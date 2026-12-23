use serde_json::Value;
use std::sync::OnceLock;

/// Runtime-loaded appearance + copy, read from kestrel.yaml.
/// Load order: $KESTREL_YAML → ./kestrel.yaml → next to the executable →
/// the copy embedded at build time.
const EMBEDDED: &str = include_str!("../../kestrel.yaml");

struct ThemeData {
    colors: Value,
    text: Value,
}

static THEME: OnceLock<ThemeData> = OnceLock::new();

fn parse_yaml(raw: &str) -> Option<ThemeData> {
    let yaml: serde_yaml::Value = serde_yaml::from_str(raw).ok()?;
    let json: Value = serde_json::to_value(yaml).ok()?;
    let colors = json.get("colors").cloned().unwrap_or(Value::Null);
    let text = json.get("text").cloned().unwrap_or(Value::Null);
    Some(ThemeData { colors, text })
}

fn candidate_files() -> Vec<std::path::PathBuf> {
    let mut out = Vec::new();
    if let Ok(p) = std::env::var("KESTREL_YAML") {
        if !p.trim().is_empty() { out.push(std::path::PathBuf::from(p)); }
    }
    out.push(std::path::PathBuf::from("kestrel.yaml"));
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            out.push(dir.join("kestrel.yaml"));
            if let Some(parent) = dir.parent() {
                out.push(parent.join("kestrel.yaml"));
            }
        }
    }
    out
}

pub fn load() {
    THEME.get_or_init(|| {
        for file in candidate_files() {
            if let Ok(raw) = std::fs::read_to_string(&file) {
                if let Some(data) = parse_yaml(&raw) {
                    return data;
                }
            }
        }
        parse_yaml(EMBEDDED).unwrap_or(ThemeData { colors: Value::Null, text: Value::Null })
    });
}

fn data() -> &'static ThemeData {
    THEME.get_or_init(|| parse_yaml(EMBEDDED).unwrap_or(ThemeData { colors: Value::Null, text: Value::Null }))
}

fn lookup<'a>(root: &'a Value, path: &str) -> Option<&'a Value> {
    let mut cur = root;
    for part in path.split('.') {
        cur = cur.get(part)?;
    }
    Some(cur)
}

pub fn colors() -> Value {
    data().colors.clone()
}

pub fn text_all() -> Value {
    data().text.clone()
}

/// Look up a copy string by dot path, returning `fallback` when absent.
pub fn t(key: &str, fallback: &str) -> String {
    lookup(&data().text, key).and_then(|v| v.as_str()).map(|s| s.to_string()).unwrap_or_else(|| fallback.to_string())
}

/// Look up a raw value (arrays, objects) from the text tree.
pub fn tv(key: &str) -> Option<Value> {
    lookup(&data().text, key).cloned()
}

/// Fill `{name}` placeholders in a template string.
pub fn fill(template: &str, vars: &[(&str, String)]) -> String {
    let mut out = template.to_string();
    for (k, v) in vars {
        out = out.replace(&format!("{{{}}}", k), v);
    }
    out
}

/// Convenience: look up and fill in one call.
pub fn tf(key: &str, fallback: &str, vars: &[(&str, String)]) -> String {
    fill(&t(key, fallback), vars)
}

pub fn color(key: &str, fallback: &str) -> String {
    lookup(&data().colors, key).and_then(|v| v.as_str()).map(|s| s.to_string()).unwrap_or_else(|| fallback.to_string())
}
