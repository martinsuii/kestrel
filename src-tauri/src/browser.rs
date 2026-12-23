//! Kestrel's own Playwright Chromium browser (separate optional download).
//!
//! The Playwright Node helper is embedded in the app and written to
//! `~/.local/share/kestrel/browser/helper.mjs`. The separate download is the
//! Playwright package + Chromium browser, installed on demand through the
//! animated setup guide. Once installed, `behavior.browserReady` is persisted
//! and the browser skill can be loaded by the agent.

use crate::events::emit;
use crate::util::which;
use serde_json::{json, Value};
use std::io::{BufRead, BufReader, Write};
use tokio::io::AsyncWriteExt as TokioWrite;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::Mutex;
use std::time::Duration;
use tauri::AppHandle;

const SKILL_DOCS: &str = include_str!("../../skills/browser/SKILL.md");
const HELPER_JS: &str = include_str!("../../skills/browser/helper.mjs");

pub fn skill_docs() -> &'static str { SKILL_DOCS }

pub fn helper_dir() -> PathBuf {
    dirs::data_dir().unwrap_or_else(|| PathBuf::from(".")).join("kestrel").join("browser")
}

fn profile_dir() -> PathBuf { helper_dir().join("kestrel-browser-profile") }

fn chromium_cache_has_browser() -> bool {
    let cache = std::env::var_os("PLAYWRIGHT_BROWSERS_PATH")
        .map(PathBuf::from)
        .unwrap_or_else(|| dirs::cache_dir().unwrap_or_else(|| PathBuf::from(".")).join("ms-playwright"));
    let Ok(rd) = std::fs::read_dir(cache) else { return false; };
    for ent in rd.flatten() {
        let name = ent.file_name().to_string_lossy().to_string();
        if !name.starts_with("chromium-") { continue; }
        let p = ent.path();
        for rel in ["chrome-linux/chrome", "chrome-linux64/chrome", "chrome-linux/headless_shell"] {
            if p.join(rel).exists() { return true; }
        }
    }
    false
}

pub fn is_installed() -> bool {
    let dir = helper_dir();
    if !dir.join("node_modules/playwright/package.json").exists() { return false; }
    if chromium_cache_has_browser() { return true; }
    // Fallback: ask Playwright for its executable path (covers custom caches).
    let node = which("node");
    let Some(node) = node else { return false; };
    if !dir.join("helper.mjs").exists() { return false; }
    let out = Command::new(node)
        .arg(dir.join("helper.mjs"))
        .current_dir(&dir)
        .env("PLAYWRIGHT_BROWSERS_PATH", std::env::var("PLAYWRIGHT_BROWSERS_PATH").unwrap_or_default())
        .stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null())
        .spawn()
        .and_then(|mut c| {
            if let Some(mut s) = c.stdin.take() { let _ = s.write_all(br#"{"action":"check"}"#); }
            c.wait_with_output()
        });
    let Ok(o) = out else { return false; };
    let v: Value = serde_json::from_slice(&o.stdout).unwrap_or(Value::Null);
    v.get("executable").and_then(|x| x.as_str()).map(|p| std::path::Path::new(p).exists()).unwrap_or(false)
}

pub fn status() -> Value {
    json!({
        "installed": is_installed(),
        "node": which("node").is_some(),
        "npm": which("npm").is_some(),
        "nodeVersion": which("node").map(|n| Command::new(n).arg("--version").output().ok().and_then(|o| String::from_utf8(o.stdout).ok()).unwrap_or_default().trim().to_string()).unwrap_or_default(),
        "dir": helper_dir().to_string_lossy(),
    })
}

fn write_helper() -> Result<(), String> {
    let dir = helper_dir();
    std::fs::create_dir_all(&dir).map_err(|e| format!("Could not create browser dir: {}", e))?;
    std::fs::write(dir.join("helper.mjs"), HELPER_JS).map_err(|e| format!("Could not write helper: {}", e))?;
    Ok(())
}

fn emit_progress(app: &AppHandle, phase: &str, line: &str, percent: Option<u8>) {
    emit(app, "browser", "setup_progress", json!({ "phase": phase, "line": line, "percent": percent }));
}

fn run_stream(mut cmd: Command, app: &AppHandle, phase: &str) -> Result<(), String> {
    cmd.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
    let mut child = cmd.spawn().map_err(|e| format!("Could not start installer: {}", e))?;
    let stderr = child.stderr.take();
    let app2 = app.clone();
    let phase2 = phase.to_string();
    let reader = std::thread::spawn(move || {
        if let Some(se) = stderr {
            for line in BufReader::new(se).lines().map_while(Result::ok) {
                let l = line.trim().to_string();
                if !l.is_empty() { emit_progress(&app2, &phase2, &l.chars().take(240).collect::<String>(), None); }
            }
        }
    });
    if let Some(so) = child.stdout.take() {
        for line in BufReader::new(so).lines().map_while(Result::ok) {
            let l = line.trim().to_string();
            if !l.is_empty() { emit_progress(app, phase, &l.chars().take(240).collect::<String>(), None); }
        }
    }
    let _ = reader.join();
    let status = child.wait().map_err(|e| format!("Installer failed: {}", e))?;
    if !status.success() { return Err(format!("Installer exited with status {}", status)); }
    Ok(())
}

/// Install the separate browser download (Playwright package + Chromium).
pub fn install(app: &AppHandle) -> Result<Value, String> {
    let Some(npm) = which("npm") else {
        return Err("npm is required to download the browser runtime. Install Node.js/npm and try again.".into());
    };
    if which("node").is_none() { return Err("node is required to run the browser helper.".into()); }
    write_helper()?;
    let dir = helper_dir();
    emit_progress(app, "start", "Preparing Kestrel browser…", Some(4));
    emit_progress(app, "runtime", "Downloading Playwright runtime (npm)…", Some(10));
    let mut c1 = Command::new(&npm);
    c1.args(["install", "--no-audit", "--no-fund", "--prefix"]).arg(&dir).arg("playwright@latest").current_dir(&dir);
    run_stream(c1, app, "runtime")?;
    emit_progress(app, "browser", "Downloading Chromium (separate download)…", Some(45));
    let cli = dir.join("node_modules").join("playwright").join("cli.js");
    if !cli.exists() { return Err("Playwright CLI was not installed correctly.".into()); }
    let mut c2 = Command::new(which("node").unwrap());
    c2.arg(&cli).args(["install", "chromium"]).current_dir(&dir);
    run_stream(c2, app, "browser")?;
    if !is_installed() {
        return Err("Install finished but Chromium was not found. Check the log and try again.".into());
    }
    emit_progress(app, "done", "Playwright Chromium is ready!", Some(100));
    Ok(status())
}

struct Running { pid: u32, port: u16 }
static BROWSER: Mutex<Option<Running>> = Mutex::new(None);

fn port_open(port: u16) -> bool {
    std::net::TcpStream::connect_timeout(&std::net::SocketAddr::from(([127, 0, 0, 1], port)), Duration::from_millis(160)).is_ok()
}

fn chromium_executable() -> Result<String, String> {
    let node = which("node").ok_or("node is not installed")?;
    let dir = helper_dir();
    write_helper()?;
    let mut child = Command::new(node).arg(dir.join("helper.mjs")).current_dir(&dir)
        .stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().map_err(|e| e.to_string())?;
    if let Some(mut s) = child.stdin.take() { let _ = s.write_all(br#"{"action":"check"}"#); }
    let out = child.wait_with_output().map_err(|e| e.to_string())?;
    let v: Value = serde_json::from_slice(&out.stdout).unwrap_or(Value::Null);
    v.get("executable").and_then(|x| x.as_str()).filter(|p| !p.is_empty()).map(|s| s.to_string())
        .ok_or_else(|| "Playwright Chromium executable not found".to_string())
}

fn ensure_running() -> Result<u16, String> {
    {
        let mut guard = BROWSER.lock().unwrap();
        if let Some(r) = guard.as_ref() {
            if std::path::Path::new(&format!("/proc/{}", r.pid)).exists() && port_open(r.port) {
                return Ok(r.port);
            }
        }
        *guard = None;
    }
    if !is_installed() { return Err("Browser is not installed yet.".into()); }
    let exe = chromium_executable()?;
    let profile = profile_dir();
    let _ = std::fs::create_dir_all(&profile);
    // Clean up a leftover Kestrel-managed Chromium that might hold the profile lock.
    let _ = Command::new("pkill").args(["-f", "kestrel-browser-profile"]).stdout(Stdio::null()).stderr(Stdio::null()).status();
    let port = std::net::TcpListener::bind(("127.0.0.1", 0)).map_err(|e| e.to_string())?.local_addr().map_err(|e| e.to_string())?.port();
    let _ = std::fs::create_dir_all(&profile);
    let profile_marker = profile.join("kestrel-browser-profile");
    let _ = std::fs::write(&profile_marker, b"kestrel");
    let child = Command::new(&exe)
        .args([
            &format!("--remote-debugging-port={}", port),
            "--remote-debugging-address=127.0.0.1",
            &format!("--user-data-dir={}", profile.to_string_lossy()),
            "--no-first-run", "--no-default-browser-check", "--disable-dev-shm-usage",
            "--disable-session-crashed-bubble", "--hide-crash-restore-bubble",
            "--window-size=1440,920",
            "--new-window", "about:blank",
        ])
        .stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null())
        .spawn()
        .map_err(|e| format!("Could not launch Chromium: {}", e))?;
    // Note: we also include the marker in the profile path itself via kestrel-browser-profile string
    // in the profile directory name so pkill targets only our managed browser.
    let pid = child.id();
    for _ in 0..55 {
        if port_open(port) {
            *BROWSER.lock().unwrap() = Some(Running { pid, port });
            return Ok(port);
        }
        std::thread::sleep(Duration::from_millis(120));
    }
    let _ = Command::new("kill").arg(pid.to_string()).status();
    Err("Chromium did not start its debugging port in time.".into())
}

/// Kill Kestrel's managed Chromium and clear the cached process state.
pub fn reset_browser() {
    if let Ok(mut g) = BROWSER.lock() {
        if let Some(r) = g.take() {
            let _ = Command::new("kill").arg(r.pid.to_string()).stdout(Stdio::null()).stderr(Stdio::null()).status();
        }
    }
    let _ = Command::new("pkill").args(["-f", "kestrel-browser-profile"]).stdout(Stdio::null()).stderr(Stdio::null()).status();
}

/// Run one Playwright browser action and return a model-readable snapshot.
pub async fn run_action(action: &Value) -> Result<String, String> {
    if !is_installed() { return Err("Browser is not set up yet. Call load_skill for browser first.".into()); }
    let atype = action.get("type").and_then(|v| v.as_str()).unwrap_or("");
    let mut cmd = serde_json::Map::new();
    let act = match atype {
        "browser_navigate" => { cmd.insert("url".into(), action.get("url").cloned().unwrap_or(Value::Null)); "navigate" }
        "browser_snapshot" => "snapshot",
        "browser_click" => { cmd.insert("ref".into(), action.get("ref").cloned().unwrap_or(Value::Null)); "click" }
        "browser_fill" => { cmd.insert("ref".into(), action.get("ref").cloned().unwrap_or(Value::Null)); cmd.insert("text".into(), action.get("text").cloned().unwrap_or(Value::Null)); "fill" }
        "browser_select" => { cmd.insert("ref".into(), action.get("ref").cloned().unwrap_or(Value::Null)); cmd.insert("value".into(), action.get("value").or_else(|| action.get("option")).cloned().unwrap_or(Value::Null)); "select" }
        "browser_press" => { cmd.insert("key".into(), action.get("key").or_else(|| action.get("keys")).cloned().unwrap_or(Value::Null)); "press" }
        "browser_scroll" => { cmd.insert("dy".into(), action.get("dy").cloned().unwrap_or(json!(600))); "scroll" }
        "browser_back" => "back",
        "browser_forward" => "forward",
        "browser_reload" => "reload",
        "browser_tabs" => "tabs",
        "browser_new_tab" => { cmd.insert("url".into(), action.get("url").cloned().unwrap_or(Value::Null)); "new_tab" }
        "browser_close_tab" => { cmd.insert("index".into(), action.get("index").cloned().unwrap_or(Value::Null)); "close_tab" }
        "browser_close" => "close",
        _ => return Err(format!("Unknown browser action: {}", atype)),
    };
    if atype == "browser_close" {
        if let Ok(mut g) = BROWSER.lock() { *g = None; }
    }
    let port = tokio::task::spawn_blocking(ensure_running).await.map_err(|e| e.to_string())??;
    cmd.insert("action".into(), json!(act));
    cmd.insert("port".into(), json!(port));
    let node = which("node").ok_or("node is not installed")?;
    let dir = helper_dir();
    let payload = serde_json::to_string(&Value::Object(cmd)).unwrap_or_default();
    let fut = async move {
        let mut child = tokio::process::Command::new(node)
            .arg(dir.join("helper.mjs"))
            .current_dir(&dir)
            .stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped())
            .kill_on_drop(true)
            .spawn()
            .map_err(|e| format!("Could not start browser helper: {}", e))?;
        if let Some(mut s) = child.stdin.take() {
            let _ = s.write_all(payload.as_bytes()).await;
            drop(s);
        }
        child.wait_with_output().await.map_err(|e| format!("Browser helper failed: {}", e))
    };
    let timeout_secs = if atype == "browser_navigate" || atype == "browser_reload" { 28 } else { 16 };
    let out = match tokio::time::timeout(Duration::from_secs(timeout_secs), fut).await {
        Ok(Ok(o)) => o,
        Ok(Err(e)) => { reset_browser(); return Err(e); }
        Err(_) => {
            reset_browser();
            return Err(format!("Browser action timed out after {}s. The managed browser was reset — try again.", timeout_secs));
        }
    };
    let v: Value = serde_json::from_slice(&out.stdout).unwrap_or(Value::Null);
    if !v.get("ok").and_then(|x| x.as_bool()).unwrap_or(false) {
        let err = v.get("error").and_then(|x| x.as_str()).unwrap_or("Browser helper failed").to_string();
        let lower = err.to_lowercase();
        if lower.contains("econnrefused") || lower.contains("connect") || lower.contains("browser has been closed") || lower.contains("target closed") || lower.contains("websocket") {
            reset_browser();
        }
        let stderr = String::from_utf8_lossy(&out.stderr);
        let msg = if err.trim().is_empty() && !stderr.trim().is_empty() { stderr.trim().chars().take(400).collect() } else { err.chars().take(500).collect() };
        return Err(msg);
    }
    let r = v.get("result").cloned().unwrap_or(Value::Null);
    let urlt = r.get("url").and_then(|x| x.as_str()).unwrap_or("");
    let title = r.get("title").and_then(|x| x.as_str()).unwrap_or("");
    let mut out_s = String::new();
    if !urlt.is_empty() { out_s.push_str(&format!("Page: {} — {}\n", title, urlt)); }
    if let Some(els) = r.get("elements").and_then(|x| x.as_array()) {
        if !els.is_empty() { out_s.push_str("Interactive elements (use these refs):\n"); }
        for el in els.iter().take(70) {
            let rf = el.get("ref").and_then(|x| x.as_str()).unwrap_or("");
            let role = el.get("role").and_then(|x| x.as_str()).unwrap_or("");
            let name = el.get("name").and_then(|x| x.as_str()).unwrap_or("");
            let val = el.get("value").and_then(|x| x.as_str()).unwrap_or("");
            let href = el.get("href").and_then(|x| x.as_str()).unwrap_or("");
            if rf.is_empty() { continue; }
            out_s.push_str(&format!("[{}] {} \"{}\"", rf, role, name.chars().take(80).collect::<String>()));
            if !val.is_empty() { out_s.push_str(&format!(" value=\"{}\"", val.chars().take(50).collect::<String>())); }
            if !href.is_empty() { out_s.push_str(&format!(" ({})", href.chars().take(100).collect::<String>())); }
            out_s.push('\n');
        }
    }
    if let Some(text) = r.get("text").and_then(|x| x.as_str()) {
        let t = text.trim();
        if !t.is_empty() {
            out_s.push_str("Visible text: ");
            out_s.push_str(&t.chars().take(1500).collect::<String>());
            out_s.push('\n');
        }
    }
    if out_s.is_empty() { out_s = r.get("summary").and_then(|x| x.as_str()).unwrap_or("Browser action completed").to_string(); }
    Ok(out_s.lines().take(100).collect::<Vec<_>>().join("\n"))
}
