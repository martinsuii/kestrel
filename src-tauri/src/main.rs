#![cfg_attr(all(not(debug_assertions), target_os = "windows"), windows_subsystem = "windows")]

mod actions;
mod browser;
mod agent;
mod capture;
mod config;
mod demo;
mod events;
mod grid;
mod input;
mod kwin;
mod mousecode;
mod ocr;
mod prompt;
mod providers;
mod safety;
mod theme;
mod tts;
mod util;
mod voice;
mod whiteboard;

use agent::Agent;
use config::{catalog_for_renderer, ConfigStore, Runtime};
use demo::DemoBridge;
use serde_json::{json, Value};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

static TEST_ANIM: std::sync::OnceLock<Option<String>> = std::sync::OnceLock::new();

fn parse_test_anim() -> Option<String> {
    let args: Vec<String> = std::env::args().collect();
    for i in 1..args.len() {
        if args[i] == "--test" && args.get(i + 1).map(|v| v == "anim").unwrap_or(false) {
            let name = args.get(i + 2).cloned().unwrap_or_default().trim().to_lowercase();
            return Some(if name.is_empty() { "all".to_string() } else { name });
        }
    }
    None
}

fn test_anim() -> Option<&'static str> {
    TEST_ANIM.get_or_init(parse_test_anim).as_deref()
}

use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager, PhysicalPosition, PhysicalSize, State, WindowEvent};
use tts::Speaker;
use voice::VoiceRecorder;

pub struct ConsoleAnchor {
    pub scale: f64,
    pub center_x_normal: i32,
    pub center_x_demo: i32,
    pub top_y: i32,
    pub width_px: u32,
    pub width_logical: f64,
    pub height_px: u32,
    pub demo_layout: bool,
}

pub struct AppState {
    pub app: AppHandle,
    pub config: Arc<ConfigStore>,
    pub speaker: Arc<Speaker>,
    pub demo: Arc<DemoBridge>,
    pub whiteboard: Arc<whiteboard::Whiteboard>,
    pub voice: Arc<VoiceRecorder>,
    pub agent: OnceLock<Arc<Agent>>,
    pub console_anchor: std::sync::Mutex<ConsoleAnchor>,
    pub dock_hidden: AtomicBool,
    pub setup_mode: AtomicBool,
    pub capturing: AtomicBool,
    pub capture_seq: AtomicU64,
    pub capture_excluded: bool,
    pub intro_active: AtomicBool,
    pub intro_started: std::sync::Mutex<Option<Instant>>,
    pub dock_attached: AtomicBool,
    pub quitting: AtomicBool,
}

impl AppState {
    fn agent(&self) -> Option<Arc<Agent>> {
        self.agent.get().cloned()
    }

    /// Resize/reposition the top dock using a stable anchor. The dock is pinned
    /// to the top-center (or top-right during the demo), and grows downward.
    pub fn position_console(&self, height_logical: Option<f64>) {
        if self.setup_mode.load(Ordering::Relaxed) { return; }
        let Some(win) = self.app.get_webview_window("console") else { return; };
        let Ok(Some(mon)) = self.app.primary_monitor() else { return; };
        let mpos = mon.position();
        let msize = mon.size();
        let scale = mon.scale_factor();
        let mut a = self.console_anchor.lock().unwrap();
        a.scale = scale;
        a.center_x_normal = mpos.x + msize.width as i32 / 2;
        let logical_w = msize.width as f64 / scale;
        a.center_x_demo = if logical_w >= 1400.0 {
            mpos.x + msize.width as i32 - ((16.0 + 340.0) * scale) as i32
        } else {
            a.center_x_normal
        };
        a.top_y = mpos.y + if self.dock_attached.load(Ordering::Relaxed) { 0 } else { (14.0 * scale) as i32 };
        let base_w = if a.width_logical > 0.0 { a.width_logical.clamp(400.0, 680.0) } else { 680.0 };
        let w = ((base_w * scale) as u32).min(msize.width.saturating_sub((16.0 * scale) as u32));
        a.width_px = w;
        if let Some(h) = height_logical {
            if h.is_finite() {
                a.height_px = ((h * scale).round() as u32)
                    .max((64.0 * scale) as u32)
                    .min(msize.height.saturating_sub((28.0 * scale) as u32));
            }
        }
        let h = a.height_px
            .max((64.0 * scale) as u32)
            .min(msize.height.saturating_sub((28.0 * scale) as u32));
        let center_x = if a.demo_layout { a.center_x_demo } else { a.center_x_normal };
        let mut x = center_x - w as i32 / 2;
        let min_x = mpos.x + (8.0 * scale) as i32;
        let max_x = mpos.x + msize.width as i32 - w as i32 - (8.0 * scale) as i32;
        x = x.max(min_x).min(max_x.max(min_x));
        let mut y = a.top_y;
        let min_y = mpos.y + if self.dock_attached.load(Ordering::Relaxed) { 0 } else { (6.0 * scale) as i32 };
        let max_y = mpos.y + msize.height as i32 - h as i32 - (8.0 * scale) as i32;
        y = y.max(min_y).min(max_y.max(min_y));
        let _ = win.set_size(PhysicalSize::new(w, h));
        let _ = win.set_position(PhysicalPosition::new(x, y));
        let _ = win.set_always_on_top(true);
    }

    pub fn capture_event(&self, hidden: bool) -> u64 {
        let seq = self.capture_seq.fetch_add(1, Ordering::SeqCst) + 1;
        self.emit_capture_state(hidden, seq);
        seq
    }

    pub fn emit_capture_state(&self, hidden: bool, seq: u64) {
        events::emit(&self.app, "ui", "capture", json!({ "hidden": hidden, "seq": seq }));
    }

    /// Hide the overlay + dock for a screenshot (native overlay opacity is
    /// authoritative; the CSS event is only a secondary measure).
    pub fn begin_capture(&self) {
        if self.capture_excluded { return; }
        self.capturing.store(true, Ordering::SeqCst);
        if let Some(win) = self.app.get_webview_window("overlay") {
            set_window_opacity(&win, 0.0);
        }
        self.capture_event(true);
    }

    /// Always restore after a capture: native opacity, window mapping and the
    /// CSS class are all reset so a lost event can never leave the overlay gone.
    pub fn end_capture(&self) {
        if self.capture_excluded { return; }
        self.capturing.store(false, Ordering::SeqCst);
        self.capture_event(false);
        self.force_show_windows();
    }

    pub fn force_show_windows(&self) {
        if let Some(win) = self.app.get_webview_window("overlay") {
            set_window_opacity(&win, 1.0);
            let _ = win.show();
            let _ = win.unminimize();
            self.ensure_overlay_inner();
        }
        if let Some(win) = self.app.get_webview_window("console") {
            let _ = win.eval("document.documentElement.classList.remove('capture-hidden')");
        }
        if let Some(win) = self.app.get_webview_window("overlay") {
            let _ = win.eval("document.documentElement.classList.remove('capture-hidden')");
        }
    }

    pub fn ensure_overlay(&self) {
        // Never pop the overlay back during an active screenshot capture.
        if self.capturing.load(Ordering::SeqCst) { return; }
        self.ensure_overlay_inner();
    }

    fn ensure_overlay_inner(&self) {
        let Some(win) = self.app.get_webview_window("overlay") else { return; };
        if let Ok(Some(mon)) = self.app.primary_monitor() {
            let mpos = mon.position();
            let msize = mon.size();
            let need_move = match (win.outer_position(), win.outer_size()) {
                (Ok(p), Ok(s)) => p.x != mpos.x || p.y != mpos.y || s.width != msize.width || s.height != msize.height,
                _ => true,
            };
            if need_move {
                let _ = win.set_position(PhysicalPosition::new(mpos.x, mpos.y));
                let _ = win.set_size(PhysicalSize::new(msize.width, msize.height));
            }
        }
        let _ = win.show();
        let _ = win.unminimize();
        set_window_opacity(&win, 1.0);
        let _ = win.set_ignore_cursor_events(true);
        polish_window(&win, true);
    }

    /// Begin the quit animation: notify the UI, then exit even if the frontend
    /// never responds.
    pub fn begin_quit(&self) {
        if self.quitting.swap(true, Ordering::SeqCst) { return; }
        events::emit(&self.app, "app", "quit", json!({}));
        let app = self.app.clone();
        tauri::async_runtime::spawn(async move {
            tokio::time::sleep(Duration::from_millis(1400)).await;
            app.exit(0);
        });
    }

    pub fn quit_frame(&self, progress: f64, start_height_logical: f64) {
        // Reverse of the startup intro: dock → dark dot sliding up to the webcam edge.
        let p = progress.clamp(0.0, 1.0);
        self.startup_intro(1.0 - p, start_height_logical);
    }

    /// Let clicks pass through the dock to whatever is underneath. Used while
    /// Kestrel injects the agent's own mouse input so the dock never swallows a click.
    pub fn set_dock_click_through(&self, through: bool) {
        if let Some(win) = self.app.get_webview_window("console") {
            let _ = win.set_ignore_cursor_events(through);
        }
    }

    pub fn ensure_dock_visible(&self, focus: bool) {
        if self.intro_active.load(Ordering::SeqCst) { return; }
        if let Some(win) = self.app.get_webview_window("console") {
            let _ = win.show();
            set_window_opacity(&win, 1.0);
            let _ = win.set_always_on_top(true);
            let _ = win.set_skip_taskbar(true);
            apply_window_hints(&win, false);
            self.position_console(None);
            polish_window(&win, false);
            if focus {
                let _ = win.set_focus();
            }
        }
    }

    fn dock_intro_rect(&self, progress: f64, target_height_logical: f64) -> Option<(f64, f64, f64, f64)> {
        let mon = self.app.primary_monitor().ok().flatten()?;
        let mpos = mon.position();
        let msize = mon.size();
        let scale = mon.scale_factor();
        let p = progress.clamp(0.0, 1.0);
        let center_x = mpos.x as f64 + msize.width as f64 / 2.0;
        let top_y = mpos.y as f64 + if self.dock_attached.load(Ordering::Relaxed) { 0.0 } else { 14.0 * scale };
        let ball = 44.0 * scale;
        let target_w = (680.0 * scale).min(msize.width as f64 - 16.0 * scale).max(ball);
        let target_h = (target_height_logical.clamp(60.0, 900.0) * scale)
            .min(msize.height as f64 - 28.0 * scale)
            .max(ball);
        let sx = center_x - ball / 2.0;
        // Start peeking out of the top centre (where a webcam/notch would be).
        let sy = mpos.y as f64 - ball * 0.35;
        let tx = (center_x - target_w / 2.0)
            .max(mpos.x as f64 + 8.0 * scale)
            .min((mpos.x + msize.width as i32) as f64 - target_w - 8.0 * scale);
        let ty = top_y;
        // One shared ease: slide + expand + morph happen simultaneously and
        // the window stays mathematically centred so both sides grow together.
        let e = 1.0 - (1.0 - p).powi(3);
        let w = ball + (target_w - ball) * e;
        let h = ball + (target_h - ball) * e;
        let x = center_x - w / 2.0;
        let _ = (sx, tx);
        let y = sy + (ty - sy) * e;
        Some((x, y, w, h))
    }

    pub fn begin_dock_intro(&self) {
        if std::env::var("KESTREL_SKIP_INTRO").is_ok() { return; }
        self.intro_active.store(true, Ordering::SeqCst);
        *self.intro_started.lock().unwrap() = Some(Instant::now());
        if let Some((x, y, w, h)) = self.dock_intro_rect(0.0, 72.0) {
            if let Some(win) = self.app.get_webview_window("console") {
                let _ = win.set_size(PhysicalSize::new(w.round().max(20.0) as u32, h.round().max(20.0) as u32));
                let _ = win.set_position(PhysicalPosition::new(x.round() as i32, y.round() as i32));
                set_window_opacity(&win, 0.0);
                let _ = win.show();
                apply_window_hints(&win, false);
                polish_window(&win, false);
            }
        }
    }

    pub fn startup_intro(&self, progress: f64, target_height_logical: f64) {
        let Some((x, y, w, h)) = self.dock_intro_rect(progress, target_height_logical) else { return; };
        if let Some(win) = self.app.get_webview_window("console") {
            if progress <= 0.001 {
                let _ = win.show();
                set_window_opacity(&win, 1.0);
            }
            let _ = win.set_size(PhysicalSize::new(w.round().max(20.0) as u32, h.round().max(20.0) as u32));
            let _ = win.set_position(PhysicalPosition::new(x.round() as i32, y.round() as i32));
        }
    }

    pub fn startup_intro_end(&self, target_height_logical: f64) {
        self.intro_active.store(false, Ordering::SeqCst);
        *self.intro_started.lock().unwrap() = None;
        if let Some(win) = self.app.get_webview_window("console") {
            let _ = win.show();
            set_window_opacity(&win, 1.0);
        }
        self.position_console(Some(target_height_logical.clamp(60.0, 900.0)));
        self.ensure_dock_visible(false);
    }

    pub fn set_console_size(&self, width_logical: f64, height_logical: f64) {
        {
            let mut a = self.console_anchor.lock().unwrap();
            a.width_logical = width_logical.clamp(400.0, 680.0);
        }
        self.position_console(Some(height_logical));
    }

    pub fn set_demo_layout(&self, demo: bool) {
        self.console_anchor.lock().unwrap().demo_layout = demo;
        self.position_console(None);
    }

    fn setup_rect_px(&self) -> Option<(f64, f64, f64, f64)> {
        let mon = self.app.primary_monitor().ok().flatten()?;
        let mpos = mon.position();
        let msize = mon.size();
        let scale = mon.scale_factor();
        let lw = msize.width as f64 / scale;
        let lh = msize.height as f64 / scale;
        let w = 740.0f64.min((lw - 80.0).max(560.0));
        let h = 700.0f64.min((lh - 90.0).max(520.0));
        let x = mpos.x as f64 / scale + ((lw - w) / 2.0).max(0.0);
        let y = mpos.y as f64 / scale + ((lh - h) / 2.0 - 14.0).max(22.0);
        Some((x * scale, y * scale, w * scale, h * scale))
    }

    fn apply_console_rect(&self, x: f64, y: f64, w: f64, h: f64) {
        if let Some(win) = self.app.get_webview_window("console") {
            let _ = win.set_size(PhysicalSize::new(w.max(200.0).round() as u32, h.max(56.0).round() as u32));
            let _ = win.set_position(PhysicalPosition::new(x.round() as i32, y.round() as i32));
        }
    }

    /// Place the console as a centered first-run setup window.
    pub fn setup_begin(&self) {
        self.intro_active.store(false, Ordering::SeqCst);
        *self.intro_started.lock().unwrap() = None;
        self.setup_mode.store(true, Ordering::Relaxed);
        if let Some((x, y, w, h)) = self.setup_rect_px() {
            self.apply_console_rect(x, y, w, h);
        }
        self.ensure_dock_visible(true);
    }

    /// Entrance motion: setup card settles into place from slightly below / smaller.
    pub fn setup_intro(&self, progress: f64) {
        let Some((tx, ty, tw, th)) = self.setup_rect_px() else { return; };
        let p = progress.clamp(0.0, 1.0);
        let eased = 1.0 - (1.0 - p).powi(3);
        let scale_from = 0.94;
        let w0 = tw * scale_from;
        let h0 = th * scale_from;
        let x0 = tx + (tw - w0) / 2.0;
        let y0 = ty + (th - h0) / 2.0 + 26.0;
        let x = x0 + (tx - x0) * eased;
        let y = y0 + (ty - y0) * eased;
        let w = w0 + (tw - w0) * eased;
        let h = h0 + (th - h0) * eased;
        self.apply_console_rect(x, y, w, h);
    }

    /// Exit motion: the setup window glides/shrinks into the top dock.
    pub fn setup_morph(&self, progress: f64, target_height_logical: f64) {
        let Some((sx, sy, sw, sh)) = self.setup_rect_px() else { return; };
        let Ok(Some(mon)) = self.app.primary_monitor() else { return; };
        let mpos = mon.position();
        let msize = mon.size();
        let scale = mon.scale_factor();
        let p = progress.clamp(0.0, 1.0);
        let eased = if p < 0.5 { 4.0 * p * p * p } else { 1.0 - (-2.0 * p + 2.0).powi(3) / 2.0 };
        let a = self.console_anchor.lock().unwrap();
        let w_log = 680.0f64;
        let w_px = (w_log * scale).min(msize.width as f64 - 16.0 * scale);
        let h_px = (target_height_logical.clamp(60.0, 900.0) * scale).min(msize.height as f64 - 28.0 * scale);
        let cx = a.center_x_normal as f64;
        let dx = (cx - w_px / 2.0).max(mpos.x as f64 + 8.0 * scale).min((mpos.x + msize.width as i32) as f64 - w_px - 8.0 * scale);
        let dy = a.top_y as f64;
        drop(a);
        let x = sx + (dx - sx) * eased;
        let y = sy + (dy - sy) * eased;
        let w = sw + (w_px - sw) * eased;
        let h = sh + (h_px - sh) * eased;
        self.apply_console_rect(x, y, w, h);
        if p >= 0.999 {
            self.setup_mode.store(false, Ordering::Relaxed);
            {
                let mut a = self.console_anchor.lock().unwrap();
                a.width_px = w_px as u32;
                a.height_px = h_px as u32;
                a.demo_layout = false;
            }
            self.position_console(Some(target_height_logical.clamp(60.0, 900.0)));
        }
    }
}

fn show_dock(app: &AppHandle, expand: bool) {
    if let Some(state) = app.try_state::<Arc<AppState>>() {
        state.dock_hidden.store(false, Ordering::Relaxed);
        state.ensure_dock_visible(true);
    }
    events::emit(app, "app", "dock", json!({ "action": if expand { "show" } else { "show" }, "expand": expand }));
}

fn hide_dock(app: &AppHandle) {
    if let Some(state) = app.try_state::<Arc<AppState>>() {
        state.dock_hidden.store(true, Ordering::Relaxed);
    }
    if let Some(win) = app.get_webview_window("console") {
        let _ = win.hide();
    }
}

fn setup_tray(app: &AppHandle) -> tauri::Result<()> {
    let show_item = MenuItem::with_id(app, "show", "Show Kestrel", true, None::<&str>)?;
    let hide_item = MenuItem::with_id(app, "hide", "Hide dock", true, None::<&str>)?;
    let demo_item = MenuItem::with_id(app, "demo", "Watch the demo", true, None::<&str>)?;
    let quit_item = MenuItem::with_id(app, "quit", "Quit Kestrel", true, None::<&str>)?;
    let sep = PredefinedMenuItem::separator(app)?;
    let menu = Menu::with_items(app, &[&show_item, &hide_item, &sep, &demo_item, &sep, &quit_item])?;

    let mut builder = TrayIconBuilder::with_id("kestrel-tray")
        .tooltip("Kestrel")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id.as_ref() {
            "show" => show_dock(app, true),
            "hide" => hide_dock(app),
            "demo" => {
                show_dock(app, false);
                if let Some(state) = app.try_state::<Arc<AppState>>() {
                    if let Some(agent) = state.agent() {
                        if !agent.is_busy() { agent.start_demo(); }
                    }
                }
            }
            "quit" => {
                if let Some(state) = app.try_state::<Arc<AppState>>() {
                    state.begin_quit();
                } else {
                    app.exit(0);
                }
            }
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = event {
                show_dock(tray.app_handle(), true);
            }
        });
    if let Some(icon) = app.default_window_icon() {
        builder = builder.icon(icon.clone());
    } else if let Ok(img) = tauri::image::Image::from_bytes(include_bytes!("../icons/icon.png")) {
        builder = builder.icon(img);
    }
    builder.build(app)?;
    Ok(())
}

fn sanitize_full(state: &AppState) -> Value {
    let mut v = state.config.sanitize();
    if let Some(o) = v.as_object_mut() {
        o.insert("appVersion".into(), json!(env!("CARGO_PKG_VERSION")));
        o.insert("backend".into(), json!(input::backend_name()));
        o.insert("capabilities".into(), input::capabilities());
        o.insert("ocr".into(), json!(ocr::tesseract_available()));
        o.insert("captureModes".into(), json!({
            "screen": if cfg!(target_os = "linux") { "xcap + spectacle/grim/ImageMagick/ffmpeg fallback" } else { "xcap native capture" }
        }));
        o.insert("theme".into(), theme::colors());
        o.insert("skipIntro".into(), json!(std::env::var("KESTREL_SKIP_INTRO").is_ok()));
        o.insert("testAnim".into(), json!(test_anim()));
        let beh = state.config.behavior_cfg();
        o.insert("defaultSystemPrompt".into(), json!(prompt::system_prompt(beh.experimental_bash, beh.experimental_mouse_code, beh.playwright_browser)));
        o.insert("ocrLanguagesAvailable".into(), json!(ocr::available_languages()));
        o.insert("browserStatus".into(), browser::status());
        o.insert("copy".into(), theme::text_all());
    }
    v
}

fn focus_console(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("console") {
        let _ = w.show();
        let _ = w.set_focus();
    }
}

/// One-time window-manager hints: utility windows stay out of taskbars/pagers/Alt-Tab.
#[cfg(target_os = "linux")]
fn apply_window_hints(win: &tauri::WebviewWindow, overlay: bool) {
    use gtk::prelude::*;
    let _ = win.set_skip_taskbar(true);
    let _ = win.set_visible_on_all_workspaces(true);
    if let Ok(gw) = win.gtk_window() {
        gw.set_skip_taskbar_hint(true);
        gw.set_skip_pager_hint(true);
        gw.set_type_hint(gtk::gdk::WindowTypeHint::Utility);
        if overlay {
            gw.set_accept_focus(false);
            gw.set_focus_on_map(false);
        }
    }
}

#[cfg(not(target_os = "linux"))]
fn apply_window_hints(_win: &tauri::WebviewWindow, _overlay: bool) {}

/// Native window opacity (used as the authoritative capture hide on Linux).
#[cfg(target_os = "linux")]
fn set_window_opacity(win: &tauri::WebviewWindow, opacity: f64) {
    use gtk::prelude::*;
    if let Ok(gw) = win.gtk_window() {
        gw.set_opacity(opacity);
    }
}

#[cfg(not(target_os = "linux"))]
fn set_window_opacity(_win: &tauri::WebviewWindow, _opacity: f64) {}

/// Lightweight keep-above + raise. KWin/X11 can silently drop the ABOVE hint
/// after focus, workspace or fullscreen changes while GTK still thinks it is
/// set, so we re-assert it explicitly (false -> true) and raise to the top.
#[cfg(target_os = "linux")]
fn polish_window(win: &tauri::WebviewWindow, overlay: bool) {
    use gtk::prelude::*;
    let _ = win.set_always_on_top(true);
    if let Ok(gw) = win.gtk_window() {
        gw.set_keep_above(false);
        gw.set_keep_above(true);
        if overlay {
            gw.set_accept_focus(false);
        }
        if let Some(gdk) = gw.window() {
            gdk.raise();
        }
    }
}

#[cfg(not(target_os = "linux"))]
fn polish_window(win: &tauri::WebviewWindow, _overlay: bool) {
    let _ = win.set_always_on_top(true);
    let _ = win.set_skip_taskbar(true);
}

/* -------------------------------- Commands -------------------------------- */

#[tauri::command]
fn get_config(state: State<'_, Arc<AppState>>) -> Value {
    json!({ "config": sanitize_full(&state), "catalog": catalog_for_renderer() })
}

#[tauri::command]
fn save_config(patch: Value, state: State<'_, Arc<AppState>>) -> Value {
    let prev_attached = state.dock_attached.load(Ordering::Relaxed);
    let next_attached = patch.get("behavior").and_then(|b| b.get("dockAttached")).and_then(|v| v.as_bool());
    state.config.update(&patch);
    if let Some(a) = next_attached {
        if a != prev_attached {
            state.dock_attached.store(a, Ordering::Relaxed);
            state.position_console(None);
        }
    }
    json!({ "ok": true, "config": sanitize_full(&state) })
}

#[tauri::command]
fn set_key(provider_id: String, key: String, state: State<'_, Arc<AppState>>) -> Value {
    if !state.config.set_secret(&provider_id, &key) {
        return json!({ "ok": false, "error": "Unknown provider" });
    }
    json!({ "ok": true, "config": sanitize_full(&state) })
}

#[tauri::command]
fn clear_key(provider_id: String, state: State<'_, Arc<AppState>>) -> Value {
    state.config.clear_secret(&provider_id);
    json!({ "ok": true, "config": sanitize_full(&state) })
}

#[tauri::command]
async fn list_models(provider_id: String, overrides: Option<Value>, state: State<'_, Arc<AppState>>) -> Result<Value, String> {
    let store = state.config.clone();
    Ok(match store.runtime_with(Some(&provider_id), overrides.as_ref()) {
        Ok(rt) => match providers::list_models(&rt).await {
            Ok(models) => json!({ "ok": true, "models": models }),
            Err(e) => json!({ "ok": false, "error": e.message, "hint": e.hint, "status": e.status }),
        },
        Err(e) => json!({ "ok": false, "error": e, "hint": "" }),
    })
}

#[tauri::command]
async fn test_provider(provider_id: String, overrides: Option<Value>, state: State<'_, Arc<AppState>>) -> Result<Value, String> {
    let store = state.config.clone();
    Ok(match store.runtime_with(Some(&provider_id), overrides.as_ref()) {
        Ok(rt) => providers::test_connection(&rt).await,
        Err(e) => json!({ "ok": false, "error": e, "hint": "" }),
    })
}

#[tauri::command]
async fn detect_ollama(state: State<'_, Arc<AppState>>) -> Result<Value, String> {
    let store = state.config.clone();
    let Ok(rt) = store.runtime_with(Some("ollama"), None) else {
        return Ok(json!({ "ok": false, "error": "Ollama is not configured" }));
    };
    Ok(match tokio::time::timeout(Duration::from_millis(3500), providers::list_models(&rt)).await {
        Ok(Ok(models)) => json!({ "ok": true, "models": models, "baseUrl": rt.base_url }),
        Ok(Err(e)) => json!({ "ok": false, "error": e.message }),
        Err(_) => json!({ "ok": false, "error": "Ollama did not respond in time" }),
    })
}

#[tauri::command]
fn open_external(url: String) -> bool {
    if !(url.starts_with("http://") || url.starts_with("https://")) { return false; }
    input::open_target(&url).is_ok()
}

fn preflight(state: &AppState) -> Result<Runtime, (String, String)> {
    if state.agent().map(|a| a.is_busy()).unwrap_or(false) {
        return Err((theme::t("composer.error_busy", "Kestrel is already doing something. Stop it first."), String::new()));
    }
    let rt = state.config.runtime_with(None, None).map_err(|e| (e, theme::t("composer.error_provider_option", "Open settings and pick a provider.")))?;
    if rt.model.is_empty() {
        return Err((
            theme::tf("composer.error_model_none", "No model selected for {provider}.", &[("provider", rt.label.clone())]),
            theme::t("composer.error_model_none_hint", "Open settings and pick a model."),
        ));
    }
    if rt.needs_key && !rt.optional_key && rt.api_key.is_empty() {
        return Err((
            theme::tf("composer.error_key_missing", "Add an API key for {provider} in settings — or switch to Ollama for a local model.", &[("provider", rt.label.clone())]),
            theme::t("composer.error_key_missing_hint", "Settings → Model."),
        ));
    }
    if (rt.kind == "openai" || rt.kind == "azure") && rt.base_url.is_empty() {
        return Err((
            theme::tf("composer.error_base_missing", "{provider} needs a base URL.", &[("provider", rt.label.clone())]),
            theme::t("composer.error_base_missing_hint", "Settings → Model → Base URL."),
        ));
    }
    Ok(rt)
}

#[tauri::command]
fn session_run(goal: String, state: State<'_, Arc<AppState>>) -> Value {
    if goal.trim().is_empty() {
        return json!({ "ok": false, "error": theme::t("composer.error_tell_what_to_do", "Tell Kestrel what to do.") });
    }
    if let Err((error, hint)) = preflight(&state) {
        return json!({ "ok": false, "error": error, "hint": hint });
    }
    if let Some(agent) = state.agent() {
        agent.start(goal);
        return json!({ "ok": true });
    }
    json!({ "ok": false, "error": "Kestrel is still starting up." })
}

#[tauri::command]
fn session_demo(state: State<'_, Arc<AppState>>) -> Value {
    if state.agent().map(|a| a.is_busy()).unwrap_or(false) {
        return json!({ "ok": false, "error": "Kestrel is already doing something. Stop it first." });
    }
    if let Some(agent) = state.agent() {
        agent.start_demo();
        return json!({ "ok": true });
    }
    json!({ "ok": false, "error": "Kestrel is still starting up." })
}

#[tauri::command]
fn session_stop(state: State<'_, Arc<AppState>>) -> Value {
    if let Some(agent) = state.agent() { agent.stop(); }
    json!({ "ok": true })
}

#[tauri::command]
fn session_toggle_pause(state: State<'_, Arc<AppState>>) -> Value {
    if let Some(agent) = state.agent() { agent.toggle_pause(); }
    json!({ "ok": true, "paused": state.agent().map(|a| a.is_paused()).unwrap_or(false) })
}

#[tauri::command]
fn session_handoff(decision: String, app: AppHandle, state: State<'_, Arc<AppState>>) -> Value {
    let ok = state.agent().map(|a| a.handoff_decision(&decision)).unwrap_or(false);
    if decision == "takeover" || decision == "resume" || decision == "end" {
        let app2 = app.clone();
        tauri::async_runtime::spawn(async move {
            tokio::time::sleep(Duration::from_millis(120)).await;
            if let Some(w) = app2.get_webview_window("console") {
                let _ = w.set_focus();
            }
        });
    }
    json!({ "ok": ok })
}

#[tauri::command]
fn session_review(approved: bool, app: AppHandle, state: State<'_, Arc<AppState>>) -> Value {
    let ok = state.agent().map(|a| a.review_decision(approved)).unwrap_or(false);
    let app2 = app.clone();
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(Duration::from_millis(100)).await;
        let _ = app2;
    });
    json!({ "ok": ok })
}

#[tauri::command]
fn session_answer(text: String, state: State<'_, Arc<AppState>>) -> Value {
    let ok = state.agent().map(|a| a.answer_question(&text)).unwrap_or(false);
    json!({ "ok": ok })
}

#[tauri::command]
fn session_continue(state: State<'_, Arc<AppState>>) -> Value {
    let ok = state.agent().map(|a| a.limit_decision("continue")).unwrap_or(false);
    json!({ "ok": ok })
}

#[tauri::command]
fn session_steer(text: String, state: State<'_, Arc<AppState>>) -> Value {
    let ok = state.agent().map(|a| a.steer(&text)).unwrap_or(false);
    json!({ "ok": ok })
}

#[tauri::command]
fn console_resize(height: f64, state: State<'_, Arc<AppState>>) {
    if height.is_finite() {
        state.position_console(Some(height));
    }
}

#[tauri::command]
fn dock_size(width: f64, height: f64, state: State<'_, Arc<AppState>>) -> Value {
    state.set_console_size(width, height);
    json!({ "ok": true })
}

#[tauri::command]
fn browser_check() -> Value {
    browser::status()
}

#[tauri::command]
async fn browser_install(app: AppHandle) -> Result<Value, String> {
    tokio::task::spawn_blocking(move || browser::install(&app)).await
        .map_err(|e| format!("Browser installer task failed: {}", e))?
}

#[tauri::command]
fn browser_setup_done(state: State<'_, Arc<AppState>>) -> Value {
    if !browser::is_installed() {
        return json!({ "ok": false, "error": "Playwright Chromium is not installed yet." });
    }
    state.config.update(&json!({ "behavior": { "browserReady": true } }));
    if let Some(agent) = state.agent() { agent.browser_setup_result(true); }
    json!({ "ok": true, "status": browser::status() })
}

#[tauri::command]
fn browser_setup_cancel(state: State<'_, Arc<AppState>>) -> Value {
    if let Some(agent) = state.agent() { agent.browser_setup_result(false); }
    json!({ "ok": true })
}

#[tauri::command]
fn startup_intro(progress: f64, target_height: f64, state: State<'_, Arc<AppState>>) -> Value {
    state.startup_intro(progress, target_height);
    json!({ "ok": true })
}

#[tauri::command]
fn startup_intro_end(target_height: f64, state: State<'_, Arc<AppState>>) -> Value {
    state.startup_intro_end(target_height);
    json!({ "ok": true })
}

#[tauri::command]
fn setup_begin(state: State<'_, Arc<AppState>>) -> Value {
    state.setup_begin();
    json!({ "ok": true })
}

#[tauri::command]
fn setup_intro(progress: f64, state: State<'_, Arc<AppState>>) -> Value {
    state.setup_intro(progress);
    json!({ "ok": true })
}

#[tauri::command]
fn setup_morph(progress: f64, target_height: f64, state: State<'_, Arc<AppState>>) -> Value {
    state.setup_morph(progress, target_height);
    json!({ "ok": true })
}

#[tauri::command]
fn whiteboard_state(state: State<'_, Arc<AppState>>) -> Value {
    state.whiteboard.state_json()
}

#[tauri::command]
fn whiteboard_close(app: AppHandle, state: State<'_, Arc<AppState>>) -> Value {
    state.whiteboard.close(&app);
    json!({ "ok": true })
}

#[tauri::command]
fn app_quit(state: State<'_, Arc<AppState>>) {
    state.begin_quit();
}

#[tauri::command]
fn app_quit_now(app: AppHandle) {
    app.exit(0);
}

#[tauri::command]
fn quit_frame(progress: f64, start_height: f64, state: State<'_, Arc<AppState>>) -> Value {
    state.quit_frame(progress, start_height);
    json!({ "ok": true })
}

#[tauri::command]
fn voice_start_recording(app: AppHandle, state: State<'_, Arc<AppState>>) -> Value {
    match state.voice.start(app.clone()) {
        Ok(_) => json!({ "ok": true }),
        Err((error, hint)) => json!({ "ok": false, "error": error, "hint": hint }),
    }
}

#[tauri::command]
async fn voice_stop_recording(state: State<'_, Arc<AppState>>) -> Result<Value, String> {
    let wav = match state.voice.stop_raw() {
        Ok(w) => w,
        Err((error, _hint)) => return Ok(json!({ "ok": false, "error": error, "hint": "" })),
    };
    let rt = match state.config.runtime_with(None, None) {
        Ok(r) => r,
        Err(e) => return Ok(json!({ "ok": false, "error": e, "hint": "" })),
    };
    Ok(match providers::transcribe(&state.config, wav, &rt).await {
        Ok(text) => json!({ "ok": true, "text": text }),
        Err(e) => json!({ "ok": false, "error": e.message, "hint": e.hint }),
    })
}

#[tauri::command]
fn voice_cancel_recording(state: State<'_, Arc<AppState>>) -> Value {
    state.voice.cancel();
    json!({ "ok": true })
}

#[tauri::command]
fn demo_respond(req_id: String, result: Option<Value>, error: Option<String>, state: State<'_, Arc<AppState>>) -> Value {
    state.demo.resolve(&req_id, result, error);
    json!({ "ok": true })
}

/* ---------------------------------- Main ---------------------------------- */

fn self_check() {
    let rt = tokio::runtime::Builder::new_multi_thread().enable_all().build().expect("runtime");
    rt.block_on(async {
        let d = capture::primary_display();
        match capture::capture_screen().await {
            Ok(f) => {
                let ocr_res = ocr::run_ocr(f.jpeg.clone(), f.width, f.height).await;
                let tm = ocr::find_text(&ocr_res.words, "Kestrel", None);
                if std::env::var("KESTREL_GRID_DUMP").is_ok() {
                    use base64::Engine as _;
                    if let Some(g) = grid::grid_overlay_base64(&f.jpeg, grid::GRID_COLS, grid::GRID_ROWS) {
                        if let Ok(b) = base64::engine::general_purpose::STANDARD.decode(g) { let _ = std::fs::write("/tmp/kestrel-grid.jpg", b); }
                    }
                    if let Some(sub) = grid::subgrid_for_cell(&f.jpeg, 17, grid::GRID_COLS, grid::GRID_ROWS, grid::SUB_COLS, grid::SUB_ROWS) {
                        if let Ok(b) = base64::engine::general_purpose::STANDARD.decode(sub.base64) { let _ = std::fs::write("/tmp/kestrel-subgrid.jpg", b); }
                    }
                }
                println!("{}", json!({
                    "capture": { "width": f.width, "height": f.height, "bytes": f.jpeg.len() },
                    "display": { "width": d.width, "height": d.height, "scale": d.scale },
                    "ocr": { "available": ocr_res.available, "words": ocr_res.words.len(), "text": ocr_res.text.chars().take(240).collect::<String>() },
                    "textMatch": tm.map(|m| json!({ "text": m.text, "x": m.cx, "y": m.cy, "score": m.score })),
                    "input": { "backend": input::backend_name() },
                    "tesseract": ocr::tesseract_available()
                }));
            }
            Err(e) => println!("{}", json!({ "error": e })),
        }
    });
}

fn main() {
    // Kestrel needs globally positioned, click-through windows. On Linux we
    // default to the X11/XWayland backend even inside a Wayland session;
    // set KESTREL_WAYLAND=1 to opt into the native Wayland backend.
    #[cfg(target_os = "linux")]
    {
        if std::env::var("DISPLAY").map(|v| !v.is_empty()).unwrap_or(false) && std::env::var("KESTREL_WAYLAND").is_err() {
            std::env::set_var("GDK_BACKEND", "x11");
        }
    }
    theme::load();
    if std::env::args().any(|a| a == "--self-check") {
        self_check();
        return;
    }
    #[cfg(target_os = "linux")]
    let capture_excluded = kwin::init_capture_exclusion();
    #[cfg(not(target_os = "linux"))]
    let capture_excluded = false;
    capture::set_kwin_capture_exclusion(capture_excluded);
    tauri::Builder::default()
        .setup(move |app| {
            let handle = app.handle().clone();

            // Overlay: click-through, always on top, covering the primary display.
            if let Some(overlay) = app.get_webview_window("overlay") {
                let _ = overlay.set_ignore_cursor_events(true);
                let _ = overlay.set_always_on_top(true);
            }
            if let Ok(Some(mon)) = app.primary_monitor() {
                let mpos = mon.position();
                let msize = mon.size();
                if let Some(overlay) = app.get_webview_window("overlay") {
                    let _ = overlay.set_position(PhysicalPosition::new(mpos.x, mpos.y));
                    let _ = overlay.set_size(PhysicalSize::new(msize.width, msize.height));
                    let _ = overlay.set_always_on_top(true);
                    let _ = overlay.set_ignore_cursor_events(true);
                    let _ = overlay.show();
                    apply_window_hints(&overlay, true);
                    polish_window(&overlay, true);
                }
            }

            let config = Arc::new(ConfigStore::load());
            let speaker = Speaker::new();
            let demo = DemoBridge::new();
            let whiteboard = whiteboard::Whiteboard::new();
            let voice = Arc::new(VoiceRecorder::default());
            let primary = app.primary_monitor().ok().flatten();
            let (cx, top_y, scale0) = match &primary {
                Some(m) => {
                    let pos = m.position();
                    let size = m.size();
                    let sc = m.scale_factor();
                    (pos.x + size.width as i32 / 2, pos.y + (14.0 * sc) as i32, sc)
                }
                None => (960, 14, 1.0),
            };
            let dock_attached0 = config.behavior_cfg().dock_attached;
            let state = Arc::new(AppState {
                app: handle.clone(),
                config,
                speaker,
                demo,
                whiteboard,
                voice,
                agent: OnceLock::new(),
                console_anchor: std::sync::Mutex::new(ConsoleAnchor {
                    scale: scale0,
                    center_x_normal: cx,
                    center_x_demo: cx,
                    top_y,
                    width_px: (680.0 * scale0) as u32,
                    width_logical: 680.0,
                    height_px: (96.0 * scale0) as u32,
                    demo_layout: false,
                }),
                dock_hidden: AtomicBool::new(false),
                setup_mode: AtomicBool::new(false),
                capturing: AtomicBool::new(false),
                capture_seq: AtomicU64::new(0),
                capture_excluded,
                intro_active: AtomicBool::new(false),
                intro_started: std::sync::Mutex::new(None),
                dock_attached: AtomicBool::new(dock_attached0),
                quitting: AtomicBool::new(false),
            });
            state.position_console(Some(96.0));
            state.ensure_overlay();
            if test_anim().is_some() && test_anim() != Some("setup") && test_anim() != Some("onboarding") {
                if matches!(test_anim(), Some("intro") | Some("launch") | Some("startup") | Some("dot")) {
                    state.begin_dock_intro();
                } else {
                    state.ensure_dock_visible(true);
                }
            } else if state.config.setup_complete_now() {
                if std::env::var("KESTREL_SKIP_INTRO").is_ok() || !state.config.behavior_cfg().dock_intro {
                    state.ensure_dock_visible(true);
                } else {
                    state.begin_dock_intro();
                }
            } else {
                state.ensure_dock_visible(true);
            }
            let agent = Agent::new(handle.clone(), state.clone());
            let _ = state.agent.set(agent.clone());
            app.manage(state);
            if let Err(e) = setup_tray(&handle) {
                eprintln!("Kestrel tray icon failed to start: {}", e);
            }

            // Physical takeover watcher + demo-window close watchdog.
            let poll_agent = agent.clone();
            tauri::async_runtime::spawn(async move {
                let mut ticker = tokio::time::interval(Duration::from_millis(170));
                loop {
                    ticker.tick().await;
                    poll_agent.check_physical_takeover();
                }
            });

            // Keep the dock and overlay mapped and above other windows. This also
            // recovers from compositor/always-on-top glitches after a while.
            let wd_app = handle.clone();
            tauri::async_runtime::spawn(async move {
                tokio::time::sleep(Duration::from_millis(450)).await;
                if let Some(st) = wd_app.try_state::<Arc<AppState>>() {
                    if st.intro_active.load(Ordering::SeqCst) {
                        let expired = st.intro_started.lock().ok().and_then(|g| *g)
                            .map(|t| t.elapsed() > Duration::from_secs(4)).unwrap_or(true);
                        if expired { st.startup_intro_end(90.0); }
                    } else {
                        st.ensure_dock_visible(false);
                    }
                }
                let mut ticker = tokio::time::interval(Duration::from_millis(1100));
                loop {
                    ticker.tick().await;
                    if let Some(st) = wd_app.try_state::<Arc<AppState>>() {
                        if st.intro_active.load(Ordering::SeqCst) {
                            let expired = st.intro_started.lock().ok().and_then(|g| *g)
                                .map(|t| t.elapsed() > Duration::from_secs(4)).unwrap_or(true);
                            if expired { st.startup_intro_end(90.0); }
                            continue;
                        }
                        if !st.capturing.load(Ordering::SeqCst) {
                            st.ensure_overlay();
                            // Hard reset in case a capture-hide event was dropped.
                            let seq = st.capture_seq.load(Ordering::SeqCst);
                            st.emit_capture_state(false, seq);
                            if let Some(ow) = wd_app.get_webview_window("overlay") {
                                set_window_opacity(&ow, 1.0);
                                let _ = ow.unminimize();
                                let _ = ow.eval("document.documentElement.classList.remove('capture-hidden')");
                            }
                            if let Some(cw) = wd_app.get_webview_window("console") {
                                let _ = cw.eval("document.documentElement.classList.remove('capture-hidden')");
                            }
                        }
                        if !st.dock_hidden.load(Ordering::Relaxed) {
                            if let Some(w) = wd_app.get_webview_window("console") {
                                let min = w.is_minimized().unwrap_or(false);
                                let vis = w.is_visible().unwrap_or(false);
                                if !vis || min {
                                    if min { let _ = w.unminimize(); }
                                    let _ = w.show();
                                    st.position_console(None);
                                }
                                polish_window(&w, false);
                            }
                        }
                    }
                }
            });

            if std::env::var("KESTREL_SETUP_AUTO_FINISH").is_ok() {
                let auto_app = handle.clone();
                tauri::async_runtime::spawn(async move {
                    tokio::time::sleep(Duration::from_millis(2300)).await;
                    if let Some(w) = auto_app.get_webview_window("console") {
                        let _ = w.eval("window.__kestrelFinishSetup && window.__kestrelFinishSetup()");
                    }
                });
            }

            if std::env::var("KESTREL_DOCK_OPEN").is_ok() {
                let dock_app = handle.clone();
                tauri::async_runtime::spawn(async move {
                    tokio::time::sleep(Duration::from_millis(2200)).await;
                    events::emit(&dock_app, "app", "dock", json!({ "action": "show", "expand": true }));
                });
            }

            if std::env::var("KESTREL_WHITEBOARD_DEMO").is_ok() {
                let wb_state = app.state::<Arc<AppState>>().inner().clone();
                let wb_handle = handle.clone();
                tauri::async_runtime::spawn(async move {
                    let delay = std::env::var("KESTREL_WB_DEMO_DELAY").ok().and_then(|v| v.parse::<u64>().ok()).unwrap_or(900);
                    tokio::time::sleep(Duration::from_millis(delay)).await;
                    let sample = if std::env::var("KESTREL_WHITEBOARD_DEMO").map(|v| v == "mindmap").unwrap_or(false) {
                        json!({
                            "type": "whiteboard",
                            "title": "Photosynthesis — mind map",
                            "width": 1040, "height": 680, "clear": true,
                            "elements": [
                                {"type":"mindmap","x":500,"y":500,"center":"Photosynthesis","branches":[
                                    {"label":"Light reactions","children":["ATP","NADPH","O₂"]},
                                    {"label":"Calvin cycle","children":["CO₂ fixed","Glucose"]},
                                    {"label":"Chloroplast","children":["Thylakoid","Stroma"]}
                                ]}
                            ]
                        })
                    } else { json!({
                        "type": "whiteboard",
                        "title": "Quadratic formula — sample",
                        "width": 1040, "height": 680, "clear": true,
                        "elements": [
                            {"type":"text","x":500,"y":78,"text":"Solving ax² + bx + c = 0","size":32,"weight":700},
                            {"type":"latex","x":500,"y":270,"latex":"x = \\frac{-b \\pm \\sqrt{b^2 - 4ac}}{2a}","size":42},
                            {"type":"box","x":500,"y":410,"w":420,"h":74,"label":"Discriminant  b² − 4ac","size":21},
                            {"type":"arrow","from":[500,500],"to":[500,448],"label":""},
                            {"type":"box","x":240,"y":560,"w":320,"h":96,"label":"b² − 4ac > 0 → two real roots","size":17},
                            {"type":"box","x":760,"y":560,"w":320,"h":96,"label":"b² − 4ac < 0 → no real roots","size":17},
                            {"type":"text","x":500,"y":650,"text":"Plot the parabola y = ax² + bx + c — roots are where it crosses y = 0","size":16,"tone":"muted"}
                        ]
                    }) };
                    let _ = wb_state.whiteboard.apply(&wb_handle, &sample);
                });
            }

            if std::env::args().any(|a| a == "--demo") {
                let demo_agent = agent.clone();
                tauri::async_runtime::spawn(async move {
                    tokio::time::sleep(Duration::from_millis(1500)).await;
                    if !demo_agent.is_busy() {
                        demo_agent.start_demo();
                    }
                });
            }
            let _ = focus_console;
            Ok(())
        })
        .on_window_event(|window, event| {
            if window.label() == "whiteboard" {
                if matches!(event, WindowEvent::Destroyed | WindowEvent::CloseRequested { .. }) {
                    if let Some(state) = window.app_handle().try_state::<Arc<AppState>>() {
                        state.whiteboard.mark_closed();
                    }
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            get_config, save_config, set_key, clear_key, list_models, test_provider, detect_ollama,
            open_external, session_run, session_demo, session_stop, session_toggle_pause, session_steer, session_continue,
            session_handoff, session_review, session_answer, console_resize, dock_size, app_quit, app_quit_now, quit_frame,
            voice_start_recording, voice_stop_recording, voice_cancel_recording, demo_respond,
            browser_check, browser_install, browser_setup_done, browser_setup_cancel, whiteboard_state, whiteboard_close, setup_begin, setup_intro, setup_morph, startup_intro, startup_intro_end
        ])
        .run(tauri::generate_context!())
        .expect("error while running Kestrel");
}
