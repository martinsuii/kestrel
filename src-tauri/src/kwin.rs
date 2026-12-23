//! KWin integration: ask the compositor to hide Kestrel's overlay/dock from
//! screenshots and screen recordings, while leaving them visible on screen.
//!
//! Plasma 6.6+ (KWin 6.6+) supports the `excludefromcapture` window-rule
//! property. Kestrel installs two dedicated rules in `kwinrulesrc` (matching
//! the exact window titles) and reloads KWin. The screenshot path then uses
//! KWin's ScreenShot2 API (via spectacle), which omits excluded windows.

use std::process::{Command, Stdio};

const OVERLAY_RULE_ID: &str = "6d3c2b8e-5f4a-4c91-9d7e-0a1b2c3d4e5f";
const DOCK_RULE_ID: &str = "7e4d3c9f-6a5b-4d02-8e8f-1b2c3d4e5f60";

const OVERLAY_DESC: &str = "Kestrel overlay (hidden from screenshots and screen recordings)";
const DOCK_DESC: &str = "Kestrel dock (hidden from screenshots and screen recordings)";

struct Section {
    name: String,
    lines: Vec<String>,
}

fn parse_sections(content: &str) -> Vec<Section> {
    let mut sections: Vec<Section> = Vec::new();
    for raw in content.lines() {
        let line = raw.trim_end_matches('\r');
        if line.trim_start().starts_with('[') && line.trim_end().ends_with(']') {
            let name = line.trim().trim_start_matches('[').trim_end_matches(']').trim().to_string();
            sections.push(Section { name, lines: Vec::new() });
        } else if line.trim().is_empty() {
            // Drop blank separator lines; we re-add canonical spacing when writing.
        } else if let Some(last) = sections.last_mut() {
            last.lines.push(line.to_string());
        } else {
            // Stray content before the first section: keep it under a harmless bucket.
            sections.push(Section { name: String::new(), lines: vec![line.to_string()] });
        }
    }
    sections
}

fn rule_section(id: &str, title: &str, desc: &str) -> Section {
    Section {
        name: id.to_string(),
        lines: vec![
            format!("Description={}", desc),
            "excludefromcapture=true".into(),
            "excludefromcapturerule=2".into(),
            format!("title={}", title),
            "titlematch=1".into(),
        ],
    }
}

fn get_key<'a>(sec: &'a Section, key: &str) -> Option<&'a str> {
    sec.lines.iter().find_map(|l| {
        let (k, v) = l.split_once('=')?;
        if k.trim() == key { Some(v) } else { None }
    })
}

fn set_key(lines: &mut Vec<String>, key: &str, value: &str) {
    if let Some(line) = lines.iter_mut().find(|l| l.split_once('=').map(|(k, _)| k.trim() == key).unwrap_or(false)) {
        *line = format!("{}={}", key, value);
    } else {
        lines.push(format!("{}={}", key, value));
    }
}

/// Merge Kestrel's two capture-exclusion rules into existing kwinrulesrc text,
/// preserving all other user rules untouched.
pub fn merge_rules_content(existing: &str) -> String {
    let mut sections = parse_sections(existing);
    sections.retain(|s| s.name != OVERLAY_RULE_ID && s.name != DOCK_RULE_ID);

    // Read existing rules list before mutating sections.
    let mut rules: Vec<String> = sections.iter()
        .find(|s| s.name == "General")
        .and_then(|g| get_key(g, "rules"))
        .map(|v| v.split(',').map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect())
        .unwrap_or_default();
    if rules.is_empty() {
        for s in sections.iter() {
            if s.name.is_empty() || s.name == "General" || s.name == OVERLAY_RULE_ID || s.name == DOCK_RULE_ID { continue; }
            if s.name.chars().all(|c| c.is_ascii_digit()) || get_key(s, "title").is_some() || get_key(s, "wmclass").is_some() {
                rules.push(s.name.clone());
            }
        }
    }
    rules.retain(|r| r != OVERLAY_RULE_ID && r != DOCK_RULE_ID);
    rules.push(OVERLAY_RULE_ID.to_string());
    rules.push(DOCK_RULE_ID.to_string());

    // Find or create [General].
    let gi = match sections.iter().position(|s| s.name == "General") {
        Some(i) => i,
        None => { sections.insert(0, Section { name: "General".into(), lines: Vec::new() }); 0 }
    };
    let general = &mut sections[gi];
    set_key(&mut general.lines, "count", &rules.len().to_string());
    set_key(&mut general.lines, "rules", &rules.join(","));

    sections.push(rule_section(OVERLAY_RULE_ID, "Kestrel Overlay", OVERLAY_DESC));
    sections.push(rule_section(DOCK_RULE_ID, "Kestrel", DOCK_DESC));

    let mut out = String::new();
    for s in sections {
        if !s.name.is_empty() {
            out.push('[');
            out.push_str(&s.name);
            out.push_str("]\n");
        }
        for l in s.lines {
            out.push_str(&l);
            out.push('\n');
        }
        out.push('\n');
    }
    out.trim_end().to_string() + "\n"
}

fn parse_version(text: &str) -> Option<(u32, u32, u32)> {
    for line in text.lines() {
        let l = line.trim();
        if let Some(rest) = l.strip_prefix("KWin version:") {
            let nums: Vec<u32> = rest.trim().split(|c: char| !c.is_ascii_digit()).filter_map(|p| p.parse().ok()).collect();
            if nums.len() >= 2 {
                return Some((nums[0], nums[1], *nums.get(2).unwrap_or(&0)));
            }
        }
    }
    for line in text.lines() {
        let l = line.trim().to_lowercase();
        if let Some(rest) = l.strip_prefix("kwin") {
            let rest = rest.trim();
            let nums: Vec<u32> = rest.split(|c: char| !c.is_ascii_digit()).filter_map(|p| p.parse().ok()).collect();
            if nums.len() >= 2 { return Some((nums[0], nums[1], *nums.get(2).unwrap_or(&0))); }
        }
    }
    None
}

fn kwin_version(qdbus: &str) -> Option<(u32, u32, u32)> {
    if let Ok(out) = Command::new(qdbus)
        .args(["org.kde.KWin", "/KWin", "org.kde.KWin.supportInformation"])
        .output()
    {
        if out.status.success() {
            if let Some(v) = parse_version(&String::from_utf8_lossy(&out.stdout)) { return Some(v); }
        }
    }
    if let Ok(out) = Command::new("kwin_wayland").arg("--version").output() {
        if let Some(v) = parse_version(&String::from_utf8_lossy(&out.stdout)) { return Some(v); }
    }
    None
}

fn reconfigure(qdbus: &str) {
    let _ = Command::new(qdbus)
        .args(["org.kde.KWin", "/KWin", "org.kde.KWin.reconfigure"])
        .stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null())
        .status();
}

/// Install/refresh the exclusion rules if the current session is KWin 6.6+ on
/// Wayland. Returns true when the overlay can stay visible during screenshots.
pub fn init_capture_exclusion() -> bool {
    if std::env::var("KESTREL_DISABLE_KWIN_EXCLUSION").is_ok() { return false; }
    if std::env::var("WAYLAND_DISPLAY").map(|v| v.is_empty()).unwrap_or(true) { return false; }
    let Some(qdbus) = crate::util::which("qdbus6").or_else(|| crate::util::which("qdbus")) else { return false; };
    let Some(ver) = kwin_version(&qdbus) else { return false; };
    if ver < (6, 6, 0) { return false; }

    let Some(config_dir) = dirs::config_dir() else { return false; };
    let path = config_dir.join("kwinrulesrc");
    let existing = std::fs::read_to_string(&path).unwrap_or_default();
    let wanted = merge_rules_content(&existing);
    if wanted != existing {
        if let Some(parent) = path.parent() { let _ = std::fs::create_dir_all(parent); }
        let tmp = path.with_extension("kwinrulesrc.tmp");
        if std::fs::write(&tmp, &wanted).is_err() { return false; }
        if std::fs::rename(&tmp, &path).is_err() {
            let _ = std::fs::remove_file(&tmp);
            if std::fs::write(&path, &wanted).is_err() { return false; }
        }
    }
    reconfigure(&qdbus);
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn merges_rules_without_clobbering_existing() {
        let existing = "[General]\ncount=1\nrules=11111111-2222-3333-4444-555555555555\n\n[11111111-2222-3333-4444-555555555555]\nDescription=My rule\ntitle=Foo\ntitlematch=1\nskiptaskbar=true\nskiptaskbarrule=2\n";
        let merged = merge_rules_content(existing);
        assert!(merged.contains("Description=My rule"));
        assert!(merged.contains("title=Foo"));
        assert!(merged.contains(OVERLAY_RULE_ID));
        assert!(merged.contains(DOCK_RULE_ID));
        assert!(merged.contains("title=Kestrel Overlay"));
        assert!(merged.contains("excludefromcapture=true"));
        assert!(merged.contains("excludefromcapturerule=2"));
        assert!(merged.contains("count=3"));
        assert!(merged.contains("rules=11111111-2222-3333-4444-555555555555,"));
        // Idempotent: merging again doesn't duplicate rules or bump count.
        let merged2 = merge_rules_content(&merged);
        assert_eq!(merged, merged2);
    }

    #[test]
    fn parses_kwin_versions() {
        assert_eq!(parse_version("KWin version: 6.8.4\n"), Some((6, 8, 4)));
        assert_eq!(parse_version("kwin 6.6.0\n"), Some((6, 6, 0)));
        assert_eq!(parse_version("nothing"), None);
    }
}
