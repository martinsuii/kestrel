use crate::util::which;
use serde::Serialize;
use std::io::Cursor;
use std::process::Stdio;
use std::sync::OnceLock;
use tokio::io::AsyncWriteExt;
use tokio::process::Command;

#[derive(Clone, Debug, Serialize)]
pub struct OcrWord {
    pub text: String,
    pub conf: f64,
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
    pub cx: f64,
    pub cy: f64,
}

#[derive(Clone, Debug, Serialize, Default)]
pub struct OcrResult {
    pub available: bool,
    pub text: String,
    pub words: Vec<OcrWord>,
}

pub fn tesseract_available() -> bool {
    which("tesseract").is_some()
}

fn parse_tsv(tsv: &str, width: u32, height: u32) -> OcrResult {
    let mut words: Vec<OcrWord> = Vec::new();
    let sx = 1000.0 / width.max(1) as f64;
    let sy = 1000.0 / height.max(1) as f64;
    for line in tsv.lines() {
        let cols: Vec<&str> = line.split('\t').collect();
        if cols.len() < 12 { continue; }
        if cols[0] != "5" { continue; }
        let left: f64 = cols[6].parse().unwrap_or(0.0);
        let top: f64 = cols[7].parse().unwrap_or(0.0);
        let w: f64 = cols[8].parse().unwrap_or(0.0);
        let h: f64 = cols[9].parse().unwrap_or(0.0);
        let conf: f64 = cols[10].parse().unwrap_or(0.0);
        let text = cols[11..].join("\t").trim().to_string();
        if text.is_empty() || conf < 20.0 { continue; }
        if !text.chars().any(|c| c.is_alphanumeric()) { continue; }
        let x = left * sx;
        let y = top * sy;
        let nw = w * sx;
        let nh = h * sy;
        words.push(OcrWord {
            text, conf,
            x, y, w: nw, h: nh,
            cx: x + nw / 2.0, cy: y + nh / 2.0,
        });
    }
    words.sort_by(|a, b| {
        let ra = (a.cy / 12.0).round() as i64;
        let rb = (b.cy / 12.0).round() as i64;
        ra.cmp(&rb).then(a.x.partial_cmp(&b.x).unwrap_or(std::cmp::Ordering::Equal))
    });
    let text = words.iter().map(|w| w.text.as_str()).collect::<Vec<_>>().join(" ");
    OcrResult { available: true, text, words }
}

/// Installed Tesseract language packs (cached).
pub fn available_languages() -> Vec<String> {
    static LANGS: OnceLock<Vec<String>> = OnceLock::new();
    LANGS.get_or_init(|| {
        let Some(bin) = which("tesseract") else { return Vec::new(); };
        let Ok(out) = std::process::Command::new(bin).arg("--list-langs").output() else { return Vec::new(); };
        let text = String::from_utf8_lossy(&out.stdout);
        let mut langs: Vec<String> = text.lines()
            .map(|l| l.trim().to_string())
            .filter(|l| !l.is_empty() && !l.contains(':') && !l.contains(' ') && l != "osd")
            .collect();
        langs.sort();
        langs.dedup();
        langs
    }).clone()
}

fn locale_lang_code() -> String {
    for key in ["LC_ALL", "LC_MESSAGES", "LANG"] {
        if let Ok(v) = std::env::var(key) {
            if !v.is_empty() {
                let prefix = v.split(&['_', '.', '@'][..]).next().unwrap_or("").to_lowercase();
                if !prefix.is_empty() && prefix != "c" && prefix != "posix" { return prefix; }
            }
        }
    }
    String::new()
}

fn tesseract_codes_for_locale(prefix: &str) -> &'static [&'static str] {
    match prefix {
        "en" => &["eng"], "de" => &["deu", "ger"], "fr" => &["fra", "fre"],
        "es" => &["spa"], "it" => &["ita"], "pt" => &["por"], "nl" => &["nld", "dut"],
        "pl" => &["pol"], "ru" => &["rus"], "uk" => &["ukr"], "tr" => &["tur"],
        "ar" => &["ara"], "hi" => &["hin"], "ja" => &["jpn"], "ko" => &["kor"],
        "zh" => &["chi_sim", "chi_tra"], "sv" => &["swe"], "no" => &["nor"],
        "da" => &["dan"], "fi" => &["fin"], "cs" => &["ces", "cze"], "el" => &["ell"],
        "he" => &["heb"], "th" => &["tha"], "vi" => &["vie"], "id" => &["ind"],
        "ro" => &["ron", "rum"], "hu" => &["hun"], "bg" => &["bul"], "hr" => &["hrv"],
        "sk" => &["slk", "slo"], "sl" => &["slv"], "sr" => &["srp"], "ca" => &["cat"],
        _ => &[],
    }
}

/// Resolve the user's language preference ("auto" or e.g. "eng+deu") against
/// installed Tesseract language packs.
pub fn resolve_languages(pref: &str, available: &[String]) -> String {
    let avail: Vec<String> = available.iter().map(|l| l.to_lowercase()).collect();
    if avail.is_empty() { return "eng".into(); }
    let pref = pref.trim().to_lowercase();
    if !pref.is_empty() && pref != "auto" {
        let mut out: Vec<String> = Vec::new();
        for tok in pref.split(|c: char| c == '+' || c == ',' || c == ';' || c.is_whitespace()) {
            let t = tok.trim();
            if t.is_empty() { continue; }
            if let Some(i) = avail.iter().position(|a| a == t) {
                let orig = available[i].clone();
                if !out.contains(&orig) { out.push(orig); }
            }
        }
        if !out.is_empty() { return out.join("+"); }
    }
    // Auto: system locale language first, then English (if installed).
    let mut out: Vec<String> = Vec::new();
    let loc = locale_lang_code();
    for code in tesseract_codes_for_locale(&loc) {
        if let Some(i) = avail.iter().position(|a| a == code) {
            let orig = available[i].clone();
            if !out.contains(&orig) { out.push(orig); }
        }
    }
    if let Some(i) = avail.iter().position(|a| a == "eng") {
        let orig = available[i].clone();
        if !out.contains(&orig) { out.push(orig); }
    }
    if out.is_empty() {
        out.push(available[0].clone());
    }
    out.join("+")
}

/// Upscale the screenshot before OCR (Tesseract reads small UI text much more
/// reliably around 1920px). Returns (bytes, width, height).
fn prepare_ocr_image(jpeg: Vec<u8>, width: u32, height: u32) -> (Vec<u8>, u32, u32) {
    let Ok(img) = image::load_from_memory(&jpeg) else { return (jpeg, width, height); };
    let (w, h) = (img.width(), img.height());
    if w == 0 || h == 0 || w >= 1600 { return (jpeg, width, height); }
    let scale = (1920.0 / w as f32).clamp(1.2, 2.0);
    let nw = (w as f32 * scale).round() as u32;
    let nh = (h as f32 * scale).round() as u32;
    let rgb = image::imageops::resize(&img.to_rgb8(), nw.max(1), nh.max(1), image::imageops::FilterType::CatmullRom);
    let mut out = Vec::new();
    if image::DynamicImage::ImageRgb8(rgb).write_to(&mut Cursor::new(&mut out), image::ImageFormat::Png).is_ok() && !out.is_empty() {
        (out, nw.max(1), nh.max(1))
    } else {
        (jpeg, width, height)
    }
}

async fn tesseract_pass(data: &[u8], width: u32, height: u32, lang: &str, psm: &str) -> Option<OcrResult> {
    let child = Command::new("tesseract")
        .args(["stdin", "stdout", "--psm", psm, "-l", lang, "tsv"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .kill_on_drop(true)
        .spawn()
        .ok()?;
    let mut child = child;
    if let Some(mut stdin) = child.stdin.take() {
        let _ = stdin.write_all(data).await;
        drop(stdin);
    }
    match tokio::time::timeout(std::time::Duration::from_secs(12), child.wait_with_output()).await {
        Ok(Ok(out)) => {
            let tsv = String::from_utf8_lossy(&out.stdout);
            Some(parse_tsv(&tsv, width, height))
        }
        _ => None,
    }
}

fn ocr_score(r: &OcrResult) -> usize {
    r.words.len() * 4 + r.text.chars().filter(|c| !c.is_whitespace()).count()
}

/// OCR the frame entirely in memory with an explicit language preference.
pub async fn run_ocr_lang(jpeg: Vec<u8>, width: u32, height: u32, lang_pref: &str) -> OcrResult {
    if !tesseract_available() {
        return OcrResult { available: false, text: String::new(), words: vec![] };
    }
    let available = available_languages();
    let lang = resolve_languages(lang_pref, &available);
    let (data, pw, ph) = prepare_ocr_image(jpeg, width, height);
    // Sparse-text pass first; fall back to automatic page segmentation when
    // the first pass finds little (dense dialogs, documents, non-Latin text).
    let mut best = tesseract_pass(&data, pw, ph, &lang, "11").await;
    let weak = best.as_ref().map(|r| r.words.len() < 6 || r.text.chars().count() < 20).unwrap_or(true);
    if weak {
        if let Some(alt) = tesseract_pass(&data, pw, ph, &lang, "3").await {
            let take_alt = match &best {
                Some(b) => ocr_score(&alt) > ocr_score(b),
                None => true,
            };
            if take_alt { best = Some(alt); }
        }
    }
    best.unwrap_or(OcrResult { available: true, text: String::new(), words: vec![] })
}

/// OCR with automatic language selection.
pub async fn run_ocr(jpeg: Vec<u8>, width: u32, height: u32) -> OcrResult {
    run_ocr_lang(jpeg, width, height, "auto").await
}

#[derive(Clone, Debug)]
pub struct TextMatch {
    pub text: String,
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
    pub cx: f64,
    pub cy: f64,
    pub score: f64,
}

fn norm_tokens(s: &str) -> Vec<String> {
    s.to_lowercase()
        .chars()
        .map(|c| if c.is_alphanumeric() { c } else { ' ' })
        .collect::<String>()
        .split_whitespace()
        .map(|x| x.to_string())
        .collect()
}

fn compact(tokens: &[String]) -> String { tokens.concat() }

fn levenshtein(a: &str, b: &str) -> usize {
    let a: Vec<char> = a.chars().collect();
    let b: Vec<char> = b.chars().collect();
    if a.is_empty() { return b.len(); }
    if b.is_empty() { return a.len(); }
    let mut prev: Vec<usize> = (0..=b.len()).collect();
    let mut cur = vec![0usize; b.len() + 1];
    for i in 1..=a.len() {
        cur[0] = i;
        for j in 1..=b.len() {
            let cost = if a[i - 1] == b[j - 1] { 0 } else { 1 };
            cur[j] = (prev[j] + 1).min(cur[j - 1] + 1).min(prev[j - 1] + cost);
        }
        std::mem::swap(&mut prev, &mut cur);
    }
    prev[b.len()]
}

fn similarity(a: &str, b: &str) -> f64 {
    let max = a.chars().count().max(b.chars().count()) as f64;
    if max <= 0.0 { return 1.0; }
    1.0 - (levenshtein(a, b) as f64 / max)
}

fn score_candidate(query_tokens: &[String], cand_tokens: &[String], conf: f64) -> f64 {
    if query_tokens.is_empty() || cand_tokens.is_empty() { return 0.0; }
    let qc = compact(query_tokens);
    let cc = compact(cand_tokens);
    let mut score = 0.0;
    if qc == cc {
        score = 1000.0;
    } else if cc.contains(&qc) || qc.contains(&cc) {
        let shorter = qc.chars().count().min(cc.chars().count()) as f64;
        let longer = qc.chars().count().max(cc.chars().count()) as f64;
        score = 880.0 - (longer - shorter) * 18.0;
    } else {
        let mut matched_q = 0usize;
        for qt in query_tokens {
            if cand_tokens.iter().any(|ct| ct == qt) { matched_q += 1; }
        }
        if matched_q == query_tokens.len() {
            score = 800.0 - (cand_tokens.len().abs_diff(query_tokens.len()) as f64) * 28.0;
        }
        let mut fuzzy_sum = 0.0f64;
        for qt in query_tokens {
            let best = cand_tokens.iter().map(|ct| similarity(qt, ct)).fold(0.0f64, f64::max);
            fuzzy_sum += best;
        }
        let fuzzy = (fuzzy_sum / query_tokens.len() as f64) * 760.0;
        let len_pen = (cand_tokens.len().abs_diff(query_tokens.len()) as f64) * 12.0;
        let fuzzy_score = fuzzy - len_pen;
        if fuzzy_score > score { score = fuzzy_score; }
        let sim = similarity(&qc, &cc);
        let whole = sim * 900.0 - (cc.chars().count().abs_diff(qc.chars().count()) as f64) * 14.0;
        if sim >= 0.72 && whole > score { score = whole; }
    }
    score + (conf - 70.0).clamp(0.0, 25.0) * 0.4
}


/// Snap a guessed coordinate click to the nearest OCR word box center.
/// Returns None when there is no text close enough to the click.
pub fn snap_click(words: &[OcrWord], x: f64, y: f64) -> Option<TextMatch> {
    if words.is_empty() { return None; }
    let mut best: Option<(&OcrWord, f64)> = None;
    for w in words {
        if w.conf < 25.0 { continue; }
        let dx = if x < w.x { w.x - x } else if x > w.x + w.w { x - (w.x + w.w) } else { 0.0 };
        let dy = if y < w.y { w.y - y } else if y > w.y + w.h { y - (w.y + w.h) } else { 0.0 };
        let dist = (dx * dx + dy * dy).sqrt();
        if dist <= 26.0 {
            let score = dist - (w.conf - 70.0).clamp(0.0, 25.0) * 0.08;
            if best.map(|(_, b)| score < b).unwrap_or(true) { best = Some((w, score)); }
        }
    }
    let (w, _) = best?;
    Some(TextMatch {
        text: w.text.clone(),
        x: w.x, y: w.y, w: w.w, h: w.h,
        cx: w.cx, cy: w.cy,
        score: 700.0,
    })
}

/// Find the on-screen text best matching `query` using OCR word boxes.
/// Coordinates are in Kestrel's normalized 0-1000 space.
pub fn find_text(words: &[OcrWord], query: &str, occurrence: Option<usize>) -> Option<TextMatch> {
    let qt = norm_tokens(query);
    if qt.is_empty() || words.is_empty() { return None; }

    let mut sorted: Vec<&OcrWord> = words.iter().filter(|w| w.conf >= 25.0).collect();
    sorted.sort_by(|a, b| a.cy.partial_cmp(&b.cy).unwrap_or(std::cmp::Ordering::Equal).then(a.x.partial_cmp(&b.x).unwrap_or(std::cmp::Ordering::Equal)));
    let mut lines: Vec<Vec<&OcrWord>> = Vec::new();
    for w in sorted {
        let placed = if let Some(last) = lines.last_mut() {
            let lcy = last.iter().map(|x| x.cy).sum::<f64>() / last.len() as f64;
            let lh = last.iter().map(|x| x.h).sum::<f64>() / last.len() as f64;
            let tol = (lh.max(w.h) * 0.62).max(9.0);
            if (w.cy - lcy).abs() <= tol {
                last.push(w);
                true
            } else { false }
        } else { false };
        if !placed { lines.push(vec![w]); }
    }

    let mut cands: Vec<TextMatch> = Vec::new();
    for line in lines {
        let mut lw = line;
        lw.sort_by(|a, b| a.x.partial_cmp(&b.x).unwrap_or(std::cmp::Ordering::Equal));
        let n = lw.len();
        for start in 0..n {
            for end in (start + 1)..=n.min(start + 10) {
                let seg = &lw[start..end];
                if end > start + 1 {
                    let prev = &lw[end - 2];
                    let cur = &lw[end - 1];
                    if cur.x - (prev.x + prev.w) > 55.0 { break; }
                }
                let cand_tokens: Vec<String> = seg.iter().flat_map(|w| norm_tokens(&w.text)).collect();
                if cand_tokens.is_empty() { continue; }
                let conf = seg.iter().map(|w| w.conf).sum::<f64>() / seg.len() as f64;
                let score = score_candidate(&qt, &cand_tokens, conf);
                if score < 480.0 { continue; }
                let x1 = seg.iter().map(|w| w.x).fold(f64::INFINITY, f64::min);
                let y1 = seg.iter().map(|w| w.y).fold(f64::INFINITY, f64::min);
                let x2 = seg.iter().map(|w| w.x + w.w).fold(f64::NEG_INFINITY, f64::max);
                let y2 = seg.iter().map(|w| w.y + w.h).fold(f64::NEG_INFINITY, f64::max);
                let text = seg.iter().map(|w| w.text.as_str()).collect::<Vec<_>>().join(" ");
                let w = (x2 - x1).max(1.0);
                let h = (y2 - y1).max(1.0);
                cands.push(TextMatch {
                    text,
                    x: x1, y: y1, w, h,
                    cx: x1 + w / 2.0, cy: y1 + h / 2.0,
                    score,
                });
            }
        }
    }
    if cands.is_empty() { return None; }
    cands.sort_by(|a, b| b.score.partial_cmp(&a.score).unwrap_or(std::cmp::Ordering::Equal));

    let mut distinct: Vec<TextMatch> = Vec::new();
    for c in cands {
        let overlaps = distinct.iter().any(|d| {
            let ix1 = d.x.max(c.x); let iy1 = d.y.max(c.y);
            let ix2 = (d.x + d.w).min(c.x + c.w); let iy2 = (d.y + d.h).min(c.y + c.h);
            if ix2 <= ix1 || iy2 <= iy1 { return false; }
            let inter = (ix2 - ix1) * (iy2 - iy1);
            let area = (d.w * d.h).min(c.w * c.h).max(1.0);
            inter / area > 0.45
        });
        if !overlaps { distinct.push(c); }
    }
    if let Some(idx) = occurrence {
        // Occurrence order follows reading order (top to bottom, left to right).
        distinct.sort_by(|a, b| a.cy.partial_cmp(&b.cy).unwrap_or(std::cmp::Ordering::Equal).then(a.cx.partial_cmp(&b.cx).unwrap_or(std::cmp::Ordering::Equal)));
        if idx >= 1 && idx <= distinct.len() { return Some(distinct[idx - 1].clone()); }
    }
    distinct.sort_by(|a, b| {
        let sa = (a.score - a.text.chars().count() as f64 * 0.8).max(0.0);
        let sb = (b.score - b.text.chars().count() as f64 * 0.8).max(0.0);
        sb.partial_cmp(&sa).unwrap_or(std::cmp::Ordering::Equal)
    });
    distinct.into_iter().next()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn w(text: &str, x: f64, y: f64) -> OcrWord {
        OcrWord { text: text.into(), conf: 92.0, x, y, w: 40.0, h: 16.0, cx: x + 20.0, cy: y + 8.0 }
    }

    #[test]
    fn finds_button_text() {
        let words = vec![w("Place", 700.0, 500.0), w("Order", 744.0, 500.0), w("$9.24", 820.0, 500.0), w("Add", 100.0, 200.0), w("to", 144.0, 200.0), w("cart", 172.0, 200.0)];
        let m = find_text(&words, "Add to cart", None).expect("match");
        assert!(m.x >= 95.0 && m.x <= 105.0, "x {}", m.x);
        let m2 = find_text(&words, "place order", None).expect("match2");
        assert!(m2.cx > 700.0 && m2.cy > 480.0);
    }

    #[test]
    fn snaps_guess_to_nearby_word() {
        let words = vec![w("Add", 100.0, 200.0), w("to", 144.0, 200.0), w("cart", 172.0, 200.0)];
        let m = snap_click(&words, 115.0, 205.0).expect("snap");
        assert_eq!(m.text, "Add");
        assert!((m.cx - 120.0).abs() < 1.0);
        assert!(snap_click(&words, 800.0, 800.0).is_none());
    }

    #[test]
    fn supports_unicode_words_and_language_resolution() {
        let tsv = "level\tpage_num\tblock_num\tpar_num\tline_num\tword_num\tleft\ttop\twidth\theight\tconf\ttext\n5\t1\t1\t1\t1\t1\t100\t200\t80\t20\t90\tGrüße\n5\t1\t1\t1\t1\t2\t200\t200\t80\t20\t90\t日本語\n";
        let r = parse_tsv(tsv, 1000, 1000);
        assert_eq!(r.words.len(), 2);
        assert!(r.words.iter().any(|w| w.text == "Grüße"));
        assert!(r.words.iter().any(|w| w.text == "日本語"));
        let avail = vec!["eng".to_string(), "deu".to_string(), "jpn".to_string()];
        assert_eq!(resolve_languages("eng+deu", &avail), "eng+deu");
        assert_eq!(resolve_languages("fra", &avail), resolve_languages("auto", &avail));
        assert!(!resolve_languages("auto", &avail).is_empty());
    }

    #[test]
    fn tolerates_typos_and_occurrence() {
        let words = vec![w("Checkout", 100.0, 120.0), w("Checkout", 800.0, 900.0)];
        let a = find_text(&words, "checkout", None).unwrap();
        assert!(a.y < 500.0);
        let b = find_text(&words, "checkout", Some(2)).unwrap();
        assert!(b.y > 800.0);
        let c = find_text(&words, "chekout", None);
        assert!(c.is_some());
    }
}
