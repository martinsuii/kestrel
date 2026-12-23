use serde_json::{json, Map, Value};

pub struct Parsed {
    pub action: Value,
    pub annotation: Option<Value>,
    pub annotations: Vec<Value>,
    pub thought: String,
    pub say: String,
}

fn clamp(n: f64, a: f64, b: f64) -> f64 { n.max(a).min(b) }

fn get_f64(v: &Value, key: &str) -> Option<f64> {
    v.get(key).and_then(|x| {
        if let Some(n) = x.as_f64() { Some(n) }
        else if let Some(s) = x.as_str() { s.trim().parse::<f64>().ok() }
        else { None }
    })
}

fn value_to_string(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Number(n) => n.to_string(),
        Value::Bool(b) => b.to_string(),
        Value::Null => String::new(),
        other => other.to_string(),
    }
}

fn point_from(v: &Value) -> Option<(f64, f64)> {
    match v {
        Value::Array(a) if a.len() >= 2 => {
            let x = a[0].as_f64().or_else(|| a[0].as_str().and_then(|s| s.parse().ok()))?;
            let y = a[1].as_f64().or_else(|| a[1].as_str().and_then(|s| s.parse().ok()))?;
            Some((clamp(x, 0.0, 1000.0), clamp(y, 0.0, 1000.0)))
        }
        Value::Object(o) => {
            let x = o.get("x").and_then(|v| v.as_f64().or_else(|| v.as_str().and_then(|s| s.parse().ok())))?;
            let y = o.get("y").and_then(|v| v.as_f64().or_else(|| v.as_str().and_then(|s| s.parse().ok())))?;
            Some((clamp(x, 0.0, 1000.0), clamp(y, 0.0, 1000.0)))
        }
        Value::String(s) => {
            let cleaned: String = s.chars().map(|c| if c.is_ascii_digit() || c == '.' || c == '-' || c == ',' || c == ' ' { c } else { ' ' }).collect();
            let nums: Vec<f64> = cleaned.split(|c: char| c == ',' || c == ' ').filter_map(|p| p.trim().parse::<f64>().ok()).collect();
            if nums.len() >= 2 { Some((clamp(nums[0], 0.0, 1000.0), clamp(nums[1], 0.0, 1000.0))) } else { None }
        }
        _ => None,
    }
}

fn action_type_alias(raw: &str) -> Option<&'static str> {
    let t = raw.to_lowercase();
    Some(match t.as_str() {
        "left_click" | "leftclick" | "click" | "tap" => "click",
        "click_text" | "clicktext" | "text_click" | "find_text" | "find_and_click" | "click_on_text" | "click_label" | "click_element" | "select_text" => "click_text",
        "click_grid" | "grid_click" | "click_cell" | "pick_cell" | "select_cell" | "grid" => "click_grid",
        "click_subgrid" | "subgrid_click" | "click_sub_cell" | "click_grid_cell" | "grid_sub_click" | "confirm_grid" => "click_subgrid",
        "click_mark" | "mark_click" | "click_id" | "click_marker" | "mark" | "tap_mark" | "click_target" => "click_mark",
        "cancel" | "cancel_click" | "abort" => "cancel",
        "clear_overlay" | "clear_drawings" | "clear_annotations" | "erase_drawings" | "clear_screen" | "clear" => "clear_overlay",
        "bash" | "shell" | "run_command" | "execute" | "terminal_command" => "bash",
        "duck" => "duck",
        "load_skill" | "use_skill" | "open_skill" => "load_skill",
        "browser_navigate" | "browser_goto" | "browser_open" => "browser_navigate",
        "browser_snapshot" | "browser_page" | "browser_inspect" => "browser_snapshot",
        "browser_click" | "browser_tap" => "browser_click",
        "browser_fill" | "browser_type" | "browser_input" => "browser_fill",
        "browser_select" | "browser_choose" => "browser_select",
        "browser_press" | "browser_key" => "browser_press",
        "browser_scroll" => "browser_scroll",
        "browser_back" => "browser_back",
        "browser_forward" => "browser_forward",
        "browser_reload" => "browser_reload",
        "browser_tabs" => "browser_tabs",
        "browser_new_tab" | "browser_open_tab" => "browser_new_tab",
        "browser_close_tab" => "browser_close_tab",
        "browser_close" => "browser_close",
        "mouse_code" | "turtle" | "mouse_script" | "paint_code" | "draw_code" | "mouse_turtle" => "mouse_code",
        "quit" | "exit" | "close_app" | "exit_app" | "shutdown_app" => "quit",
        "whiteboard" | "open_whiteboard" | "request_whiteboard" | "whiteboard_draw" | "draw_whiteboard" | "show_whiteboard" | "explain_on_whiteboard" | "board" | "diagram" | "draw_diagram" | "mindmap" | "draw_mindmap" | "latex" | "draw_formula" => "whiteboard",
        "whiteboard_close" | "close_whiteboard" => "whiteboard_close",
        "right_click" | "rightclick" | "context_click" => "right_click",
        "double_click" | "doubleclick" | "double-click" => "double_click",
        "move" | "move_mouse" | "mouse_move" | "hover" => "move",
        "drag" | "drag_and_drop" => "drag",
        "scroll" | "scroll_wheel" | "wheel" => "scroll",
        "type" | "type_text" | "write" | "input" | "text" | "paste" => "type",
        "key" | "keypress" | "key_press" | "hotkey" | "press_key" | "keys" | "shortcut" => "key",
        "open" | "open_app" | "open_url" | "launch" | "goto" | "navigate" => "open",
        "wait" | "sleep" | "delay" | "pause" => "wait",
        "ask_user" | "ask" | "question" | "clarify" => "ask_user",
        "handoff" | "handoff_to_user" | "takeover" | "stop_for_user" => "handoff",
        "done" | "finish" | "complete" | "finished" | "task_complete" => "done",
        _ => return None,
    })
}

fn first_point(v: &Value, keys: &[&str]) -> Option<(f64, f64)> {
    for k in keys {
        if let Some(val) = v.get(*k) {
            if let Some(p) = point_from(val) { return Some(p); }
        }
    }
    None
}

pub fn normalize_action(raw: &Value) -> Result<Value, String> {
    let mut obj: Map<String, Value>;
    if let Value::String(s) = raw {
        let trimmed = s.trim();
        if let Some(t) = action_type_alias(trimmed) {
            obj = Map::new();
            obj.insert("type".into(), json!(t));
        } else if trimmed.starts_with("http://") || trimmed.starts_with("https://") || trimmed.starts_with("www.") || (trimmed.contains('.') && !trimmed.contains(' ')) {
            return Ok(json!({"type": "open", "target": trimmed}));
        } else {
            return Err(format!("Unknown action \"{}\".", trimmed));
        }
    } else if let Value::Object(o) = raw {
        obj = o.clone();
    } else {
        return Err("Action must be an object.".into());
    }

    let raw_type = obj.get("type").or_else(|| obj.get("action")).or_else(|| obj.get("name"))
        .map(value_to_string).unwrap_or_default().trim().to_lowercase();
    if raw_type.is_empty() { return Err("Action is missing a \"type\".".into()); }
    let mut canonical = match raw_type.as_str() {
        "middle_click" => "click",
        other => action_type_alias(other).ok_or_else(|| format!("Unknown action type \"{}\".", other))?,
    };
    // If the model sends a click with a label/string instead of coordinates,
    // treat it as click_text rather than failing.
    if ["click", "double_click", "right_click"].contains(&canonical) {
        let has_xy = (obj.get("x").is_some() && obj.get("y").is_some())
            || ["position", "point", "coords", "coordinate"].iter().any(|k| obj.get(*k).is_some());
        let text_target = obj.get("text").or_else(|| obj.get("label")).or_else(|| obj.get("target")).and_then(|v| v.as_str()).map(|s| s.trim().to_string()).filter(|s| !s.is_empty());
        if !has_xy {
            if let Some(t) = text_target {
                // Ignore target strings that are really coordinate pairs.
                let coordish = t.chars().all(|c| c.is_ascii_digit() || c == '.' || c == ',' || c == ' ' || c == '-' || c == '(' || c == ')');
                if !coordish {
                    canonical = "click_text";
                    obj.entry("text".to_string()).or_insert(json!(t));
                }
            }
        }
    }

    let mut out = Map::new();
    out.insert("type".into(), json!(canonical));

    match canonical {
        "click" | "double_click" | "right_click" | "move" => {
            let pt = if obj.get("x").is_some() && obj.get("y").is_some() {
                match (get_f64_from(&obj, "x"), get_f64_from(&obj, "y")) {
                    (Some(x), Some(y)) => Some((clamp(x, 0.0, 1000.0), clamp(y, 0.0, 1000.0))),
                    _ => None,
                }
            } else { None }
                .or_else(|| first_point(&Value::Object(obj.clone()), &["position", "point", "coords", "coordinate", "target"]));
            let (x, y) = pt.ok_or_else(|| format!("The {} action needs x and y coordinates.", canonical))?;
            out.insert("x".into(), json!(x));
            out.insert("y".into(), json!(y));
            if canonical == "click" {
                let b = obj.get("button").map(value_to_string).unwrap_or_else(|| if raw_type == "middle_click" { "middle".into() } else { "left".into() }).to_lowercase();
                out.insert("button".into(), json!(if ["left", "right", "middle"].contains(&b.as_str()) { b } else { "left".into() }));
            }
        }
        "click_grid" | "click_subgrid" => {
            let raw_cell = obj.get("cell").or_else(|| obj.get("number")).or_else(|| obj.get("grid")).or_else(|| obj.get("id"))
                .or_else(|| obj.get("gridCell")).or_else(|| obj.get("subCell"));
            let cell = raw_cell.and_then(|v| {
                if let Some(n) = v.as_f64() { Some(n) }
                else { v.as_str().and_then(|s| s.trim().trim_start_matches('#').parse::<f64>().ok()) }
            }).ok_or_else(|| format!("The {} action needs a numeric \"cell\".", canonical))?;
            let cell = cell.round() as i64;
            if cell < 1 { return Err(format!("The {} action needs a cell number of 1 or more.", canonical)); }
            out.insert("cell".into(), json!(cell));
            let b = obj.get("button").map(value_to_string).unwrap_or_else(|| "left".into()).to_lowercase();
            out.insert("button".into(), json!(if ["left", "right", "middle"].contains(&b.as_str()) { b } else { "left".into() }));
            if obj.get("double").and_then(|v| v.as_bool()).unwrap_or(false) || get_f64_from(&obj, "clicks").map(|n| n >= 2.0).unwrap_or(false) {
                out.insert("double".into(), json!(true));
            }
        }
        "click_mark" => {
            let raw_mark = obj.get("mark").or_else(|| obj.get("id")).or_else(|| obj.get("number"))
                .or_else(|| obj.get("marker")).or_else(|| obj.get("cell")).or_else(|| obj.get("target"));
            let mark = raw_mark.and_then(|v| {
                if let Some(n) = v.as_f64() { Some(n) }
                else { v.as_str().and_then(|s| s.trim().trim_start_matches('#').parse::<f64>().ok()) }
            }).ok_or_else(|| "The click_mark action needs a numeric \"mark\" id.".to_string())?;
            let mark = mark.round() as i64;
            if mark < 1 { return Err("The click_mark action needs a mark id of 1 or more.".into()); }
            out.insert("mark".into(), json!(mark));
            let b = obj.get("button").map(value_to_string).unwrap_or_else(|| "left".into()).to_lowercase();
            out.insert("button".into(), json!(if ["left", "right", "middle"].contains(&b.as_str()) { b } else { "left".into() }));
            if obj.get("double").and_then(|v| v.as_bool()).unwrap_or(false) || get_f64_from(&obj, "clicks").map(|n| n >= 2.0).unwrap_or(false) {
                out.insert("double".into(), json!(true));
            }
        }
        "cancel" => {
            let r = obj.get("reason").or_else(|| obj.get("message")).map(value_to_string).unwrap_or_default();
            if !r.is_empty() { out.insert("reason".into(), json!(r.chars().take(160).collect::<String>())); }
        }
        "click_text" => {
            let text = obj.get("text").or_else(|| obj.get("target")).or_else(|| obj.get("label"))
                .or_else(|| obj.get("query")).or_else(|| obj.get("contains")).or_else(|| obj.get("title"))
                .map(value_to_string).map(|s| s.trim().to_string()).unwrap_or_default();
            if text.is_empty() { return Err("The click_text action needs the visible \"text\" to click.".into()); }
            out.insert("text".into(), json!(text));
            let b = obj.get("button").map(value_to_string).unwrap_or_else(|| "left".into()).to_lowercase();
            out.insert("button".into(), json!(if ["left", "right", "middle"].contains(&b.as_str()) { b } else { "left".into() }));
            let idx = obj.get("occurrence").or_else(|| obj.get("index")).or_else(|| obj.get("match_index"));
            if let Some(v) = idx {
                let n = if let Some(n) = v.as_f64() { Some(n) } else { v.as_str().and_then(|s| s.trim().parse::<f64>().ok()) };
                if let Some(n) = n { if n >= 1.0 { out.insert("occurrence".into(), json!(n.round() as i64)); } }
            }
            if obj.get("double").and_then(|v| v.as_bool()).unwrap_or(false) || get_f64_from(&obj, "clicks").map(|n| n >= 2.0).unwrap_or(false) {
                out.insert("double".into(), json!(true));
            }
        }
        "drag" => {
            let from = first_point(&Value::Object(obj.clone()), &["from", "start", "fromPosition", "from_point", "fromPos"])
                .or_else(|| if obj.get("x").is_some() { Some((get_f64_from(&obj, "x").unwrap_or(0.0), get_f64_from(&obj, "y").unwrap_or(0.0))) } else { None });
            let to = first_point(&Value::Object(obj.clone()), &["to", "end", "toPosition", "to_point", "toPos", "destination"])
                .or_else(|| if obj.get("toX").is_some() { Some((get_f64_from(&obj, "toX").unwrap_or(0.0), get_f64_from(&obj, "toY").unwrap_or(0.0))) } else { None });
            let (from, to) = match (from, to) {
                (Some(f), Some(t)) => (f, t),
                _ => return Err("The drag action needs \"from\" and \"to\" coordinate pairs.".into()),
            };
            out.insert("from".into(), json!([from.0, from.1]));
            out.insert("to".into(), json!([to.0, to.1]));
        }
        "scroll" => {
            let pt = first_point(&Value::Object(obj.clone()), &["position", "point"]).unwrap_or((500.0, 500.0));
            out.insert("x".into(), json!(pt.0));
            out.insert("y".into(), json!(pt.1));
            let raw_dy = obj.get("dy").or_else(|| obj.get("deltaY")).or_else(|| obj.get("delta")).or_else(|| obj.get("amount")).or_else(|| obj.get("distance"));
            let dir_up = obj.get("direction").map(|d| value_to_string(d).to_lowercase().contains("up")).unwrap_or(false);
            let mut dy = raw_dy.map(|v| {
                if let Some(s) = v.as_str() {
                    let lower = s.to_lowercase();
                    let n = s.chars().filter(|c| c.is_ascii_digit() || *c == '-' || *c == '.').collect::<String>().parse::<f64>().unwrap_or(3.0).abs();
                    if lower.contains("up") { -n } else { n }
                } else { v.as_f64().unwrap_or(3.0) }
            }).unwrap_or(3.0);
            if dir_up { dy = -dy.abs(); }
            let dy = clamp(dy.round(), -15.0, 15.0);
            let dy = if dy == 0.0 { 3.0 } else { dy };
            let dx = clamp(get_f64_from(&obj, "dx").or_else(|| get_f64_from(&obj, "deltaX")).unwrap_or(0.0).round(), -15.0, 15.0);
            out.insert("dy".into(), json!(dy));
            out.insert("dx".into(), json!(dx));
        }
        "type" => {
            let t = obj.get("text").or_else(|| obj.get("value")).or_else(|| obj.get("content")).or_else(|| obj.get("content_text"));
            let t = t.ok_or_else(|| "The type action needs \"text\".".to_string())?;
            out.insert("text".into(), json!(value_to_string(t)));
        }
        "key" => {
            let keys = obj.get("keys").or_else(|| obj.get("key")).or_else(|| obj.get("combo")).or_else(|| obj.get("shortcut")).or_else(|| obj.get("hotkey"))
                .ok_or_else(|| "The key action needs \"keys\", e.g. \"CTRL+L\" or \"ENTER\".".to_string())?;
            let k = if let Some(arr) = keys.as_array() {
                arr.iter().map(value_to_string).collect::<Vec<_>>().join("+")
            } else { value_to_string(keys).trim().to_string() };
            out.insert("keys".into(), json!(k));
        }
        "open" => {
            let target = obj.get("target").or_else(|| obj.get("app")).or_else(|| obj.get("url")).or_else(|| obj.get("name")).or_else(|| obj.get("application"))
                .ok_or_else(|| "The open action needs a \"target\" (app alias or URL).".to_string())?;
            out.insert("target".into(), json!(value_to_string(target).trim()));
        }
        "wait" => {
            let ms = get_f64_from(&obj, "ms").or_else(|| get_f64_from(&obj, "duration"))
                .or_else(|| get_f64_from(&obj, "seconds").map(|s| s * 1000.0)).unwrap_or(800.0);
            out.insert("ms".into(), json!(clamp(ms.round(), 100.0, 15000.0)));
        }
        "ask_user" => {
            let q = obj.get("question").or_else(|| obj.get("text")).or_else(|| obj.get("prompt"))
                .map(value_to_string).unwrap_or_else(|| "What should I do next?".into());
            out.insert("question".into(), json!(q));
        }
        "handoff" => {
            let r = obj.get("reason").or_else(|| obj.get("message")).map(value_to_string)
                .unwrap_or_else(|| "Kestrel asked a human to take over this step.".into());
            out.insert("reason".into(), json!(r));
        }
        "bash" => {
            let cmd = obj.get("command").or_else(|| obj.get("cmd")).or_else(|| obj.get("script")).or_else(|| obj.get("text"))
                .map(value_to_string).map(|s| s.trim().to_string()).unwrap_or_default();
            if cmd.is_empty() { return Err("The bash action needs a \"command\" string.".into()); }
            let timeout = get_f64_from(&obj, "timeout").or_else(|| get_f64_from(&obj, "timeoutSeconds")).unwrap_or(30.0);
            out.insert("command".into(), json!(cmd.chars().take(4000).collect::<String>()));
            out.insert("timeout".into(), json!(clamp(timeout.round(), 1.0, 120.0)));
        }
        "duck" => {}
        "quit" => {}
        "clear_overlay" => {}
        "load_skill" => {
            let name = obj.get("name").or_else(|| obj.get("skill")).map(value_to_string).unwrap_or_default().trim().to_lowercase();
            if name.is_empty() { return Err("The load_skill action needs a \"name\" (e.g. \"browser\").".into()); }
            out.insert("name".into(), json!(name));
        }
        "browser_navigate" => {
            let url = obj.get("url").or_else(|| obj.get("target")).or_else(|| obj.get("href")).map(value_to_string).unwrap_or_default();
            if url.trim().is_empty() { return Err("browser_navigate needs a \"url\".".into()); }
            out.insert("url".into(), json!(url.trim().chars().take(2000).collect::<String>()));
        }
        "browser_snapshot" | "browser_back" | "browser_forward" | "browser_reload" | "browser_tabs" | "browser_close" => {}
        "browser_click" => {
            let rf = obj.get("ref").or_else(|| obj.get("element")).or_else(|| obj.get("target")).map(value_to_string).unwrap_or_default();
            if rf.trim().is_empty() { return Err("browser_click needs a \"ref\" from the latest snapshot (e.g. k12).".into()); }
            out.insert("ref".into(), json!(rf.trim()));
        }
        "browser_fill" => {
            let rf = obj.get("ref").or_else(|| obj.get("element")).map(value_to_string).unwrap_or_default();
            if rf.trim().is_empty() { return Err("browser_fill needs a \"ref\" from the latest snapshot.".into()); }
            out.insert("ref".into(), json!(rf.trim()));
            let t = obj.get("text").or_else(|| obj.get("value")).map(value_to_string).unwrap_or_default();
            out.insert("text".into(), json!(t.chars().take(4000).collect::<String>()));
        }
        "browser_select" => {
            let rf = obj.get("ref").or_else(|| obj.get("element")).map(value_to_string).unwrap_or_default();
            if rf.trim().is_empty() { return Err("browser_select needs a \"ref\".".into()); }
            out.insert("ref".into(), json!(rf.trim()));
            let v = obj.get("value").or_else(|| obj.get("option")).or_else(|| obj.get("label")).map(value_to_string).unwrap_or_default();
            out.insert("value".into(), json!(v));
        }
        "browser_press" => {
            let k = obj.get("key").or_else(|| obj.get("keys")).map(value_to_string).unwrap_or_else(|| "Enter".into());
            out.insert("key".into(), json!(k.trim()));
        }
        "browser_scroll" => {
            let dy = get_f64_from(&obj, "dy").or_else(|| get_f64_from(&obj, "deltaY")).unwrap_or(600.0);
            out.insert("dy".into(), json!(dy.round() as i64));
        }
        "browser_new_tab" => {
            if let Some(u) = obj.get("url").or_else(|| obj.get("target")) { out.insert("url".into(), json!(value_to_string(u))); }
        }
        "browser_close_tab" => {
            if let Some(i) = get_f64_from(&obj, "index").or_else(|| get_f64_from(&obj, "tab")) { out.insert("index".into(), json!(i.round() as i64)); }
        }
        "mouse_code" => {
            let code = obj.get("code").or_else(|| obj.get("script")).or_else(|| obj.get("source")).or_else(|| obj.get("text"))
                .map(value_to_string).unwrap_or_default();
            if code.trim().is_empty() { return Err("The mouse_code action needs a \"code\" string.".into()); }
            out.insert("code".into(), json!(code.chars().take(8000).collect::<String>()));
        }
        "whiteboard" => {
            if let Some(t) = obj.get("title") { out.insert("title".into(), json!(value_to_string(t).chars().take(120).collect::<String>())); }
            if let Some(w) = get_f64_from(&obj, "width").or_else(|| get_f64_from(&obj, "w")) { out.insert("width".into(), json!(clamp(w, 420.0, 1600.0).round())); }
            if let Some(h) = get_f64_from(&obj, "height").or_else(|| get_f64_from(&obj, "h")) { out.insert("height".into(), json!(clamp(h, 320.0, 1100.0).round())); }
            let clear = obj.get("clear").or_else(|| obj.get("replace")).and_then(|v| v.as_bool()).unwrap_or(false);
            out.insert("clear".into(), json!(clear));
            let mut els: Vec<Value> = Vec::new();
            let raw = obj.get("elements").or_else(|| obj.get("shapes")).or_else(|| obj.get("items")).or_else(|| obj.get("draw")).or_else(|| obj.get("ops"));
            if let Some(v) = raw {
                if let Some(arr) = v.as_array() {
                    for item in arr { if item.is_object() { els.push(item.clone()); } }
                } else if v.is_object() {
                    els.push(v.clone());
                }
            }
            if let Some(single) = obj.get("element") { if single.is_object() { els.push(single.clone()); } }
            // Convenience aliases for common single-element whiteboard requests.
            if els.is_empty() {
                if let Some(expr) = obj.get("latex").or_else(|| obj.get("formula")).or_else(|| obj.get("expression")) {
                    let mut e = Map::new();
                    e.insert("type".into(), json!("latex"));
                    e.insert("latex".into(), expr.clone());
                    if let Some(x) = get_f64_from(&obj, "x") { e.insert("x".into(), json!(x)); }
                    if let Some(y) = get_f64_from(&obj, "y") { e.insert("y".into(), json!(y)); }
                    if let Some(sz) = get_f64_from(&obj, "size").or_else(|| get_f64_from(&obj, "fontSize")) { e.insert("size".into(), json!(sz)); }
                    els.push(Value::Object(e));
                }
            }
            if let Some(a) = obj.get("annotations").or_else(|| obj.get("annotation")) {
                if let Some(arr) = a.as_array() { for item in arr { if item.is_object() { els.push(item.clone()); } } }
                else if a.is_object() { els.push(a.clone()); }
            }
            out.insert("elements".into(), json!(els));
        }
        "whiteboard_close" => {}
        "done" => {
            let s = obj.get("summary").or_else(|| obj.get("message")).or_else(|| obj.get("result")).map(value_to_string)
                .unwrap_or_else(|| "Task complete.".into());
            out.insert("summary".into(), json!(s));
        }
        _ => return Err(format!("Unknown action type \"{}\".", raw_type)),
    }
    Ok(Value::Object(out))
}

fn get_f64_from(obj: &Map<String, Value>, key: &str) -> Option<f64> {
    obj.get(key).and_then(|v| v.as_f64().or_else(|| v.as_str().and_then(|s| s.parse::<f64>().ok())))
}

pub fn normalize_annotation(raw: &Value) -> Option<Value> {
    let obj = raw.as_object()?;
    let raw_type = obj.get("type").or_else(|| obj.get("kind")).map(value_to_string).unwrap_or_default().to_lowercase();
    let kind = match raw_type.as_str() {
        "rectangle" | "rect" | "highlight" | "rounded_box" | "frame" | "box" => "box",
        "ellipse" | "ring" | "highlight_circle" | "spot" | "circle" => "circle",
        "pointer" | "line" | "curve" | "arrow" => "arrow",
        "label" | "note" | "caption" | "pill" | "text" => "text",
        _ => return None,
    };
    let label = obj.get("label").map(value_to_string).unwrap_or_default();
    let label: String = label.chars().take(80).collect();
    let val = Value::Object(obj.clone());
    match kind {
        "circle" => {
            let pt = if obj.get("x").is_some() {
                match (get_f64_from(obj, "x"), get_f64_from(obj, "y")) { (Some(x), Some(y)) => Some((x, y)), _ => None }
            } else { None }
                .or_else(|| first_point(&val, &["position", "center", "point"]))?;
            let r = obj.get("r").or_else(|| obj.get("radius")).and_then(|v| v.as_f64().or_else(|| v.as_str().and_then(|s| s.parse().ok()))).unwrap_or(34.0);
            Some(json!({"type":"circle","x":pt.0,"y":pt.1,"r":clamp(r,8.0,300.0),"label":label}))
        }
        "box" => {
            let (x, y, w, h);
            if let (Some(px), Some(py), Some(pw)) = (get_f64_from(obj, "x"), get_f64_from(obj, "y"), get_f64_from(obj, "w")) {
                x = px; y = py; w = pw; h = get_f64_from(obj, "h").or_else(|| get_f64_from(obj, "height")).unwrap_or(60.0);
            } else {
                let p1 = if obj.get("x").is_some() {
                    match (get_f64_from(obj, "x"), get_f64_from(obj, "y")) { (Some(a), Some(b)) => Some((a, b)), _ => None }
                } else { None }
                    .or_else(|| first_point(&val, &["position", "topLeft"]));
                let p2 = if obj.get("x2").is_some() {
                    match (get_f64_from(obj, "x2"), get_f64_from(obj, "y2")) { (Some(a), Some(b)) => Some((a, b)), _ => None }
                } else { None }
                    .or_else(|| first_point(&val, &["bottomRight", "end"]));
                match (p1, p2) {
                    (Some(a), Some(b)) => {
                        x = a.0.min(b.0); y = a.1.min(b.1); w = (b.0 - a.0).abs(); h = (b.1 - a.1).abs();
                    }
                    (Some(a), None) => {
                        x = a.0; y = a.1;
                        w = get_f64_from(obj, "w").or_else(|| get_f64_from(obj, "width")).unwrap_or(200.0);
                        h = get_f64_from(obj, "h").or_else(|| get_f64_from(obj, "height")).unwrap_or(80.0);
                    }
                    _ => return None,
                }
            }
            Some(json!({"type":"box","x":clamp(x,0.0,1000.0),"y":clamp(y,0.0,1000.0),"w":clamp(w,8.0,1000.0),"h":clamp(h,8.0,1000.0),"label":label}))
        }
        "arrow" => {
            let from = first_point(&val, &["from", "start", "fromPosition"])?;
            let to = first_point(&val, &["to", "end", "toPosition", "target"])?;
            Some(json!({"type":"arrow","from":[from.0,from.1],"to":[to.0,to.1],"label":label}))
        }
        "text" => {
            let pt = if obj.get("x").is_some() {
                match (get_f64_from(obj, "x"), get_f64_from(obj, "y")) { (Some(a), Some(b)) => Some((a, b)), _ => None }
            } else { None }
                .or_else(|| first_point(&val, &["position", "point"]))
                .unwrap_or((500.0, 500.0));
            let text = obj.get("text").or_else(|| obj.get("label")).or_else(|| obj.get("content")).map(value_to_string).unwrap_or_default();
            let text: String = text.chars().take(120).collect();
            if text.is_empty() { return None; }
            Some(json!({"type":"text","x":pt.0,"y":pt.1,"text":text,"label":label}))
        }
        _ => None,
    }
}

fn extract_json_objects(text: &str) -> Vec<Value> {
    let mut found: Vec<Value> = Vec::new();
    let mut add = |v: Value| {
        match v {
            Value::Array(arr) => for o in arr { if o.is_object() { found.push(o); } },
            Value::Object(_) => found.push(v),
            _ => {}
        }
    };
    if let Ok(whole) = serde_json::from_str::<Value>(text.trim()) { add(whole); }
    // Fenced blocks
    if let Ok(re) = regex::Regex::new(r"(?s)```(?:json|JSON)?\s*(.*?)```") {
        for cap in re.captures_iter(text) {
            if let Some(m) = cap.get(1) {
                if let Ok(v) = serde_json::from_str::<Value>(m.as_str().trim()) { add(v); }
            }
        }
    }
    // Balanced-brace scan
    let bytes = text.as_bytes();
    let mut i = 0usize;
    while i < bytes.len() {
        if bytes[i] != b'{' { i += 1; continue; }
        let mut depth = 0i32;
        let mut in_str = false;
        let mut esc = false;
        let mut end: Option<usize> = None;
        for j in i..bytes.len() {
            let ch = bytes[j];
            if in_str {
                if esc { esc = false; }
                else if ch == b'\\' { esc = true; }
                else if ch == b'"' { in_str = false; }
                continue;
            }
            match ch {
                b'"' => in_str = true,
                b'{' => depth += 1,
                b'}' => {
                    depth -= 1;
                    if depth == 0 { end = Some(j); break; }
                }
                _ => {}
            }
        }
        if let Some(e) = end {
            if let Ok(v) = serde_json::from_str::<Value>(&text[i..=e]) {
                if v.is_object() { found.push(v); }
            }
            i = e + 1;
        } else { i += 1; }
    }
    found
}

pub fn parse_model_text(text: &str) -> Result<Parsed, String> {
    let objs = extract_json_objects(text);
    let mut scored: Vec<(i32, usize, Value)> = Vec::new();
    for (idx, o) in objs.iter().enumerate() {
        let has_action = o.get("action").is_some() || o.get("type").is_some() || o.get("action_type").is_some();
        let has_keys = ["thought", "say", "action", "annotation", "summary", "type"].iter().any(|k| o.get(k).is_some());
        let score = (if has_action { 2 } else { 0 }) + (if has_keys { 1 } else { 0 });
        if score >= 2 { scored.push((score, idx, o.clone())); }
    }
    scored.sort_by_key(|(s, idx, _)| (*s, *idx));
    let pick = scored.last().map(|(_, _, o)| o.clone())
        .or_else(|| objs.last().cloned())
        .ok_or_else(|| "Your reply did not contain a JSON object. Reply with only one JSON object.".to_string())?;

    let mut raw_action = pick.get("action").cloned();
    if raw_action.is_none() && pick.get("type").is_some() { raw_action = Some(pick.clone()); }
    if raw_action.is_none() {
        if let Some(at) = pick.get("action_type") {
            let mut merged = pick.as_object().cloned().unwrap_or_default();
            merged.insert("type".into(), at.clone());
            raw_action = Some(Value::Object(merged));
        }
    }
    let raw_action = raw_action.ok_or_else(|| "Your reply did not include an \"action\".".to_string())?;
    let action = normalize_action(&raw_action)?;
    let mut annotations: Vec<Value> = Vec::new();
    let raw_ann = pick.get("annotations").or_else(|| pick.get("annotation")).or_else(|| pick.get("draw"));
    if let Some(v) = raw_ann {
        if let Some(arr) = v.as_array() {
            for item in arr {
                if let Some(a) = normalize_annotation(item) { annotations.push(a); }
            }
        } else if let Some(a) = normalize_annotation(v) {
            annotations.push(a);
        }
    }
    let annotation = annotations.first().cloned();
    let thought: String = pick.get("thought").or_else(|| pick.get("reasoning")).map(value_to_string).unwrap_or_default().chars().take(400).collect();
    let say: String = pick.get("say").or_else(|| pick.get("speak")).map(value_to_string).unwrap_or_default().chars().take(280).collect();
    Ok(Parsed { action, annotation, annotations, thought, say })
}

pub fn human_action_label(action: &Value) -> String {
    let atype = action.get("type").and_then(|v| v.as_str()).unwrap_or("");
    match atype {
        "click" => match action.get("button").and_then(|v| v.as_str()) {
            Some("right") => "Right-click".into(),
            Some("middle") => "Middle-click".into(),
            _ => "Click".into(),
        },
        "double_click" => "Double-click".into(),
        "right_click" => "Right-click".into(),
        "click_text" => {
            let t = action.get("text").and_then(|v| v.as_str()).unwrap_or("");
            let t: String = t.chars().take(32).collect();
            format!("Click “{}”", t)
        }
        "click_mark" => {
            let c = action.get("mark").and_then(|v| v.as_i64()).unwrap_or(0);
            format!("Click mark {}", c)
        }
        "click_grid" => {
            let c = action.get("cell").and_then(|v| v.as_i64()).unwrap_or(0);
            format!("Click grid {}", c)
        }
        "click_subgrid" => {
            let c = action.get("cell").and_then(|v| v.as_i64()).unwrap_or(0);
            format!("Click sub-cell {}", c)
        }
        "cancel" => "Cancel".into(),
        "bash" => "Bash".into(),
        "duck" => "Duck".into(),
        "quit" => "Quit Kestrel".into(),
        "clear_overlay" => "Clear drawings".into(),
        "mouse_code" => "Draw with mouse code".into(),
        "load_skill" => { let n = action.get("name").and_then(|v| v.as_str()).unwrap_or("skill"); format!("Load skill {}", n) }
        "browser_navigate" => { let u = action.get("url").and_then(|v| v.as_str()).unwrap_or(""); format!("Open {}", u.chars().take(40).collect::<String>()) }
        "browser_snapshot" => "Read the page".into(),
        "browser_click" => "Click the element".into(),
        "browser_fill" => "Fill the field".into(),
        "browser_select" => "Choose an option".into(),
        "browser_press" => "Press a key".into(),
        "browser_scroll" => "Scroll the page".into(),
        "browser_back" => "Go back".into(),
        "browser_forward" => "Go forward".into(),
        "browser_reload" => "Reload the page".into(),
        "browser_tabs" => "List tabs".into(),
        "browser_new_tab" => "Open a new tab".into(),
        "browser_close_tab" => "Close a tab".into(),
        "browser_close" => "Close Kestrel browser".into(),
        "whiteboard" => "Whiteboard".into(),
        "whiteboard_close" => "Close whiteboard".into(),
        "move" => "Move".into(),
        "drag" => "Drag".into(),
        "scroll" => if action.get("dy").and_then(|v| v.as_f64()).unwrap_or(0.0) > 0.0 { "Scroll down".into() } else { "Scroll up".into() },
        "type" => "Type".into(),
        "key" => action.get("keys").and_then(|v| v.as_str()).unwrap_or("Key").to_string(),
        "open" => "Open".into(),
        "wait" => "Wait".into(),
        "ask_user" => "Ask you".into(),
        "handoff" => "Your turn".into(),
        "done" => "Done".into(),
        other => other.to_string(),
    }
}

pub fn with_tone(mut annotation: Value, tone: &str) -> Value {
    if let Some(o) = annotation.as_object_mut() {
        o.insert("tone".into(), json!(tone));
    }
    annotation
}


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn click_with_text_becomes_click_text() {
        let a = normalize_action(&json!({"type":"click","text":"Add to cart"})).unwrap();
        assert_eq!(a["type"], "click_text");
        assert_eq!(a["text"], "Add to cart");
        let b = normalize_action(&json!({"type":"click_text","text":"Place Order","occurrence":2})).unwrap();
        assert_eq!(b["type"], "click_text");
        assert_eq!(b["occurrence"], 2);
    }

    #[test]
    fn click_mark_normalizes() {
        let a = normalize_action(&json!({"type":"click_mark","mark":7})).unwrap();
        assert_eq!(a["type"], "click_mark");
        assert_eq!(a["mark"], 7);
        let b = normalize_action(&json!({"type":"click_id","id":"#12","button":"right"})).unwrap();
        assert_eq!(b["mark"], 12);
        assert_eq!(b["button"], "right");
        assert!(normalize_action(&json!({"type":"click_mark"})).is_err());
    }

    #[test]
    fn load_skill_and_browser_actions_normalize() {
        let a = normalize_action(&json!({"type":"load_skill","name":"browser"})).unwrap();
        assert_eq!(a["type"], "load_skill");
        assert_eq!(a["name"], "browser");
        let b = normalize_action(&json!({"type":"browser_navigate","url":"https://example.com"})).unwrap();
        assert_eq!(b["type"], "browser_navigate");
        let c = normalize_action(&json!({"type":"browser_click","ref":"k3"})).unwrap();
        assert_eq!(c["ref"], "k3");
    }

    #[test]
    fn mouse_code_normalizes() {
        let a = normalize_action(&json!({"type":"turtle","script":"import turtle\nt=turtle.Turtle()\n"})).unwrap();
        assert_eq!(a["type"], "mouse_code");
        assert!(a["code"].as_str().unwrap().contains("turtle"));
        assert!(normalize_action(&json!({"type":"mouse_code"})).is_err());
    }

    #[test]
    fn clear_overlay_normalizes() {
        let a = normalize_action(&json!({"type":"clear_drawings"})).unwrap();
        assert_eq!(a["type"], "clear_overlay");
        let b = normalize_action(&json!({"type":"clear_overlay"})).unwrap();
        assert_eq!(b["type"], "clear_overlay");
    }

    #[test]
    fn quit_normalizes() {
        let a = normalize_action(&json!({"type":"quit"})).unwrap();
        assert_eq!(a["type"], "quit");
        let b = normalize_action(&json!({"type":"close_app"})).unwrap();
        assert_eq!(b["type"], "quit");
    }

    #[test]
    fn bash_and_duck_normalize() {
        let a = normalize_action(&json!({"type":"bash","command":"echo hi","timeout":5})).unwrap();
        assert_eq!(a["type"], "bash");
        assert_eq!(a["command"], "echo hi");
        assert_eq!(a["timeout"], 5.0);
        assert!(normalize_action(&json!({"type":"bash"})).is_err());
        let d = normalize_action(&json!({"type":"duck"})).unwrap();
        assert_eq!(d["type"], "duck");
    }

    #[test]
    fn grid_actions_normalize() {
        let a = normalize_action(&json!({"type":"click_grid","cell":17})).unwrap();
        assert_eq!(a["type"], "click_grid");
        assert_eq!(a["cell"], 17);
        assert_eq!(a["button"], "left");
        let b = normalize_action(&json!({"type":"click_subgrid","cell":"9","button":"right"})).unwrap();
        assert_eq!(b["type"], "click_subgrid");
        assert_eq!(b["cell"], 9);
        assert_eq!(b["button"], "right");
        assert!(normalize_action(&json!({"type":"click_grid","cell":0})).is_err());
        let c = normalize_action(&json!({"type":"cancel","reason":"not here"})).unwrap();
        assert_eq!(c["type"], "cancel");
    }

    #[test]
    fn whiteboard_normalizes_elements() {
        let a = normalize_action(&json!({
            "type":"whiteboard","title":"Test","width":900,"height":640,"clear":true,
            "elements":[{"type":"latex","latex":"x^2"},{"type":"mindmap","center":"A","branches":["B"]}]
        })).unwrap();
        assert_eq!(a["type"], "whiteboard");
        assert_eq!(a["elements"].as_array().unwrap().len(), 2);
        assert_eq!(a["width"], 900.0);
        let b = normalize_action(&json!({"type":"latex","latex":"a^2+b^2=c^2","x":400,"y":300})).unwrap();
        assert_eq!(b["type"], "whiteboard");
        assert_eq!(b["elements"].as_array().unwrap().len(), 1);
    }
}
