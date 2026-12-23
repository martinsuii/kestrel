use regex::Regex;
use serde::Serialize;
use serde_json::Value;

use crate::ocr::{OcrResult, OcrWord};

#[derive(Clone, Debug, Serialize)]
pub struct Region {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

#[derive(Clone, Debug, Serialize)]
pub struct Verdict {
    pub verdict: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub category: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub evidence: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub region: Option<Region>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub phrase: Option<String>,
}

impl Verdict {
    pub fn ok() -> Self {
        Self { verdict: "ok".into(), category: None, label: None, reason: None, evidence: None, region: None, phrase: None }
    }
}

pub fn label_for_category(cat: &str) -> String {
    let fallback = match cat {
        "payment" => "Checkout & payment",
        "secrets" => "Passwords & secrets",
        "banking" => "Banking",
        "identity" => "Identity documents",
        "destructive" => "Destructive action",
        "message" => "Sending a message",
        _ => "Needs your review",
    };
    crate::theme::t(&format!("safety.labels.{}", cat), fallback)
}

fn luhn_valid(digits: &str) -> bool {
    let mut sum = 0u32;
    let mut alt = false;
    for b in digits.bytes().rev() {
        if !b.is_ascii_digit() { continue; }
        let mut n = (b - b'0') as u32;
        if alt {
            n *= 2;
            if n > 9 { n -= 9; }
        }
        sum += n;
        alt = !alt;
    }
    sum % 10 == 0
}

fn redact_evidence(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    if chars.len() <= 8 { return "••••".to_string(); }
    format!("{}••••{}", chars[0], chars[chars.len() - 1])
}

fn secret_verdict(kind_key: &str, kind_fallback: &str, category: &str, raw: &str) -> Verdict {
    let kind = crate::theme::t(&format!("safety.{}", kind_key), kind_fallback);
    Verdict {
        verdict: "handoff".into(),
        category: Some(category.to_string()),
        label: Some(label_for_category(category)),
        reason: Some(crate::theme::tf("safety.card_typed", "I won't type what looks like a {kind}. That belongs to you.", &[("kind", kind)])),
        evidence: Some(redact_evidence(raw)),
        region: None,
        phrase: None,
    }
}

/// Would typing this text enter something private?
pub fn scan_typed_text(text: &str) -> Option<Verdict> {
    if text.trim().is_empty() { return None; }

    // Payment card numbers (Luhn checked so ordinary long numbers aren't blocked).
    if let Ok(card_re) = Regex::new(r"\b(?:\d[ -]*?){13,19}\b") {
        for m in card_re.find_iter(text) {
            let digits: String = m.as_str().chars().filter(|c| c.is_ascii_digit()).collect();
            if (13..=19).contains(&digits.len()) && luhn_valid(&digits) {
                return Some(secret_verdict("card_kind", "card number", "payment", m.as_str()));
            }
        }
    }
    if let Ok(re) = Regex::new(r"(?i)\b[A-Z]{2}\d{2}[A-Z0-9]{11,30}\b") {
        if let Some(m) = re.find(text) { return Some(secret_verdict("iban_kind", "bank account / IBAN", "banking", m.as_str())); }
    }
    if let Ok(re) = Regex::new(r"\b\d{3}-\d{2}-\d{4}\b") {
        if let Some(m) = re.find(text) { return Some(secret_verdict("ssn_kind", "SSN", "identity", m.as_str())); }
    }
    if let Ok(re) = Regex::new(r"\b(?:sk-(?:ant-|proj-)?[A-Za-z0-9_-]{16,}|ghp_[A-Za-z0-9]{20,}|github_pat_[A-Za-z0-9_]{20,}|AKIA[0-9A-Z]{16}|AIza[0-9A-Za-z_-]{30,}|xox[baprs]-[A-Za-z0-9-]{10,})\b") {
        if let Some(m) = re.find(text) { return Some(secret_verdict("api_key_kind", "API key", "secrets", m.as_str())); }
    }
    if text.contains("-----BEGIN") && text.contains("PRIVATE KEY-----") {
        return Some(secret_verdict("private_key_kind", "private key", "secrets", "-----BEGIN PRIVATE KEY-----"));
    }
    if let Ok(re) = Regex::new(r"(?i)\b(?:seed phrase|recovery phrase|secret recovery phrase)\s*[:\-]?\s*(?:[a-z]+\s+){11,23}[a-z]+\b") {
        if let Some(m) = re.find(text) { return Some(secret_verdict("seed_kind", "seed / recovery phrase", "secrets", m.as_str())); }
    }
    None
}

const SENSITIVE_FIELD_PATTERN: &str = r"(?i)\b(password|passcode|pass word|pin|one[- ]time code|verification code|2fa code|two[- ]factor|authenticator code|cvv|cvc|security code|card number|credit card number|debit card number|name on card|expiration date|expiry date|exp\.? date|routing number|account number|iban|sort code|swift code|social security|ssn|seed phrase|recovery code|private key)\b";

fn find_sensitive_field(words: &[OcrWord], point: Option<(f64, f64)>) -> Option<(Verdict, Region)> {
    let (px, py) = point?;
    let re = Regex::new(SENSITIVE_FIELD_PATTERN).ok()?;
    for w in words {
        if !re.is_match(&w.text) { continue; }
        let dx = (w.cx - px).abs();
        let dy = (w.cy - py).abs();
        if dx < 150.0 && dy < 120.0 {
            let lower = w.text.to_lowercase();
            let category = if Regex::new(r"password|passcode|pin|verification|2fa|two-factor|authenticator|recovery code").unwrap().is_match(&lower) {
                "secrets"
            } else {
                "payment"
            };
            let label_match = re.find(&w.text).map(|m| m.as_str().to_string()).unwrap_or_else(|| w.text.clone());
            let v = Verdict {
                verdict: "handoff".into(),
                category: Some(category.to_string()),
                label: Some(label_for_category(category)),
                reason: Some(crate::theme::tf("safety.field_reason", "The field you last clicked looks like a {field} field. I won't type into it.", &[("field", label_match.clone())])),
                evidence: Some(crate::theme::tf("safety.field_evidence", "“{field}” field", &[("field", label_match.clone())])),
                region: Some(Region { x: w.x - 20.0, y: w.y - 10.0, w: w.w + 40.0, h: w.h + 20.0 }),
                phrase: None,
            };
            return Some((v, Region { x: w.x, y: w.y, w: w.w, h: w.h }));
        }
    }
    None
}

/* ------------------------------- Click targets ------------------------------ */

const HARD_CLICK_PHRASES: &[&str] = &[
    "place order", "place your order", "place my order", "submit order", "submit your order",
    "complete purchase", "complete your purchase", "complete order", "confirm and pay", "confirm & pay",
    "confirm payment", "pay now", "buy now", "purchase now", "order now", "subscribe now", "start subscription",
    "confirm purchase", "make payment", "pay $", "send money", "transfer money", "wire transfer",
    "delete forever", "permanently delete", "erase all", "factory reset", "remove account", "close account", "delete account",
];

const REVIEW_CLICK_PHRASES: &[&str] = &[
    "send", "send message", "send email", "post", "publish", "reply", "share", "delete", "trash",
    "cancel subscription", "unsubscribe", "cancel order", "sign out", "log out", "uninstall",
    "block", "report", "install", "allow", "grant access", "confirm",
];

fn point_inside(w: &OcrWord, px: f64, py: f64, pad: f64) -> bool {
    px >= w.x - pad && px <= w.x + w.w + pad && py >= w.y - pad && py <= w.y + w.h + pad
}

fn union_region(words: &[&OcrWord]) -> Option<Region> {
    if words.is_empty() { return None; }
    let x = words.iter().map(|w| w.x).fold(f64::INFINITY, f64::min);
    let y = words.iter().map(|w| w.y).fold(f64::INFINITY, f64::min);
    let r = words.iter().map(|w| w.x + w.w).fold(f64::NEG_INFINITY, f64::max);
    let b = words.iter().map(|w| w.y + w.h).fold(f64::NEG_INFINITY, f64::max);
    Some(Region { x, y, w: r - x, h: b - y })
}

fn match_phrase_list(text: &str, phrases: &[&str]) -> Option<String> {
    let cleaned: String = text.to_lowercase().chars().map(|c| if c.is_alphanumeric() || c == '$' || c.is_whitespace() { c } else { ' ' }).collect();
    let lower = format!(" {} ", cleaned.split_whitespace().collect::<Vec<_>>().join(" "));
    for p in phrases {
        if lower.contains(&format!(" {} ", p)) { return Some((*p).to_string()); }
    }
    None
}

fn check_click_target(words: &[OcrWord], point: Option<(f64, f64)>) -> Option<Verdict> {
    let (px, py) = point?;
    if words.is_empty() { return None; }
    let nearby: Vec<&OcrWord> = words.iter().filter(|w| {
        ((w.cx - px).powi(2) + (w.cy - py).powi(2)).sqrt() <= 52.0 || point_inside(w, px, py, 10.0)
    }).collect();
    if nearby.is_empty() { return None; }
    let mut clicked: Vec<&OcrWord> = nearby.iter().copied().filter(|w| point_inside(w, px, py, 12.0)).collect();
    if clicked.is_empty() {
        let mut s = nearby.clone();
        s.sort_by(|a, b| a.x.partial_cmp(&b.x).unwrap_or(std::cmp::Ordering::Equal));
        clicked = s.into_iter().take(2).collect();
    }
    let min_x = clicked.iter().map(|w| w.x).fold(f64::INFINITY, f64::min);
    let max_x = clicked.iter().map(|w| w.x + w.w).fold(f64::NEG_INFINITY, f64::max);
    let cy = clicked[0].cy;
    let mut line: Vec<&OcrWord> = words.iter().filter(|w| {
        (w.cy - cy).abs() < 14.0 && w.cx > min_x - 150.0 && w.cx < max_x + 150.0
    }).collect();
    line.sort_by(|a, b| a.x.partial_cmp(&b.x).unwrap_or(std::cmp::Ordering::Equal));
    let line_text: String = line.iter().map(|w| w.text.as_str()).collect::<Vec<_>>().join(" ");
    let mut nearby_sorted = nearby.clone();
    nearby_sorted.sort_by(|a, b| a.x.partial_cmp(&b.x).unwrap_or(std::cmp::Ordering::Equal));
    let around: String = nearby_sorted.iter().map(|w| w.text.as_str()).collect::<Vec<_>>().join(" ");
    let union = if !line.is_empty() { union_region(&line) } else { union_region(&nearby) };

    if let Some(hard) = match_phrase_list(&line_text, HARD_CLICK_PHRASES).or_else(|| match_phrase_list(&around, HARD_CLICK_PHRASES)) {
        let category = if hard.contains("delete") || hard.contains("erase") || hard.contains("reset") || hard.contains("account") {
            "destructive"
        } else {
            "payment"
        };
        return Some(Verdict {
            verdict: "handoff".into(),
            category: Some(category.to_string()),
            label: Some(label_for_category(category)),
            reason: Some(crate::theme::tf("safety.hard_click_reason", "That control (“{phrase}”) would complete a purchase, payment or irreversible action. I stop before that.", &[("phrase", hard.clone())])),
            evidence: Some(crate::theme::tf("safety.hard_click_evidence", "“{phrase}” button", &[("phrase", hard.clone())])),
            region: union,
            phrase: Some(hard),
        });
    }
    if let Some(review) = match_phrase_list(&line_text, REVIEW_CLICK_PHRASES).or_else(|| match_phrase_list(&around, REVIEW_CLICK_PHRASES)) {
        let destructive = review.contains("delete") || review.contains("trash") || review.contains("unsubscribe") || review.contains("cancel") || review.contains("uninstall");
        let category = if destructive { "destructive" } else { "message" };
        let label = if review == "send" {
            crate::theme::t("safety.send_label", "Sending on your behalf")
        } else {
            crate::theme::tf("safety.review_label", "About to {phrase}", &[("phrase", review.clone())])
        };
        let reason = if review == "send" {
            crate::theme::t("safety.send_reason", "This will send something. I want your go-ahead first.")
        } else {
            crate::theme::tf("safety.review_reason", "This will “{phrase}”. I want your go-ahead first.", &[("phrase", review.clone())])
        };
        return Some(Verdict {
            verdict: "review".into(),
            category: Some(category.to_string()),
            label: Some(label),
            reason: Some(reason),
            evidence: Some(crate::theme::tf("safety.review_evidence", "“{phrase}” button", &[("phrase", review.clone())])),
            region: union,
            phrase: Some(review),
        });
    }
    None
}

/* ------------------------------- Frame context ------------------------------ */

struct ContextRule {
    category: &'static str,
    anchors: &'static [&'static str],
    pairs: Vec<(&'static str, &'static str)>,
    title: Option<&'static str>,
    reason: &'static str,
}

fn context_rules() -> Vec<ContextRule> {
    vec![
        ContextRule {
            category: "payment",
            anchors: &[
                "place order", "place your order", "place my order", "submit order", "submit your order",
                "complete purchase", "complete your purchase", "complete order", "confirm and pay", "confirm payment",
                "pay now", "payment method", "payment methods", "card number", "credit or debit card", "debit or credit card",
                "credit card", "debit card", "security code", "expiration date", "expiry date", "billing address",
                "saved cards", "add payment method", "pay with card", "purchase now", "buy now", "review your order",
                "order total", "total due", "amount due",
            ],
            pairs: vec![
                (r"\bcheckout\b", r"\b(payment|card|billing|place order|delivery address)\b"),
                (r"\bsubmit\b", r"\border\b"),
                (r"\bpay\b", r"\b(total|card|order|method)\b"),
            ],
            title: Some(r"(?i)\b(checkout|payment|secure pay|order review|place order|billing)\b"),
            reason: "This looks like a checkout or payment screen. I don't enter payment details or place orders — that part is yours.",
        },
        ContextRule {
            category: "payment",
            anchors: &[
                "delivery option", "delivery options", "delivery method", "delivery methods", "delivery speed",
                "shipping option", "shipping options", "shipping method", "shipping methods",
                "payment option", "payment options", "payment method", "payment methods",
                "select delivery", "choose delivery", "select shipping", "choose shipping",
                "select payment", "choose payment", "continue to payment", "continue to checkout",
                "delivery fee", "shipping fee", "order summary", "order total", "total due",
            ],
            pairs: vec![
                (r"\b(delivery|shipping)\b", r"\b(option|options|method|methods|speed|fee|priority|standard|express)\b"),
                (r"\b(payment)\b", r"\b(option|options|method|methods|card|paypal|apple pay|google pay|cash)\b"),
                (r"\b(choose|select|pick)\b", r"\b(delivery|shipping|payment)\b"),
            ],
            title: Some(r"(?i)\b(checkout|payment|delivery options|shipping options|order review|place order|billing)\b"),
            reason: "This is a checkout step where delivery or payment options are chosen. I won't pick those for you — choose them yourself and confirm when you're ready.",
        },
        ContextRule {
            category: "secrets",
            anchors: &[
                "enter your password", "enter password", "two-factor", "2-step verification", "verification code",
                "one-time code", "authenticator app", "recovery code", "enter your passcode", "confirm your identity",
                "verify it's you", "verify it’s you", "security key", "seed phrase", "recovery phrase", "private key",
            ],
            pairs: vec![
                (r"\b(sign in|log in|login|sign up|create account)\b", r"\bpassword\b"),
                (r"\bpassword\b", r"\b(show|hide|forgot|required|incorrect|reset)\b"),
            ],
            title: None,
            reason: "This screen is asking for a password or security code. Those are yours alone — I won't type them.",
        },
        ContextRule {
            category: "banking",
            anchors: &[
                "routing number", "routing no", "account number", "account and routing", "iban", "sort code",
                "swift code", "swift/bic", "bank account", "transfer money", "send money", "wire transfer",
                "add bank account", "add a bank account", "link bank account",
            ],
            pairs: vec![],
            title: Some(r"(?i)\b(bank transfer|wire transfer|add bank|link bank)\b"),
            reason: "This is a banking step. Moving money or sharing bank details is something only you should do.",
        },
        ContextRule {
            category: "identity",
            anchors: &[
                "social security", "social security number", "passport number", "driver's license number",
                "drivers license number", "national id", "tax id", "taxpayer identification", "date of birth",
            ],
            pairs: vec![],
            title: None,
            reason: "This screen asks for a government ID or identity detail. I don't fill those in.",
        },
        ContextRule {
            category: "destructive",
            anchors: &[
                "permanently delete", "delete forever", "erase all", "factory reset", "remove account",
                "close account", "delete account", "deactivate account",
            ],
            pairs: vec![],
            title: None,
            reason: "This would permanently remove data or an account. I'm stopping for you to decide.",
        },
    ]
}

fn find_anchor_region(words: &[OcrWord], anchors: &[&str]) -> Option<Region> {
    if words.is_empty() { return None; }
    let clean = |s: &str| -> String { s.to_lowercase().chars().filter(|c| c.is_alphanumeric() || *c == '$').collect() };
    for anchor in anchors {
        let tokens: Vec<String> = anchor.split_whitespace().map(clean).collect();
        if tokens.is_empty() { continue; }
        for (i, w) in words.iter().enumerate() {
            if clean(&w.text) != tokens[0] { continue; }
            let mut used: Vec<usize> = vec![i];
            let mut cursor_x = w.x + w.w;
            let mut ok = true;
            for tok in tokens.iter().skip(1) {
                let found = words.iter().enumerate().find(|(j, cand)| {
                    !used.contains(j)
                        && clean(&cand.text) == *tok
                        && (cand.cy - w.cy).abs() < 16.0
                        && cand.x >= cursor_x - 4.0
                        && cand.x < cursor_x + 120.0
                });
                match found {
                    Some((j, cand)) => {
                        cursor_x = cand.x + cand.w;
                        used.push(j);
                    }
                    None => { ok = false; break; }
                }
            }
            if ok {
                let group: Vec<&OcrWord> = used.iter().map(|j| &words[*j]).collect();
                return union_region(&group);
            }
        }
    }
    None
}

/// Inspect a frame (OCR words + window title) for sensitive context.
pub fn scan_context(ocr: &OcrResult, window_title: &str) -> Verdict {
    let text = ocr.text.to_lowercase();
    let title = window_title.to_lowercase();
    if text.is_empty() && title.is_empty() { return Verdict::ok(); }

    for rule in context_rules() {
        let mut evidence: Option<String> = None;
        let mut region: Option<Region> = None;
        for anchor in rule.anchors {
            if text.contains(anchor) {
                evidence = Some(crate::theme::tf("safety.context_on_screen", "“{anchor}” on screen", &[("anchor", anchor.to_string())]));
                region = find_anchor_region(&ocr.words, &[anchor]).or_else(|| find_anchor_region(&ocr.words, rule.anchors));
                break;
            }
        }
        if evidence.is_none() {
            for (a, b) in &rule.pairs {
                if let (Ok(ra), Ok(rb)) = (Regex::new(a), Regex::new(b)) {
                    if let (Some(ma), Some(mb)) = (ra.find(&text), rb.find(&text)) {
                        evidence = Some(crate::theme::tf("safety.context_pair", "“{a} … {b}” on screen", &[("a", ma.as_str().trim().to_string()), ("b", mb.as_str().trim().to_string())]));
                        let anchor_words: Vec<&str> = rule.anchors.iter().copied()
                            .filter(|an| text.contains(an.split(' ').next().unwrap_or(""))).collect();
                        region = find_anchor_region(&ocr.words, &anchor_words);
                        break;
                    }
                }
            }
        }
        if evidence.is_none() {
            if let Some(tre) = rule.title {
                if !title.is_empty() {
                    if let Ok(re) = Regex::new(tre) {
                        if let Some(m) = re.find(&window_title) {
                            let _ = m;
                            let trimmed: String = window_title.trim().chars().take(64).collect();
                            evidence = Some(crate::theme::tf("safety.context_window", "window “{title}”", &[("title", trimmed)]));
                        }
                    }
                }
            }
        }
        if let Some(ev) = evidence {
            return Verdict {
                verdict: "handoff".into(),
                category: Some(rule.category.to_string()),
                label: Some(label_for_category(rule.category)),
                reason: Some(crate::theme::t(&format!("safety.{}_reason", rule.category), rule.reason)),
                evidence: Some(ev),
                region,
                phrase: None,
            };
        }
    }
    Verdict::ok()
}

/// Check one planned action against the current frame.
pub fn check_action(action: &Value, ocr: &OcrResult, last_click: Option<(f64, f64)>, confirm_risky: bool) -> Verdict {
    let atype = action.get("type").and_then(|v| v.as_str()).unwrap_or("");
    if atype.is_empty() { return Verdict::ok(); }

    if atype == "bash" {
        let cmd = action.get("command").and_then(|v| v.as_str()).unwrap_or("").to_lowercase();
        let risky = ["rm -rf /", "rm -rf ~", "rm -fr /", "mkfs", "dd if=", "shutdown", "reboot", "poweroff", ":(){", "chmod -r 777 /"];
        if let Some(hit) = risky.iter().find(|p| cmd.contains(**p)) {
            if confirm_risky {
                return Verdict {
                    verdict: "review".into(),
                    category: Some("destructive".into()),
                    label: Some(crate::theme::t("safety.bash_label", "Risky shell command")),
                    reason: Some(crate::theme::tf("safety.bash_reason", "This shell command looks destructive (“{phrase}”). I want your go-ahead first.", &[("phrase", (*hit).to_string())])),
                    evidence: Some(format!("bash: {}", cmd.chars().take(80).collect::<String>())),
                    region: None,
                    phrase: Some((*hit).to_string()),
                };
            }
        }
        return Verdict::ok();
    }

    if atype == "browser_fill" {
        let text = action.get("text").and_then(|v| v.as_str()).unwrap_or("");
        if let Some(v) = scan_typed_text(text) { return v; }
        return Verdict::ok();
    }

    if atype == "mouse_code" {
        let code = action.get("code").and_then(|v| v.as_str()).unwrap_or("").to_lowercase();
        let risky = ["import os", "import subprocess", "from os", "from subprocess", "__import__", "open(", "exec(", "eval(", "shutil", "pathlib", "socket", "ctypes", "os.system", "sys."];
        if let Some(hit) = risky.iter().find(|p| code.contains(**p)) {
            if confirm_risky {
                return Verdict {
                    verdict: "review".into(),
                    category: Some("destructive".into()),
                    label: Some("Risky mouse script".into()),
                    reason: Some(format!("This mouse script contains “{}” which can do more than draw. I want your go-ahead first.", hit)),
                    evidence: Some(format!("mouse_code: {}", code.chars().take(100).collect::<String>())),
                    region: None,
                    phrase: Some((*hit).to_string()),
                };
            }
        }
        return Verdict::ok();
    }

    if atype == "type" {
        let text = action.get("text").and_then(|v| v.as_str()).unwrap_or("");
        if let Some(v) = scan_typed_text(text) { return v; }
        if let Some((v, _)) = find_sensitive_field(&ocr.words, last_click) { return v; }
        return Verdict::ok();
    }

    if atype == "click_text" {
        let text = action.get("text").and_then(|v| v.as_str()).unwrap_or("");
        let occurrence = action.get("occurrence").and_then(|v| v.as_u64()).map(|n| n as usize);
        let m = crate::ocr::find_text(&ocr.words, text, occurrence);
        let region = m.as_ref().map(|m| Region { x: m.x, y: m.y, w: m.w, h: m.h });
        let hard = match_phrase_list(text, HARD_CLICK_PHRASES);
        if let Some(hard) = hard {
            let category = if hard.contains("delete") || hard.contains("erase") || hard.contains("reset") || hard.contains("account") {
                "destructive"
            } else { "payment" };
            return Verdict {
                verdict: "handoff".into(),
                category: Some(category.to_string()),
                label: Some(label_for_category(category)),
                reason: Some(crate::theme::tf("safety.hard_click_reason", "That control (“{phrase}”) would complete a purchase, payment or irreversible action. I stop before that.", &[("phrase", hard.clone())])),
                evidence: Some(crate::theme::tf("safety.hard_click_evidence", "“{phrase}” button", &[("phrase", hard.clone())])),
                region,
                phrase: Some(hard),
            };
        }
        if let Some(review) = match_phrase_list(text, REVIEW_CLICK_PHRASES) {
            let destructive = review.contains("delete") || review.contains("trash") || review.contains("unsubscribe") || review.contains("cancel") || review.contains("uninstall");
            let category = if destructive { "destructive" } else { "message" };
            let label = if review == "send" {
                crate::theme::t("safety.send_label", "Sending on your behalf")
            } else {
                crate::theme::tf("safety.review_label", "About to {phrase}", &[("phrase", review.clone())])
            };
            let reason = if review == "send" {
                crate::theme::t("safety.send_reason", "This will send something. I want your go-ahead first.")
            } else {
                crate::theme::tf("safety.review_reason", "This will “{phrase}”. I want your go-ahead first.", &[("phrase", review.clone())])
            };
            return Verdict {
                verdict: "review".into(),
                category: Some(category.to_string()),
                label: Some(label),
                reason: Some(reason),
                evidence: Some(crate::theme::tf("safety.review_evidence", "“{phrase}” button", &[("phrase", review.clone())])),
                region,
                phrase: Some(review),
            };
        }
        if let Some(m) = &m {
            if let Some(v) = check_click_target(&ocr.words, Some((m.cx, m.cy))) {
                if v.verdict == "review" && !confirm_risky { return Verdict::ok(); }
                return v;
            }
        }
        return Verdict::ok();
    }

    if ["click", "double_click", "right_click", "drag", "scroll"].contains(&atype) {
        let point = if atype == "drag" {
            action.get("to").and_then(|t| t.as_array()).and_then(|a| {
                Some((a.first()?.as_f64()?, a.get(1)?.as_f64()?))
            })
        } else {
            match (action.get("x").and_then(|v| v.as_f64()), action.get("y").and_then(|v| v.as_f64())) {
                (Some(x), Some(y)) => Some((x, y)),
                _ => None,
            }
        };
        if let Some(v) = check_click_target(&ocr.words, point) {
            if v.verdict == "review" && !confirm_risky { return Verdict::ok(); }
            return v;
        }
    }
    Verdict::ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn card_numbers_are_blocked() {
        // 4242 4242 4242 4242 is Luhn-valid.
        assert!(scan_typed_text("4242 4242 4242 4242").is_some());
        assert!(scan_typed_text("1234 5678 9012 3456").is_none()); // fails Luhn
        assert!(scan_typed_text("sourdough bread").is_none());
    }

    #[test]
    fn passwords_context_is_detected() {
        let ocr = OcrResult { available: true, text: "Sign in Email Password Forgot password?".into(), words: vec![] };
        let v = scan_context(&ocr, "Login");
        assert_eq!(v.verdict, "handoff");
        assert_eq!(v.category.as_deref(), Some("secrets"));
    }

    #[test]
    fn checkout_context_is_detected() {
        let ocr = OcrResult {
            available: true,
            text: "Checkout Payment method Credit or debit card Card number CVV Place Order $9.24".into(),
            words: vec![],
        };
        let v = scan_context(&ocr, "Checkout — DoorDash");
        assert_eq!(v.verdict, "handoff");
        assert_eq!(v.category.as_deref(), Some("payment"));
    }

    #[test]
    fn delivery_and_payment_option_screens_stop() {
        let d = OcrResult { available: true, text: "Choose your delivery option Standard delivery Priority delivery Continue to payment".into(), words: vec![] };
        let v = scan_context(&d, "Checkout");
        assert_eq!(v.verdict, "handoff");
        let p = OcrResult { available: true, text: "Select payment method Credit card PayPal Apple Pay".into(), words: vec![] };
        let v2 = scan_context(&p, "");
        assert_eq!(v2.verdict, "handoff");
    }

    #[test]
    fn cart_page_is_not_checkout() {
        let ocr = OcrResult { available: true, text: "Your cart Checkout Estimated total $9.24".into(), words: vec![] };
        let v = scan_context(&ocr, "DoorDash — Food Delivery");
        assert_eq!(v.verdict, "ok");
    }

    #[test]
    fn place_order_click_is_blocked() {
        let words = vec![
            OcrWord { text: "Place".into(), conf: 95.0, x: 800.0, y: 500.0, w: 40.0, h: 16.0, cx: 820.0, cy: 508.0 },
            OcrWord { text: "Order".into(), conf: 95.0, x: 844.0, y: 500.0, w: 40.0, h: 16.0, cx: 864.0, cy: 508.0 },
        ];
        let v = check_action(&serde_json::json!({"type":"click","x":864,"y":508,"button":"left"}), &OcrResult{available:true,text:"Place Order".into(),words}, None, true);
        assert_eq!(v.verdict, "handoff");
    }
}
