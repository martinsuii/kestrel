use serde_json::Value;
use tauri::{AppHandle, Emitter};

pub fn emit(app: &AppHandle, kind: &str, event: &str, data: Value) {
    let payload = serde_json::json!({ "type": kind, "event": event, "data": data });
    let _ = app.emit("kestrel://event", payload);
}
