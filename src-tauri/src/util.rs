use std::process::Command;

/// Resolve an executable on PATH (or via `where` on Windows).
pub fn which(bin: &str) -> Option<String> {
    let checker = if cfg!(target_os = "windows") { "where" } else { "which" };
    let out = Command::new(checker).arg(bin).output().ok()?;
    if !out.status.success() { return None; }
    let s = String::from_utf8_lossy(&out.stdout);
    s.lines().next().map(|l| l.trim().to_string()).filter(|l| !l.is_empty())
}

pub fn uri_encode(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{:02X}", b));
        }
    }
    out
}
