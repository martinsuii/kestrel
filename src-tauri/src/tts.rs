use crate::config::ConfigStore;
use crate::providers;
use crate::util::which;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::Duration;

struct Inner {
    seq: u64,
    child: Option<Child>,
    temp: Option<PathBuf>,
}

pub struct Speaker {
    inner: Mutex<Inner>,
}

impl Speaker {
    pub fn new() -> Arc<Self> {
        Arc::new(Self { inner: Mutex::new(Inner { seq: 0, child: None, temp: None }) })
    }

    pub fn stop(&self) {
        let mut inner = self.inner.lock().unwrap();
        inner.seq += 1;
        if let Some(mut c) = inner.child.take() {
            let _ = c.kill();
            let _ = c.wait();
        }
        if let Some(p) = inner.temp.take() {
            let _ = std::fs::remove_file(p);
        }
    }

    /// Fire-and-forget narration. A newer line interrupts the previous one.
    pub fn say(self: &Arc<Self>, config: Arc<ConfigStore>, text: String) {
        let clean: String = text.split_whitespace().collect::<Vec<_>>().join(" ");
        if clean.is_empty() { return; }
        if !config.voice_cfg().speak { return; }
        let speaker = self.clone();
        tauri::async_runtime::spawn(async move {
            speaker.say_inner(config, clean).await;
        });
    }

    async fn say_inner(self: &Arc<Self>, config: Arc<ConfigStore>, clean: String) {
        let my_seq = {
            let mut inner = self.inner.lock().unwrap();
            inner.seq += 1;
            if let Some(mut c) = inner.child.take() {
                let _ = c.kill();
                let _ = c.wait();
            }
            if let Some(p) = inner.temp.take() {
                let _ = std::fs::remove_file(p);
            }
            inner.seq
        };

        let voice = config.voice_cfg();
        let mut audio: Option<Vec<u8>> = None;
        if let Ok(active) = config.runtime_with(None, None) {
            audio = providers::synthesize_speech(&config, &voice, &active, &clean).await;
        }
        if self.inner.lock().unwrap().seq != my_seq { return; }

        if let Some(bytes) = audio {
            let tmp = std::env::temp_dir().join(format!("kestrel-tts-{}.mp3", uuid::Uuid::new_v4()));
            if std::fs::write(&tmp, &bytes).is_ok() {
                if let Some(child) = spawn_player(&tmp) {
                    {
                        let mut inner = self.inner.lock().unwrap();
                        if inner.seq != my_seq {
                            drop(inner);
                            let _ = std::fs::remove_file(&tmp);
                            return;
                        }
                        inner.child = Some(child);
                        inner.temp = Some(tmp.clone());
                    }
                    // Clean the temp clip once the player has surely opened it.
                    std::thread::spawn(move || {
                        std::thread::sleep(Duration::from_secs(8));
                        let _ = std::fs::remove_file(&tmp);
                    });
                    return;
                }
                let _ = std::fs::remove_file(&tmp);
            }
        }
        // System voice fallback.
        if let Some(child) = spawn_system_voice(&clean) {
            let mut inner = self.inner.lock().unwrap();
            if inner.seq == my_seq {
                inner.child = Some(child);
            } else {
                drop(inner);
            }
        }
    }
}

fn spawn_player(file: &std::path::Path) -> Option<Child> {
    let path = file.to_str()?.to_string();
    if cfg!(target_os = "macos") {
        if let Some(bin) = which("afplay") {
            return Command::new(bin).arg(&path).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().ok();
        }
        return None;
    }
    if cfg!(target_os = "windows") {
        if let Some(ps) = which("powershell").or_else(|| which("pwsh")) {
            let script = format!(
                "Add-Type -AssemblyName presentationCore; $p = New-Object System.Windows.Media.MediaPlayer; $p.Open([uri]'{}'); $p.Play(); Start-Sleep -Seconds 12",
                path.replace('\'', "''")
            );
            return Command::new(ps).args(["-NoProfile", "-Command", &script]).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().ok();
        }
        return None;
    }
    // Linux: ffplay handles mp3 without touching a speaker server directly.
    if let Some(ff) = which("ffplay") {
        return Command::new(ff).args(["-nodisp", "-autoexit", "-loglevel", "quiet", &path]).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().ok();
    }
    if let Some(mp) = which("mpg123") {
        return Command::new(mp).args(["-q", &path]).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().ok();
    }
    None
}

fn spawn_system_voice(text: &str) -> Option<Child> {
    if cfg!(target_os = "macos") {
        let bin = which("say")?;
        return Command::new(bin).args(["-r", "205", text]).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().ok();
    }
    if cfg!(target_os = "windows") {
        let ps = which("powershell").or_else(|| which("pwsh"))?;
        let safe = text.replace('\'', "''");
        let script = format!("Add-Type -AssemblyName System.Speech; $s = New-Object System.Speech.Synthesis.SpeechSynthesizer; $s.Rate = 1; $s.Speak('{}')", safe);
        return Command::new(ps).args(["-NoProfile", "-Command", &script]).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().ok();
    }
    let bin = which("espeak-ng").or_else(|| which("espeak"))?;
    Command::new(bin).args(["-s", "168", "-p", "48", "-a", "115", "--", text]).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().ok()
}
