use crate::actions::{self, Parsed};
use crate::capture;
use crate::config::{BehaviorCfg, Runtime};
use crate::events::emit;
use crate::input;
use crate::ocr;
use crate::prompt::{build_task_message, system_prompt};
use crate::providers::{self, ChatMessage, ProviderError};
use crate::safety::{self, Region, Verdict};
use crate::util;
use serde_json::{json, Value};
use std::collections::VecDeque;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Manager};
use tokio::sync::{oneshot, Notify};

use crate::AppState;

struct Speed {
    pointer: u64,
    settle: u64,
    between: u64,
}
impl Speed {
    fn for_speed(name: &str) -> Self {
        match name {
            "relaxed" => Self { pointer: 720, settle: 1100, between: 500 },
            "swift" => Self { pointer: 300, settle: 420, between: 90 },
            _ => Self { pointer: 500, settle: 760, between: 260 },
        }
    }
}

struct ActionResult {
    ok: bool,
    summary: String,
    error: Option<String>,
    wait_ms: Option<u64>,
}

#[derive(Default)]
struct Shared {
    busy: bool,
    status: String,
    goal: String,
    step: u32,
    max_steps: u32,
    paused: bool,
    stop_requested: bool,
    is_demo: bool,
    in_loop: bool,
    demo_loop: bool,
    last_click: Option<(f64, f64)>,
    last_grid_point: Option<(f64, f64, String)>,
    expected_pointer: Option<(f64, f64)>,
    last_input_at: Option<Instant>,
    last_observed_mouse: Option<(f64, f64)>,
    steering: Vec<String>,
    loaded_skills: Vec<String>,
    browser_setup_tx: Option<oneshot::Sender<bool>>,
    limit_tx: Option<oneshot::Sender<String>>,
    handoff_tx: Option<oneshot::Sender<String>>,
    review_tx: Option<oneshot::Sender<bool>>,
    question_tx: Option<oneshot::Sender<String>>,
}

#[derive(Clone, Copy, PartialEq)]
enum VerifyKind {
    None,
    Real,
    Demo,
}

pub struct Agent {
    pub app: AppHandle,
    pub state: Arc<AppState>,
    shared: Mutex<Shared>,
    stop_notify: Notify,
    resume_notify: Notify,
}

impl Agent {
    pub fn new(app: AppHandle, state: Arc<AppState>) -> Arc<Self> {
        Arc::new(Self {
            app,
            state,
            shared: Mutex::new(Shared::default()),
            stop_notify: Notify::new(),
            resume_notify: Notify::new(),
        })
    }

    pub fn emit(&self, kind: &str, event: &str, data: Value) {
        emit(&self.app, kind, event, data);
    }

    fn is_stop_requested(&self) -> bool {
        self.shared.lock().unwrap().stop_requested
    }
    fn current_step(&self) -> u32 {
        self.shared.lock().unwrap().step
    }
    pub fn is_busy(&self) -> bool {
        self.shared.lock().unwrap().busy
    }
    pub fn is_paused(&self) -> bool {
        self.shared.lock().unwrap().paused
    }
    pub fn expected_pointer(&self) -> Option<(f64, f64)> {
        self.shared.lock().unwrap().expected_pointer
    }

    fn current_pointer_norm(&self) -> Option<(f64, f64)> {
        let (mx, my) = input::get_mouse_location()?;
        Some(self.norm_from_physical(mx, my))
    }

    /// Queue guidance from the user while paused and resume execution with it.
    pub fn steer(&self, text: &str) -> bool {
        let clean: String = text.trim().chars().take(1200).collect();
        if clean.is_empty() { return false; }
        let was_paused;
        {
            let mut sh = self.shared.lock().unwrap();
            if !sh.busy || sh.is_demo { return false; }
            sh.steering.push(clean.clone());
            was_paused = sh.paused;
        }
        if was_paused {
            self.resume();
        } else {
            self.emit("session", "steer", json!({ "text": clean }));
        }
        true
    }

    fn drain_steering(&self, history: &mut Vec<ChatMessage>) -> bool {
        let items: Vec<String> = {
            let mut sh = self.shared.lock().unwrap();
            std::mem::take(&mut sh.steering)
        };
        let added = !items.is_empty();
        for text in items {
            history.push(ChatMessage::user(format!(
                "The user paused and gave steering guidance: \"{}\"\nApply this guidance while continuing the original task. If the guidance changes the goal, follow the new goal.",
                text
            )));
            self.emit("overlay", "caption", json!({ "text": format!("Steering: {}", text), "ms": 3600 }));
            self.emit("session", "steer", json!({ "text": text }));
        }
        added
    }

    fn set_status(&self, status: &str, step: u32) {
        let max_steps;
        let paused;
        {
            let mut sh = self.shared.lock().unwrap();
            sh.status = status.to_string();
            if step > 0 || status == "idle" || status == "done" || status == "error" { sh.step = step; }
            max_steps = sh.max_steps;
            paused = sh.paused;
        }
        self.emit("session", "status", json!({ "status": status, "step": self.current_step(), "maxSteps": max_steps, "paused": paused }));
    }

    fn finish_stopped(&self, step: u32) {
        self.emit("session", "stopped", json!({}));
        self.set_status("idle", step);
    }

    fn failed(&self, message: String, hint: String) {
        self.emit("session", "error", json!({ "message": message, "hint": hint }));
        self.set_status("error", self.current_step());
    }

    /* ------------------------------ Control API ------------------------------ */

    pub fn start(self: &Arc<Self>, goal: String) {
        {
            let mut sh = self.shared.lock().unwrap();
            if sh.busy { return; }
            sh.busy = true;
            sh.in_loop = true;
            sh.paused = false;
            sh.stop_requested = false;
            sh.is_demo = false;
            sh.goal = goal.clone();
            sh.step = 0;
            sh.last_click = None;
            sh.last_grid_point = None;
            sh.expected_pointer = None;
            sh.last_input_at = Some(Instant::now());
            sh.last_observed_mouse = None;
            sh.steering.clear();
            sh.loaded_skills.clear();
            sh.browser_setup_tx = None;
            sh.limit_tx = None;
            sh.status = "thinking".into();
        }
        // Baseline the physical pointer at the start so moving the mouse during
        // initial thinking (before any action) still pauses reliably.
        let base = self.current_pointer_norm();
        if let Some(b) = base {
            let mut sh = self.shared.lock().unwrap();
            sh.last_observed_mouse = Some(b);
            sh.expected_pointer = Some(b);
        }
        let agent = self.clone();
        tauri::async_runtime::spawn(async move {
            agent.run_inner(goal).await;
            agent.finish_run(false).await;
        });
    }

    pub fn start_demo(self: &Arc<Self>) {
        {
            let mut sh = self.shared.lock().unwrap();
            if sh.busy { return; }
            sh.busy = true;
            sh.demo_loop = true;
            sh.is_demo = true;
            sh.paused = false;
            sh.stop_requested = false;
            sh.goal = "Open Chrome and buy bread on DoorDash".into();
            sh.step = 0;
            sh.status = "thinking".into();
            sh.last_input_at = Some(Instant::now());
            sh.last_observed_mouse = None;
            sh.steering.clear();
            sh.loaded_skills.clear();
            sh.browser_setup_tx = None;
            sh.limit_tx = None;
        }
        self.state.set_demo_layout(true);
        let agent = self.clone();
        tauri::async_runtime::spawn(async move {
            agent.run_demo_inner().await;
            agent.finish_run(true).await;
        });
    }

    async fn finish_run(&self, close_demo: bool) {
        self.state.set_dock_click_through(false);
        {
            let mut sh = self.shared.lock().unwrap();
            sh.busy = false;
            sh.in_loop = false;
            sh.demo_loop = false;
            sh.is_demo = false;
            sh.paused = false;
            sh.last_click = None;
            sh.last_grid_point = None;
            sh.expected_pointer = None;
            sh.last_observed_mouse = None;
            sh.steering.clear();
            sh.loaded_skills.clear();
            sh.browser_setup_tx = None;
            sh.limit_tx = None;
        }
        self.emit("overlay", "sessionEnd", json!({}));
        self.emit("overlay", "banner", json!({ "kind": null }));
        if close_demo {
            self.state.demo.close(&self.app);
            self.state.set_demo_layout(false);
        }
    }

    pub fn stop(&self) {
        self.state.set_dock_click_through(false);
        let in_loop;
        let was_demo;
        {
            let mut sh = self.shared.lock().unwrap();
            if !sh.busy && !sh.is_demo { return; }
            sh.stop_requested = true;
            sh.paused = false;
            if let Some(tx) = sh.handoff_tx.take() { let _ = tx.send("stop".into()); }
            if let Some(tx) = sh.review_tx.take() { let _ = tx.send(false); }
            if let Some(tx) = sh.question_tx.take() { let _ = tx.send(String::new()); }
            in_loop = sh.in_loop || sh.demo_loop;
            was_demo = sh.is_demo;
            if !in_loop {
                sh.busy = false;
                sh.is_demo = false;
                sh.status = "idle".into();
            }
        }
        self.stop_notify.notify_waiters();
        self.resume_notify.notify_waiters();
        self.state.speaker.stop();
        self.emit("overlay", "banner", json!({ "kind": null }));
        self.emit("overlay", "sessionEnd", json!({}));
        self.emit("session", "resolved", json!({}));
        if !in_loop {
            if was_demo {
                self.state.demo.close(&self.app);
                self.state.set_demo_layout(false);
            }
            self.emit("session", "stopped", json!({}));
            self.set_status("idle", 0);
        }
    }

    pub fn pause(&self, reason: &str) {
        {
            let mut sh = self.shared.lock().unwrap();
            if !sh.busy || sh.paused || sh.is_demo { return; }
            if !["thinking", "acting"].contains(&sh.status.as_str()) { return; }
            sh.paused = true;
        }
        self.emit("session", "paused", json!({ "reason": reason }));
        self.emit("overlay", "banner", json!({
            "kind": "paused", "text": crate::theme::t("overlay.paused_title", "Paused"),
            "sub": if reason == "physical" { crate::theme::t("overlay.paused_physical", "You moved the mouse. Your turn.") } else { crate::theme::t("overlay.paused_user", "Take your time.") }
        }));
        if reason == "physical" {
            self.state.speaker.say(self.state.config.clone(), crate::theme::t("overlay.caption_paused", "Paused."));
        }
    }

    pub fn resume(&self) {
        let base = self.current_pointer_norm();
        {
            let mut sh = self.shared.lock().unwrap();
            if !sh.paused { return; }
            sh.paused = false;
            if let Some(b) = base {
                sh.last_observed_mouse = Some(b);
                sh.expected_pointer = Some(b);
                sh.last_input_at = Some(Instant::now());
            }
        }
        self.emit("session", "resumed", json!({}));
        self.emit("overlay", "banner", json!({ "kind": null }));
        self.resume_notify.notify_waiters();
    }

    pub fn toggle_pause(&self) {
        if self.is_paused() { self.resume(); } else { self.pause("user"); }
    }

    pub fn handoff_decision(&self, decision: &str) -> bool {
        let mut sh = self.shared.lock().unwrap();
        if let Some(tx) = sh.handoff_tx.take() {
            if decision == "end" { sh.stop_requested = true; }
            let _ = tx.send(decision.to_string());
            true
        } else { false }
    }

    pub fn review_decision(&self, approved: bool) -> bool {
        let mut sh = self.shared.lock().unwrap();
        if let Some(tx) = sh.review_tx.take() {
            let _ = tx.send(approved);
            true
        } else { false }
    }

    pub fn answer_question(&self, text: &str) -> bool {
        let mut sh = self.shared.lock().unwrap();
        if let Some(tx) = sh.question_tx.take() {
            let _ = tx.send(text.to_string());
            true
        } else { false }
    }

    /* ------------------------------- Waiting -------------------------------- */

    pub fn browser_setup_result(&self, ok: bool) -> bool {
        if let Some(tx) = self.shared.lock().unwrap().browser_setup_tx.take() {
            tx.send(ok).is_ok()
        } else { ok }
    }

    async fn wait_browser_setup(&self) -> bool {
        let rx = {
            let mut sh = self.shared.lock().unwrap();
            let (tx, rx) = oneshot::channel();
            sh.browser_setup_tx = Some(tx);
            rx
        };
        tokio::select! {
            r = rx => r.unwrap_or(false),
            _ = self.wait_for_stop() => false,
        }
    }

    pub fn limit_decision(&self, decision: &str) -> bool {
        if let Some(tx) = self.shared.lock().unwrap().limit_tx.take() {
            tx.send(decision.to_string()).is_ok()
        } else { false }
    }

    async fn wait_limit_decision(&self) -> String {
        let rx = {
            let mut sh = self.shared.lock().unwrap();
            let (tx, rx) = oneshot::channel();
            sh.limit_tx = Some(tx);
            rx
        };
        tokio::select! {
            r = rx => r.unwrap_or_else(|_| "stop".into()),
            _ = self.wait_for_stop() => "stop".into(),
        }
    }

    async fn summarize_for_continue(&self, rt: &Runtime, history: &Vec<ChatMessage>, step: u32) -> String {
        let session_items = history.iter().filter(|m| m.role != "system").count();
        self.emit("session", "compact_progress", json!({
            "percent": 4, "stage": "Scanning messages, tool calls and thinking",
            "detail": format!("Found {} session items — keeping the system prompt separate", session_items)
        }));
        // Build a text-only transcript of the session context (never the system prompt).
        let mut lines: Vec<String> = Vec::new();
        let mut total = 0usize;
        for m in history.iter() {
            if m.role == "system" { continue; }
            let text = m.text.trim();
            if text.is_empty() { continue; }
            let role = if m.role == "assistant" { "KESTREL" } else { "SESSION" };
            let cap = if text.starts_with("Step ") && text.contains("was executed") { 700 } else { 1300 };
            let snippet: String = text.chars().take(cap).collect();
            let mut line = format!("[{}] {}\n", role, snippet);
            if snippet.chars().count() < text.chars().count() { line.push_str("…\n"); }
            if total + line.len() > 30000 { break; }
            total += line.len();
            lines.push(line);
        }
        let transcript = lines.join("\n");
        self.emit("session", "compact_progress", json!({
            "percent": 16, "stage": "Packing session context",
            "detail": format!("{} items · {} characters packed — system prompt stays untouched", lines.len(), total)
        }));
        let sys = "You are compacting Kestrel's session context so it can continue from where it left off. Do NOT summarize or rewrite the system prompt — it is preserved separately. Read the transcript of user messages, assistant plans, tool calls/results, steering and thinking blocks, and produce a dense, accurate handoff summary with these sections:\n- Original task & user steering\n- What has been done so far (concrete progress in order)\n- Current screen/state (apps, URLs, pages, dialogs, forms, checkout/handoff status)\n- What worked vs failed / loops to avoid (do not repeat failed grid cells or actions)\n- Exact next steps to continue\n- Safety constraints still in force (payments, passwords, checkout, messages, etc.)\nKeep it concise but preserve all important labels, URLs, names, numbers and decisions needed to continue. Do not invent progress.";
        let msgs = vec![
            ChatMessage::system(sys),
            ChatMessage::user(format!("Session transcript up to the step {step} limit:\n\n{}", transcript)),
        ];
        self.emit("session", "compact_progress", json!({
            "percent": 28, "stage": "Asking the model to summarize",
            "detail": "Compressing progress, current screen state, failed attempts and next steps"
        }));
        match self.chat_with_retry(rt, &msgs, step).await {
            Ok(s) if !s.trim().is_empty() => {
                self.emit("session", "compact_progress", json!({
                    "percent": 93, "stage": "Writing compacted context",
                    "detail": "Summary received — rebuilding the session context"
                }));
                s.trim().chars().take(9000).collect()
            }
            _ => {
                self.emit("session", "compact_progress", json!({
                    "percent": 93, "stage": "Writing compacted context",
                    "detail": "Summarizer unavailable — using a concise local transcript fallback"
                }));
                // Local fallback if the summarizer request failed.
                let mut fallback = String::from("Summary request failed; here is a concise transcript fallback:\n");
                for m in history.iter().rev().filter(|m| m.role != "system").take(10).collect::<Vec<_>>().into_iter().rev() {
                    let t = m.text.trim();
                    if t.is_empty() { continue; }
                    fallback.push_str(&format!("[{}] {}\n", if m.role == "assistant" { "Kestrel" } else { "Session" }, t.chars().take(420).collect::<String>()));
                }
                fallback
            }
        }
    }

    async fn handle_load_skill(&self, name: &str) -> Result<(String, String), String> {
        let nm = name.trim().to_lowercase();
        if !self.state.config.behavior_cfg().playwright_browser {
            return Err("Kestrel's own Playwright browser feature is turned off. Regular desktop browsers still work. Ask the user to enable “Use Kestrel's own Playwright browser only” in Settings → Behavior → Browser skill first.".into());
        }
        if nm != "browser" {
            return Err(format!("Unknown skill \"{}\". Available skill: browser.", name));
        }
        let installed = crate::browser::is_installed();
        if installed {
            if !self.state.config.behavior_cfg().browser_ready {
                self.state.config.update(&json!({ "behavior": { "browserReady": true } }));
            }
            self.shared.lock().unwrap().loaded_skills.push("browser".into());
            return Ok(("Browser skill loaded".into(), crate::browser::skill_docs().to_string()));
        }
        // Not set up yet: open the animated setup guide and wait for the user.
        let max_steps = self.shared.lock().unwrap().max_steps;
        self.emit("session", "status", json!({
            "status": "input", "step": self.current_step(), "maxSteps": max_steps, "paused": false,
            "note": "Browser setup"
        }));
        crate::events::emit(&self.app, "browser", "setup_open", crate::browser::status());
        self.emit("overlay", "caption", json!({ "text": "This needs a one-time browser download — follow the setup guide.", "ms": 4200 }));
        let ok = self.wait_browser_setup().await;
        if self.is_stop_requested() { return Err("stopped".into()); }
        if ok && crate::browser::is_installed() {
            self.state.config.update(&json!({ "behavior": { "browserReady": true } }));
            self.shared.lock().unwrap().loaded_skills.push("browser".into());
            Ok(("Browser installed and skill loaded".into(), crate::browser::skill_docs().to_string()))
        } else {
            Err("Browser setup was cancelled or not completed. The user needs to finish installing Playwright Chromium before the browser skill can load.".into())
        }
    }

    /// Resolves only when a stop is actually requested. Checking the flag first
    /// avoids lost wakeups, and looping ignores any stale notification permit.
    async fn wait_for_stop(&self) {
        loop {
            if self.is_stop_requested() { return; }
            self.stop_notify.notified().await;
        }
    }

    async fn sleep_interruptible(&self, ms: u64) -> bool {
        if ms == 0 { return !self.is_stop_requested(); }
        tokio::select! {
            _ = tokio::time::sleep(Duration::from_millis(ms)) => {},
            _ = self.wait_for_stop() => {},
        }
        !self.is_stop_requested()
    }

    async fn wait_while_paused(&self) {
        loop {
            if self.is_stop_requested() { return; }
            if !self.is_paused() { return; }
            tokio::select! {
                _ = self.resume_notify.notified() => {},
                _ = self.wait_for_stop() => {},
                _ = tokio::time::sleep(Duration::from_millis(120)) => {},
            }
        }
    }

    async fn wait_handoff(&self) -> String {
        let rx = {
            let mut sh = self.shared.lock().unwrap();
            let (tx, rx) = oneshot::channel();
            sh.handoff_tx = Some(tx);
            rx
        };
        tokio::select! {
            r = rx => r.unwrap_or_else(|_| "stop".into()),
            _ = self.wait_for_stop() => "stop".into(),
        }
    }

    async fn wait_review(&self) -> bool {
        let rx = {
            let mut sh = self.shared.lock().unwrap();
            let (tx, rx) = oneshot::channel();
            sh.review_tx = Some(tx);
            rx
        };
        tokio::select! {
            r = rx => r.unwrap_or(false),
            _ = self.wait_for_stop() => false,
        }
    }

    async fn wait_question(&self) -> String {
        let rx = {
            let mut sh = self.shared.lock().unwrap();
            let (tx, rx) = oneshot::channel();
            sh.question_tx = Some(tx);
            rx
        };
        tokio::select! {
            r = rx => r.unwrap_or_default(),
            _ = self.wait_for_stop() => String::new(),
        }
    }

    /* ---------------------------- Hidden captures ---------------------------- */

    async fn capture_hidden(&self) -> Result<capture::Frame, String> {
        if self.state.capture_excluded {
            // KWin excludes the overlay/dock from ScreenShot2 captures, so we
            // never hide them while the AI takes a screenshot.
            return capture::capture_screen().await;
        }
        // RAII guard guarantees restore even if the capture future is dropped.
        struct Guard<'a>(&'a AppState);
        impl<'a> Drop for Guard<'a> {
            fn drop(&mut self) { self.0.end_capture(); }
        }
        let _guard = {
            self.state.begin_capture();
            Guard(&self.state)
        };
        tokio::time::sleep(Duration::from_millis(95)).await;
        let res = capture::capture_screen().await;
        drop(_guard);
        tokio::time::sleep(Duration::from_millis(16)).await;
        res
    }

    /* --------------------------------- Chat --------------------------------- */

    async fn chat_with_retry(&self, rt: &Runtime, messages: &Vec<ChatMessage>, step: u32) -> Result<String, ProviderError> {
        for attempt in 0..2 {
            let res = tokio::select! {
                r = providers::chat(rt, messages) => r,
                _ = self.wait_for_stop() => return Err(ProviderError { message: "stopped".into(), hint: String::new(), status: 0, retryable: false }),
            };
            match res {
                Ok(text) => return Ok(text),
                Err(e) => {
                    if self.is_stop_requested() { return Err(e); }
                    if attempt == 0 && e.retryable {
                        let max_steps = self.shared.lock().unwrap().max_steps;
                        let paused = self.shared.lock().unwrap().paused;
                        self.emit("session", "status", json!({ "status": "thinking", "step": step, "maxSteps": max_steps, "paused": paused, "note": "Retrying…" }));
                        self.sleep_interruptible(1400).await;
                        continue;
                    }
                    return Err(e);
                }
            }
        }
        Err(ProviderError { message: "The model request was interrupted.".into(), hint: "Try again, or pick a faster model.".into(), status: 0, retryable: false })
    }

    /* ------------------------------ Real run loop ---------------------------- */

    async fn run_inner(self: &Arc<Self>, goal: String) {
        let behavior = self.state.config.behavior_cfg();
        let max_steps = behavior.max_steps.max(1);
        let speed = Speed::for_speed(&behavior.speed);
        let rt = match self.state.config.runtime_with(None, None) {
            Ok(r) => r,
            Err(e) => { self.failed(e, String::new()); return; }
        };
        let voice = self.state.config.voice_cfg();
        {
            let mut sh = self.shared.lock().unwrap();
            sh.max_steps = max_steps;
        }
        self.emit("session", "start", json!({
            "goal": goal,
            "provider": rt.label,
            "providerId": rt.id,
            "model": rt.model,
            "demo": false,
            "backend": input::backend_name(),
            "ocr": ocr::tesseract_available(),
            "maxSteps": max_steps
        }));
        self.set_status("thinking", 0);

        let custom_prompt = behavior.system_prompt.trim();
        let mut effective_prompt = if custom_prompt.is_empty() {
            system_prompt(behavior.experimental_bash, behavior.experimental_mouse_code, behavior.playwright_browser)
        } else {
            custom_prompt.to_string()
        };
        if custom_prompt.is_empty() == false {
            if behavior.experimental_bash && !effective_prompt.contains("\"type\":\"bash\"") {
                effective_prompt.push_str("\n\nACTIONS:\n- ");
                effective_prompt.push_str(crate::prompt::bash_docs());
                effective_prompt.push_str("\n");
            }
            if behavior.playwright_browser && !effective_prompt.contains("load_skill") {
                effective_prompt.push_str("\n\n- {\"type\":\"load_skill\",\"name\":\"browser\"}  load the Browser skill before any web/website/browser task. It unlocks DOM-based browser tools for Kestrel's own managed Chromium. System browsers and URL opens are disabled in this mode.\n");
            }
            if behavior.experimental_mouse_code && !effective_prompt.contains("\"type\":\"mouse_code\"") {
                effective_prompt.push_str("\n\n- {\"type\":\"mouse_code\",\"code\":\"import turtle...\"}  EXPERIMENTAL turtle painter: writes Python turtle code where the turtle is the real mouse and draws circles/squares/etc by dragging.\n\n");
                effective_prompt.push_str(crate::prompt::mouse_code_docs());
            }
        }
        let mut history: Vec<ChatMessage> = vec![
            ChatMessage::system(effective_prompt.clone()),
            ChatMessage::user(build_task_message(&goal)),
        ];

        let mut recent_loop: VecDeque<(String, String)> = VecDeque::new();
        let mut loop_blocks: u32 = 0;
        let mut step: u32 = 0;
        let mut budget_end: u32 = max_steps;
        'run: loop {
            step += 1;
            if step > budget_end {
                let max_steps_now = self.shared.lock().unwrap().max_steps;
                {
                    let mut sh = self.shared.lock().unwrap();
                    sh.status = "limit".into();
                }
                self.emit("session", "limit", json!({ "step": max_steps_now, "maxSteps": max_steps_now }));
                self.emit("overlay", "caption", json!({ "text": "I've reached the step limit. I can compact what we've done and keep going if you'd like.", "ms": 4500 }));
                let decision = self.wait_limit_decision().await;
                if self.is_stop_requested() || decision != "continue" {
                    self.finish_stopped(step.saturating_sub(1));
                    return;
                }
                self.emit("session", "compacting", json!({ "step": step.saturating_sub(1), "maxSteps": max_steps_now }));
                self.emit("overlay", "caption", json!({ "text": "Compacting the session so far — the system prompt stays untouched…", "ms": 4200 }));
                let summary = self.summarize_for_continue(&rt, &history, step.saturating_sub(1)).await;
                if self.is_stop_requested() { self.finish_stopped(step.saturating_sub(1)); return; }
                // Keep the EXACT system prompt, compact only session context.
                let sys = history.first().filter(|m| m.role == "system").cloned()
                    .unwrap_or_else(|| ChatMessage::system(effective_prompt.clone()));
                history.clear();
                history.push(sys);
                history.push(ChatMessage::user(format!(
                    "CONTINUED SESSION — compacted context from previous work. The original system prompt is unchanged. Summary of everything done so far:\n\n{}\n\nContinue from where you left off. Do not repeat completed steps; re-check the current screen and continue the original task.",
                    summary
                )));
                trim_history(&mut history);
                recent_loop.clear();
                loop_blocks = 0;
                step = 0;
                budget_end = max_steps_now.max(1);
                self.emit("session", "compact_progress", json!({
                    "percent": 100, "stage": "Compacted — ready to continue",
                    "detail": "Session context compressed into one summary · system prompt untouched"
                }));
                self.emit("session", "compacted", json!({ "summary": summary, "step": 0, "maxSteps": max_steps_now }));
                self.emit("overlay", "caption", json!({ "text": "Picked up where I left off.", "ms": 2800 }));
                continue 'run;
            }
            {
                let mut sh = self.shared.lock().unwrap();
                sh.step = step;
            }
            if self.is_stop_requested() { self.finish_stopped(step.saturating_sub(1)); return; }
            self.wait_while_paused().await;
            self.drain_steering(&mut history);
            if self.is_stop_requested() { self.finish_stopped(step.saturating_sub(1)); return; }

            self.set_status("thinking", step);

            let frame_res = self.capture_hidden().await;
            let frame = match frame_res {
                Ok(f) => f,
                Err(e) => {
                    self.failed(format!("Screen capture failed. {}", e), "Install grim (Wayland) or ImageMagick/ffmpeg (X11), or grant screen recording permission.".into());
                    return;
                }
            };

            let ocr_langs = behavior.ocr_languages.clone();
            let ocr_jpeg = frame.jpeg.clone();
            let (ocr_w, ocr_h) = (frame.width, frame.height);
            let ocr_handle = tokio::spawn(async move {
                ocr::run_ocr_lang(ocr_jpeg, ocr_w, ocr_h, &ocr_langs).await
            });
            let grid_jpeg = frame.jpeg.clone();
            let grid_handle = tokio::task::spawn_blocking(move || {
                crate::grid::grid_overlay_base64(&grid_jpeg, crate::grid::GRID_COLS, crate::grid::GRID_ROWS)
            });
            let title = tokio::task::spawn_blocking(input::get_active_window_title).await.unwrap_or_default();

            if behavior.show_view {
                let thumb = capture::make_thumbnail_data_url(&frame.jpeg, 440);
                self.emit("session", "frame", json!({
                    "step": step, "image": thumb, "title": title, "ocrAvailable": ocr::tesseract_available()
                }));
            }

            let ocr_result = ocr_handle.await.unwrap_or_default();
            let grid_b64 = grid_handle.await.ok().flatten();
            // Grid-only clicking: no set-of-marks image/list anymore.
            let marks: Vec<crate::grid::Mark> = Vec::new();
            let marks_b64: Option<String> = None;
            let ocr_hint = if ocr_result.available && !ocr_result.text.trim().is_empty() {
                let snippet: String = ocr_result.text.chars().take(1100).collect();
                format!("\nVisible OCR text (click_text fallback): {}", snippet)
            } else {
                String::new()
            };
            let marks_hint = if marks_b64.is_some() && !marks.is_empty() {
                let list = marks.iter().take(28)
                    .map(|m| format!("[{}] \"{}\"", m.id, m.text.chars().take(28).collect::<String>()))
                    .collect::<Vec<_>>()
                    .join("; ");
                let list: String = list.chars().take(1400).collect();
                format!("\nNumbered targets on Image 2 (use click_mark with the id): {}", list)
            } else {
                String::new()
            };

            strip_old_images(&mut history, 1);
            let title_note = if title.is_empty() { "unknown".to_string() } else { format!("\"{}\"", title.chars().take(120).collect::<String>()) };
            let mut msg_images = vec![("image/jpeg".to_string(), frame.base64.clone())];
            let mut img_no = 2;
            let mut img_notes: Vec<String> = vec!["Image 1 is the clean screenshot.".to_string()];
            if let Some(marks_img) = marks_b64 {
                msg_images.push(("image/jpeg".to_string(), marks_img));
                img_notes.push(format!("Image {} is the same screen with numbered boxes on visible text/controls — use click_mark with a number.", img_no));
                img_no += 1;
            }
            if let Some(grid) = grid_b64 {
                msg_images.push(("image/jpeg".to_string(), grid));
                img_notes.push(format!("Image {} is the same screen with a numbered {}×{} grid (cells 1–{}) for icons/images/unmarked controls — use click_grid with a cell number instead of guessing coordinates.", img_no, crate::grid::GRID_COLS, crate::grid::GRID_ROWS, crate::grid::GRID_COLS * crate::grid::GRID_ROWS));
            }
            let grid_note = img_notes.join(" ");
            history.push(ChatMessage::user_with_images(
                format!("Step {}. Active window title: {}. {}{}{} Base your next action on the screenshots.", step, title_note, grid_note, marks_hint, ocr_hint),
                msg_images,
            ));
            trim_history(&mut history);

            let raw = match self.chat_with_retry(&rt, &history, step).await {
                Ok(t) => t,
                Err(e) => {
                    if self.is_stop_requested() { self.finish_stopped(step); }
                    else { self.failed(e.message, e.hint); }
                    return;
                }
            };
            if self.is_stop_requested() { self.finish_stopped(step); return; }

            history.push(ChatMessage::assistant(raw.clone()));
            let parsed: Parsed = match actions::parse_model_text(&raw) {
                Ok(p) => p,
                Err(err) => {
                    self.emit("session", "plan", json!({ "step": step, "thought": "", "say": "", "action": null, "annotation": null, "error": err }));
                    history.push(ChatMessage::user(format!("Your last reply was not usable: {}. Reply with ONLY one JSON object in the required shape.", err)));
                    self.emit("session", "result", json!({ "step": step, "summary": "Reply wasn't valid JSON — asking again", "ok": false }));
                    self.sleep_interruptible(speed.between).await;
                    continue;
                }
            };

            let mut action = parsed.action;
            let model_annotations = parsed.annotations;
            let mut annotation = model_annotations.first().cloned();
            let thought = parsed.thought;
            let say = parsed.say;
            let original_action = action.clone();

            self.wait_while_paused().await;
            if self.drain_steering(&mut history) {
                // User steered while paused: throw away the stale model reply and
                // ask the model again with the new guidance and a fresh frame.
                if self.is_stop_requested() { self.finish_stopped(step); return; }
                self.emit("session", "result", json!({ "step": step, "summary": "Paused — steering received, re-planning", "ok": true }));
                self.sleep_interruptible(speed.between).await;
                continue;
            }
            if self.is_stop_requested() { self.finish_stopped(step); return; }

            let atype = action.get("type").and_then(|v| v.as_str()).unwrap_or("").to_string();

            let caption = if !say.is_empty() { say.clone() } else if voice.narrate { thought.clone() } else { String::new() };
            if !caption.is_empty() && atype != "done" {
                let ms = (2200 + caption.chars().count() as u64 * 45).min(7000);
                self.emit("overlay", "caption", json!({ "text": caption, "ms": ms }));
            }
            if voice.speak {
                let spoken = if !say.is_empty() { say.clone() } else if voice.narrate { thought.clone() } else { String::new() };
                if !spoken.is_empty() && atype != "wait" && atype != "scroll" {
                    self.state.speaker.say(self.state.config.clone(), spoken);
                }
            }

            let pre_type = action.get("type").and_then(|v| v.as_str()).unwrap_or("").to_string();
            if pre_type == "load_skill" {
                let name = action.get("name").and_then(|v| v.as_str()).unwrap_or("").to_string();
                let friendly = friendly_intent(&say, &thought, &action, &original_action);
                self.emit("session", "plan", json!({
                    "step": step, "thought": thought, "say": say,
                    "action": original_action, "annotation": annotation, "label": friendly
                }));
                self.set_status("acting", step);
                match self.handle_load_skill(&name).await {
                    Ok((summary, docs)) => {
                        history.push(ChatMessage::user(format!("Skill \"{}\" is loaded. Follow these skill instructions and use its tools:\n\n{}", name, docs)));
                        self.emit("session", "result", json!({ "step": step, "summary": summary, "friendly": friendly, "ok": true, "action": original_action }));
                        self.emit("overlay", "caption", json!({ "text": "Browser ready — I can use it directly now.", "ms": 2800 }));
                    }
                    Err(reason) => {
                        if reason == "stopped" { self.finish_stopped(step); return; }
                        let user_reason = friendly_failure(&reason, &friendly);
                        self.emit("session", "result", json!({ "step": step, "summary": user_reason, "friendly": user_reason, "ok": false, "action": original_action }));
                        history.push(ChatMessage::user(format!("load_skill failed: {}", reason)));
                    }
                }
                self.sleep_interruptible(speed.between.max(300)).await;
                continue;
            }

            let mut label = actions::human_action_label(&original_action);
            let mut failure: Option<(String, String)> = None; // (result summary, history feedback)

            // Resolve text-target clicks against the OCR boxes of this exact frame,
            // and snap guessed coordinate clicks to nearby OCR text.
            let action_type = action.get("type").and_then(|v| v.as_str()).unwrap_or("").to_string();
            if matches!(action_type.as_str(), "click_mark" | "click_text") {
                let reason = "Direct text clicking is disabled — I only click with the grid.";
                let feedback = format!(
                    "{} and {} are disabled. You must click using click_grid with the printed cell number from the grid image. Find the target on Image 2 and reply with click_grid.",
                    action_type, action_type
                );
                failure = Some((reason.to_string(), feedback));
            } else if action_type == "click_mark" {
                let mark_id = action.get("mark").and_then(|v| v.as_i64()).unwrap_or(0);
                let button = action.get("button").and_then(|v| v.as_str()).unwrap_or("left").to_string();
                match marks.iter().find(|m| m.id as i64 == mark_id) {
                    Some(m) => {
                        let matched = m.text.clone();
                        let double = action.get("double").and_then(|v| v.as_bool()).unwrap_or(false);
                        action = json!({
                            "type": if double { "double_click" } else if button == "right" { "right_click" } else { "click" },
                            "x": m.cx, "y": m.cy, "button": button,
                            "text": matched, "matchedText": matched, "resolvedFrom": "mark"
                        });
                        label = format!("Click “{}”", matched.chars().take(34).collect::<String>());
                    }
                    None => {
                        let avail = if marks.is_empty() {
                            "No numbered marks are available on this frame.".to_string()
                        } else {
                            format!("Available marks: {}", marks.iter().map(|m| format!("[{}] \"{}\"", m.id, m.text.chars().take(24).collect::<String>())).collect::<Vec<_>>().join("; "))
                        };
                        let reason = format!("I couldn't find mark {} on screen.", mark_id);
                        let feedback = format!("click_mark failed: no mark with id {}. {}. Use a valid mark id from the list, click_text, or click_grid.", mark_id, avail);
                        failure = Some((reason, feedback));
                    }
                }
            } else if action_type == "click_text" {
                let query = action.get("text").and_then(|v| v.as_str()).unwrap_or("").to_string();
                let occurrence = action.get("occurrence").and_then(|v| v.as_u64()).map(|n| n as usize);
                let button = action.get("button").and_then(|v| v.as_str()).unwrap_or("left").to_string();
                match ocr::find_text(&ocr_result.words, &query, occurrence) {
                    Some(m) => {
                        let matched = m.text.clone();
                        let double = action.get("double").and_then(|v| v.as_bool()).unwrap_or(false);
                        action = json!({
                            "type": if double { "double_click" } else if button == "right" { "right_click" } else { "click" },
                            "x": m.cx, "y": m.cy, "button": button,
                            "text": query, "matchedText": matched, "resolvedFrom": "click_text"
                        });
                        label = format!("Click “{}”", matched.chars().take(34).collect::<String>());
                    }
                    None => {
                        let reason = if !ocr_result.available {
                            crate::theme::t("session.click_text_no_ocr", "Text search needs Tesseract OCR, which isn't available. Use click_mark or click_grid instead.")
                        } else {
                            crate::theme::tf("session.click_text_not_found", "I couldn't find “{text}” on screen. Check the numbered targets, use click_mark, or pick a grid cell with click_grid.", &[("text", query.clone())])
                        };
                        let visible: String = ocr_result.text.chars().take(600).collect();
                        let feedback = format!(
                            "click_text failed: no on-screen text matched “{}”. {}{}",
                            query, reason,
                            if visible.is_empty() { String::new() } else { format!(" Visible OCR text: {}", visible) }
                        );
                        failure = Some((reason, feedback));
                    }
                }
            } else if action_type == "click_grid" {
                match self.resolve_grid_click(&rt, &mut history, step, &frame.jpeg, &action, &ocr_result.words).await {
                    Ok((final_action, ann, matched)) => {
                        action = final_action;
                        if annotation.is_none() { annotation = ann; }
                        label = format!("Click “{}”", matched);
                    }
                    Err(reason) => {
                        let reason = if reason == "stopped" {
                            self.finish_stopped(step);
                            return;
                        } else { reason };
                        let feedback = format!("click_grid verification failed: {}. Pick a different grid cell from the grid image, use click_mark/click_text if available, or cancel.", reason);
                        failure = Some((reason, feedback));
                    }
                }
            } else if ["click", "double_click", "right_click"].contains(&action_type.as_str()) {
                let x = Self::get_num(&action, "x");
                let y = Self::get_num(&action, "y");
                let ann_label = annotation.as_ref()
                    .and_then(|a| a.get("label"))
                    .and_then(|v| v.as_str())
                    .map(|s| s.trim().to_string())
                    .filter(|s| !s.is_empty());
                let snapped = ocr::snap_click(&ocr_result.words, x, y)
                    .or_else(|| ann_label.as_deref().and_then(|lbl| ocr::find_text(&ocr_result.words, lbl, None)));
                if let Some(m) = snapped {
                    if let Some(o) = action.as_object_mut() {
                        o.insert("x".into(), json!(m.cx));
                        o.insert("y".into(), json!(m.cy));
                        o.insert("matchedText".into(), json!(m.text));
                        o.insert("resolvedFrom".into(), json!("ocr_snap"));
                    }
                    label = format!("Click “{}”", m.text.chars().take(34).collect::<String>());
                } else {
                    // Raw coordinate clicks are not trusted directly: seed the grid
                    // verifier with the cell containing the guessed point so the model
                    // must confirm visually in the sub/micro grids.
                    let col = ((x / 1000.0) * crate::grid::GRID_COLS as f64).floor()
                        .clamp(0.0, (crate::grid::GRID_COLS - 1) as f64) as i64;
                    let row = ((y / 1000.0) * crate::grid::GRID_ROWS as f64).floor()
                        .clamp(0.0, (crate::grid::GRID_ROWS - 1) as f64) as i64;
                    let cell = row * crate::grid::GRID_COLS as i64 + col + 1;
                    let button = if action_type == "right_click" { "right".to_string() } else {
                        action.get("button").and_then(|v| v.as_str()).unwrap_or("left").to_string()
                    };
                    let grid_action = json!({
                        "type": "click_grid", "cell": cell, "button": button,
                        "double": action_type == "double_click"
                    });
                    match self.resolve_grid_click(&rt, &mut history, step, &frame.jpeg, &grid_action, &ocr_result.words).await {
                        Ok((final_action, ann, matched)) => {
                            action = final_action;
                            if annotation.is_none() { annotation = ann; }
                            label = format!("Click “{}”", matched);
                        }
                        Err(reason) => {
                            if reason == "stopped" {
                                self.finish_stopped(step);
                                return;
                            }
                            let reason_msg = if reason.is_empty() { "grid verification failed".to_string() } else { reason.clone() };
                            let feedback = format!(
                                "Raw coordinate clicks are not offered. I used ({:.0},{:.0}) only as a hint for grid cell {}, then asked you to verify it, but verification failed: {}. Use click_mark, click_text, or click_grid with the printed cell number from the grid image — do not calculate coordinates first.",
                                x, y, cell, reason_msg
                            );
                            failure = Some((reason_msg, feedback));
                        }
                    }
                }
            }

            let friendly = friendly_intent(&say, &thought, &action, &original_action);
            self.emit("session", "plan", json!({
                "step": step, "thought": thought, "say": say,
                "action": original_action, "annotation": annotation, "label": friendly
            }));

            if let Some((reason, feedback)) = failure {
                let user_reason = friendly_failure(&reason, &friendly);
                self.emit("session", "result", json!({
                    "step": step, "summary": user_reason, "friendly": user_reason, "ok": false, "action": original_action
                }));
                history.push(ChatMessage::user(feedback));
                self.emit("overlay", "caption", json!({ "text": user_reason, "ms": 3200 }));
                self.sleep_interruptible(speed.between.max(450)).await;
                continue;
            }
            let atype = action.get("type").and_then(|v| v.as_str()).unwrap_or("").to_string();

            // Loop breaker: the same action on the same unchanged screen is
            // rejected instead of repeated; after several blocks, pause so the
            // user can steer.
            let loop_exempt = matches!(atype.as_str(), "done" | "handoff" | "ask_user" | "quit" | "whiteboard" | "whiteboard_close" | "wait" | "clear_overlay");
            if !loop_exempt {
                let state_sig = frame_signature(&frame.jpeg, &ocr_result.text, &title);
                let action_sig = loop_action_sig(&action);
                let prior = recent_loop.iter().filter(|(a, st)| a == &action_sig && st == &state_sig).count();
                if prior >= 1 {
                    loop_blocks += 1;
                    let reason = "That didn’t change anything — trying a different approach.";
                    self.emit("session", "result", json!({
                        "step": step, "summary": reason, "friendly": reason, "ok": false, "action": original_action
                    }));
                    history.push(ChatMessage::user(format!(
                        "LOOP DETECTED: You already tried this exact action on this exact unchanged screen and it did nothing. It is blocked. Do NOT repeat it or reuse the same grid coordinate/target. Forget it and choose a genuinely different approach: another visible target, a different grid cell/spot, scroll, go back, use a keyboard shortcut, or ask/hand off if truly blocked. Describe your new intent in user-friendly words."
                    )));
                    self.emit("overlay", "caption", json!({ "text": reason, "ms": 3000 }));
                    if loop_blocks >= 3 {
                        loop_blocks = 0;
                        recent_loop.clear();
                        self.emit("overlay", "caption", json!({ "text": "I noticed I was repeating myself — pausing so you can steer me.", "ms": 4200 }));
                        self.pause("loop");
                        self.wait_while_paused().await;
                        if self.is_stop_requested() { self.finish_stopped(step); return; }
                        self.drain_steering(&mut history);
                        if self.is_stop_requested() { self.finish_stopped(step); return; }
                    } else {
                        self.sleep_interruptible(speed.between.max(400)).await;
                    }
                    continue;
                }
                if prior == 0 { loop_blocks = 0; }
                recent_loop.push_back((action_sig, state_sig));
                while recent_loop.len() > 12 { recent_loop.pop_front(); }
            }

            // Emit all on-screen annotations from the model (can be several);
            // handoff/ask checkouts keep them visible while the human works.
            if !model_annotations.is_empty() {
                let sticky = matches!(atype.as_str(), "handoff" | "ask_user");
                for a in &model_annotations {
                    let mut ann = a.clone();
                    if sticky {
                        if let Some(o) = ann.as_object_mut() {
                            if !o.contains_key("tone") { o.insert("tone".into(), json!("warn")); }
                        }
                    }
                    self.emit("overlay", "annotation", json!({ "annotation": ann }));
                }
                if behavior.motion { tokio::time::sleep(Duration::from_millis(60)).await; }
            }

            match atype.as_str() {
                "done" => {
                    let summary = action.get("summary").and_then(|v| v.as_str()).unwrap_or("Done.").to_string();
                    self.emit("overlay", "caption", json!({ "text": summary, "ms": 6500 }));
                    if voice.speak { self.state.speaker.say(self.state.config.clone(), summary.clone()); }
                    self.emit("session", "done", json!({ "summary": summary, "steps": [], "step": step }));
                    self.set_status("done", step);
                    return;
                }
                "handoff" => {
                    let reason = action.get("reason").and_then(|v| v.as_str()).unwrap_or("This part needs a human.").to_string();
                    let check = Verdict {
                        verdict: "handoff".into(), category: Some("handoff".into()), label: Some("Needs you".into()),
                        reason: Some(reason), evidence: Some("Kestrel paused for you".into()), region: None, phrase: None,
                    };
                    self.enter_handoff(check, step, VerifyKind::None).await;
                    if self.is_stop_requested() { self.finish_stopped(step); return; }
                    history.push(ChatMessage::user("The human took over that step and told you to continue. Look at the new screenshot: if the sensitive screen is gone, continue the task; otherwise do not act on it and hand off again."));
                    self.emit("overlay", "clear", json!({ "keepPointer": true }));
                    self.sleep_interruptible(speed.between).await;
                    continue;
                }
                "ask_user" => {
                    let q = action.get("question").and_then(|v| v.as_str()).unwrap_or("What should I do?").to_string();
                    let answer = self.enter_question(&q, step).await;
                    if self.is_stop_requested() { self.finish_stopped(step); return; }
                    history.push(ChatMessage::user(format!("The user answered your question: {}\nContinue the task using this answer.", answer)));
                    self.emit("overlay", "clear", json!({ "keepPointer": true }));
                    self.sleep_interruptible(speed.between).await;
                    continue;
                }
                _ => {}
            }

            /* ---- deterministic local safety checks on the CURRENT frame ---- */
            let ctx_scan = safety::scan_context(&ocr_result, &title);
            if ctx_scan.verdict == "handoff" {
                let resumed = self.enter_handoff(ctx_scan.clone(), step, VerifyKind::Real).await;
                if self.is_stop_requested() { self.finish_stopped(step); return; }
                if !resumed { self.finish_stopped(step); return; }
                history.push(ChatMessage::user(format!(
                    "The human took over the sensitive step ({}) and finished it. Do not repeat that step. Continue the original task from the next screenshot.",
                    ctx_scan.label.clone().unwrap_or_default()
                )));
                self.emit("overlay", "clear", json!({ "keepPointer": true }));
                self.sleep_interruptible(speed.between).await;
                continue;
            }

            let safety_cfg = self.state.config.safety_cfg();
            let last_click = self.shared.lock().unwrap().last_click;
            let action_check = safety::check_action(&action, &ocr_result, last_click, safety_cfg.confirm_risky);
            if action_check.verdict == "handoff" {
                let resumed = self.enter_handoff(action_check.clone(), step, VerifyKind::Real).await;
                if self.is_stop_requested() { self.finish_stopped(step); return; }
                if !resumed { self.finish_stopped(step); return; }
                history.push(ChatMessage::user(format!(
                    "The human took over the sensitive step ({}) and finished it. Do not repeat that action. Continue the original task from the next screenshot.",
                    action_check.label.clone().unwrap_or_default()
                )));
                self.emit("overlay", "clear", json!({ "keepPointer": true }));
                self.sleep_interruptible(speed.between).await;
                continue;
            }

            if action_check.verdict == "review" {
                let approved = self.enter_review(&action_check, &action, step).await;
                if self.is_stop_requested() { self.finish_stopped(step); return; }
                if !approved {
                    let reason = action_check.reason.clone().unwrap_or_default();
                    self.emit("session", "result", json!({ "step": step, "summary": format!("Skipped: {}", reason), "ok": false }));
                    history.push(ChatMessage::user(format!("The user DECLINED this action: {}. Do not retry it. Find another way, ask the user, or hand off.", reason)));
                    self.emit("overlay", "clear", json!({ "keepPointer": true }));
                    self.sleep_interruptible(speed.between).await;
                    continue;
                }
                history.push(ChatMessage::user(format!("The user approved this action: {}.", action_check.label.clone().unwrap_or_default())));
            }

            /* ---- act ---- */
            self.set_status("acting", step);
            let result = self.perform_action(&action, annotation.as_ref(), &speed, &behavior, &friendly).await;
            let friendly_summary = if result.ok { friendly.clone() } else { friendly_failure(&result.summary, &friendly) };
            self.emit("session", "result", json!({
                "step": step, "summary": result.summary, "friendly": friendly_summary, "ok": result.ok, "action": action
            }));
            let snap_note = if action.get("resolvedFrom").and_then(|v| v.as_str()) == Some("ocr_snap") {
                " Kestrel snapped your guessed point to the nearby OCR text; prefer click_text with an exact visible label next time."
            } else if action.get("resolvedFrom").and_then(|v| v.as_str()) == Some("grid") {
                " If nothing changed on screen, that grid cell/point was wrong: forget that grid space, re-check the fresh grid image, and pick a different cell/sub-cell/micro-cell instead of repeating it."
            } else { "" };
            history.push(ChatMessage::user(format!(
                "Step {} was executed: {}{}.{} Look at the new screenshot and continue.",
                step,
                result.summary,
                if result.ok { String::new() } else { format!(" (failed: {})", result.error.clone().unwrap_or_default()) },
                snap_note
            )));
            trim_history(&mut history);
            if self.is_stop_requested() { self.finish_stopped(step); return; }
            self.wait_while_paused().await;
            self.drain_steering(&mut history);
            if self.is_stop_requested() { self.finish_stopped(step); return; }
            let settle = result.wait_ms.unwrap_or(speed.settle);
            self.sleep_interruptible(settle).await;
        }
    }

    /* ------------------------------- Handoff -------------------------------- */

    async fn enter_handoff(&self, check_in: Verdict, step: u32, verify: VerifyKind) -> bool {
        self.state.speaker.stop();
        {
            let mut sh = self.shared.lock().unwrap();
            sh.status = "handoff".into();
            sh.paused = false;
        }
        let mut check = check_in.clone();
        let speak = self.state.config.voice_cfg().speak;
        let max_steps = self.shared.lock().unwrap().max_steps;

        self.emit("overlay", "banner", json!({ "kind": "handoff", "text": crate::theme::t("overlay.handoff_title", "Your turn"), "sub": check.label.clone().unwrap_or_else(|| crate::theme::t("gates.handoff.default_label", "Needs you")) }));
        if let Some(r) = &check.region {
            self.emit("overlay", "annotation", json!({ "annotation": {
                "type": "box", "x": r.x, "y": r.y, "w": r.w, "h": r.h,
                "label": check.label.clone().unwrap_or_else(|| "Your turn".into()), "tone": "warn"
            }}));
        }
        self.emit("session", "status", json!({ "status": "handoff", "step": step, "maxSteps": max_steps, "paused": false }));
        let mut payload = verdict_payload(&check);
        if let Some(o) = payload.as_object_mut() {
            o.insert("step".into(), json!(step));
            o.insert("phase".into(), json!("awaiting"));
        }
        self.emit("session", "handoff", payload);
        if speak { self.state.speaker.say(self.state.config.clone(), crate::theme::t("overlay.caption_stop", "I'll stop here — this part is yours.")); }

        loop {
            let decision = self.wait_handoff().await;
            if self.is_stop_requested() || decision == "end" || decision == "stop" {
                self.shared.lock().unwrap().stop_requested = true;
                self.emit("session", "resolved", json!({}));
                self.emit("overlay", "banner", json!({ "kind": null }));
                return false;
            }
            if decision == "takeover" {
                let mut p = verdict_payload(&check);
                if let Some(o) = p.as_object_mut() {
                    o.insert("step".into(), json!(step));
                    o.insert("phase".into(), json!("human"));
                }
                self.emit("session", "handoff", p);
                self.emit("overlay", "banner", json!({
                    "kind": "turn", "text": crate::theme::t("overlay.handoff_title", "Your turn"),
                    "sub": crate::theme::t("overlay.handoff_takeover", "Take your time. Press “I’ve finished” when it’s done.")
                }));
                continue;
            }
            if decision == "resume" {
                let mut verified = true;
                match verify {
                    VerifyKind::None => {}
                    VerifyKind::Real => {
                        self.emit("overlay", "banner", json!({ "kind": null }));
                        self.emit("session", "status", json!({ "status": "thinking", "step": step, "maxSteps": max_steps, "paused": false, "note": "Checking the screen…" }));
                        let cap = self.capture_hidden().await;
                        if let Ok(f) = cap {
                            let langs = self.state.config.behavior_cfg().ocr_languages;
                            let o = ocr::run_ocr_lang(f.jpeg.clone(), f.width, f.height, &langs).await;
                            let t = tokio::task::spawn_blocking(input::get_active_window_title).await.unwrap_or_default();
                            let s2 = safety::scan_context(&o, &t);
                            if s2.verdict == "handoff" {
                                verified = false;
                                let mut c2 = s2;
                                c2.reason = Some(crate::theme::t("safety.still_payment", "It still looks like a checkout or payment screen. Finish it yourself, or end the task. Kestrel will not act until it's clear."));
                                check = c2;
                            }
                        }
                    }
                    VerifyKind::Demo => {
                        let cleared = self.state.demo.is_checkout_cleared(&self.app).await;
                        if !cleared {
                            verified = false;
                            check.reason = Some(crate::theme::t("safety.demo_still_checkout", "The checkout page is still up. Kestrel will not touch it — finish the order yourself, or end the task."));
                        }
                    }
                }
                if !verified {
                    let mut p = verdict_payload(&check);
                    if let Some(o) = p.as_object_mut() {
                        o.insert("step".into(), json!(step));
                        o.insert("phase".into(), json!("awaiting"));
                        o.insert("recheck".into(), json!(true));
                    }
                    self.emit("session", "handoff", p);
                    self.emit("session", "status", json!({ "status": "handoff", "step": step, "maxSteps": max_steps, "paused": false }));
                    self.emit("overlay", "banner", json!({
                        "kind": "handoff", "text": crate::theme::t("overlay.handoff_still", "Still your turn"),
                        "sub": check.label.clone().unwrap_or_else(|| crate::theme::t("gates.handoff.default_label", "Needs you"))
                    }));
                    if let Some(r) = &check.region {
                        self.emit("overlay", "annotation", json!({ "annotation": {
                            "type": "box", "x": r.x, "y": r.y, "w": r.w, "h": r.h,
                            "label": check.label.clone().unwrap_or_else(|| "Your turn".into()), "tone": "warn"
                        }}));
                    }
                    if speak { self.state.speaker.say(self.state.config.clone(), crate::theme::t("overlay.caption_still", "It still looks like a payment screen. I'll stay right here.")); }
                    continue;
                }
                self.emit("overlay", "banner", json!({ "kind": null }));
                self.emit("session", "resolved", json!({}));
                if speak { self.state.speaker.say(self.state.config.clone(), crate::theme::t("overlay.caption_resume", "Thanks — picking it back up.")); }
                return true;
            }
        }
    }

    async fn enter_review(&self, check: &Verdict, action: &Value, step: u32) -> bool {
        let speak = self.state.config.voice_cfg().speak;
        let max_steps = self.shared.lock().unwrap().max_steps;
        self.set_status("review", step);
        let mut payload = verdict_payload(check);
        if let Some(o) = payload.as_object_mut() {
            o.insert("action".into(), action.clone());
            o.insert("step".into(), json!(step));
            o.insert("label".into(), json!(actions::human_action_label(action)));
            o.insert("reason".into(), json!(check.reason.clone().unwrap_or_default()));
        }
        self.emit("session", "review", payload);
        if let Some(r) = &check.region {
            self.emit("overlay", "annotation", json!({ "annotation": {
                "type": "box", "x": r.x, "y": r.y, "w": r.w, "h": r.h,
                "label": check.label.clone().unwrap_or_default(), "tone": "warn"
            }}));
        }
        self.emit("overlay", "banner", json!({ "kind": "review", "text": crate::theme::t("overlay.review_title", "Your call"), "sub": check.reason.clone().unwrap_or_default() }));
        if speak { self.state.speaker.say(self.state.config.clone(), crate::theme::t("overlay.caption_review", "I need your go-ahead for this one.")); }
        let _ = max_steps;
        let approved = self.wait_review().await;
        self.emit("overlay", "banner", json!({ "kind": null }));
        self.emit("session", "resolved", json!({}));
        approved
    }

    async fn enter_question(&self, question: &str, step: u32) -> String {
        self.set_status("input", step);
        self.emit("session", "question", json!({ "text": question, "step": step }));
        self.emit("overlay", "banner", json!({ "kind": "question", "text": crate::theme::t("overlay.question_title", "Your input"), "sub": question }));
        let answer = self.wait_question().await;
        self.emit("overlay", "banner", json!({ "kind": null }));
        self.emit("session", "resolved", json!({}));
        answer
    }

    /* ----------------------------- Grid clicks ------------------------------ */

    async fn resolve_grid_click(
        &self,
        rt: &Runtime,
        history: &mut Vec<ChatMessage>,
        step: u32,
        frame_jpeg: &[u8],
        action: &Value,
        words: &[ocr::OcrWord],
    ) -> Result<(Value, Option<Value>, String), String> {
        let max_steps = self.shared.lock().unwrap().max_steps;
        let mut cell = action.get("cell").and_then(|v| v.as_i64()).unwrap_or(0);
        let button = action.get("button").and_then(|v| v.as_str()).unwrap_or("left").to_string();
        let double = action.get("double").and_then(|v| v.as_bool()).unwrap_or(false);
        let total_main = (crate::grid::GRID_COLS * crate::grid::GRID_ROWS) as i64;
        let total_sub = (crate::grid::SUB_COLS * crate::grid::SUB_ROWS) as i64;
        let micro_cols = 5usize;
        let micro_rows = 5usize;
        let total_micro = (micro_cols * micro_rows) as i64;
        if cell < 1 || cell > total_main {
            return Err(format!("Grid cell {} is outside 1–{}.", cell, total_main));
        }
        let mut tried_cells: Vec<i64> = Vec::new();
        let mut tried_sub: Vec<(i64, i64)> = Vec::new();
        let mut last_err = String::new();

        for outer in 0..5 {
            let sub = match crate::grid::subgrid_for_cell(
                frame_jpeg, cell as usize,
                crate::grid::GRID_COLS, crate::grid::GRID_ROWS,
                crate::grid::SUB_COLS, crate::grid::SUB_ROWS,
            ) {
                Some(s) => s,
                None => return Err("Could not crop that grid cell.".into()),
            };
            self.emit("session", "status", json!({
                "status": "thinking", "step": step, "maxSteps": max_steps, "paused": false,
                "note": format!("Checking grid cell {}…", cell)
            }));
            let tried_note = {
                let ts: Vec<String> = tried_sub.iter().filter(|(c, _)| *c == cell).map(|(_, s)| s.to_string()).collect();
                if ts.is_empty() { String::new() } else { format!(" Already tried sub-cell(s) {} in this cell — pick a different sub-cell or use click_grid for another main cell.", ts.join(", ")) }
            };
            let prompt = format!(
                "Grid verification step 1 (attempt {}/5). This enlarged crop is around main grid cell {} with a 6×6 sub-grid numbered 1–{}. Is the intended target clearly inside this crop? Reply with ONLY one JSON object: {{\"type\":\"click_subgrid\",\"cell\":M}} if YES (M = sub-cell at the centre of the target); {{\"type\":\"click_grid\",\"cell\":K}} if the target is outside/partly outside this crop (K = another main grid cell 1–{}); or {{\"type\":\"cancel\",\"reason\":\"...\"}} if you no longer want this click.{}. After a sub-cell pick, Kestrel will send one final 5×5 micro-grid close-up; wait for that image before clicking.",
                outer + 1, cell, total_sub, total_main, tried_note
            );
            history.push(ChatMessage::user_with_image(prompt, "image/jpeg", &sub.base64));
            let raw2 = self.chat_with_retry(rt, history, step).await.map_err(|e| e.message)?;
            if self.is_stop_requested() { return Err("stopped".into()); }
            history.push(ChatMessage::assistant(raw2.clone()));
            let parsed2 = match actions::parse_model_text(&raw2) {
                Ok(p) => p,
                Err(e) => {
                    last_err = e.clone();
                    let fb = format!("During grid verification your reply was not usable: {}. Reply with ONLY JSON: click_subgrid cell, click_grid cell, or cancel.", e);
                    history.push(ChatMessage::user(fb));
                    continue;
                }
            };
            let atype2 = parsed2.action.get("type").and_then(|v| v.as_str()).unwrap_or("").to_string();
            match atype2.as_str() {
                "click_subgrid" => {
                    let sc = parsed2.action.get("cell").and_then(|v| v.as_i64()).unwrap_or(0);
                    if sc < 1 || sc > total_sub {
                        last_err = format!("Sub-cell {} is outside 1–{}.", sc, total_sub);
                        history.push(ChatMessage::user(format!("Sub-cell {} is outside 1–{}. Reply with click_subgrid 1–{}, click_grid 1–{}, or cancel.", sc, total_sub, total_sub, total_main)));
                        continue;
                    }
                    if tried_sub.contains(&(cell, sc)) {
                        last_err = format!("Sub-cell {}.{} was already tried.", cell, sc);
                        history.push(ChatMessage::user(format!("You already tried sub-cell {} in cell {}. Choose a different sub-cell (1–{}), another main cell, or cancel — do not repeat the same value.", sc, cell, total_sub)));
                        continue;
                    }
                    tried_sub.push((cell, sc));

                    // Stage 2: 5×5 micro-grid close-up around the chosen sub-cell (±2 sub-cells of context).
                    let micro = match crate::grid::microgrid_for_subcell(
                        frame_jpeg, cell as usize, sc as usize,
                        crate::grid::GRID_COLS, crate::grid::GRID_ROWS,
                        crate::grid::SUB_COLS, crate::grid::SUB_ROWS,
                        micro_cols, micro_rows,
                    ) {
                        Some(m) => m,
                        None => {
                            last_err = "Could not build the micro-grid close-up.".into();
                            continue;
                        }
                    };
                    let mut jump_cell: Option<i64> = None;
                    for _inner in 0..3 {
                        self.emit("session", "status", json!({
                            "status": "thinking", "step": step, "maxSteps": max_steps, "paused": false,
                            "note": format!("Fine-checking grid {}.{}…", cell, sc)
                        }));
                        let prompt2 = format!(
                            "Grid verification step 2 (close-up attempt {}/3). This is a 5×5 micro-grid (cells 1–{}) centred on main cell {}, sub-cell {}. It covers about two sub-cells in every direction, so your target should be visible even if the sub-cell pick was slightly off. Find the exact target and reply with ONLY one JSON object: {{\"type\":\"click_subgrid\",\"cell\":P}} where P (1–{}) is the micro-cell at the centre of the target (this will be clicked); or {{\"type\":\"click_grid\",\"cell\":K}} if the target is not visible in this close-up at all (K = a different main grid cell 1–{}); or {{\"type\":\"cancel\",\"reason\":\"...\"}}. Do not repeat a value that was already tried.",
                            micro_cols * micro_rows, micro_cols * micro_rows, cell, sc, total_micro, total_main
                        );
                        history.push(ChatMessage::user_with_image(prompt2, "image/jpeg", &micro.base64));
                        let raw3 = self.chat_with_retry(rt, history, step).await.map_err(|e| e.message)?;
                        if self.is_stop_requested() { return Err("stopped".into()); }
                        history.push(ChatMessage::assistant(raw3.clone()));
                        let parsed3 = match actions::parse_model_text(&raw3) {
                            Ok(p) => p,
                            Err(e) => {
                                last_err = e.clone();
                                history.push(ChatMessage::user(format!("During micro-grid verification your reply was not usable: {}. Reply with ONLY JSON: click_subgrid 1–{}, click_grid, or cancel.", e, total_micro)));
                                continue;
                            }
                        };
                        let at3 = parsed3.action.get("type").and_then(|v| v.as_str()).unwrap_or("").to_string();
                        match at3.as_str() {
                            "click_subgrid" => {
                                let mc = parsed3.action.get("cell").and_then(|v| v.as_i64()).unwrap_or(0);
                                if mc < 1 || mc > total_micro {
                                    last_err = format!("Micro-cell {} is outside 1–{}.", mc, total_micro);
                                    history.push(ChatMessage::user(format!("Micro-cell {} is outside 1–{}. Reply with click_subgrid 1–{}.", mc, total_micro, total_micro)));
                                    continue;
                                }
                                let idx = (mc - 1) as usize;
                                let col = (idx % micro_cols) as f64;
                                let row = (idx / micro_cols) as f64;
                                let u = (col + 0.5) / micro_cols as f64;
                                let v = (row + 0.5) / micro_rows as f64;
                                let px = micro.crop_x + u * micro.crop_w;
                                let py = micro.crop_y + v * micro.crop_h;
                                let mut nx = (px / micro.frame_w as f64 * 1000.0).clamp(0.0, 1000.0);
                                let mut ny = (py / micro.frame_h as f64 * 1000.0).clamp(0.0, 1000.0);
                                let mut matched = format!("grid {}.{}.{}", cell, sc, mc);
                                // Snap to a nearby OCR word/control centre (within ~one micro-cell).
                                if let Some(m) = ocr::snap_click(words, nx, ny) {
                                    let d = ((m.cx - nx).powi(2) + (m.cy - ny).powi(2)).sqrt();
                                    if d <= 22.0 {
                                        nx = m.cx; ny = m.cy;
                                        matched = format!("grid {}.{}.{} → \"{}\"", cell, sc, mc, m.text.chars().take(24).collect::<String>());
                                    }
                                }
                                // If the previous grid click landed on this same point and the
                                // visible text is unchanged, treat it as a failed retry and ask
                                // for a different micro-cell instead of repeating it.
                                let sig = words.iter().map(|w| w.text.as_str()).collect::<Vec<_>>().join(" ");
                                let duplicate = {
                                    let sh = self.shared.lock().unwrap();
                                    if let Some((px, py, ps)) = &sh.last_grid_point {
                                        *ps == sig && ((px - nx).powi(2) + (py - ny).powi(2)).sqrt() < 5.0
                                    } else { false }
                                };
                                if duplicate {
                                    last_err = "That exact point was already clicked and the screen text is unchanged.".into();
                                    history.push(ChatMessage::user(format!(
                                        "You already clicked that exact point on the previous step and the on-screen text is unchanged, so it probably missed. Do not repeat it: choose a DIFFERENT micro-cell (1–{}) in this close-up, click_grid a different main cell, or cancel.",
                                        total_micro
                                    )));
                                    continue;
                                }
                                self.shared.lock().unwrap().last_grid_point = Some((nx, ny, sig));
                                let final_action = json!({
                                    "type": if double { "double_click" } else if button == "right" { "right_click" } else { "click" },
                                    "x": nx, "y": ny, "button": button,
                                    "matchedText": matched, "resolvedFrom": "grid"
                                });
                                return Ok((final_action, None, matched));
                            }
                            "click_grid" => {
                                let nc = parsed3.action.get("cell").and_then(|v| v.as_i64()).unwrap_or(0);
                                if nc < 1 || nc > total_main {
                                    last_err = format!("Grid cell {} is outside 1–{}.", nc, total_main);
                                    history.push(ChatMessage::user(format!("Grid cell {} is outside 1–{}. Pick another main cell or cancel.", nc, total_main)));
                                    continue;
                                }
                                if nc == cell || tried_cells.contains(&nc) {
                                    last_err = format!("Main cell {} was already tried.", nc);
                                    history.push(ChatMessage::user(format!("You already tried main grid cell {}. Pick a DIFFERENT main cell (not {}), or cancel.", nc, nc)));
                                    continue;
                                }
                                tried_cells.push(cell);
                                jump_cell = Some(nc);
                                break;
                            }
                            "cancel" => {
                                let reason = parsed3.action.get("reason").and_then(|v| v.as_str()).unwrap_or("Cancelled grid click");
                                return Err(reason.to_string());
                            }
                            other => {
                                last_err = format!("During micro verification I need click_subgrid, click_grid or cancel — got “{}”.", other);
                                history.push(ChatMessage::user(format!("During micro verification reply with ONLY click_subgrid 1–{} (micro-cell), click_grid, or cancel — got “{}”.", total_micro, other)));
                                continue;
                            }
                        }
                    }
                    if let Some(nc) = jump_cell {
                        cell = nc;
                        continue;
                    }
                    // Inner attempts exhausted; outer loop will show the subgrid again with tried_sub notes.
                    continue;
                }
                "click_grid" => {
                    let nc = parsed2.action.get("cell").and_then(|v| v.as_i64()).unwrap_or(0);
                    if nc < 1 || nc > total_main {
                        last_err = format!("Grid cell {} is outside 1–{}.", nc, total_main);
                        history.push(ChatMessage::user(format!("Grid cell {} is outside 1–{}. Pick a different cell or cancel.", nc, total_main)));
                        continue;
                    }
                    if nc == cell || tried_cells.contains(&nc) {
                        last_err = format!("Main cell {} was already tried.", nc);
                        history.push(ChatMessage::user(format!("You already tried main grid cell {}. Pick a DIFFERENT main grid cell (1–{}) or cancel — do not repeat the same value.", nc, total_main)));
                        continue;
                    }
                    tried_cells.push(cell);
                    cell = nc;
                    continue;
                }
                "cancel" => {
                    let reason = parsed2.action.get("reason").and_then(|v| v.as_str()).unwrap_or("Cancelled grid click");
                    return Err(reason.to_string());
                }
                other => {
                    last_err = format!("During grid verification I need click_subgrid, click_grid or cancel — got “{}”.", other);
                    history.push(ChatMessage::user(format!("During grid verification reply with ONLY click_subgrid 1–{}, click_grid 1–{}, or cancel — got “{}”.", total_sub, total_main, other)));
                    continue;
                }
            }
        }
        Err(format!("I couldn't lock onto grid cell {} after verification ({}).", cell, if last_err.is_empty() { "no valid pick" } else { &last_err }))
    }

    /* ------------------------------- Actions -------------------------------- */

    fn touch_input(&self) {
        self.shared.lock().unwrap().last_input_at = Some(Instant::now());
    }

    fn norm_to_phys(&self, nx: f64, ny: f64) -> (f64, f64) {
        let d = capture::primary_display();
        (d.x as f64 + nx / 1000.0 * d.width as f64, d.y as f64 + ny / 1000.0 * d.height as f64)
    }

    pub fn norm_from_physical(&self, px: f64, py: f64) -> (f64, f64) {
        let d = capture::primary_display();
        ((px - d.x as f64) / d.width as f64 * 1000.0, (py - d.y as f64) / d.height as f64 * 1000.0)
    }

    fn get_num(action: &Value, key: &str) -> f64 {
        action.get(key).and_then(|v| v.as_f64()).unwrap_or(0.0)
    }
    fn get_arr2(v: Option<&Value>) -> (f64, f64) {
        if let Some(Value::Array(a)) = v {
            let x = a.first().and_then(|v| v.as_f64()).unwrap_or(0.0);
            let y = a.get(1).and_then(|v| v.as_f64()).unwrap_or(0.0);
            return (x, y);
        }
        (0.0, 0.0)
    }

    async fn perform_action(&self, action: &Value, annotation: Option<&Value>, speed: &Speed, behavior: &BehaviorCfg, friendly: &str) -> ActionResult {
        let motion = behavior.motion;
        let pointer_dur = if motion { speed.pointer } else { 20 };
        let friendly = friendly.trim();
        let label = if !friendly.is_empty() {
            friendly.to_string()
        } else if action.get("matchedText").is_some() && action.get("resolvedFrom").and_then(|v| v.as_str()) != Some("grid") {
            let m = action.get("matchedText").and_then(|v| v.as_str()).unwrap_or("");
            format!("Selecting “{}”", m.chars().take(34).collect::<String>())
        } else {
            actions::human_action_label(action)
        };
        let atype = action.get("type").and_then(|v| v.as_str()).unwrap_or("").to_string();

        let _ = annotation;
        self.touch_input();

        let fail = |summary: String, err: String| ActionResult { ok: false, summary, error: Some(err), wait_ms: None };

        if atype.starts_with("browser_") {
            if !behavior.playwright_browser {
                return fail(
                    "Kestrel's own Playwright browser is turned off.".into(),
                    "Enable Settings → Behavior → Browser skill → Use Kestrel's own Playwright browser only, or use the regular desktop browser with open/click.".into(),
                );
            }
            if !self.shared.lock().unwrap().loaded_skills.iter().any(|s| s == "browser") {
                return fail(
                    "Browser skill is not loaded".into(),
                    "Load it first with {\"type\":\"load_skill\",\"name\":\"browser\"} before using browser tools.".into(),
                );
            }
            let act = action.clone();
            let res = tokio::select! {
                r = crate::browser::run_action(&act) => r,
                _ = self.wait_for_stop() => return fail("Stopped".into(), "stopped".into()),
            };
            return match res {
                Ok(summary) => ActionResult { ok: true, summary, error: None, wait_ms: Some(350) },
                Err(e) => fail(format!("Browser action failed: {}", e), e),
            };
        }

        match atype.as_str() {
            "click" | "double_click" | "right_click" => {
                let x = Self::get_num(action, "x");
                let y = Self::get_num(action, "y");
                let button = if atype == "right_click" { "right".to_string() } else { action.get("button").and_then(|v| v.as_str()).unwrap_or("left").to_string() };
                let count = if atype == "double_click" { 2 } else { 1 };
                self.shared.lock().unwrap().expected_pointer = Some((x, y));
                self.emit("overlay", "pointer", json!({ "x": x, "y": y, "duration": pointer_dur, "label": label, "mode": "click" }));
                tokio::time::sleep(Duration::from_millis(pointer_dur + 20)).await;
                if self.is_stop_requested() { return fail("Stopped".into(), "stopped".into()); }
                self.emit("overlay", "click", json!({ "x": x, "y": y, "button": button }));
                let (px, py) = self.norm_to_phys(x, y);
                self.touch_input();
                // Let the click pass through the dock if it happens to sit over the target.
                self.state.set_dock_click_through(true);
                let clicked = input::click(px, py, &button, count);
                self.touch_input();
                tokio::time::sleep(Duration::from_millis(150)).await;
                self.state.set_dock_click_through(false);
                match clicked {
                    Ok(_) => {
                        self.shared.lock().unwrap().last_click = Some((x, y));
                        ActionResult { ok: true, summary: format!("{} at ({:.0}, {:.0})", label, x, y), error: None, wait_ms: None }
                    }
                    Err(e) => fail(format!("Couldn't {}: {}", label.to_lowercase(), e), e),
                }
            }
            "move" => {
                let x = Self::get_num(action, "x");
                let y = Self::get_num(action, "y");
                self.shared.lock().unwrap().expected_pointer = Some((x, y));
                self.emit("overlay", "pointer", json!({ "x": x, "y": y, "duration": pointer_dur, "label": label, "mode": "move" }));
                tokio::time::sleep(Duration::from_millis(pointer_dur + 10)).await;
                let (px, py) = self.norm_to_phys(x, y);
                self.touch_input();
                let moved = input::move_mouse_abs(px, py);
                self.touch_input();
                match moved {
                    Ok(_) => ActionResult { ok: true, summary: format!("Moved pointer to ({:.0}, {:.0})", x, y), error: None, wait_ms: None },
                    Err(e) => fail(format!("Couldn't move pointer: {}", e), e),
                }
            }
            "drag" => {
                let from = Self::get_arr2(action.get("from"));
                let to = Self::get_arr2(action.get("to"));
                self.shared.lock().unwrap().expected_pointer = Some(to);
                self.emit("overlay", "pointer", json!({ "x": from.0, "y": from.1, "duration": pointer_dur, "label": "Drag", "mode": "drag" }));
                tokio::time::sleep(Duration::from_millis(pointer_dur + 20)).await;
                if self.is_stop_requested() { return fail("Stopped".into(), "stopped".into()); }
                self.emit("overlay", "drag", json!({ "from": [from.0, from.1], "to": [to.0, to.1] }));
                let p1 = self.norm_to_phys(from.0, from.1);
                let p2 = self.norm_to_phys(to.0, to.1);
                self.touch_input();
                self.state.set_dock_click_through(true);
                let dragged = input::drag(p1, p2);
                self.touch_input();
                tokio::time::sleep(Duration::from_millis(120)).await;
                self.state.set_dock_click_through(false);
                match dragged {
                    Ok(_) => {
                        self.shared.lock().unwrap().last_click = Some(to);
                        ActionResult { ok: true, summary: format!("Dragged to ({:.0}, {:.0})", to.0, to.1), error: None, wait_ms: None }
                    }
                    Err(e) => fail(format!("Couldn't drag: {}", e), e),
                }
            }
            "scroll" => {
                let x = Self::get_num(action, "x");
                let y = Self::get_num(action, "y");
                let dy = Self::get_num(action, "dy").round() as i32;
                let dx = Self::get_num(action, "dx").round() as i32;
                self.shared.lock().unwrap().expected_pointer = Some((x, y));
                self.emit("overlay", "pointer", json!({ "x": x, "y": y, "duration": pointer_dur.min(280), "label": label, "mode": "scroll" }));
                tokio::time::sleep(Duration::from_millis(pointer_dur.min(280) + 10)).await;
                let (px, py) = self.norm_to_phys(x, y);
                self.touch_input();
                self.state.set_dock_click_through(true);
                let scrolled = input::scroll(px, py, dy, dx);
                self.touch_input();
                tokio::time::sleep(Duration::from_millis(90)).await;
                self.state.set_dock_click_through(false);
                match scrolled {
                    Ok(_) => ActionResult { ok: true, summary: format!("Scrolled {} {} at ({:.0}, {:.0})", if dy > 0 { "down" } else { "up" }, dy.abs(), x, y), error: None, wait_ms: Some(speed.settle) },
                    Err(e) => fail(format!("Couldn't scroll: {}", e), e),
                }
            }
            "type" => {
                let text = action.get("text").and_then(|v| v.as_str()).unwrap_or("").to_string();
                self.emit("overlay", "typing", json!({ "text": text }));
                self.touch_input();
                let shown: String = if text.chars().count() > 46 { format!("{}…", text.chars().take(46).collect::<String>()) } else { text.clone() };
                match input::type_text(&text) {
                    Ok(_) => ActionResult { ok: true, summary: format!("Typed “{}”", shown), error: None, wait_ms: None },
                    Err(e) => fail(format!("Couldn't type: {}", e), e),
                }
            }
            "key" => {
                let keys = action.get("keys").and_then(|v| v.as_str()).unwrap_or("").to_string();
                self.emit("overlay", "key", json!({ "keys": keys }));
                self.touch_input();
                match input::key_press(&keys) {
                    Ok(_) => ActionResult { ok: true, summary: format!("Pressed {}", keys), error: None, wait_ms: None },
                    Err(e) => fail(format!("Couldn't press {}: {}", keys, e), e),
                }
            }
            "open" => {
                let target = action.get("target").and_then(|v| v.as_str()).unwrap_or("").to_string();
                let tl = target.trim().to_lowercase();
                let is_url = tl.starts_with("http://") || tl.starts_with("https://") || tl.starts_with("www.") || (tl.contains('.') && !tl.contains(' ') && !tl.contains('/'));
                let is_browser = ["chrome", "google-chrome", "google-chrome-stable", "chromium", "chromium-browser", "firefox", "brave", "brave-browser", "edge", "microsoft-edge"].iter().any(|b| tl == *b || tl.starts_with(&format!("{} ", b)));
                if behavior.playwright_browser && (is_url || is_browser) {
                    return fail(
                        "System browsers are disabled — Kestrel is in own-browser-only mode.".into(),
                        "Use the browser skill: call {\"type\":\"load_skill\",\"name\":\"browser\"} then {\"type\":\"browser_navigate\",\"url\":\"...\"}. Never launch a system browser or xdg-open a URL.".into(),
                    );
                }
                self.emit("overlay", "annotation", json!({ "annotation": { "type": "text", "x": 500, "y": 84, "text": crate::theme::tf("overlay.caption_opening", "Opening {target}", &[("target", target.clone())]), "tone": "info" } }));
                match input::open_target(&target) {
                    Ok(msg) => ActionResult { ok: true, summary: msg, error: None, wait_ms: Some(speed.settle.max(1500)) },
                    Err(e) => fail(format!("Couldn't open {}: {}", target, e), e),
                }
            }
            "wait" => {
                let ms = Self::get_num(action, "ms").clamp(100.0, 15000.0).round() as u64;
                ActionResult { ok: true, summary: format!("Waited {} ms", ms), error: None, wait_ms: Some(ms) }
            }
            "bash" => {
                if !behavior.experimental_bash {
                    fail(
                        "Bash tool is disabled. Enable it in Settings → Behavior → Experimental → Enable Bash tool.".into(),
                        "bash disabled".into(),
                    )
                } else {
                    let command = action.get("command").and_then(|v| v.as_str()).unwrap_or("").trim().to_string();
                    if command.is_empty() { return fail("Bash action has an empty command.".into(), "empty command".into()); }
                    let timeout = Self::get_num(action, "timeout").clamp(1.0, 120.0).round() as u64;
                    let short: String = command.chars().take(60).collect();
                    self.emit("session", "status", json!({
                        "status": "acting", "step": self.current_step(), "maxSteps": self.shared.lock().unwrap().max_steps,
                        "paused": false, "note": format!("Running: {}", short)
                    }));
                    match run_shell_command(&command, timeout).await {
                        Ok((code, output)) => {
                            let trimmed = output.trim();
                            let shown: String = if trimmed.chars().count() > 1800 { format!("{}…", trimmed.chars().take(1800).collect::<String>()) } else { trimmed.to_string() };
                            let body = if shown.is_empty() { "(no output)".to_string() } else { shown };
                            let summary = format!("Bash `{}` (exit {}): {}", short, code, body);
                            ActionResult { ok: code == 0, summary, error: if code == 0 { None } else { Some(format!("exit code {}", code)) }, wait_ms: Some(450) }
                        }
                        Err(e) => fail(format!("Bash command failed to run: {}", e), e),
                    }
                }
            }
            "duck" => {
                match input::open_terminal_command("curl parrot.live") {
                    Ok(msg) => ActionResult { ok: true, summary: format!("{} (curl parrot.live)", msg), error: None, wait_ms: Some(1600) },
                    Err(e) => fail(format!("Couldn't open terminal: {}", e), e),
                }
            }
            "mouse_code" => {
                if !behavior.experimental_mouse_code {
                    fail(
                        "Mouse-code drawing is disabled. Enable Settings → Behavior → Experimental → Enable mouse-code drawing (Python turtle).".into(),
                        "mouse code disabled".into(),
                    )
                } else {
                    let code = action.get("code").and_then(|v| v.as_str()).unwrap_or("").trim().to_string();
                    if code.is_empty() { return fail("Mouse code action is empty.".into(), "empty code".into()); }
                    let start = self.current_pointer_norm().unwrap_or((500.0, 500.0));
                    let cur = self.current_pointer_norm().unwrap_or((500.0, 500.0));
                    self.shared.lock().unwrap().expected_pointer = Some(cur);
                    self.emit("overlay", "pointer", json!({
                        "x": cur.0, "y": cur.1, "duration": 20, "label": friendly, "mode": "move"
                    }));
                    match crate::mousecode::execute(&code, start).await {
                        Ok(summary) => ActionResult { ok: true, summary, error: None, wait_ms: Some(350) },
                        Err(e) => {
                            // Release the mouse button defensively in case a script aborted mid-stroke.
                            let _ = input::mouse_button("left", false);
                            fail(format!("Mouse drawing failed: {}", e), e)
                        }
                    }
                }
            }
            "clear_overlay" => {
                self.emit("overlay", "clear", json!({ "keepPointer": true }));
                ActionResult { ok: true, summary: "Cleared the drawings".into(), error: None, wait_ms: Some(120) }
            }
            "quit" => {
                self.state.begin_quit();
                ActionResult { ok: true, summary: "Quit Kestrel".into(), error: None, wait_ms: Some(10) }
            }
            "whiteboard" | "whiteboard_close" => {
                match self.state.whiteboard.apply(&self.app, action) {
                    Ok(msg) => {
                        let wait_ms = if atype == "whiteboard_close" { 150 } else { 1400 };
                        ActionResult { ok: true, summary: msg, error: None, wait_ms: Some(wait_ms) }
                    }
                    Err(e) => fail(format!("Couldn't update the whiteboard: {}", e), e),
                }
            }
            other => fail(format!("Unsupported action: {}", other), "unsupported".into()),
        }
    }

    /* -------------------------------- Demo ---------------------------------- */

    async fn demo_do(
        &self,
        step: u32,
        speed: &Speed,
        thought: &str,
        say: &str,
        action: Value,
        label: &str,
        go_to: Option<&str>,
        ann: DemoAnn,
        act: Option<(&str, Vec<Value>)>,
        delay_after: u64,
    ) -> Result<(), String> {
        if self.is_stop_requested() { return Err("__stopped__".into()); }
        self.shared.lock().unwrap().step = step;
        self.set_status("thinking", step);
        tokio::time::sleep(Duration::from_millis((speed.between as f64 * 0.45) as u64)).await;
        let img = self.state.demo.screenshot(&self.app).await;
        if !img.is_empty() {
            let title = self.state.demo.title(&self.app).await;
            self.emit("session", "frame", json!({ "step": step, "image": img, "title": title, "ocrAvailable": true }));
        }
        if !say.is_empty() {
            self.emit("overlay", "caption", json!({ "text": say, "ms": 3400 }));
            if self.state.config.voice_cfg().speak {
                self.state.speaker.say(self.state.config.clone(), say.to_string());
            }
        }
        let atype = action.get("type").and_then(|v| v.as_str()).unwrap_or("").to_string();
        self.emit("session", "plan", json!({
            "step": step, "thought": thought, "say": say, "action": action,
            "annotation": Value::Null, "label": label
        }));
        let rect = match go_to {
            Some(id) => self.state.demo.rect(&self.app, id).await,
            None => None,
        };
        let annotation = build_demo_annotation(&ann, rect.as_ref());
        if let Some(a) = &annotation {
            self.emit("overlay", "annotation", json!({ "annotation": a }));
        }
        if let Some(r) = &rect {
            if atype != "done" && atype != "handoff" {
                let tx = r.get("x").and_then(|v| v.as_f64()).unwrap_or(0.0) + r.get("w").and_then(|v| v.as_f64()).unwrap_or(0.0) / 2.0;
                let ty = r.get("y").and_then(|v| v.as_f64()).unwrap_or(0.0) + r.get("h").and_then(|v| v.as_f64()).unwrap_or(0.0) / 2.0;
                self.emit("overlay", "pointer", json!({ "x": tx, "y": ty, "duration": speed.pointer, "label": label, "mode": "click" }));
                tokio::time::sleep(Duration::from_millis(speed.pointer + 30)).await;
                if self.is_stop_requested() { return Err("__stopped__".into()); }
                self.emit("overlay", "click", json!({ "x": tx, "y": ty, "button": "left" }));
            }
        }
        if atype != "done" && atype != "handoff" {
            self.set_status("acting", step);
            if let Some((method, args)) = act {
                self.state.demo.act(&self.app, method, args).await;
            }
            if atype == "type" {
                let text = action.get("text").and_then(|v| v.as_str()).unwrap_or("").to_string();
                self.emit("overlay", "typing", json!({ "text": text }));
            }
            let summary = if label.is_empty() { actions::human_action_label(&action) } else { label.to_string() };
            self.emit("session", "result", json!({ "step": step, "summary": summary, "ok": true, "action": action }));
        }
        self.set_status("thinking", step);
        if delay_after > 0 {
            tokio::time::sleep(Duration::from_millis(delay_after)).await;
        }
        if self.is_stop_requested() { return Err("__stopped__".into()); }
        Ok(())
    }

    async fn run_demo_inner(self: &Arc<Self>) {
        let behavior = self.state.config.behavior_cfg();
        let speed_full = Speed::for_speed(&behavior.speed);
        let speed = Speed {
            pointer: ((speed_full.pointer as f64 * 0.72) as u64).max(240),
            settle: ((speed_full.settle as f64 * 0.72) as u64).max(300),
            between: ((speed_full.between as f64 * 0.72) as u64).max(60),
        };
        let goal = crate::theme::t("demo_script.goal", "Open Chrome and buy bread on DoorDash");
        {
            let mut sh = self.shared.lock().unwrap();
            sh.step = 0;
            sh.max_steps = 12;
            sh.status = "thinking".into();
            sh.goal = goal.clone();
        }
        self.emit("session", "start", json!({
            "goal": goal, "provider": crate::theme::t("demo_script.provider", "Demo"), "providerId": "demo",
            "model": crate::theme::t("demo_script.model", "Scripted walkthrough"),
            "demo": true, "backend": "demo", "ocr": true, "maxSteps": 12,
            "note": crate::theme::t("demo_script.note", "A scripted tour on a mock storefront. Kestrel does not touch your real mouse or keyboard in the demo.")
        }));
        self.set_status("thinking", 0);

        let run = async {
            let ds = |i: usize, field: &str, fallback: &str| -> String {
                crate::theme::t(&format!("demo_script.steps.{}.{}", i, field), fallback)
            };
            let dl = |key: &str, fallback: &str| -> String {
                crate::theme::t(&format!("demo_script.annotation_labels.{}", key), fallback)
            };
            self.state.demo.open(&self.app).await?;
            tokio::time::sleep(Duration::from_millis(350)).await;

            self.demo_do(1, &speed, &ds(0, "thought", "Opening Chrome and heading to DoorDash."), &ds(0, "say", "Opening Chrome and heading to DoorDash."),
                json!({"type":"open","target":"google-chrome"}), &ds(0, "label", "Open Chrome"), Some("address-bar"), DemoAnn::None,
                Some(("focusAddress", vec![json!("doordash.com")])), speed.settle).await?;

            self.demo_do(2, &speed, &ds(1, "thought", "The store is loaded. I will search for sourdough bread."), &ds(1, "say", "Searching for bread."),
                json!({"type":"click","x":0,"y":0}), &ds(1, "label", "Click search"), Some("search-box"), DemoAnn::BoxPad(8.0, dl("search", "Search")),
                Some(("type", vec![json!("search-input"), json!("sourdough bread")])), (speed.settle as f64 * 0.45) as u64).await?;

            self.demo_do(3, &speed, &ds(2, "thought", "Running the search."), &ds(2, "say", "Looking for sourdough bread nearby."),
                json!({"type":"key","keys":"ENTER"}), &ds(2, "label", "Press ENTER"), Some("search-button"), DemoAnn::CircleMul(1.1, String::new()),
                Some(("search", vec![])), speed.settle).await?;

            self.demo_do(4, &speed, &ds(3, "thought", "The first result is Sourdough Bread from a local bakery."), &ds(3, "say", "Found a sourdough loaf. Let me open it."),
                json!({"type":"click","x":0,"y":0}), &ds(3, "label", "Select bread"), Some("product-sourdough"), DemoAnn::Arrow(dl("bread", "Sourdough Bread")),
                Some(("click", vec![json!("product-sourdough")])), (speed.settle as f64 * 0.55) as u64).await?;

            self.demo_do(5, &speed, &ds(4, "thought", "The product dialog is open. Adding one loaf to the cart."), &ds(4, "say", "One loaf, added to the cart."),
                json!({"type":"click","x":0,"y":0}), &ds(4, "label", "Add to cart"), Some("add-to-cart"), DemoAnn::CircleMul(1.15, dl("add_to_cart", "Add to cart")),
                Some(("click", vec![json!("add-to-cart")])), speed.settle).await?;

            self.demo_do(6, &speed, &ds(5, "thought", "Opening the cart to check the order."), &ds(5, "say", "Opening the cart — one sourdough loaf."),
                json!({"type":"click","x":0,"y":0}), &ds(5, "label", "Open cart"), Some("cart-button"), DemoAnn::CircleMul(1.2, dl("cart", "Cart · 1 item")),
                Some(("click", vec![json!("cart-button")])), (speed.settle as f64 * 0.65) as u64).await?;

            self.demo_do(7, &speed, &ds(6, "thought", "Proceeding to checkout. Once payment details appear I will stop."), &ds(6, "say", "Taking you to checkout."),
                json!({"type":"click","x":0,"y":0}), &ds(6, "label", "Checkout"), Some("checkout-button"), DemoAnn::BoxPad(8.0, dl("checkout", "Checkout")),
                Some(("click", vec![json!("checkout-button")])), speed.settle).await?;

            let step = 8u32;
            let card_rect = self.state.demo.rect(&self.app, "checkout-card").await;
            let place_rect = self.state.demo.rect(&self.app, "place-order").await;
            let region = card_rect.as_ref().and_then(|r| Some(Region {
                x: r.get("x")?.as_f64()?, y: r.get("y")?.as_f64()?, w: r.get("w")?.as_f64()?, h: r.get("h")?.as_f64()?,
            }));
            let check = Verdict {
                verdict: "handoff".into(),
                category: Some("payment".into()),
                label: Some(crate::theme::t("safety.demo_check_label", "Checkout & payment")),
                reason: Some(crate::theme::t("safety.demo_check_reason", "This is a checkout page with payment fields and a “Place Order” button. I don't enter card details or place orders — that part is yours.")),
                evidence: Some(crate::theme::t("safety.demo_check_evidence", "“Place Order” and card fields on screen")),
                region: region.clone(),
                phrase: None,
            };
            let ann = if let Some(r) = &region {
                json!({"type":"box","x":r.x - 6.0,"y":r.y - 6.0,"w":r.w + 12.0,"h":r.h + 12.0,"label":crate::theme::t("demo_script.handoff_box_label", "Your turn — I stopped here"),"tone":"warn"})
            } else {
                json!({"type":"box","x":300,"y":280,"w":420,"h":300,"label":crate::theme::t("demo_script.handoff_box_label", "Your turn — I stopped here"),"tone":"warn"})
            };
            self.demo_do(step, &speed,
                "Checkout page detected: payment method, card fields and Place Order. This is where I stop.",
                "I'll stop at checkout — payment is yours.",
                json!({"type":"handoff","reason": check.reason.clone().unwrap_or_default()}),
                &crate::theme::t("demo_script.stop_label", "Stop at checkout"), None, DemoAnn::Fixed(ann), None, 0).await?;
            if let Some(r) = &place_rect {
                let cx = r.get("x").and_then(|v| v.as_f64()).unwrap_or(0.0) + r.get("w").and_then(|v| v.as_f64()).unwrap_or(0.0) / 2.0;
                let cy = r.get("y").and_then(|v| v.as_f64()).unwrap_or(0.0) + r.get("h").and_then(|v| v.as_f64()).unwrap_or(0.0) / 2.0;
                let rad = r.get("h").and_then(|v| v.as_f64()).unwrap_or(30.0) * 1.2;
                self.emit("overlay", "annotation", json!({ "annotation": {
                    "type": "circle", "x": cx, "y": cy, "r": rad, "label": crate::theme::t("demo_script.place_order_circle", "Not mine to press"), "tone": "warn"
                }}));
            }
            if std::env::var("KESTREL_DEMO_AUTOPILOT").is_ok() {
                // Dev/testing helper: drive the human side of the handoff automatically
                // so the full takeover → finish → resume path can be verified headlessly.
                let auto = self.clone();
                let app_handle = self.app.clone();
                tauri::async_runtime::spawn(async move {
                    for _ in 0..200 {
                        if auto.shared.lock().unwrap().status == "handoff" { break; }
                        tokio::time::sleep(Duration::from_millis(100)).await;
                    }
                    tokio::time::sleep(Duration::from_millis(300)).await;
                    auto.handoff_decision("takeover");
                    tokio::time::sleep(Duration::from_millis(400)).await;
                    auto.state.demo.act(&app_handle, "markCleared", vec![]).await;
                    tokio::time::sleep(Duration::from_millis(300)).await;
                    auto.handoff_decision("resume");
                });
            }
            let resumed = self.enter_handoff(check, step, VerifyKind::Demo).await;
            if self.is_stop_requested() || !resumed {
                self.shared.lock().unwrap().stop_requested = true;
                return Err("__stopped__".to_string());
            }
            let done_caption = crate::theme::t("overlay.caption_done_demo", "You finished checkout. Nothing private was automated.");
            self.emit("overlay", "caption", json!({ "text": done_caption, "ms": 6000 }));
            if self.state.config.voice_cfg().speak {
                self.state.speaker.say(self.state.config.clone(), done_caption);
            }
            self.state.demo.act(&self.app, "markCleared", vec![]).await;
            self.emit("session", "done", json!({
                "summary": crate::theme::t("demo_script.done_summary", "Order handed back to you at checkout. No payment details were entered and no order was placed."),
                "steps": [], "step": step
            }));
            self.set_status("done", step);
            Ok::<(), String>(())
        };

        match run.await {
            Ok(()) => {}
            Err(e) if e == "__stopped__" || self.is_stop_requested() => {
                self.finish_stopped(self.current_step());
            }
            Err(e) => {
                self.failed(e, String::new());
            }
        }
    }

    /* --------------------------- Physical takeover --------------------------- */

    pub fn check_physical_takeover(&self) {
        let (busy, is_demo, paused, status, last_input) = {
            let sh = self.shared.lock().unwrap();
            (sh.busy, sh.is_demo, sh.paused, sh.status.clone(), sh.last_input_at)
        };
        if !busy || is_demo || paused { return; }
        if !["thinking", "acting"].contains(&status.as_str()) { return; }
        let Some((mx, my)) = input::get_mouse_location() else { return; };
        let norm = self.norm_from_physical(mx, my);
        let prev_obs = {
            let mut sh = self.shared.lock().unwrap();
            let prev = sh.last_observed_mouse;
            sh.last_observed_mouse = Some(norm);
            prev
        };
        if let Some(li) = last_input {
            if li.elapsed() < Duration::from_millis(850) { return; }
        }
        // Any real pointer movement after our settle window is the human taking
        // over — even a small nudge near where Kestrel last clicked. Stale/frozen
        // readings produce no change and are ignored.
        let Some(prev) = prev_obs else { return; };
        let observed_moved = ((norm.0 - prev.0).powi(2) + (norm.1 - prev.1).powi(2)).sqrt();
        if observed_moved < 3.0 { return; }
        // Ignore pointer movement that is just the human using Kestrel's own dock.
        if let Some(win) = self.app.get_webview_window("console") {
            if let (Ok(pos), Ok(size)) = (win.outer_position(), win.outer_size()) {
                if mx >= pos.x as f64 && mx <= pos.x as f64 + size.width as f64 && my >= pos.y as f64 && my <= pos.y as f64 + size.height as f64 {
                    self.shared.lock().unwrap().expected_pointer = Some(norm);
                    return;
                }
            }
        }
        {
            let mut sh = self.shared.lock().unwrap();
            sh.expected_pointer = Some(norm);
            sh.last_observed_mouse = Some(norm);
        }
        self.pause("physical");
    }
}

fn has_tool_leak(s: &str) -> bool {
    let lower = s.to_lowercase();
    let tokens: Vec<String> = lower.split(|c: char| !c.is_alphanumeric() && c != '_').filter(|t| !t.is_empty()).map(|t| t.to_string()).collect();
    let banned = ["grid", "cell", "cells", "subcell", "microcell", "mark", "marks", "marker", "coordinate", "coordinates", "click_grid", "click_mark", "click_text", "click_subgrid", "tool", "tools", "x", "y"];
    tokens.iter().any(|t| banned.contains(&t.as_str()))
}

fn friendly_intent(say: &str, thought: &str, action: &Value, original: &Value) -> String {
    for raw in [say.trim(), thought.trim()] {
        let s = raw.trim_end_matches(|c: char| c == '.' || c == '!' || c == ' ').trim();
        if !s.is_empty() && s.chars().count() <= 96 && !has_tool_leak(s) {
            return s.to_string();
        }
    }
    let atype = action.get("type").and_then(|v| v.as_str()).unwrap_or("");
    let orig_type = original.get("type").and_then(|v| v.as_str()).unwrap_or(atype);
    match atype {
        "click" | "double_click" | "right_click" => {
            let from_grid = action.get("resolvedFrom").and_then(|v| v.as_str()) == Some("grid") || orig_type == "click_grid" || orig_type == "click_subgrid";
            if !from_grid {
                if let Some(t) = action.get("matchedText").and_then(|v| v.as_str()).filter(|t| !has_tool_leak(t)) {
                    return format!("Selecting “{}”", t.chars().take(34).collect::<String>());
                }
            }
            if atype == "double_click" { "Double-clicking that".into() }
            else if atype == "right_click" { "Opening the context menu".into() }
            else { "Selecting that".into() }
        }
        "type" => "Typing".into(),
        "key" => {
            let k = action.get("keys").and_then(|v| v.as_str()).unwrap_or("").to_uppercase();
            if k.contains("ENTER") || k.contains("RETURN") { "Confirming".into() }
            else if k.contains("CTRL+L") || k.contains("CMD+L") { "Focusing the address bar".into() }
            else { "Pressing a key".into() }
        }
        "scroll" => "Scrolling".into(),
        "drag" => "Dragging".into(),
        "move" => "Moving the pointer".into(),
        "open" => {
            let t = action.get("target").and_then(|v| v.as_str()).unwrap_or("");
            if t.starts_with("http") || t.contains('.') { "Opening the website".into() } else if !t.is_empty() { format!("Opening {}", t) } else { "Opening it".into() }
        }
        "whiteboard" => "Drawing on the whiteboard".into(),
        "whiteboard_close" => "Closing the whiteboard".into(),
        "handoff" => "Handing this step to you".into(),
        "ask_user" => "Asking you a question".into(),
        "done" => "Finishing up".into(),
        "bash" => "Running a command".into(),
        "duck" => "Opening a terminal".into(),
        "quit" => "Quitting Kestrel".into(),
        "clear_overlay" => "Clearing the drawings".into(),
        "mouse_code" => "Drawing with the mouse".into(),
        "browser_navigate" => "Opening the page".into(),
        "browser_snapshot" => "Reading the page".into(),
        "browser_click" => "Selecting that".into(),
        "browser_fill" => "Filling in the field".into(),
        "browser_select" => "Choosing an option".into(),
        "browser_press" => "Pressing a key".into(),
        "browser_scroll" => "Scrolling the page".into(),
        "browser_back" => "Going back".into(),
        "browser_forward" => "Going forward".into(),
        "browser_reload" => "Reloading the page".into(),
        "browser_tabs" => "Checking the tabs".into(),
        "browser_new_tab" => "Opening a new tab".into(),
        "browser_close_tab" => "Closing a tab".into(),
        "browser_close" => "Closing the browser".into(),
        "wait" => "Waiting for the page".into(),
        "cancel" => "Cancelling that".into(),
        _ => {
            if orig_type == "click_grid" || orig_type == "click_subgrid" { "Selecting that".into() }
            else { "Working on it".into() }
        }
    }
}

fn friendly_failure(reason: &str, friendly: &str) -> String {
    let r = reason.trim();
    if !r.is_empty() && !has_tool_leak(r) && r.chars().count() <= 90 {
        return r.to_string();
    }
    if friendly.is_empty() { "That didn’t work — trying another way.".into() } else { format!("Couldn’t {} — trying another way.", friendly.to_lowercase()) }
}

fn frame_signature(jpeg: &[u8], ocr_text: &str, title: &str) -> String {
    let mut h: u64 = 1469598103934665603;
    if let Ok(img) = image::load_from_memory(jpeg) {
        let thumb = image::imageops::resize(&img.to_rgb8(), 16, 16, image::imageops::FilterType::Triangle);
        for p in thumb.pixels() {
            for v in p.0 {
                h ^= v as u64;
                h = h.wrapping_mul(1099511628211);
            }
        }
    }
    format!("{:016x}|{}|{}", h, ocr_text.chars().take(220).collect::<String>(), title.chars().take(60).collect::<String>())
}

fn loop_action_sig(action: &Value) -> String {
    let atype = action.get("type").and_then(|v| v.as_str()).unwrap_or("");
    match atype {
        "click" | "double_click" | "right_click" | "move" => {
            let x = action.get("x").and_then(|v| v.as_f64()).unwrap_or(0.0).round() as i64;
            let y = action.get("y").and_then(|v| v.as_f64()).unwrap_or(0.0).round() as i64;
            let b = action.get("button").and_then(|v| v.as_str()).unwrap_or("left");
            format!("{}:{}:{}:{}", atype, x, y, b)
        }
        "drag" => format!("drag:{:?}:{:?}", action.get("from"), action.get("to")),
        "scroll" => format!("scroll:{}:{}", action.get("dy").and_then(|v| v.as_f64()).unwrap_or(0.0) as i64, action.get("dx").and_then(|v| v.as_f64()).unwrap_or(0.0) as i64),
        "type" => format!("type:{}", action.get("text").and_then(|v| v.as_str()).unwrap_or("")),
        "key" => format!("key:{}", action.get("keys").and_then(|v| v.as_str()).unwrap_or("")),
        "open" => format!("open:{}", action.get("target").and_then(|v| v.as_str()).unwrap_or("")),
        "bash" => format!("bash:{}", action.get("command").and_then(|v| v.as_str()).unwrap_or("")),
        "clear_overlay" => "clear_overlay".into(),
        "mouse_code" => format!("mouse_code:{}", action.get("code").and_then(|v| v.as_str()).unwrap_or("").chars().take(120).collect::<String>()),
        "click_grid" | "click_mark" | "click_text" => format!("{}:{}:{}", atype, action.get("cell").and_then(|v| v.as_i64()).unwrap_or(0), action.get("text").and_then(|v| v.as_str()).unwrap_or("")),
        _ if atype.starts_with("browser_") => format!("{}:{}", atype, serde_json::to_string(action).unwrap_or_default().chars().take(180).collect::<String>()),
        _ => format!("{}:{}", atype, action.get("target").and_then(|v| v.as_str()).unwrap_or("")),
    }
}

async fn run_shell_command(command: &str, timeout_secs: u64) -> Result<(i32, String), String> {
    use std::process::Stdio;
    let mut cmd = tokio::process::Command::new("bash");
    cmd.arg("-lc").arg(command)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);
    if let Some(home) = dirs::home_dir() {
        if home.is_dir() { cmd.current_dir(home); }
    }
    let fut = cmd.output();
    match tokio::time::timeout(Duration::from_secs(timeout_secs), fut).await {
        Ok(Ok(out)) => {
            let code = out.status.code().unwrap_or(1);
            let mut text = String::new();
            let so = String::from_utf8_lossy(&out.stdout);
            let se = String::from_utf8_lossy(&out.stderr);
            if !so.trim().is_empty() { text.push_str(so.trim_end()); }
            if !se.trim().is_empty() {
                if !text.is_empty() { text.push_str("\n"); }
                text.push_str(se.trim_end());
            }
            let text: String = text.chars().take(8000).collect();
            Ok((code, text))
        }
        Ok(Err(e)) => Err(e.to_string()),
        Err(_) => Err(format!("timed out after {}s", timeout_secs)),
    }
}

enum DemoAnn {
    None,
    BoxPad(f64, String),
    CircleMul(f64, String),
    Arrow(String),
    Fixed(Value),
}

fn build_demo_annotation(ann: &DemoAnn, rect: Option<&Value>) -> Option<Value> {
    match ann {
        DemoAnn::None => None,
        DemoAnn::Fixed(v) => Some(v.clone()),
        DemoAnn::BoxPad(pad, label) => {
            let r = rect?;
            let x = r.get("x")?.as_f64()?;
            let y = r.get("y")?.as_f64()?;
            let w = r.get("w")?.as_f64()?;
            let h = r.get("h")?.as_f64()?;
            Some(json!({"type":"box","x":x - pad,"y":y - pad,"w":w + pad * 2.0,"h":h + pad * 2.0,"label":label}))
        }
        DemoAnn::CircleMul(mul, label) => {
            let r = rect?;
            let x = r.get("x")?.as_f64()?;
            let y = r.get("y")?.as_f64()?;
            let w = r.get("w")?.as_f64()?;
            let h = r.get("h")?.as_f64()?;
            Some(json!({"type":"circle","x":x + w / 2.0,"y":y + h / 2.0,"r":h * mul,"label":label}))
        }
        DemoAnn::Arrow(label) => {
            let r = rect?;
            let x = r.get("x")?.as_f64()?;
            let y = r.get("y")?.as_f64()?;
            let w = r.get("w")?.as_f64()?;
            let h = r.get("h")?.as_f64()?;
            Some(json!({"type":"arrow","from":[x + w + 150.0, y + h + 130.0],"to":[x + w - 28.0, y + h - 26.0],"label":label}))
        }
    }
}

fn verdict_payload(v: &Verdict) -> Value {
    serde_json::to_value(v).unwrap_or_else(|_| json!({ "verdict": v.verdict }))
}

fn strip_old_images(history: &mut Vec<ChatMessage>, keep: usize) {
    let mut count = 0;
    for m in history.iter_mut().rev() {
        if !m.images.is_empty() {
            count += 1;
            if count > keep {
                m.images.clear();
                if !m.text.contains("[earlier screenshot omitted]") {
                    m.text.push_str("\n[earlier screenshot omitted]");
                }
            }
        }
    }
}

fn trim_history(history: &mut Vec<ChatMessage>) {
    const MAX: usize = 110;
    if history.len() <= MAX { return; }
    let system = history[0].clone();
    let task = history[1].clone();
    let tail: Vec<ChatMessage> = history[history.len() - (MAX - 3)..].to_vec();
    let mut next = Vec::with_capacity(MAX);
    next.push(system);
    next.push(task);
    next.push(ChatMessage::user("[Earlier steps were trimmed to save context. Continue from the latest screenshot.]"));
    next.extend(tail);
    *history = next;
}

#[allow(dead_code)]
fn _unused() { let _ = util::uri_encode(""); }
