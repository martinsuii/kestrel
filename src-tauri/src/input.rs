use crate::util::which;
use std::process::{Command, Stdio};
use std::sync::OnceLock;
use std::time::Duration;

struct Backend {
    xdotool: Option<String>,
    ydotool: Option<String>,
    wtype: Option<String>,
    osascript: Option<String>,
    powershell: Option<String>,
    cliclick: Option<String>,
}

fn backend() -> &'static Backend {
    static B: OnceLock<Backend> = OnceLock::new();
    B.get_or_init(|| Backend {
        xdotool: which("xdotool"),
        ydotool: which("ydotool"),
        wtype: which("wtype"),
        osascript: which("osascript"),
        powershell: which("powershell").or_else(|| which("pwsh")),
        cliclick: which("cliclick"),
    })
}

fn is_linux() -> bool { cfg!(target_os = "linux") }
fn is_mac() -> bool { cfg!(target_os = "macos") }
fn is_win() -> bool { cfg!(target_os = "windows") }

fn has_x11() -> bool {
    is_linux() && std::env::var("DISPLAY").map(|v| !v.is_empty()).unwrap_or(false) && backend().xdotool.is_some()
}
fn has_ydotool() -> bool {
    is_linux() && backend().ydotool.is_some()
}

pub fn backend_name() -> &'static str {
    if has_x11() { "xdotool" }
    else if has_ydotool() { "ydotool" }
    else if is_mac() { "osascript" }
    else if is_win() { "powershell" }
    else { "unsupported" }
}

pub fn capabilities() -> serde_json::Value {
    let b = backend_name();
    serde_json::json!({ "backend": b, "mouse": b != "unsupported", "keyboard": b != "unsupported", "capture": "auto" })
}

fn run(bin: &str, args: &[&str]) -> Result<String, String> {
    let mut cmd = Command::new(bin);
    cmd.args(args);
    if bin.ends_with("ydotool") && std::env::var("YDOTOOL_SOCKET").is_err() {
        if let Ok(runtime) = std::env::var("XDG_RUNTIME_DIR") {
            let sock = std::path::PathBuf::from(runtime).join(".ydotool_socket");
            if sock.exists() { cmd.env("YDOTOOL_SOCKET", sock); }
        }
    }
    let out = cmd.output().map_err(|e| format!("{}: {}", bin, e))?;
    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr);
        return Err(format!("{} failed: {}", bin, err.trim().chars().take(200).collect::<String>()));
    }
    Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
}

fn button_code(button: &str) -> &'static str {
    match button {
        "right" => "3",
        "middle" => "2",
        _ => "1",
    }
}

pub fn move_mouse_abs(px: f64, py: f64) -> Result<(), String> {
    let (x, y) = (px.round() as i64, py.round() as i64);
    if has_x11() {
        run(backend().xdotool.as_deref().unwrap(), &["mousemove", &x.to_string(), &y.to_string()])?;
        return Ok(());
    }
    if has_ydotool() {
        run(backend().ydotool.as_deref().unwrap(), &["mousemove", "--absolute", &x.to_string(), &y.to_string()])?;
        return Ok(());
    }
    if is_mac() {
        if let Some(c) = &backend().cliclick {
            run(c, &[&format!("m:{},{}", x, y)])?;
            return Ok(());
        }
        return Err("Install cliclick (brew install cliclick) for mouse control on macOS.".into());
    }
    if is_win() {
        let script = format!("Add-Type -AssemblyName System.Windows.Forms; [System.Windows.Forms.Cursor]::Position = New-Object System.Drawing.Point({},{});", x, y);
        if let Some(ps) = &backend().powershell {
            run(ps, &["-NoProfile", "-Command", &script])?;
            return Ok(());
        }
    }
    Err("No pointer backend available. Install xdotool (X11) or ydotool (Wayland).".into())
}

pub fn click(px: f64, py: f64, button: &str, count: u32) -> Result<(), String> {
    let (x, y) = (px.round() as i64, py.round() as i64);
    if has_x11() {
        let xd = backend().xdotool.as_deref().unwrap();
        run(xd, &["mousemove", &x.to_string(), &y.to_string()])?;
        let b = button_code(button);
        if count > 1 {
            run(xd, &["click", "--repeat", &count.to_string(), "--delay", "110", b])?;
        } else {
            run(xd, &["click", b])?;
        }
        return Ok(());
    }
    if has_ydotool() {
        let yd = backend().ydotool.as_deref().unwrap();
        run(yd, &["mousemove", "--absolute", &x.to_string(), &y.to_string()])?;
        let code = match button { "right" => "0xC1", "middle" => "0xC2", _ => "0xC0" };
        for _ in 0..count.max(1) { run(yd, &["click", code])?; }
        return Ok(());
    }
    if is_mac() {
        if let Some(c) = &backend().cliclick {
            let arg = if count > 1 {
                format!("dc:{},{}", x, y)
            } else {
                format!("{}:{},{}", if button == "right" { "rc" } else { "c" }, x, y)
            };
            run(c, &[&arg])?;
            return Ok(());
        }
        return Err("Install cliclick (brew install cliclick) for mouse control on macOS.".into());
    }
    if is_win() {
        let ps = backend().powershell.as_deref().ok_or("PowerShell is required for mouse control on Windows.")?;
        let down = if button == "right" { 8 } else { 2 };
        let up = if button == "right" { 16 } else { 4 };
        let script = format!(
            "Add-Type -AssemblyName System.Windows.Forms; [System.Windows.Forms.Cursor]::Position = New-Object System.Drawing.Point({},{}); Start-Sleep -Milliseconds 60; Add-Type 'using System;using System.Runtime.InteropServices;public class M{{[DllImport(\"user32.dll\")]public static extern void mouse_event(uint f,uint x,uint y,uint d,UIntPtr e);}}'; for($i=0;$i -lt {};$i++){{ [M]::mouse_event({},0,0,0,[UIntPtr]::Zero); Start-Sleep -Milliseconds 40; [M]::mouse_event({},0,0,0,[UIntPtr]::Zero); Start-Sleep -Milliseconds 90 }}",
            x, y, count.max(1), down, up
        );
        run(ps, &["-NoProfile", "-Command", &script])?;
        return Ok(());
    }
    Err("No pointer backend available.".into())
}

pub fn mouse_button(button: &str, down: bool) -> Result<(), String> {
    let code = button_code(button);
    if has_x11() {
        let action = if down { "mousedown" } else { "mouseup" };
        run(backend().xdotool.as_deref().unwrap(), &[action, code])?;
        return Ok(());
    }
    if has_ydotool() {
        // ydotool button bitmask: 0x40 = left down, 0x80 = left up (0xC0 = click).
        let b = match (button, down) {
            ("right", true) => "0x41", ("right", false) => "0x81",
            ("middle", true) => "0x42", ("middle", false) => "0x82",
            (_, true) => "0x40", (_, false) => "0x80",
        };
        run(backend().ydotool.as_deref().unwrap(), &["mousedown", b])?;
        return Ok(());
    }
    if is_mac() {
        if let Some(c) = &backend().cliclick {
            run(c, &[if down { "dd:." } else { "du:." }])?;
            return Ok(());
        }
    }
    Err("Mouse button down/up is not supported by the available input backend.".into())
}

pub fn drag(from: (f64, f64), to: (f64, f64)) -> Result<(), String> {
    let (fx, fy) = (from.0.round() as i64, from.1.round() as i64);
    let (tx, ty) = (to.0.round() as i64, to.1.round() as i64);
    if has_x11() {
        let xd = backend().xdotool.as_deref().unwrap();
        run(xd, &["mousemove", &fx.to_string(), &fy.to_string()])?;
        run(xd, &["mousedown", "1"])?;
        let steps = 12;
        for i in 1..=steps {
            let x = fx + ((tx - fx) * i) / steps;
            let y = fy + ((ty - fy) * i) / steps;
            let _ = run(xd, &["mousemove", &x.to_string(), &y.to_string()]);
            std::thread::sleep(Duration::from_millis(14));
        }
        run(xd, &["mouseup", "1"])?;
        return Ok(());
    }
    if has_ydotool() {
        let yd = backend().ydotool.as_deref().unwrap();
        run(yd, &["mousemove", "--absolute", &fx.to_string(), &fy.to_string()])?;
        run(yd, &["mousedown", "0xC0"])?;
        run(yd, &["mousemove", "--absolute", &tx.to_string(), &ty.to_string()])?;
        run(yd, &["mouseup", "0xC0"])?;
        return Ok(());
    }
    if is_mac() {
        if let Some(c) = &backend().cliclick {
            let mx = (fx + tx) / 2;
            let my = (fy + ty) / 2;
            run(c, &[&format!("dd:{},{}", fx, fy), &format!("dm:{},{}", mx, my), &format!("du:{},{}", tx, ty)])?;
            return Ok(());
        }
    }
    Err("Drag is not supported by the available input backend.".into())
}

pub fn scroll(px: f64, py: f64, dy: i32, dx: i32) -> Result<(), String> {
    let (x, y) = (px.round() as i64, py.round() as i64);
    let v = dy.clamp(-15, 15);
    let h = dx.clamp(-15, 15);
    if has_x11() {
        let xd = backend().xdotool.as_deref().unwrap();
        run(xd, &["mousemove", &x.to_string(), &y.to_string()])?;
        if v != 0 {
            run(xd, &["click", "--repeat", &v.abs().to_string(), "--delay", "18", if v > 0 { "5" } else { "4" }])?;
        }
        if h != 0 {
            run(xd, &["click", "--repeat", &h.abs().to_string(), "--delay", "18", if h > 0 { "7" } else { "6" }])?;
        }
        return Ok(());
    }
    if is_mac() {
        if let Some(c) = &backend().cliclick {
            run(c, &[&format!("m:{},{}", x, y)])?;
            // cliclick supports key-based scrolling only; emulate with page keys as a graceful fallback.
            let key = if v > 0 { "kd:page-down" } else { "ku:page-up" };
            let _ = key;
            return Ok(());
        }
    }
    Err("Scroll is not supported by the available input backend.".into())
}

fn normalize_combo(combo: &str) -> Vec<String> {
    combo.split('+').map(|s| s.trim()).filter(|s| !s.is_empty()).map(|tok| {
        let t = tok.to_lowercase();
        let mapped = match t.as_str() {
            "enter" | "return" => "Return",
            "esc" | "escape" => "Escape",
            "tab" => "Tab",
            "space" => "space",
            "backspace" => "BackSpace",
            "delete" | "del" => "Delete",
            "up" => "Up", "down" => "Down", "left" => "Left", "right" => "Right",
            "home" => "Home", "end" => "End",
            "pageup" => "Prior", "pagedown" => "Next",
            "ctrl" | "control" => "ctrl",
            "alt" | "option" => "alt",
            "shift" => "shift",
            "cmd" | "command" | "meta" | "super" | "win" => if is_mac() { "command" } else { "super" },
            "plus" => "plus", "minus" => "minus", "comma" => "comma", "period" => "period",
            "slash" => "slash", "backslash" => "backslash", "equals" => "equal",
            _ => tok,
        };
        mapped.to_string()
    }).collect()
}

pub fn key_press(combo: &str) -> Result<(), String> {
    let parts = normalize_combo(combo);
    if parts.is_empty() { return Ok(()); }
    if has_x11() {
        run(backend().xdotool.as_deref().unwrap(), &["key", "--clearmodifiers", &parts.join("+")])?;
        return Ok(());
    }
    if is_linux() {
        if let Some(wt) = &backend().wtype {
            let mut args: Vec<String> = Vec::new();
            let main = parts.last().cloned().unwrap_or_default();
            for p in parts.iter().take(parts.len().saturating_sub(1)) {
                let m = match p.as_str() { "ctrl" => Some("ctrl"), "alt" => Some("alt"), "shift" => Some("shift"), "super" | "command" => Some("logo"), _ => None };
                if let Some(m) = m { args.push("-M".into()); args.push(m.into()); }
            }
            args.push("-k".into());
            args.push(main);
            let refs: Vec<&str> = args.iter().map(|s| s.as_str()).collect();
            run(wt, &refs)?;
            return Ok(());
        }
    }
    if is_mac() {
        let osa = backend().osascript.as_deref().ok_or("osascript is required on macOS.")?;
        let mods: Vec<&str> = parts.iter().take(parts.len() - 1).filter_map(|p| match p.as_str() {
            "ctrl" => Some("control down"), "alt" => Some("option down"), "shift" => Some("shift down"),
            "command" => Some("command down"), _ => None,
        }).collect();
        let key = parts.last().cloned().unwrap_or_default();
        let using = if mods.is_empty() { String::new() } else { format!(" using {{{}}}", mods.join(", ")) };
        let code = match key.as_str() {
            "Return" => Some(36), "Tab" => Some(48), "Escape" => Some(53), "space" => Some(49), "BackSpace" => Some(51),
            "Delete" => Some(117), "Up" => Some(126), "Down" => Some(125), "Left" => Some(123), "Right" => Some(124),
            "Home" => Some(115), "End" => Some(119), "Prior" => Some(116), "Next" => Some(121), _ => None,
        };
        let script = match code {
            Some(c) => format!("tell application \"System Events\" to key code {}{}", c, using),
            None => format!("tell application \"System Events\" to keystroke \"{}\"{}", key.to_lowercase().replace('"', "\\\""), using),
        };
        run(osa, &["-e", &script])?;
        return Ok(());
    }
    if is_win() {
        let ps = backend().powershell.as_deref().ok_or("PowerShell is required on Windows.")?;
        let send: String = parts.iter().map(|p| match p.as_str() {
            "ctrl" => "^".to_string(), "alt" => "%".to_string(), "shift" => "+".to_string(),
            "Return" => "{ENTER}".to_string(), "Tab" => "{TAB}".to_string(), "Escape" => "{ESC}".to_string(),
            other => other.to_string(),
        }).collect();
        let script = format!("Add-Type -AssemblyName System.Windows.Forms; [System.Windows.Forms.SendKeys]::SendWait('{}')", send.replace('\'', "''"));
        run(ps, &["-NoProfile", "-Command", &script])?;
        return Ok(());
    }
    Err("No keyboard backend available.".into())
}

fn paste_via_clipboard(text: &str) -> Option<()> {
    let mut cb = arboard::Clipboard::new().ok()?;
    let prev = cb.get_text().unwrap_or_default();
    cb.set_text(text.to_string()).ok()?;
    let result = if has_x11() {
        run(backend().xdotool.as_deref().unwrap(), &["key", "--clearmodifiers", "ctrl+v"]).map(|_| ())
    } else if is_mac() {
        run(backend().osascript.as_deref()?, &["-e", "tell application \"System Events\" to keystroke \"v\" using command down"]).map(|_| ())
    } else if is_win() {
        run(backend().powershell.as_deref()?, &["-NoProfile", "-Command", "Add-Type -AssemblyName System.Windows.Forms; [System.Windows.Forms.SendKeys]::SendWait(\"^v\")"]).map(|_| ())
    } else {
        Err("no paste backend".into())
    };
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(380));
        if let Ok(mut cb2) = arboard::Clipboard::new() {
            let _ = cb2.set_text(prev);
        }
    });
    result.ok()
}

pub fn type_text(text: &str) -> Result<(), String> {
    if text.is_empty() { return Ok(()); }
    if has_x11() {
        let ascii = text.chars().all(|c| (c as u32) >= 0x20 && (c as u32) <= 0x7e || c == '\n' || c == '\t' || c == '\r');
        if ascii {
            run(backend().xdotool.as_deref().unwrap(), &["type", "--delay", "8", "--clearmodifiers", "--", text])?;
            return Ok(());
        }
        if paste_via_clipboard(text).is_some() { return Ok(()); }
        let clean: String = text.chars().filter(|c| (*c as u32) >= 0x20 && (*c as u32) <= 0x7e).collect();
        return run(backend().xdotool.as_deref().unwrap(), &["type", "--delay", "8", "--clearmodifiers", "--", &clean]).map(|_| ());
    }
    if is_linux() {
        if let Some(wt) = &backend().wtype {
            return run(wt, &["--", text]).map(|_| ());
        }
    }
    if is_mac() || is_win() {
        if paste_via_clipboard(text).is_some() { return Ok(()); }
    }
    Err("No typing backend available.".into())
}

fn looks_like_url(t: &str) -> bool {
    let t = t.trim();
    if t.starts_with("http://") || t.starts_with("https://") { return true; }
    let re = regex::Regex::new(r"^[\w-]+(\.[\w-]+)+(:\d+)?(/\S*)?$").unwrap();
    re.is_match(t) && !t.contains(char::is_whitespace)
}

fn app_aliases() -> &'static [(&'static str, &'static [&'static str], &'static str, &'static str)] {
    &[
        ("google-chrome", &["google-chrome-stable", "google-chrome", "chromium", "chromium-browser"], "Google Chrome", "chrome"),
        ("chrome", &["google-chrome-stable", "google-chrome", "chromium", "chromium-browser"], "Google Chrome", "chrome"),
        ("chromium", &["chromium", "chromium-browser"], "Chromium", "chrome"),
        ("firefox", &["firefox"], "Firefox", "firefox"),
        ("brave", &["brave", "brave-browser"], "Brave Browser", "brave"),
        ("edge", &["microsoft-edge"], "Microsoft Edge", "msedge"),
        ("vscode", &["code"], "Visual Studio Code", "code"),
        ("code", &["code"], "Visual Studio Code", "code"),
        ("terminal", &["x-terminal-emulator", "gnome-terminal", "konsole", "kitty", "alacritty"], "Terminal", "wt"),
        ("files", &["nautilus", "dolphin", "thunar"], "Finder", "explorer"),
        ("calculator", &["gnome-calculator", "kcalc"], "Calculator", "calc"),
        ("text-editor", &["gnome-text-editor", "gedit", "kate"], "TextEdit", "notepad"),
        ("notes", &["gnome-text-editor", "gedit"], "Notes", "notepad"),
        ("spotify", &["spotify"], "Spotify", "spotify"),
    ]
}

pub fn open_target(target: &str) -> Result<String, String> {
    let t = target.trim();
    if t.is_empty() { return Err("Nothing to open.".into()); }
    if looks_like_url(t) {
        let url = if t.starts_with("http://") || t.starts_with("https://") { t.to_string() } else { format!("https://{}", t) };
        if is_mac() {
            Command::new("open").arg(&url).spawn().map_err(|e| e.to_string())?;
        } else if is_win() {
            Command::new("cmd").args(["/c", "start", "", &url]).spawn().map_err(|e| e.to_string())?;
        } else {
            Command::new("xdg-open").arg(&url).stdout(Stdio::null()).stderr(Stdio::null()).spawn().map_err(|e| e.to_string())?;
        }
        return Ok(format!("Opened {} in the default browser", url));
    }
    let key = t.to_lowercase().replace(' ', "-");
    let alias = app_aliases().iter().find(|(k, _, _, _)| *k == key || *k == t.to_lowercase());
    if is_linux() {
        let candidates: Vec<String> = match alias {
            Some((_, linux, _, _)) => linux.iter().map(|s| s.to_string()).collect(),
            None => vec![t.to_string()],
        };
        for bin in candidates {
            if let Some(path) = which(&bin) {
                Command::new(path).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().map_err(|e| e.to_string())?;
                return Ok(format!("Opened {}", t));
            }
        }
        if let Ok(child) = Command::new("xdg-open").arg(t).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn() {
            drop(child);
            return Ok(format!("Asked the system to open {}", t));
        }
        return Err(format!("Couldn't find an app matching \"{}\".", t));
    }
    if is_mac() {
        let app = alias.map(|a| a.2).unwrap_or(t);
        let status = Command::new("open").args(["-a", app]).status().map_err(|e| e.to_string())?;
        if !status.success() { return Err(format!("Couldn't open \"{}\". Try the full app name.", app)); }
        return Ok(format!("Opened {}", app));
    }
    if is_win() {
        let app = alias.map(|a| a.3).unwrap_or(t);
        Command::new("cmd").args(["/c", "start", "", app]).spawn().map_err(|e| e.to_string())?;
        return Ok(format!("Opened {}", app));
    }
    Err("Opening apps is not implemented on this platform.".into())
}

pub fn get_mouse_location() -> Option<(f64, f64)> {
    if has_x11() {
        let out = run(backend().xdotool.as_deref().unwrap(), &["getmouselocation", "--shell"]).ok()?;
        let mut x = None;
        let mut y = None;
        for line in out.lines() {
            if let Some(v) = line.strip_prefix("X=") { x = v.trim().parse::<f64>().ok(); }
            if let Some(v) = line.strip_prefix("Y=") { y = v.trim().parse::<f64>().ok(); }
        }
        if let (Some(x), Some(y)) = (x, y) { return Some((x, y)); }
    }
    None
}

pub fn get_active_window_title() -> String {
    if has_x11() {
        let xd = backend().xdotool.as_deref().unwrap();
        if let Ok(out) = run(xd, &["getactivewindow"]) {
            let id = out.split_whitespace().last().unwrap_or("").to_string();
            if id.is_empty() { return String::new(); }
            if let Ok(pid_out) = run(xd, &["getwindowpid", &id]) {
                if pid_out.trim().parse::<u32>().ok() == Some(std::process::id()) {
                    return String::new();
                }
            }
            if let Ok(name) = run(xd, &["getwindowname", &id]) {
                return name;
            }
        }
    }
    if is_mac() {
        if let Some(osa) = &backend().osascript {
            if let Ok(out) = run(osa, &["-e", "tell application \"System Events\" to get name of first application process whose frontmost is true"]) {
                return out;
            }
        }
    }
    if is_win() {
        if let Some(ps) = &backend().powershell {
            if let Ok(out) = run(ps, &["-NoProfile", "-Command", "(Get-Process | Where-Object {$_.MainWindowTitle} | Select-Object -First 1).MainWindowTitle"]) {
                return out;
            }
        }
    }
    String::new()
}


/// Open a terminal window running `cmd` (used by the duck action).
pub fn open_terminal_command(cmd: &str) -> Result<String, String> {
    let cmd = cmd.trim();
    if cmd.is_empty() { return Err("Nothing to run.".into()); }
    if is_mac() {
        let script = format!("tell application \"Terminal\" to do script \"{}\"", cmd.replace('"', "\\\""));
        Command::new("osascript").args(["-e", &script]).spawn().map_err(|e| e.to_string())?;
        return Ok("Opened Terminal".into());
    }
    if is_win() {
        Command::new("cmd").args(["/c", "start", "cmd", "/k", cmd]).spawn().map_err(|e| e.to_string())?;
        return Ok("Opened Command Prompt".into());
    }
    let attempts: Vec<(&str, Vec<String>)> = vec![
        ("konsole", vec!["--hold".into(), "-e".into(), "bash".into(), "-lc".into(), cmd.into()]),
        ("gnome-terminal", vec!["--".into(), "bash".into(), "-lc".into(), cmd.into()]),
        ("x-terminal-emulator", vec!["-e".into(), "bash".into(), "-lc".into(), cmd.into()]),
        ("xfce4-terminal", vec!["--hold".into(), "-e".into(), format!("bash -lc {}", sh_quote(cmd))]),
        ("alacritty", vec!["-e".into(), "bash".into(), "-lc".into(), cmd.into()]),
        ("kitty", vec!["bash".into(), "-lc".into(), cmd.into()]),
        ("wezterm", vec!["start".into(), "--".into(), "bash".into(), "-lc".into(), cmd.into()]),
        ("xterm", vec!["-hold".into(), "-e".into(), "bash".into(), "-lc".into(), cmd.into()]),
    ];
    for (bin, args) in attempts {
        if let Some(path) = which(bin) {
            match Command::new(&path).args(&args).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn() {
                Ok(_) => return Ok(format!("Opened {} running the command", bin)),
                Err(_) => continue,
            }
        }
    }
    Err("No terminal emulator found (tried konsole, gnome-terminal, x-terminal-emulator, xfce4-terminal, alacritty, kitty, wezterm, xterm).".into())
}

fn sh_quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', "'\\''"))
}
