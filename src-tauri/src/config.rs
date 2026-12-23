use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;
use std::sync::Mutex;

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProviderDef {
    pub id: &'static str,
    pub label: &'static str,
    pub monogram: &'static str,
    pub kind: &'static str,
    pub base_url: &'static str,
    pub default_model: &'static str,
    pub models: Vec<&'static str>,
    pub key_env: &'static str,
    pub needs_key: bool,
    pub optional_key: bool,
    pub local: bool,
    pub needs_base: bool,
    pub base_placeholder: &'static str,
    pub hint: &'static str,
    pub supports_transcription: bool,
    pub supports_tts: bool,
    pub transcription_model: &'static str,
    pub tts_model: &'static str,
    pub extra_headers: Vec<(&'static str, &'static str)>,
}

pub fn provider_defs() -> Vec<ProviderDef> {
    let mut v = Vec::new();
    v.push(ProviderDef {
        id: "openai", label: "OpenAI", monogram: "OA", kind: "openai",
        base_url: "https://api.openai.com/v1", default_model: "gpt-5",
        models: vec!["gpt-5", "gpt-5-mini", "gpt-4.1", "gpt-4.1-mini", "gpt-4o"],
        key_env: "OPENAI_API_KEY", needs_key: true, optional_key: false, local: false, needs_base: false,
        base_placeholder: "", hint: "Vision + voice. Works with any vision-capable chat model.",
        supports_transcription: true, supports_tts: true, transcription_model: "whisper-1", tts_model: "gpt-4o-mini-tts",
        extra_headers: vec![],
    });
    v.push(ProviderDef {
        id: "anthropic", label: "Anthropic", monogram: "AN", kind: "anthropic",
        base_url: "https://api.anthropic.com/v1", default_model: "claude-sonnet-4-5",
        models: vec!["claude-sonnet-4-5", "claude-haiku-4-5", "claude-opus-4-1"],
        key_env: "ANTHROPIC_API_KEY", needs_key: true, optional_key: false, local: false, needs_base: false,
        base_placeholder: "", hint: "Claude models. Excellent at long, careful computer-use tasks.",
        supports_transcription: false, supports_tts: false, transcription_model: "", tts_model: "",
        extra_headers: vec![],
    });
    v.push(ProviderDef {
        id: "google", label: "Google Gemini", monogram: "GM", kind: "gemini",
        base_url: "https://generativelanguage.googleapis.com/v1beta", default_model: "gemini-2.5-flash",
        models: vec!["gemini-2.5-flash", "gemini-2.5-pro", "gemini-2.0-flash"],
        key_env: "GEMINI_API_KEY", needs_key: true, optional_key: false, local: false, needs_base: false,
        base_placeholder: "", hint: "Fast, low-cost vision models from Google AI Studio.",
        supports_transcription: false, supports_tts: false, transcription_model: "", tts_model: "",
        extra_headers: vec![],
    });
    v.push(ProviderDef {
        id: "openrouter", label: "OpenRouter", monogram: "OR", kind: "openai",
        base_url: "https://openrouter.ai/api/v1", default_model: "openai/gpt-4.1",
        models: vec!["openai/gpt-4.1", "google/gemini-2.5-flash", "anthropic/claude-sonnet-4.5", "qwen/qwen2.5-vl-72b-instruct"],
        key_env: "OPENROUTER_API_KEY", needs_key: true, optional_key: false, local: false, needs_base: false,
        base_placeholder: "", hint: "One key, hundreds of models from every lab.",
        supports_transcription: false, supports_tts: false, transcription_model: "", tts_model: "",
        extra_headers: vec![("HTTP-Referer", "https://kestrel.local"), ("X-Title", "Kestrel")],
    });
    v.push(ProviderDef {
        id: "groq", label: "Groq", monogram: "GQ", kind: "openai",
        base_url: "https://api.groq.com/openai/v1", default_model: "meta-llama/llama-4-scout-17b-16e-instruct",
        models: vec!["meta-llama/llama-4-scout-17b-16e-instruct", "meta-llama/llama-4-maverick-17b-128e-instruct", "llama-3.2-90b-vision-preview"],
        key_env: "GROQ_API_KEY", needs_key: true, optional_key: false, local: false, needs_base: false,
        base_placeholder: "", hint: "Very fast inference. Also transcribes voice with Whisper.",
        supports_transcription: true, supports_tts: false, transcription_model: "whisper-large-v3-turbo", tts_model: "",
        extra_headers: vec![],
    });
    v.push(ProviderDef {
        id: "mistral", label: "Mistral", monogram: "MI", kind: "openai",
        base_url: "https://api.mistral.ai/v1", default_model: "pixtral-large-latest",
        models: vec!["pixtral-large-latest", "mistral-medium-latest", "pixtral-12b-2409"],
        key_env: "MISTRAL_API_KEY", needs_key: true, optional_key: false, local: false, needs_base: false,
        base_placeholder: "", hint: "European models with strong vision (Pixtral).",
        supports_transcription: true, supports_tts: false, transcription_model: "voxtral-mini-latest", tts_model: "",
        extra_headers: vec![],
    });
    v.push(ProviderDef {
        id: "xai", label: "xAI", monogram: "XA", kind: "openai",
        base_url: "https://api.x.ai/v1", default_model: "grok-4-fast-non-reasoning",
        models: vec!["grok-4-fast-non-reasoning", "grok-4-fast-reasoning", "grok-4"],
        key_env: "XAI_API_KEY", needs_key: true, optional_key: false, local: false, needs_base: false,
        base_placeholder: "", hint: "Grok models with image understanding.",
        supports_transcription: false, supports_tts: false, transcription_model: "", tts_model: "",
        extra_headers: vec![],
    });
    v.push(ProviderDef {
        id: "deepseek", label: "DeepSeek", monogram: "DS", kind: "openai",
        base_url: "https://api.deepseek.com/v1", default_model: "deepseek-flash",
        models: vec!["deepseek-flash", "deepseek-v4-pro"],
        key_env: "DEEPSEEK_API_KEY", needs_key: true, optional_key: false, local: false, needs_base: false,
        base_placeholder: "", hint: "DeepSeek V4.1 Flash (vision + thinking) and V4 Pro. Legacy deepseek-chat/reasoner aliases are retired and migrated to Flash.",
        supports_transcription: false, supports_tts: false, transcription_model: "", tts_model: "",
        extra_headers: vec![],
    });
    v.push(ProviderDef {
        id: "together", label: "Together AI", monogram: "TG", kind: "openai",
        base_url: "https://api.together.xyz/v1", default_model: "Qwen/Qwen2.5-VL-72B-Instruct",
        models: vec!["Qwen/Qwen2.5-VL-72B-Instruct", "meta-llama/Llama-4-Scout-17B-16E-Instruct", "google/gemma-3-27b-it"],
        key_env: "TOGETHER_API_KEY", needs_key: true, optional_key: false, local: false, needs_base: false,
        base_placeholder: "", hint: "Open models hosted on Together, including strong vision models.",
        supports_transcription: false, supports_tts: false, transcription_model: "", tts_model: "",
        extra_headers: vec![],
    });
    v.push(ProviderDef {
        id: "fireworks", label: "Fireworks", monogram: "FW", kind: "openai",
        base_url: "https://api.fireworks.ai/inference/v1", default_model: "accounts/fireworks/models/qwen2-vl-72b-instruct",
        models: vec!["accounts/fireworks/models/qwen2-vl-72b-instruct", "accounts/fireworks/models/llama4-scout-instruct-basic"],
        key_env: "FIREWORKS_API_KEY", needs_key: true, optional_key: false, local: false, needs_base: false,
        base_placeholder: "", hint: "Fast open-model inference with vision support.",
        supports_transcription: false, supports_tts: false, transcription_model: "", tts_model: "",
        extra_headers: vec![],
    });
    v.push(ProviderDef {
        id: "cerebras", label: "Cerebras", monogram: "CB", kind: "openai",
        base_url: "https://api.cerebras.ai/v1", default_model: "llama-4-scout-17b-16e-instruct",
        models: vec!["llama-4-scout-17b-16e-instruct", "llama-4-maverick-17b-128e-instruct"],
        key_env: "CEREBRAS_API_KEY", needs_key: true, optional_key: false, local: false, needs_base: false,
        base_placeholder: "", hint: "Extremely fast Llama inference.",
        supports_transcription: false, supports_tts: false, transcription_model: "", tts_model: "",
        extra_headers: vec![],
    });
    v.push(ProviderDef {
        id: "azure", label: "Azure OpenAI", monogram: "AZ", kind: "azure",
        base_url: "", default_model: "",
        models: vec![],
        key_env: "AZURE_OPENAI_API_KEY", needs_key: true, optional_key: false, local: false, needs_base: true,
        base_placeholder: "https://<resource>.openai.azure.com",
        hint: "Uses your deployment name as the model. Set the resource endpoint as base URL.",
        supports_transcription: false, supports_tts: false, transcription_model: "", tts_model: "",
        extra_headers: vec![],
    });
    v.push(ProviderDef {
        id: "ollama", label: "Ollama", monogram: "OL", kind: "ollama",
        base_url: "http://127.0.0.1:11434", default_model: "qwen2.5vl:7b",
        models: vec!["qwen2.5vl:7b", "qwen2.5vl:3b", "llama3.2-vision", "llava", "gemma3:12b", "mistral-small3.1"],
        key_env: "", needs_key: false, optional_key: false, local: true, needs_base: false,
        base_placeholder: "", hint: "Fully local. Nothing leaves your machine. Pick an installed vision model.",
        supports_transcription: false, supports_tts: false, transcription_model: "", tts_model: "",
        extra_headers: vec![],
    });
    v.push(ProviderDef {
        id: "lmstudio", label: "LM Studio", monogram: "LM", kind: "openai",
        base_url: "http://127.0.0.1:1234/v1", default_model: "",
        models: vec![],
        key_env: "", needs_key: false, optional_key: false, local: true, needs_base: false,
        base_placeholder: "", hint: "Local OpenAI-compatible server. Load a vision model first.",
        supports_transcription: false, supports_tts: false, transcription_model: "", tts_model: "",
        extra_headers: vec![],
    });
    v.push(ProviderDef {
        id: "custom", label: "Custom endpoint", monogram: "CX", kind: "openai",
        base_url: "", default_model: "",
        models: vec![],
        key_env: "CUSTOM_API_KEY", needs_key: false, optional_key: true, local: false, needs_base: true,
        base_placeholder: "http://localhost:8080/v1",
        hint: "Any OpenAI-compatible server (vLLM, LiteLLM, LocalAI, a gateway…).",
        supports_transcription: true, supports_tts: true, transcription_model: "whisper-1", tts_model: "tts-1",
        extra_headers: vec![],
    });
    v
}

pub fn provider(id: &str) -> Option<ProviderDef> {
    provider_defs().into_iter().find(|p| p.id == id)
}

pub fn catalog_for_renderer() -> Vec<Value> {
    provider_defs().into_iter().map(|p| {
        let hint = crate::theme::t(&format!("providers.{}.hint", p.id), p.hint);
        json!({
        "id": p.id,
        "label": p.label,
        "monogram": p.monogram,
        "kind": p.kind,
        "defaultModel": p.default_model,
        "models": p.models,
        "needsKey": p.needs_key,
        "optionalKey": p.optional_key,
        "local": p.local,
        "needsBase": p.needs_base,
        "basePlaceholder": if p.base_placeholder.is_empty() { p.base_url } else { p.base_placeholder },
        "baseUrl": p.base_url,
        "hint": hint,
        "keyEnv": p.key_env,
        "supportsTranscription": p.supports_transcription,
        "supportsTts": p.supports_tts,
        "docsUrl": ""
    })
    }).collect()
}

#[derive(Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct ProviderCfg {
    #[serde(default)]
    pub model: String,
    #[serde(default)]
    pub base_url: String,
}

fn default_true() -> bool { true }
fn default_stt_provider() -> String { "auto".to_string() }
fn default_tts_provider() -> String { "auto".to_string() }
fn default_tts_voice() -> String { "alloy".to_string() }
fn default_speed() -> String { "balanced".to_string() }
fn default_max_steps() -> u32 { 40 }
fn default_active_provider() -> String { "openai".to_string() }

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VoiceCfg {
    #[serde(default = "default_true")]
    pub speak: bool,
    #[serde(default = "default_true")]
    pub narrate: bool,
    #[serde(default = "default_stt_provider")]
    pub stt_provider: String,
    #[serde(default)]
    pub stt_base_url: String,
    #[serde(default)]
    pub stt_model: String,
    #[serde(default)]
    pub stt_key: String,
    #[serde(default = "default_tts_provider")]
    pub tts_provider: String,
    #[serde(default = "default_tts_voice")]
    pub tts_voice: String,
}
impl Default for VoiceCfg {
    fn default() -> Self {
        Self {
            speak: true, narrate: true, stt_provider: default_stt_provider(),
            stt_base_url: String::new(), stt_model: String::new(), stt_key: String::new(),
            tts_provider: default_tts_provider(), tts_voice: default_tts_voice(),
        }
    }
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BehaviorCfg {
    #[serde(default = "default_speed")]
    pub speed: String,
    #[serde(default = "default_max_steps")]
    pub max_steps: u32,
    #[serde(default = "default_true")]
    pub motion: bool,
    #[serde(default = "default_true")]
    pub show_view: bool,
    #[serde(default)]
    pub experimental_bash: bool,
    #[serde(default)]
    pub system_prompt: String,
    #[serde(default)]
    pub dock_attached: bool,
    #[serde(default = "default_ocr_languages")]
    pub ocr_languages: String,
    #[serde(default)]
    pub experimental_mouse_code: bool,
    #[serde(default = "default_true")]
    pub dock_intro: bool,
    #[serde(default)]
    pub browser_ready: bool,
    #[serde(default)]
    pub playwright_browser: bool,
}
fn default_ocr_languages() -> String { "auto".into() }
impl Default for BehaviorCfg {
    fn default() -> Self {
        Self {
            speed: default_speed(), max_steps: default_max_steps(), motion: true, show_view: true,
            experimental_bash: false, system_prompt: String::new(), dock_attached: false,
            ocr_languages: default_ocr_languages(), experimental_mouse_code: false, dock_intro: true,
            browser_ready: false, playwright_browser: false,
        }
    }
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SafetyCfg {
    #[serde(default = "default_true")]
    pub confirm_risky: bool,
    #[serde(default = "default_true")]
    pub handoff_payments: bool,
}
impl Default for SafetyCfg {
    fn default() -> Self {
        Self { confirm_risky: true, handoff_payments: true }
    }
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Config {
    #[serde(default = "default_one")]
    pub version: u32,
    #[serde(default = "default_active_provider")]
    pub active_provider: String,
    #[serde(default)]
    pub providers: BTreeMap<String, ProviderCfg>,
    #[serde(default)]
    pub secrets: BTreeMap<String, String>,
    #[serde(default)]
    pub voice: VoiceCfg,
    #[serde(default)]
    pub behavior: BehaviorCfg,
    #[serde(default)]
    pub safety: SafetyCfg,
    #[serde(default)]
    pub setup_complete: Option<bool>,
}
fn default_one() -> u32 { 1 }

impl Default for Config {
    fn default() -> Self {
        let mut providers = BTreeMap::new();
        for p in provider_defs() {
            providers.insert(p.id.to_string(), ProviderCfg::default());
        }
        Self {
            version: 1,
            active_provider: default_active_provider(),
            providers,
            secrets: BTreeMap::new(),
            voice: VoiceCfg::default(),
            behavior: BehaviorCfg::default(),
            safety: SafetyCfg::default(),
            setup_complete: None,
        }
    }
}

pub struct ConfigStore {
    pub path: PathBuf,
    pub inner: Mutex<Config>,
}

fn config_dir() -> PathBuf {
    dirs::config_dir().unwrap_or_else(|| PathBuf::from(".")).join("kestrel")
}

impl ConfigStore {
    pub fn load() -> Self {
        let dir = config_dir();
        let path = dir.join("config.json");
        let mut cfg = Config::default();
        if let Ok(text) = fs::read_to_string(&path) {
            if let Ok(parsed) = serde_json::from_str::<Config>(&text) {
                cfg = parsed;
            }
        }
        for p in provider_defs() {
            cfg.providers.entry(p.id.to_string()).or_default();
        }
        cfg.safety.handoff_payments = true;
        if let Some(ds) = cfg.providers.get_mut("deepseek") {
            // DeepSeek retired the legacy chat/reasoner aliases; use the current actual model.
            if ds.model.is_empty() || ds.model == "deepseek-chat" || ds.model == "deepseek-reasoner" || ds.model == "deepseek-v4-flash" {
                ds.model = "deepseek-flash".to_string();
            }
        }
        if !cfg.providers.contains_key(&cfg.active_provider) {
            cfg.active_provider = "openai".to_string();
        }
        Self { path, inner: Mutex::new(cfg) }
    }

    fn save_locked(&self, cfg: &Config) {
        if let Some(parent) = self.path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        if let Ok(text) = serde_json::to_string_pretty(cfg) {
            let tmp = self.path.with_extension("json.tmp");
            if fs::write(&tmp, text).is_ok() {
                #[cfg(unix)]
                {
                    use std::os::unix::fs::PermissionsExt;
                    let _ = fs::set_permissions(&tmp, fs::Permissions::from_mode(0o600));
                }
                let _ = fs::rename(&tmp, &self.path);
            }
        }
    }

    pub fn snapshot(&self) -> Config {
        self.inner.lock().unwrap().clone()
    }

    pub fn secret_for(&self, cfg: &Config, id: &str) -> String {
        if let Some(stored) = cfg.secrets.get(id) {
            let raw = stored.strip_prefix("plain:").unwrap_or(stored);
            if !raw.is_empty() {
                return raw.to_string();
            }
        }
        if let Some(p) = provider(id) {
            if !p.key_env.is_empty() {
                if let Ok(v) = std::env::var(p.key_env) {
                    let v = v.trim().to_string();
                    if !v.is_empty() { return v; }
                }
            }
        }
        String::new()
    }

    pub fn setup_complete_now(&self) -> bool {
        let cfg = self.snapshot();
        cfg.setup_complete.unwrap_or(false) || std::env::var("KESTREL_SKIP_SETUP").is_ok()
    }

    pub fn sanitize(&self) -> Value {
        let cfg = self.snapshot();
        let mut providers = serde_json::Map::new();
        for p in provider_defs() {
            let pc = cfg.providers.get(p.id).cloned().unwrap_or_default();
            let secret = self.secret_for(&cfg, p.id);
            let from_env = !cfg.secrets.contains_key(p.id) && !secret.is_empty();
            let hint = if secret.len() >= 4 { secret[secret.len() - 4..].to_string() } else { String::new() };
            providers.insert(p.id.to_string(), json!({
                "model": pc.model,
                "baseUrl": pc.base_url,
                "hasKey": !secret.is_empty(),
                "keyHint": hint,
                "keyFromEnv": from_env
            }));
        }
        let stt_key_set = cfg.voice.stt_key.strip_prefix("plain:").map(|s| !s.is_empty()).unwrap_or(false);
        let setup_done = cfg.setup_complete.unwrap_or(false) || std::env::var("KESTREL_SKIP_SETUP").is_ok();
        json!({
            "activeProvider": cfg.active_provider,
            "setupComplete": setup_done,
            "providers": providers,
            "voice": {
                "speak": cfg.voice.speak,
                "narrate": cfg.voice.narrate,
                "sttProvider": cfg.voice.stt_provider,
                "ttsProvider": cfg.voice.tts_provider,
                "ttsVoice": cfg.voice.tts_voice,
                "sttBaseUrl": cfg.voice.stt_base_url,
                "sttModel": cfg.voice.stt_model,
                "sttKeySet": stt_key_set
            },
            "behavior": {
                "speed": cfg.behavior.speed,
                "maxSteps": cfg.behavior.max_steps,
                "motion": cfg.behavior.motion,
                "showView": cfg.behavior.show_view,
                "experimentalBash": cfg.behavior.experimental_bash,
                "systemPrompt": cfg.behavior.system_prompt,
                "dockAttached": cfg.behavior.dock_attached,
                "ocrLanguages": cfg.behavior.ocr_languages,
                "experimentalMouseCode": cfg.behavior.experimental_mouse_code,
                "dockIntro": cfg.behavior.dock_intro,
                "browserReady": cfg.behavior.browser_ready,
                "playwrightBrowser": cfg.behavior.playwright_browser
            },
            "safety": {
                "confirmRisky": cfg.safety.confirm_risky,
                "handoffPayments": true
            }
        })
    }

    pub fn set_secret(&self, id: &str, key: &str) -> bool {
        if provider(id).is_none() { return false; }
        let mut cfg = self.inner.lock().unwrap();
        let key = key.trim();
        if key.is_empty() {
            cfg.secrets.remove(id);
        } else {
            cfg.secrets.insert(id.to_string(), format!("plain:{}", key));
        }
        self.save_locked(&cfg);
        true
    }

    pub fn clear_secret(&self, id: &str) -> bool {
        let mut cfg = self.inner.lock().unwrap();
        cfg.secrets.remove(id);
        self.save_locked(&cfg);
        true
    }

    pub fn update(&self, patch: &Value) -> Value {
        let mut cfg = self.inner.lock().unwrap();
        if let Some(id) = patch.get("activeProvider").and_then(|v| v.as_str()) {
            if provider(id).is_some() { cfg.active_provider = id.to_string(); }
        }
        if let Some(provs) = patch.get("providers").and_then(|v| v.as_object()) {
            for (id, val) in provs {
                if provider(id).is_none() { continue; }
                let entry = cfg.providers.entry(id.clone()).or_default();
                if let Some(m) = val.get("model").and_then(|v| v.as_str()) {
                    entry.model = m.trim().to_string();
                }
                if let Some(b) = val.get("baseUrl").and_then(|v| v.as_str()) {
                    entry.base_url = b.trim().trim_end_matches('/').to_string();
                }
            }
        }
        if let Some(v) = patch.get("voice").and_then(|v| v.as_object()) {
            for key in ["sttProvider", "ttsProvider", "ttsVoice", "sttBaseUrl", "sttModel"] {
                if let Some(s) = v.get(key).and_then(|x| x.as_str()) {
                    let val = s.trim().to_string();
                    match key {
                        "sttProvider" => cfg.voice.stt_provider = val,
                        "ttsProvider" => cfg.voice.tts_provider = val,
                        "ttsVoice" => cfg.voice.tts_voice = val,
                        "sttBaseUrl" => cfg.voice.stt_base_url = val,
                        "sttModel" => cfg.voice.stt_model = val,
                        _ => {}
                    }
                }
            }
            if let Some(b) = v.get("speak").and_then(|x| x.as_bool()) { cfg.voice.speak = b; }
            if let Some(b) = v.get("narrate").and_then(|x| x.as_bool()) { cfg.voice.narrate = b; }
            if let Some(s) = v.get("sttKey").and_then(|x| x.as_str()) {
                let key = s.trim();
                if !key.is_empty() { cfg.voice.stt_key = format!("plain:{}", key); }
            }
            if v.get("clearSttKey").and_then(|x| x.as_bool()).unwrap_or(false) {
                cfg.voice.stt_key.clear();
            }
        }
        if let Some(b) = patch.get("behavior").and_then(|v| v.as_object()) {
            if let Some(s) = b.get("speed").and_then(|x| x.as_str()) {
                if ["relaxed", "balanced", "swift"].contains(&s) { cfg.behavior.speed = s.to_string(); }
            }
            if let Some(n) = b.get("maxSteps").and_then(|x| x.as_f64()) {
                cfg.behavior.max_steps = (n.round() as i64).clamp(3, 100) as u32;
            }
            if let Some(x) = b.get("motion").and_then(|x| x.as_bool()) { cfg.behavior.motion = x; }
            if let Some(x) = b.get("showView").and_then(|x| x.as_bool()) { cfg.behavior.show_view = x; }
            if let Some(x) = b.get("experimentalBash").and_then(|x| x.as_bool()) { cfg.behavior.experimental_bash = x; }
            if let Some(s) = b.get("systemPrompt").and_then(|x| x.as_str()) {
                cfg.behavior.system_prompt = s.chars().take(40000).collect();
            }
            if let Some(x) = b.get("dockAttached").and_then(|x| x.as_bool()) { cfg.behavior.dock_attached = x; }
            if let Some(x) = b.get("experimentalMouseCode").and_then(|x| x.as_bool()) { cfg.behavior.experimental_mouse_code = x; }
            if let Some(x) = b.get("dockIntro").and_then(|x| x.as_bool()) { cfg.behavior.dock_intro = x; }
            if let Some(x) = b.get("browserReady").and_then(|x| x.as_bool()) { cfg.behavior.browser_ready = x; }
            if let Some(x) = b.get("playwrightBrowser").and_then(|x| x.as_bool()) { cfg.behavior.playwright_browser = x; }
            if let Some(s) = b.get("ocrLanguages").and_then(|x| x.as_str()) {
                let v = s.trim().chars().take(120).collect::<String>();
                cfg.behavior.ocr_languages = if v.is_empty() { "auto".into() } else { v };
            }
        }
        if let Some(s) = patch.get("safety").and_then(|v| v.as_object()) {
            if let Some(x) = s.get("confirmRisky").and_then(|x| x.as_bool()) { cfg.safety.confirm_risky = x; }
            cfg.safety.handoff_payments = true;
        }
        if let Some(x) = patch.get("setupComplete").and_then(|v| v.as_bool()) {
            cfg.setup_complete = Some(x);
        }
        self.save_locked(&cfg);
        // Release the config lock before sanitize() takes it again.
        drop(cfg);
        self.sanitize()
    }

    /// Runtime view of a provider, with optional overrides from the settings panel preview.
    pub fn runtime_with(&self, provider_id: Option<&str>, overrides: Option<&Value>) -> Result<Runtime, String> {
        let cfg = self.snapshot();
        let id = provider_id.unwrap_or(&cfg.active_provider);
        let p = provider(id).ok_or_else(|| format!("Unknown provider: {}", id))?;
        let pc = cfg.providers.get(id).cloned().unwrap_or_default();
        let mut base_url = if pc.base_url.is_empty() { p.base_url.to_string() } else { pc.base_url.clone() };
        let api_key = self.secret_for(&cfg, id);
        let mut model = if pc.model.is_empty() { p.default_model.to_string() } else { pc.model.clone() };
        let mut base_override_key = api_key.clone();
        if let Some(ov) = overrides {
            if let Some(m) = ov.get("model").and_then(|v| v.as_str()) {
                if !m.trim().is_empty() { model = m.trim().to_string(); }
            }
            if let Some(b) = ov.get("baseUrl").and_then(|v| v.as_str()) {
                if !b.trim().is_empty() { base_url = b.trim().trim_end_matches('/').to_string(); }
            }
            if let Some(k) = ov.get("apiKey").and_then(|v| v.as_str()) {
                if !k.trim().is_empty() { base_override_key = k.trim().to_string(); }
            }
        }
        base_url = base_url.trim_end_matches('/').to_string();
        Ok(Runtime {
            id: p.id.to_string(), label: p.label.to_string(), kind: p.kind.to_string(),
            base_url, api_key: base_override_key, model,
            needs_key: p.needs_key, optional_key: p.optional_key, local: p.local,
            supports_transcription: p.supports_transcription, supports_tts: p.supports_tts,
            transcription_model: p.transcription_model.to_string(), tts_model: p.tts_model.to_string(),
            extra_headers: p.extra_headers.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect(),
        })
    }

    pub fn voice_cfg(&self) -> VoiceCfg {
        self.snapshot().voice
    }
    pub fn behavior_cfg(&self) -> BehaviorCfg {
        self.snapshot().behavior
    }
    pub fn safety_cfg(&self) -> SafetyCfg {
        self.snapshot().safety
    }
    pub fn stt_key(&self) -> String {
        let v = self.snapshot().voice.stt_key;
        v.strip_prefix("plain:").unwrap_or(&v).to_string()
    }
}

#[derive(Clone)]
pub struct Runtime {
    pub id: String,
    pub label: String,
    pub kind: String,
    pub base_url: String,
    pub api_key: String,
    pub model: String,
    pub needs_key: bool,
    pub optional_key: bool,
    pub local: bool,
    pub supports_transcription: bool,
    pub supports_tts: bool,
    pub transcription_model: String,
    pub tts_model: String,
    pub extra_headers: Vec<(String, String)>,
}


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn update_does_not_deadlock_and_persists_setup() {
        let path = std::env::temp_dir().join(format!("kestrel-config-test-{}.json", uuid::Uuid::new_v4()));
        let store = ConfigStore { path: path.clone(), inner: Mutex::new(Config::default()) };
        let res = store.update(&json!({"behavior": {"speed": "swift"}, "setupComplete": true}));
        assert_eq!(res["behavior"]["speed"], "swift");
        assert_eq!(res["setupComplete"], true);
        let saved = fs::read_to_string(&path).unwrap_or_default();
        assert!(saved.contains("setupComplete"));
        let _ = fs::remove_file(&path);
    }
}
