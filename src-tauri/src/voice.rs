use crate::events::emit;
use crate::util::which;
use serde_json::json;
use std::io::Read;
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};
use tauri::AppHandle;

struct RecState {
    child: Child,
    reader: Option<JoinHandle<()>>,
    buffer: Arc<Mutex<Vec<u8>>>,
}

#[derive(Default)]
pub struct VoiceRecorder {
    inner: Mutex<Option<RecState>>,
}

const SAMPLE_RATE: u32 = 16000;
const MAX_SECONDS: usize = 90;

fn recorder_candidates() -> Vec<(String, Vec<String>)> {
    let mut v: Vec<(String, Vec<String>)> = Vec::new();
    if cfg!(target_os = "linux") {
        if let Some(p) = which("parec") {
            v.push((p, vec!["--format=s16le".into(), "--rate=16000".into(), "--channels=1".into(), "--raw".into()]));
        }
        if let Some(a) = which("arecord") {
            v.push((a, vec!["-f".into(), "S16_LE".into(), "-r".into(), "16000".into(), "-c".into(), "1".into(), "-t".into(), "raw".into(), "-q".into()]));
        }
        if let Some(ff) = which("ffmpeg") {
            v.push((ff.clone(), vec!["-loglevel".into(), "error".into(), "-f".into(), "pulse".into(), "-i".into(), "default".into(), "-f".into(), "s16le".into(), "-ar".into(), "16000".into(), "-ac".into(), "1".into(), "pipe:1".into()]));
            v.push((ff, vec!["-loglevel".into(), "error".into(), "-f".into(), "alsa".into(), "-i".into(), "default".into(), "-f".into(), "s16le".into(), "-ar".into(), "16000".into(), "-ac".into(), "1".into(), "pipe:1".into()]));
        }
    } else if cfg!(target_os = "macos") {
        if let Some(ff) = which("ffmpeg") {
            v.push((ff, vec!["-loglevel".into(), "error".into(), "-f".into(), "avfoundation".into(), "-i".into(), ":0".into(), "-f".into(), "s16le".into(), "-ar".into(), "16000".into(), "-ac".into(), "1".into(), "pipe:1".into()]));
        }
    } else if cfg!(target_os = "windows") {
        if let Some(ff) = which("ffmpeg") {
            v.push((ff, vec!["-loglevel".into(), "error".into(), "-f".into(), "dshow".into(), "-i".into(), "audio=default".into(), "-f".into(), "s16le".into(), "-ar".into(), "16000".into(), "-ac".into(), "1".into(), "pipe:1".into()]));
        }
    }
    v
}

impl VoiceRecorder {
    pub fn start(&self, app: AppHandle) -> Result<(), (String, String)> {
        let mut guard = self.inner.lock().unwrap();
        if guard.is_some() {
            return Ok(());
        }
        let candidates = recorder_candidates();
        if candidates.is_empty() {
            return Err((
                "No audio recorder found.".into(),
                "Install PulseAudio/PipeWire tools (parec), alsa-utils (arecord), or ffmpeg — or type your task instead.".into(),
            ));
        }
        let mut last_err = String::new();
        for (bin, args) in candidates {
            let args_ref: Vec<&str> = args.iter().map(|s| s.as_str()).collect();
            let spawn = Command::new(&bin).args(&args_ref).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn();
            let mut child = match spawn {
                Ok(c) => c,
                Err(e) => { last_err = format!("{}: {}", bin, e); continue; }
            };
            // Give the recorder a moment to fail if there is no device.
            std::thread::sleep(Duration::from_millis(220));
            if let Ok(Some(status)) = child.try_wait() {
                let mut err = String::new();
                if let Some(mut se) = child.stderr.take() { let _ = se.read_to_string(&mut err); }
                last_err = format!("{} exited ({}): {}", bin, status, err.trim().chars().take(140).collect::<String>());
                continue;
            }
            let mut stdout = match child.stdout.take() {
                Some(s) => s,
                None => { let _ = child.kill(); continue; }
            };
            let buffer = Arc::new(Mutex::new(Vec::<u8>::with_capacity(SAMPLE_RATE as usize * 4)));
            let buf_clone = buffer.clone();
            let app_clone = app.clone();
            let reader = std::thread::spawn(move || {
                let mut chunk = [0u8; 2048];
                let max_bytes = SAMPLE_RATE as usize * 2 * MAX_SECONDS;
                let mut last_emit = Instant::now();
                let mut pending: Vec<u8> = Vec::new();
                loop {
                    match stdout.read(&mut chunk) {
                        Ok(0) => break,
                        Ok(n) => {
                            pending.extend_from_slice(&chunk[..n]);
                            // Compute RMS on complete i16 samples.
                            if pending.len() >= 2 {
                                let samples = pending.len() / 2;
                                let mut sum = 0.0f64;
                                for i in 0..samples {
                                    let v = i16::from_le_bytes([pending[i * 2], pending[i * 2 + 1]]) as f64;
                                    sum += v * v;
                                }
                                let rms = (sum / samples as f64).sqrt() / 32768.0;
                                let level = (rms * 5.0).clamp(0.0, 1.0);
                                if last_emit.elapsed() >= Duration::from_millis(55) {
                                    last_emit = Instant::now();
                                    emit(&app_clone, "voice", "level", json!({ "level": level }));
                                }
                                if let Ok(mut b) = buf_clone.lock() {
                                    if b.len() < max_bytes {
                                        let take = pending.len().min(max_bytes - b.len());
                                        b.extend_from_slice(&pending[..take]);
                                    }
                                }
                                pending.clear();
                            }
                        }
                        Err(_) => break,
                    }
                }
                emit(&app_clone, "voice", "level", json!({ "level": 0.0 }));
            });
            *guard = Some(RecState { child, reader: Some(reader), buffer });
            return Ok(());
        }
        Err((
            format!("Couldn't start a microphone recorder. {}", last_err),
            "Check that a microphone is connected and PipeWire/PulseAudio or ALSA is running — or just type your task.".into(),
        ))
    }

    fn take_state(&self) -> Option<RecState> {
        self.inner.lock().unwrap().take()
    }

    pub fn stop_raw(&self) -> Result<Vec<u8>, (String, String)> {
        let Some(mut st) = self.take_state() else {
            return Err(("Nothing is recording.".into(), String::new()));
        };
        let _ = st.child.kill();
        let _ = st.child.wait();
        if let Some(r) = st.reader.take() { let _ = r.join(); }
        let pcm = st.buffer.lock().map(|b| b.clone()).unwrap_or_default();
        if pcm.len() < SAMPLE_RATE as usize / 2 {
            return Err(("That recording was empty — try again, a little closer to the mic.".into(), String::new()));
        }
        Ok(wrap_wav(&pcm))
    }

    pub fn cancel(&self) {
        if let Some(mut st) = self.take_state() {
            let _ = st.child.kill();
            let _ = st.child.wait();
            if let Some(r) = st.reader.take() { let _ = r.join(); }
        }
    }
}

fn wrap_wav(pcm: &[u8]) -> Vec<u8> {
    let data_len = pcm.len() as u32;
    let mut out = Vec::with_capacity(44 + pcm.len());
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + data_len).to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes()); // PCM
    out.extend_from_slice(&1u16.to_le_bytes()); // mono
    out.extend_from_slice(&SAMPLE_RATE.to_le_bytes());
    out.extend_from_slice(&(SAMPLE_RATE * 2).to_le_bytes());
    out.extend_from_slice(&2u16.to_le_bytes());
    out.extend_from_slice(&16u16.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data_len.to_le_bytes());
    out.extend_from_slice(pcm);
    out
}
