use crate::capture;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::sync::Mutex;
use std::time::Duration;
use tauri::{AppHandle, Manager, WebviewUrl, WebviewWindowBuilder};

#[derive(Default)]
pub struct DemoBridge {
    pending: Mutex<HashMap<String, tokio::sync::oneshot::Sender<Result<Value, String>>>>,
}

impl DemoBridge {
    pub fn new() -> std::sync::Arc<Self> {
        std::sync::Arc::new(Self::default())
    }

    pub fn resolve(&self, req_id: &str, result: Option<Value>, error: Option<String>) {
        let tx = self.pending.lock().unwrap().remove(req_id);
        if let Some(tx) = tx {
            let _ = tx.send(match error {
                Some(e) => Err(e),
                None => Ok(result.unwrap_or(Value::Null)),
            });
        }
    }

    pub async fn call(&self, app: &AppHandle, method: &str, args: Vec<Value>) -> Result<Value, String> {
        let win = app.get_webview_window("demo").ok_or_else(|| "Demo window is not open.".to_string())?;
        let id = uuid::Uuid::new_v4().to_string();
        let (tx, rx) = tokio::sync::oneshot::channel();
        self.pending.lock().unwrap().insert(id.clone(), tx);
        let script = format!(
            "window.__kestrelDemoCall && window.__kestrelDemoCall({}, {}, {})",
            json!(id), json!(method), json!(args)
        );
        win.eval(&script).map_err(|e| e.to_string())?;
        match tokio::time::timeout(Duration::from_secs(6), rx).await {
            Ok(Ok(res)) => res,
            Ok(Err(_)) => Err("Demo window did not respond.".into()),
            Err(_) => {
                self.pending.lock().unwrap().remove(&id);
                Err("Demo window timed out.".into())
            }
        }
    }

    async fn wait_ready(&self, app: &AppHandle) -> bool {
        let Some(win) = app.get_webview_window("demo") else { return false; };
        let id = uuid::Uuid::new_v4().to_string();
        let (tx, rx) = tokio::sync::oneshot::channel();
        self.pending.lock().unwrap().insert(id.clone(), tx);
        let script = format!(
            "(function f(){{ if (window.__kestrelDemo) {{ window.__TAURI__.core.invoke('demo_respond', {{ reqId: {}, result: 'ready', error: null }}).catch(function(){{}}); }} else {{ setTimeout(f, 40); }} }})()",
            json!(id)
        );
        if win.eval(&script).is_err() { return false; }
        matches!(tokio::time::timeout(Duration::from_secs(6), rx).await, Ok(Ok(Ok(_))))
    }

    pub async fn open(&self, app: &AppHandle) -> Result<(), String> {
        if app.get_webview_window("demo").is_some() {
            if let Some(w) = app.get_webview_window("demo") {
                let _ = w.eval("location.reload()");
            }
            tokio::time::sleep(Duration::from_millis(350)).await;
            let _ = self.wait_ready(app).await;
            return Ok(());
        }
        let d = capture::primary_display();
        let scale = if d.scale > 0.0 { d.scale as f64 } else { 1.0 };
        let logical_w = d.width as f64 / scale;
        let logical_h = d.height as f64 / scale;
        let wide = logical_w >= 1500.0;
        // On wide screens the console docks on the right during the demo, so
        // the mock storefront gets the left two-thirds of the desktop.
        let width = if wide {
            1080.0f64.min((logical_w - 620.0 - 80.0).max(820.0))
        } else {
            1000.0f64.min((logical_w - 120.0).max(820.0))
        };
        let height = 680.0f64.min((logical_h - 110.0).max(560.0));
        let x = (d.x as f64 / scale) + if wide { 24.0 } else { ((logical_w - width) / 2.0).max(0.0) };
        let y = (d.y as f64 / scale) + 36.0;

        WebviewWindowBuilder::new(app, "demo", WebviewUrl::App("demo.html".into()))
            .title("DoorDash — demo")
            .inner_size(width, height)
            .position(x, y)
            .decorations(false)
            .resizable(false)
            .maximizable(false)
            .focused(true)
            .build()
            .map_err(|e| format!("Could not open demo window: {}", e))?;
        tokio::time::sleep(Duration::from_millis(250)).await;
        let _ = self.wait_ready(app).await;
        Ok(())
    }

    pub fn close(&self, app: &AppHandle) {
        if let Some(w) = app.get_webview_window("demo") {
            let _ = w.close();
        }
        self.pending.lock().unwrap().clear();
    }

    pub fn is_open(&self, app: &AppHandle) -> bool {
        app.get_webview_window("demo").is_some()
    }

    pub async fn rect(&self, app: &AppHandle, id: &str) -> Option<Value> {
        let cr = self.call(app, "rect", vec![json!(id)]).await.ok()?;
        if !cr.is_object() { return None; }
        let cx = cr.get("x")?.as_f64()?;
        let cy = cr.get("y")?.as_f64()?;
        let cw = cr.get("w")?.as_f64()?;
        let ch = cr.get("h")?.as_f64()?;
        let win = app.get_webview_window("demo")?;
        let pos = win.outer_position().ok()?;
        let scale = win.scale_factor().ok()? as f64;
        let d = capture::primary_display();
        let px = pos.x as f64 + cx * scale;
        let py = pos.y as f64 + cy * scale;
        let x = (px - d.x as f64) / d.width as f64 * 1000.0;
        let y = (py - d.y as f64) / d.height as f64 * 1000.0;
        let w = cw * scale / d.width as f64 * 1000.0;
        let h = ch * scale / d.height as f64 * 1000.0;
        Some(json!({ "x": x, "y": y, "w": w, "h": h }))
    }

    pub async fn point(&self, app: &AppHandle, id: &str) -> Option<(f64, f64)> {
        let r = self.rect(app, id).await?;
        Some((r.get("x")?.as_f64()? + r.get("w")?.as_f64()? / 2.0, r.get("y")?.as_f64()? + r.get("h")?.as_f64()? / 2.0))
    }

    pub async fn act(&self, app: &AppHandle, method: &str, args: Vec<Value>) -> Option<Value> {
        self.call(app, method, args).await.ok()
    }

    pub async fn title(&self, app: &AppHandle) -> String {
        self.call(app, "getTitle", vec![]).await.ok()
            .and_then(|v| v.as_str().map(|s| s.to_string()))
            .unwrap_or_else(|| "DoorDash — demo".to_string())
    }

    pub async fn screenshot(&self, _app: &AppHandle) -> String {
        tokio::task::spawn_blocking(capture::capture_demo_window).await.ok().flatten().unwrap_or_default()
    }

    pub async fn is_checkout_cleared(&self, app: &AppHandle) -> bool {
        self.call(app, "isCheckoutCleared", vec![]).await.ok().and_then(|v| v.as_bool()).unwrap_or(false)
    }
}
