use base64::Engine as _;
use image::codecs::jpeg::JpegEncoder;
use image::imageops::FilterType;
use image::{DynamicImage, RgbImage};
use std::process::Stdio;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;
use xcap::{Monitor, Window};

const MAX_EDGE: u32 = 1280;

static KWIN_EXCLUDED: AtomicBool = AtomicBool::new(false);

/// When true, the overlay/dock are excluded from KWin capture, so screenshots
/// must come from KWin ScreenShot2 (spectacle) and windows are never hidden.
pub fn set_kwin_capture_exclusion(active: bool) {
    KWIN_EXCLUDED.store(active, Ordering::SeqCst);
}
pub fn kwin_capture_exclusion_active() -> bool {
    KWIN_EXCLUDED.load(Ordering::SeqCst)
}

#[derive(Clone, Copy, Debug)]
pub struct DisplayInfo {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
    pub scale: f32,
}

#[derive(Clone)]
pub struct Frame {
    pub jpeg: Vec<u8>,
    pub base64: String,
    pub width: u32,
    pub height: u32,
}

pub fn primary_display() -> DisplayInfo {
    if let Ok(monitors) = Monitor::all() {
        if let Some(m) = monitors.iter().find(|m| m.is_primary().unwrap_or(false)).or_else(|| monitors.first()) {
            let width = m.width().unwrap_or(1920);
            let height = m.height().unwrap_or(1080);
            if width > 0 && height > 0 {
                return DisplayInfo {
                    x: m.x().unwrap_or(0),
                    y: m.y().unwrap_or(0),
                    width,
                    height,
                    scale: m.scale_factor().unwrap_or(1.0),
                };
            }
        }
    }
    DisplayInfo { x: 0, y: 0, width: 1920, height: 1080, scale: 1.0 }
}

fn encode_jpeg(rgb: &RgbImage, quality: u8) -> Option<Vec<u8>> {
    let mut buf = Vec::new();
    let mut enc = JpegEncoder::new_with_quality(&mut buf, quality);
    enc.encode_image(&DynamicImage::ImageRgb8(rgb.clone())).ok()?;
    Some(buf)
}

fn fit_rgb(rgb: RgbImage, max_edge: u32) -> RgbImage {
    let (w, h) = (rgb.width(), rgb.height());
    let longest = w.max(h);
    if longest <= max_edge { return rgb; }
    let scale = max_edge as f32 / longest as f32;
    let nw = (w as f32 * scale).round().max(1.0) as u32;
    let nh = (h as f32 * scale).round().max(1.0) as u32;
    image::imageops::resize(&rgb, nw, nh, FilterType::Triangle)
}

fn frame_from_rgb(rgb: RgbImage) -> Option<Frame> {
    let small = fit_rgb(rgb, MAX_EDGE);
    let jpeg = encode_jpeg(&small, 84)?;
    let base64 = base64::engine::general_purpose::STANDARD.encode(&jpeg);
    Some(Frame { jpeg, base64, width: small.width(), height: small.height() })
}

fn frame_from_bytes(bytes: &[u8]) -> Option<Frame> {
    let img = image::load_from_memory(bytes).ok()?;
    frame_from_rgb(img.to_rgb8())
}

/// KDE Plasma's spectacle works through KWin's ScreenShot2 D-Bus API, which is
/// the only reliable way to grab the whole desktop on KDE Wayland.
async fn capture_via_spectacle() -> Result<Vec<u8>, String> {
    let Some(bin) = crate::util::which("spectacle") else { return Err("spectacle not installed".into()); };
    let tmp = std::env::temp_dir().join(format!("kestrel-shot-{}.png", uuid::Uuid::new_v4()));
    let tmp_s = tmp.to_string_lossy().to_string();
    let out = tokio::process::Command::new(bin)
        .args(["-b", "-n", "-f", "-o", &tmp_s])
        .stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::piped())
        .output().await;
    let mut err = String::new();
    if let Ok(o) = out {
        if !o.status.success() { err = String::from_utf8_lossy(&o.stderr).trim().chars().take(160).collect(); }
    }
    let bytes = std::fs::read(&tmp).unwrap_or_default();
    let _ = std::fs::remove_file(&tmp);
    if bytes.len() > 100 { return Ok(bytes); }
    Err(format!("spectacle produced no image. {}", err))
}

async fn capture_via_command(display: &DisplayInfo) -> Result<Vec<u8>, String> {
    if cfg!(target_os = "linux") {
        let mut errors: Vec<String> = Vec::new();
        // 1. Wayland: grim
        if std::env::var("WAYLAND_DISPLAY").is_ok() {
            if let Some(grim) = crate::util::which("grim") {
                if let Ok(out) = tokio::process::Command::new(grim).args(["-t", "jpeg", "-q", "84", "-"]).output().await {
                    if out.status.success() && !out.stdout.is_empty() { return Ok(out.stdout); }
                    errors.push(format!("grim: {}", String::from_utf8_lossy(&out.stderr).trim()));
                }
            }
        }
        // 2. X11 via ImageMagick
        if std::env::var("DISPLAY").is_ok() {
            if let Some(import) = crate::util::which("import") {
                if let Ok(out) = tokio::process::Command::new(import).args(["-window", "root", "jpeg:-"]).output().await {
                    if out.status.success() && !out.stdout.is_empty() { return Ok(out.stdout); }
                    errors.push(format!("import: {}", String::from_utf8_lossy(&out.stderr).trim()));
                }
            }
            // 3. ffmpeg x11grab
            if let Some(ff) = crate::util::which("ffmpeg") {
                let b = display;
                let size = format!("{}x{}", (b.width as f32 * b.scale) as u32, (b.height as f32 * b.scale) as u32);
                let disp = std::env::var("DISPLAY").unwrap_or_else(|_| ":0".into());
                let input = format!("{}+{}+{}", disp, (b.x as f32 * b.scale) as i32, (b.y as f32 * b.scale) as i32);
                let out = tokio::process::Command::new(ff)
                    .args(["-loglevel", "error", "-f", "x11grab", "-video_size", &size, "-i", &input,
                        "-frames:v", "1", "-f", "image2pipe", "-vcodec", "mjpeg", "-q:v", "4", "-"])
                    .output().await;
                if let Ok(o) = out {
                    if o.status.success() && !o.stdout.is_empty() { return Ok(o.stdout); }
                    errors.push(format!("ffmpeg: {}", String::from_utf8_lossy(&o.stderr).trim()));
                }
            }
        }
        return Err(errors.join(" · "));
    }
    if cfg!(target_os = "macos") {
        let tmp = std::env::temp_dir().join(format!("kestrel-cap-{}.jpg", uuid::Uuid::new_v4()));
        let status = tokio::process::Command::new("screencapture").args(["-x", "-t", "jpg", tmp.to_str().unwrap_or("")]).status().await;
        if let Ok(s) = status {
            if s.success() {
                let bytes = std::fs::read(&tmp).unwrap_or_default();
                let _ = std::fs::remove_file(&tmp);
                if !bytes.is_empty() { return Ok(bytes); }
            }
        }
        let _ = std::fs::remove_file(&tmp);
        return Err("screencapture failed (grant Screen Recording permission to your terminal)".into());
    }
    if cfg!(target_os = "windows") {
        let tmp = std::env::temp_dir().join(format!("kestrel-cap-{}.png", uuid::Uuid::new_v4()));
        let path_esc = tmp.to_string_lossy().replace('\\', "\\\\");
        let script = format!(
            "Add-Type -AssemblyName System.Windows.Forms,System.Drawing; $b=[System.Windows.Forms.SystemInformation]::VirtualScreen; $bmp=New-Object System.Drawing.Bitmap $b.Width,$b.Height; $g=[System.Drawing.Graphics]::FromImage($bmp); $g.CopyFromScreen($b.Left,$b.Top,0,0,$bmp.Size); $bmp.Save('{}',[System.Drawing.Imaging.ImageFormat]::Png)",
            path_esc
        );
        let _ = tokio::process::Command::new("powershell").args(["-NoProfile", "-Command", &script])
            .stdout(Stdio::null()).stderr(Stdio::null()).status().await;
        let bytes = std::fs::read(&tmp).unwrap_or_default();
        let _ = std::fs::remove_file(&tmp);
        if !bytes.is_empty() { return Ok(bytes); }
        return Err("PowerShell screen capture failed".into());
    }
    Err("Screen capture is not implemented for this platform.".into())
}

/// Capture the primary display. Kestrel first asks the app to hide its own UI
/// (CSS-hidden transparent windows), so only the user's screen is captured.
pub async fn capture_screen() -> Result<Frame, String> {
    if cfg!(target_os = "linux") && KWIN_EXCLUDED.load(Ordering::SeqCst) {
        // KWin's ScreenShot2 (used by spectacle) omits windows marked
        // excludefromcapture, so the overlay stays visible and hidden from the
        // AI screenshot at the same time. Do not fall back to a capture path
        // that could include the overlay.
        match capture_via_spectacle().await {
            Ok(bytes) => match frame_from_bytes(&bytes) {
                Some(frame) => return Ok(frame),
                None => return Err("KWin screenshot could not be decoded.".into()),
            },
            Err(e) => return Err(format!("KWin ScreenShot2 capture failed (overlay is excluded from capture): {}", e)),
        }
    }
    let mut errors: Vec<String> = Vec::new();
    let mode = std::env::var("KESTREL_CAPTURE").unwrap_or_else(|_| "auto".into());
    // On a Wayland session, grab the composited desktop first (KDE spectacle →
    // ScreenShot2), since XWayland capture cannot see native Wayland windows.
    if mode != "os" && cfg!(target_os = "linux") && std::env::var("WAYLAND_DISPLAY").map(|v| !v.is_empty()).unwrap_or(false) {
        match capture_via_spectacle().await {
            Ok(bytes) => {
                if let Some(frame) = frame_from_bytes(&bytes) { return Ok(frame); }
                errors.push("spectacle image could not be decoded".into());
            }
            Err(e) => errors.push(e),
        }
    }
    if mode != "os" {
        // xcap: native X11 / Wayland / macOS / Windows capture.
        let result = tokio::task::spawn_blocking(|| -> Result<Frame, String> {
            let monitors = Monitor::all().map_err(|e| format!("xcap monitors: {}", e))?;
            if monitors.is_empty() { return Err("no monitors found".into()); }
            let primary = monitors.iter().find(|m| m.is_primary().unwrap_or(false)).or_else(|| monitors.first()).unwrap();
            let img = primary.capture_image().map_err(|e| format!("xcap capture: {}", e))?;
            let rgb = DynamicImage::ImageRgba8(img).to_rgb8();
            frame_from_rgb(rgb).ok_or_else(|| "could not encode frame".to_string())
        }).await;
        match result {
            Ok(Ok(frame)) => return Ok(frame),
            Ok(Err(e)) => errors.push(e),
            Err(e) => errors.push(format!("capture task: {}", e)),
        }
    }
    if mode != "xcap" {
        let display = primary_display();
        match capture_via_command(&display).await {
            Ok(bytes) => {
                if let Some(frame) = frame_from_bytes(&bytes) { return Ok(frame); }
                errors.push("could not decode captured image".into());
            }
            Err(e) => errors.push(e),
        }
    }
    Err(format!("Screen capture failed. {}", errors.join(" · ")))
}

pub fn make_thumbnail_data_url(jpeg: &[u8], width: u32) -> String {
    let Ok(img) = image::load_from_memory(jpeg) else { return String::new(); };
    let rgb = img.to_rgb8();
    let (w, h) = (rgb.width(), rgb.height());
    if w == 0 || h == 0 { return String::new(); }
    let nh = ((h as f32) * (width as f32 / w as f32)).round().max(1.0) as u32;
    let resized = image::imageops::resize(&rgb, width, nh, FilterType::Triangle);
    match encode_jpeg(&resized, 72) {
        Some(buf) => format!("data:image/jpeg;base64,{}", base64::engine::general_purpose::STANDARD.encode(&buf)),
        None => String::new(),
    }
}

/// Grab the demo storefront window's own pixels (not the desktop behind it).
pub fn capture_demo_window() -> Option<String> {
    let windows = Window::all().ok()?;
    let win = windows.into_iter().find(|w| {
        w.title().map(|t| t.contains("DoorDash") || t.contains("demo")).unwrap_or(false)
    })?;
    let img = win.capture_image().ok()?;
    let rgb = DynamicImage::ImageRgba8(img).to_rgb8();
    let (w, h) = (rgb.width(), rgb.height());
    if w == 0 || h == 0 { return None; }
    let width = 440u32;
    let nh = ((h as f32) * (width as f32 / w as f32)).round().max(1.0) as u32;
    let resized = image::imageops::resize(&rgb, width, nh, FilterType::Triangle);
    let jpeg = encode_jpeg(&resized, 76)?;
    Some(format!("data:image/jpeg;base64,{}", base64::engine::general_purpose::STANDARD.encode(&jpeg)))
}

#[allow(dead_code)]
pub async fn _timeout_guard() {
    let _ = tokio::time::timeout(Duration::from_millis(1), async {}).await;
}
