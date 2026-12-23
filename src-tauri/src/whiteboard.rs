use crate::capture;
use crate::events::emit;
use serde_json::{json, Value};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tauri::{AppHandle, LogicalSize, Manager, WebviewUrl, WebviewWindowBuilder};

const DEFAULT_W: f64 = 920.0;
const DEFAULT_H: f64 = 640.0;

#[derive(Clone)]
struct WbState {
    open: bool,
    title: String,
    width: f64,
    height: f64,
    elements: Vec<Value>,
    revealed: usize,
    stream_id: u64,
}

impl Default for WbState {
    fn default() -> Self {
        Self {
            open: false,
            title: "Whiteboard".into(),
            width: DEFAULT_W,
            height: DEFAULT_H,
            elements: Vec::new(),
            revealed: 0,
            stream_id: 0,
        }
    }
}

fn snapshot_locked(st: &WbState) -> Value {
    let n = st.revealed.min(st.elements.len());
    json!({
        "open": st.open,
        "title": st.title,
        "width": st.width,
        "height": st.height,
        "elements": st.elements[..n],
        "animate": true,
        "streaming": n < st.elements.len()
    })
}

fn reveal_delay(el: &Value) -> u64 {
    let t = el.get("type").and_then(|v| v.as_str()).unwrap_or("").to_lowercase();
    match t.as_str() {
        "mindmap" => 2700,
        "latex" | "math" | "formula" => 760,
        "text" => 560,
        "note" => 620,
        "box" | "rect" | "rectangle" | "rounded" | "circle" | "ellipse" => 570,
        "arrow" | "line" => 540,
        "draw" | "path" | "stroke" => 680,
        _ => 540,
    }
}

pub struct Whiteboard {
    state: Mutex<WbState>,
}

impl Whiteboard {
    pub fn new() -> Arc<Self> {
        Arc::new(Self { state: Mutex::new(WbState::default()) })
    }

    pub fn snapshot_now(&self) -> Value {
        snapshot_locked(&self.state.lock().unwrap())
    }

    pub fn state_json(&self) -> Value {
        self.snapshot_now()
    }

    pub fn mark_closed(&self) {
        let mut st = self.state.lock().unwrap();
        st.open = false;
        st.elements.clear();
        st.revealed = 0;
        st.title = "Whiteboard".into();
        st.stream_id = st.stream_id.wrapping_add(1);
    }

    pub fn close(&self, app: &AppHandle) {
        if let Some(w) = app.get_webview_window("whiteboard") {
            let _ = w.close();
        }
        self.mark_closed();
    }

    fn clamp_to_monitor(width: f64, height: f64) -> (f64, f64, f64, f64) {
        let d = capture::primary_display();
        let scale = if d.scale > 0.0 { d.scale as f64 } else { 1.0 };
        let logical_w = d.width as f64 / scale;
        let logical_h = d.height as f64 / scale;
        let max_w = (logical_w - 48.0).max(420.0);
        let max_h = (logical_h - 96.0).max(320.0);
        let w = width.clamp(420.0, 1600.0).min(max_w);
        let h = height.clamp(320.0, 1100.0).min(max_h);
        let x = d.x as f64 / scale + ((logical_w - w) / 2.0).max(0.0);
        let y = d.y as f64 / scale + ((logical_h - h) / 2.0 - 18.0).max(8.0);
        (w, h, x, y)
    }

    pub fn apply(self: &Arc<Self>, app: &AppHandle, action: &Value) -> Result<String, String> {
        let atype = action.get("type").and_then(|v| v.as_str()).unwrap_or("");
        if atype == "whiteboard_close" {
            self.close(app);
            return Ok("Closed the whiteboard".into());
        }

        let has_window = app.get_webview_window("whiteboard").is_some();
        let incoming: Vec<Value> = action.get("elements").and_then(|v| v.as_array()).cloned().unwrap_or_default();
        let explicit_w = action.get("width").and_then(|v| v.as_f64());
        let explicit_h = action.get("height").and_then(|v| v.as_f64());
        let want_clear = action.get("clear").and_then(|v| v.as_bool()).unwrap_or(false);

        let (summary, title, width, height, has_pending, initial_snapshot) = {
            let mut st = self.state.lock().unwrap();
            let fresh = !st.open || !has_window;
            if fresh {
                st.elements.clear();
                st.revealed = 0;
                st.title = "Whiteboard".into();
                st.width = DEFAULT_W;
                st.height = DEFAULT_H;
            }
            if let Some(t) = action.get("title").and_then(|v| v.as_str()) {
                if !t.trim().is_empty() { st.title = t.trim().chars().take(120).collect(); }
            }
            if let Some(w) = explicit_w { st.width = w; }
            if let Some(h) = explicit_h { st.height = h; }
            let (cw, ch, _, _) = Self::clamp_to_monitor(st.width, st.height);
            st.width = cw;
            st.height = ch;
            let replace = fresh || want_clear;
            if replace {
                st.elements = incoming.clone();
                st.revealed = 0;
            } else {
                st.elements.extend(incoming.iter().cloned());
            }
            st.open = true;
            st.stream_id = st.stream_id.wrapping_add(1);
            let pending = st.revealed < st.elements.len();
            let snap = snapshot_locked(&st);
            let text = if has_window && !fresh {
                if incoming.is_empty() && want_clear {
                    format!("Cleared the whiteboard — {}", st.title)
                } else {
                    format!("Drawing {} element{} on the whiteboard — {}", incoming.len(), if incoming.len() == 1 { "" } else { "s" }, st.title)
                }
            } else {
                format!("Opening the whiteboard ({:.0}×{:.0}) — {} — drawing {} element{} live", st.width, st.height, st.title, st.elements.len(), if st.elements.len() == 1 { "" } else { "s" })
            };
            (text, st.title.clone(), st.width, st.height, pending, snap)
        };

        if let Some(win) = app.get_webview_window("whiteboard") {
            if explicit_w.is_some() || explicit_h.is_some() {
                let _ = win.set_size(LogicalSize::new(width, height));
            }
            let _ = win.set_title(&format!("{} — Kestrel Whiteboard", title));
            let _ = win.show();
            let _ = win.set_focus();
            emit(app, "whiteboard", "render", initial_snapshot);
        } else {
            let (w, h, x, y) = Self::clamp_to_monitor(width, height);
            let built = WebviewWindowBuilder::new(app, "whiteboard", WebviewUrl::App("whiteboard.html".into()))
                .title(format!("{} — Kestrel Whiteboard", title))
                .inner_size(w, h)
                .min_inner_size(360.0, 280.0)
                .position(x, y)
                .decorations(false)
                .resizable(true)
                .maximizable(true)
                .minimizable(true)
                .shadow(true)
                .focused(true)
                .build();
            if let Err(e) = built {
                return Err(format!("Could not open whiteboard window: {}", e));
            }
            let wb = self.clone();
            let app2 = app.clone();
            tauri::async_runtime::spawn(async move {
                tokio::time::sleep(Duration::from_millis(380)).await;
                emit(&app2, "whiteboard", "render", wb.snapshot_now());
            });
            emit(app, "whiteboard", "render", initial_snapshot);
        }

        // Stream the remaining elements one at a time so the board visibly
        // builds in real time (outlines draw, text writes, mind maps grow).
        if has_pending {
            let wb = self.clone();
            let app2 = app.clone();
            let sid = { self.state.lock().unwrap().stream_id };
            tauri::async_runtime::spawn(async move {
                tokio::time::sleep(Duration::from_millis(160)).await;
                loop {
                    let (snap, delay) = {
                        let mut st = wb.state.lock().unwrap();
                        if st.stream_id != sid || st.revealed >= st.elements.len() { break; }
                        st.revealed += 1;
                        let delay = reveal_delay(&st.elements[st.revealed - 1]);
                        (snapshot_locked(&st), delay)
                    };
                    emit(&app2, "whiteboard", "render", snap);
                    tokio::time::sleep(Duration::from_millis(delay)).await;
                }
            });
        }
        Ok(summary)
    }
}
