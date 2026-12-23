use crate::config::{Runtime, VoiceCfg};
use crate::util::{uri_encode, which};
use reqwest::Client;
use serde_json::{json, Value};
use std::sync::OnceLock;
use std::time::{Duration, Instant};

fn http() -> &'static Client {
    static CLIENT: OnceLock<Client> = OnceLock::new();
    CLIENT.get_or_init(|| {
        Client::builder()
            .user_agent("Kestrel/0.1")
            .build()
            .unwrap_or_else(|_| Client::new())
    })
}

#[derive(Clone, Debug)]
pub struct ProviderError {
    pub message: String,
    pub hint: String,
    pub status: u16,
    pub retryable: bool,
}

impl ProviderError {
    fn new(message: impl Into<String>) -> Self {
        Self { message: message.into(), hint: String::new(), status: 0, retryable: false }
    }
    fn with_hint(mut self, hint: impl Into<String>) -> Self {
        self.hint = hint.into();
        self
    }
    fn retryable(mut self) -> Self {
        self.retryable = true;
        self
    }
}

#[derive(Clone)]
pub struct ChatMessage {
    pub role: String,
    pub text: String,
    /// (mime, base64)
    pub images: Vec<(String, String)>,
}

impl ChatMessage {
    pub fn system(t: impl Into<String>) -> Self { Self { role: "system".into(), text: t.into(), images: vec![] } }
    pub fn user(t: impl Into<String>) -> Self { Self { role: "user".into(), text: t.into(), images: vec![] } }
    pub fn assistant(t: impl Into<String>) -> Self { Self { role: "assistant".into(), text: t.into(), images: vec![] } }
    pub fn user_with_image(t: impl Into<String>, mime: &str, data: &str) -> Self {
        Self { role: "user".into(), text: t.into(), images: vec![(mime.into(), data.into())] }
    }
    pub fn user_with_images(t: impl Into<String>, images: Vec<(String, String)>) -> Self {
        Self { role: "user".into(), text: t.into(), images }
    }
}

fn friendly_http_error(status: u16, body: &str, label: &str) -> ProviderError {
    let mut detail = String::new();
    if let Ok(j) = serde_json::from_str::<Value>(body) {
        detail = j.pointer("/error/message").and_then(|v| v.as_str()).map(|s| s.to_string())
            .or_else(|| j.pointer("/error/type").and_then(|v| v.as_str()).map(|s| s.to_string()))
            .or_else(|| j.get("message").and_then(|v| v.as_str()).map(|s| s.to_string()))
            .or_else(|| j.get("error").and_then(|v| v.as_str()).map(|s| s.to_string()))
            .or_else(|| j.get("detail").and_then(|v| v.as_str()).map(|s| s.to_string()))
            .unwrap_or_default();
    }
    if detail.is_empty() {
        detail = body.split_whitespace().collect::<Vec<_>>().join(" ");
        if detail.len() > 220 { detail.truncate(220); }
    }
    let mut message = format!("{} request failed ({})", label, status);
    if !detail.is_empty() { message = format!("{}: {}", message, detail); }
    let hint = match status {
        401 | 403 => "Check that the API key is correct and has access to this model.",
        404 => "The model or endpoint was not found. Try refreshing the model list, or check the base URL.",
        429 => "Rate limited or out of credit. Wait a moment or check your provider billing.",
        400 => "The provider rejected the request. Some models do not accept images — pick a vision-capable model.",
        500..=599 => "The provider had a server error. Try again in a moment.",
        _ => "",
    };
    ProviderError { message, hint: hint.to_string(), status, retryable: status == 429 || status >= 500 }
}

async fn read_json(resp: reqwest::Response, label: &str) -> Result<Value, ProviderError> {
    let status = resp.status().as_u16();
    let text = resp.text().await.map_err(|e| ProviderError::new(format!("{} response error: {}", label, e)))?;
    if !(200..300).contains(&status) {
        return Err(friendly_http_error(status, &text, label));
    }
    serde_json::from_str(&text).map_err(|_| ProviderError::new(format!("{} returned a non-JSON response. Check the base URL.", label)))
}

fn map_reqwest_error(e: reqwest::Error, label: &str, local: bool) -> ProviderError {
    if e.is_timeout() {
        ProviderError::new(format!("{} timed out.", label))
            .with_hint("The model took too long to answer. Try a faster model or check your connection.")
            .retryable()
    } else {
        let cause = e.to_string();
        ProviderError::new(format!("Couldn't reach {}: {}", label, cause))
            .with_hint(if local { "Is the local server running on that base URL?" } else { "Check your internet connection and the base URL." })
            .retryable()
    }
}

fn join_url(base: &str, suffix: &str) -> String {
    format!("{}/{}", base.trim_end_matches('/'), suffix.trim_start_matches('/'))
}

fn apply_extra_headers(mut rb: reqwest::RequestBuilder, rt: &Runtime) -> reqwest::RequestBuilder {
    for (k, v) in &rt.extra_headers {
        rb = rb.header(k.as_str(), v.as_str());
    }
    rb
}

fn to_openai_messages(messages: &[ChatMessage], images_as_strings: bool) -> Vec<Value> {
    messages.iter().map(|m| {
        let has_images = !m.images.is_empty();
        if m.role == "system" || m.role == "assistant" || !has_images {
            return json!({ "role": m.role, "content": m.text });
        }
        if images_as_strings {
            let imgs: Vec<&str> = m.images.iter().map(|(_, d)| d.as_str()).collect();
            return json!({ "role": "user", "content": m.text, "images": imgs });
        }
        let mut content = Vec::new();
        if !m.text.is_empty() { content.push(json!({ "type": "text", "text": m.text })); }
        for (mime, data) in &m.images {
            content.push(json!({ "type": "image_url", "image_url": { "url": format!("data:{};base64,{}", mime, data) } }));
        }
        json!({ "role": "user", "content": content })
    }).collect()
}

fn extract_openai_text(v: &Value) -> String {
    let content = v.pointer("/choices/0/message/content");
    match content {
        Some(Value::String(s)) => s.clone(),
        Some(Value::Array(arr)) => arr.iter().filter_map(|c| c.get("text").and_then(|t| t.as_str())).collect::<Vec<_>>().join(""),
        _ => String::new(),
    }
}

async fn chat_openai(rt: &Runtime, messages: &[ChatMessage]) -> Result<String, ProviderError> {
    let (url, mut headers) = if rt.kind == "azure" {
        if rt.base_url.is_empty() {
            return Err(ProviderError::new("Azure OpenAI needs a resource endpoint.").with_hint("Open settings and enter your resource URL, e.g. https://my-resource.openai.azure.com"));
        }
        if rt.model.is_empty() {
            return Err(ProviderError::new("Azure OpenAI needs a deployment name.").with_hint("Put your deployment name in the Model field."));
        }
        (
            format!("{}/openai/deployments/{}/chat/completions?api-version=2024-10-21", rt.base_url, uri_encode(&rt.model)),
            vec![("api-key".to_string(), rt.api_key.clone())],
        )
    } else {
        let mut h = Vec::new();
        if !rt.api_key.is_empty() { h.push(("Authorization".to_string(), format!("Bearer {}", rt.api_key))); }
        (join_url(&rt.base_url, "chat/completions"), h)
    };
    let mut rb = http().post(&url).timeout(Duration::from_secs(150)).json(&json!({
        "model": rt.model,
        "messages": to_openai_messages(messages, false),
        "temperature": 0.2,
        "stream": false
    }));
    for (k, v) in headers.drain(..) { rb = rb.header(k, v); }
    rb = apply_extra_headers(rb, rt);
    let resp = rb.send().await.map_err(|e| map_reqwest_error(e, &rt.label, rt.local))?;
    let data = read_json(resp, &rt.label).await?;
    let text = extract_openai_text(&data);
    if text.is_empty() {
        let refusal = data.pointer("/choices/0/message/refusal").and_then(|v| v.as_str()).unwrap_or("");
        return Err(ProviderError::new(if refusal.is_empty() {
            format!("{} returned an empty response.", rt.label)
        } else {
            format!("{} refused: {}", rt.label, refusal)
        }));
    }
    Ok(text)
}

fn anthropic_blocks(m: &ChatMessage) -> Vec<Value> {
    let mut blocks = Vec::new();
    for (mime, data) in &m.images {
        blocks.push(json!({ "type": "image", "source": { "type": "base64", "media_type": mime, "data": data } }));
    }
    if !m.text.is_empty() { blocks.push(json!({ "type": "text", "text": m.text })); }
    if blocks.is_empty() { blocks.push(json!({ "type": "text", "text": "" })); }
    blocks
}

async fn chat_anthropic(rt: &Runtime, messages: &[ChatMessage]) -> Result<String, ProviderError> {
    let system: Vec<String> = messages.iter().filter(|m| m.role == "system").map(|m| m.text.clone()).collect();
    let mut rest: Vec<(String, Vec<Value>)> = Vec::new();
    for m in messages.iter().filter(|m| m.role != "system") {
        let role = if m.role == "assistant" { "assistant" } else { "user" };
        let blocks = anthropic_blocks(m);
        if let Some(last) = rest.last_mut() {
            if last.0 == role { last.1.extend(blocks); continue; }
        }
        rest.push((role.to_string(), blocks));
    }
    let msgs: Vec<Value> = rest.into_iter().map(|(role, blocks)| {
        let content = if blocks.len() == 1 && blocks[0].get("type").and_then(|v| v.as_str()) == Some("text") {
            blocks[0].get("text").cloned().unwrap_or(Value::Null)
        } else {
            Value::Array(blocks)
        };
        json!({ "role": role, "content": content })
    }).collect();
    let mut body = json!({
        "model": rt.model,
        "max_tokens": 1200,
        "temperature": 0.2,
        "messages": msgs
    });
    if !system.is_empty() { body["system"] = json!(system.join("\n\n")); }
    let mut rb = http().post(join_url(&rt.base_url, "messages"))
        .timeout(Duration::from_secs(150))
        .header("x-api-key", &rt.api_key)
        .header("anthropic-version", "2023-06-01")
        .json(&body);
    rb = apply_extra_headers(rb, rt);
    let resp = rb.send().await.map_err(|e| map_reqwest_error(e, &rt.label, rt.local))?;
    let data = read_json(resp, &rt.label).await?;
    let text = data.get("content").and_then(|c| c.as_array()).map(|arr| {
        arr.iter().filter(|b| b.get("type").and_then(|t| t.as_str()) == Some("text"))
            .filter_map(|b| b.get("text").and_then(|t| t.as_str())).collect::<Vec<_>>().join("")
    }).unwrap_or_default();
    if text.is_empty() { return Err(ProviderError::new(format!("{} returned an empty response.", rt.label))); }
    Ok(text)
}

async fn chat_gemini(rt: &Runtime, messages: &[ChatMessage]) -> Result<String, ProviderError> {
    if rt.api_key.is_empty() {
        return Err(ProviderError::new("Gemini needs an API key.").with_hint("Paste a key from Google AI Studio."));
    }
    let system: Vec<String> = messages.iter().filter(|m| m.role == "system").map(|m| m.text.clone()).collect();
    let mut contents: Vec<(String, Vec<Value>)> = Vec::new();
    for m in messages.iter().filter(|m| m.role != "system") {
        let role = if m.role == "assistant" { "model" } else { "user" };
        let mut parts = Vec::new();
        for (mime, data) in &m.images {
            parts.push(json!({ "inline_data": { "mime_type": mime, "data": data } }));
        }
        if !m.text.is_empty() { parts.push(json!({ "text": m.text })); }
        if parts.is_empty() { parts.push(json!({ "text": "" })); }
        if let Some(last) = contents.last_mut() {
            if last.0 == role { last.1.extend(parts); continue; }
        }
        contents.push((role.to_string(), parts));
    }
    let contents_json: Vec<Value> = contents.into_iter().map(|(role, parts)| json!({ "role": role, "parts": parts })).collect();
    let mut body = json!({
        "contents": contents_json,
        "generationConfig": { "temperature": 0.2 }
    });
    if !system.is_empty() { body["system_instruction"] = json!({ "parts": [{ "text": system.join("\n\n") }] }); }
    let url = format!("{}/models/{}:generateContent", rt.base_url, uri_encode(&rt.model));
    let resp = http().post(url).query(&[("key", &rt.api_key)])
        .timeout(Duration::from_secs(150))
        .json(&body)
        .send().await.map_err(|e| map_reqwest_error(e, &rt.label, rt.local))?;
    let data = read_json(resp, &rt.label).await?;
    let text = data.pointer("/candidates/0/content/parts").and_then(|p| p.as_array()).map(|arr| {
        arr.iter().filter(|p| p.get("thought").and_then(|t| t.as_bool()) != Some(true))
            .filter_map(|p| p.get("text").and_then(|t| t.as_str())).collect::<Vec<_>>().join("")
    }).unwrap_or_default();
    if text.is_empty() {
        let block = data.pointer("/promptFeedback/blockReason").and_then(|v| v.as_str())
            .or_else(|| data.pointer("/candidates/0/finishReason").and_then(|v| v.as_str()));
        let msg = match block {
            Some(b) => format!("{} returned no text ({}).", rt.label, b),
            None => format!("{} returned no text.", rt.label),
        };
        return Err(ProviderError::new(msg).with_hint("Try again or pick another model."));
    }
    Ok(text)
}

async fn chat_ollama(rt: &Runtime, messages: &[ChatMessage]) -> Result<String, ProviderError> {
    if rt.base_url.is_empty() {
        return Err(ProviderError::new("Ollama needs a base URL.").with_hint("Default is http://127.0.0.1:11434"));
    }
    let body = json!({
        "model": rt.model,
        "stream": false,
        "options": { "temperature": 0.2 },
        "messages": to_openai_messages(messages, true)
    });
    let resp = http().post(join_url(&rt.base_url, "api/chat"))
        .timeout(Duration::from_secs(180))
        .json(&body)
        .send().await.map_err(|e| map_reqwest_error(e, &rt.label, rt.local))?;
    let data = read_json(resp, &rt.label).await?;
    let text = data.pointer("/message/content").and_then(|v| v.as_str()).unwrap_or("").to_string();
    if text.is_empty() {
        return Err(ProviderError::new(format!("{} returned an empty response. Is \"{}\" installed?", rt.label, rt.model))
            .with_hint(format!("Run: ollama pull {}", rt.model)));
    }
    Ok(text)
}

pub async fn chat(rt: &Runtime, messages: &[ChatMessage]) -> Result<String, ProviderError> {
    if rt.model.is_empty() {
        return Err(ProviderError::new("No model selected.").with_hint("Open settings and choose a model (or click Refresh to list models)."));
    }
    if rt.needs_key && !rt.optional_key && rt.api_key.is_empty() {
        return Err(ProviderError::new(format!("No API key for {}.", rt.label)).with_hint("Open settings and paste a key, or switch to Ollama for a local model."));
    }
    if (rt.kind == "openai" || rt.kind == "azure") && rt.base_url.is_empty() {
        return Err(ProviderError::new(format!("{} needs a base URL.", rt.label)).with_hint("Set it in settings."));
    }
    match rt.kind.as_str() {
        "anthropic" => chat_anthropic(rt, messages).await,
        "gemini" => chat_gemini(rt, messages).await,
        "ollama" => chat_ollama(rt, messages).await,
        "azure" | "openai" => chat_openai(rt, messages).await,
        other => Err(ProviderError::new(format!("Unsupported provider kind: {}", other))),
    }
}

fn filter_model_ids(ids: Vec<String>) -> Vec<String> {
    let blocked = regex::Regex::new(r"(?i)(embedding|embed-|whisper|tts-|dall-e|moderation|transcribe|realtime|audio-preview|image-preview|sora)").unwrap();
    let mut out: Vec<String> = ids.into_iter()
        .filter(|id| !id.trim().is_empty())
        .filter(|id| !blocked.is_match(id))
        .collect();
    out.sort();
    out.dedup();
    out.truncate(500);
    out
}

pub async fn list_models(rt: &Runtime) -> Result<Vec<String>, ProviderError> {
    let mut ids: Vec<String> = Vec::new();
    match rt.kind.as_str() {
        "ollama" => {
            let resp = http().get(join_url(&rt.base_url, "api/tags")).timeout(Duration::from_secs(12))
                .send().await.map_err(|e| map_reqwest_error(e, &rt.label, true))?;
            let data = read_json(resp, &rt.label).await?;
            if let Some(arr) = data.get("models").and_then(|m| m.as_array()) {
                for m in arr {
                    if let Some(name) = m.get("name").and_then(|n| n.as_str()) { ids.push(name.to_string()); }
                }
            }
        }
        "gemini" => {
            if rt.api_key.is_empty() { return Err(ProviderError::new("Gemini needs an API key first.")); }
            let resp = http().get(join_url(&rt.base_url, "models")).query(&[("key", &rt.api_key), ("pageSize", &"200".to_string())])
                .timeout(Duration::from_secs(12)).send().await.map_err(|e| map_reqwest_error(e, &rt.label, false))?;
            let data = read_json(resp, &rt.label).await?;
            if let Some(arr) = data.get("models").and_then(|m| m.as_array()) {
                for m in arr {
                    let supports = m.get("supportedGenerationMethods").and_then(|s| s.as_array())
                        .map(|a| a.iter().any(|x| x.as_str() == Some("generateContent"))).unwrap_or(false);
                    if !supports { continue; }
                    if let Some(name) = m.get("name").and_then(|n| n.as_str()) {
                        ids.push(name.trim_start_matches("models/").to_string());
                    }
                }
            }
        }
        "anthropic" => {
            if rt.api_key.is_empty() { return Err(ProviderError::new("Anthropic needs an API key first.")); }
            let resp = http().get(join_url(&rt.base_url, "models?limit=200"))
                .header("x-api-key", &rt.api_key).header("anthropic-version", "2023-06-01")
                .timeout(Duration::from_secs(12)).send().await.map_err(|e| map_reqwest_error(e, &rt.label, false))?;
            let data = read_json(resp, &rt.label).await?;
            if let Some(arr) = data.get("data").and_then(|m| m.as_array()) {
                for m in arr {
                    if let Some(id) = m.get("id").and_then(|n| n.as_str()) { ids.push(id.to_string()); }
                }
            }
        }
        "azure" => return Ok(vec![]),
        _ => {
            let mut rb = http().get(join_url(&rt.base_url, "models")).timeout(Duration::from_secs(12));
            if !rt.api_key.is_empty() { rb = rb.bearer_auth(&rt.api_key); }
            rb = apply_extra_headers(rb, rt);
            let resp = rb.send().await.map_err(|e| map_reqwest_error(e, &rt.label, rt.local))?;
            let data = read_json(resp, &rt.label).await?;
            if let Some(arr) = data.get("data").and_then(|m| m.as_array()) {
                for m in arr {
                    if let Some(id) = m.get("id").and_then(|n| n.as_str()) { ids.push(id.to_string()); }
                }
            }
        }
    }
    Ok(filter_model_ids(ids))
}

pub async fn test_connection(rt: &Runtime) -> Value {
    let started = Instant::now();
    if rt.kind == "ollama" {
        match list_models(rt).await {
            Ok(models) => {
                let detail = if models.is_empty() {
                    "Ollama is running, but no models are installed".to_string()
                } else {
                    format!("{} local model{} available", models.len(), if models.len() == 1 { "" } else { "s" })
                };
                return json!({ "ok": true, "latencyMs": started.elapsed().as_millis() as u64, "models": models, "detail": detail });
            }
            Err(e) => return json!({ "ok": false, "error": e.message, "hint": e.hint }),
        }
    }
    let msgs = vec![
        ChatMessage::system("You are a connectivity check. Reply with the single word OK."),
        ChatMessage::user("Reply with OK."),
    ];
    match chat(rt, &msgs).await {
        Ok(text) => {
            let sample: String = text.trim().chars().take(40).collect();
            json!({
                "ok": true,
                "latencyMs": started.elapsed().as_millis() as u64,
                "detail": if sample.is_empty() { "Model replied".to_string() } else { format!("Model replied: “{}”", sample) }
            })
        }
        Err(e) => json!({ "ok": false, "error": e.message, "hint": e.hint }),
    }
}

/* ------------------------------ Speech to text ------------------------------ */

async fn transcribe_with_api(base_url: &str, api_key: &str, model: &str, audio: Vec<u8>, label: &str, extra: &[(String, String)]) -> Result<String, ProviderError> {
    let mut rb = http().post(join_url(base_url, "audio/transcriptions")).timeout(Duration::from_secs(90));
    if !api_key.is_empty() { rb = rb.bearer_auth(api_key); }
    for (k, v) in extra { rb = rb.header(k.as_str(), v.as_str()); }
    let part = reqwest::multipart::Part::bytes(audio).file_name("speech.wav").mime_str("audio/wav")
        .map_err(|e| ProviderError::new(e.to_string()))?;
    let form = reqwest::multipart::Form::new()
        .part("file", part)
        .text("model", model.to_string())
        .text("response_format", "json");
    let resp = rb.multipart(form).send().await.map_err(|e| map_reqwest_error(e, label, false))?;
    let data = read_json(resp, label).await?;
    let text = data.get("text").and_then(|t| t.as_str()).unwrap_or("").trim().to_string();
    if text.is_empty() { return Err(ProviderError::new(format!("{} returned an empty transcription.", label))); }
    Ok(text)
}

fn transcribe_local(audio: &[u8], path_hint: &str) -> Result<String, ProviderError> {
    let cli = which("whisper-cli").or_else(|| which("whisper-cpp"));
    let py = which("whisper");
    if cli.is_none() && py.is_none() {
        return Err(ProviderError::new("No local speech recognizer found.").with_hint("Install whisper.cpp (whisper-cli) or use OpenAI/Groq for voice."));
    }
    let tmp = std::env::temp_dir().join(format!("kestrel-stt-{}", uuid::Uuid::new_v4()));
    let _ = std::fs::create_dir_all(&tmp);
    let wav_path = tmp.join("speech.wav");
    if std::fs::write(&wav_path, audio).is_err() {
        return Err(ProviderError::new("Could not write temporary audio for local transcription."));
    }
    let result = (|| -> Result<String, ProviderError> {
        if let Some(cli) = cli {
            if path_hint.is_empty() {
                return Err(ProviderError::new("Set the voice model path to a whisper.cpp .bin file.").with_hint("Settings → Voice → whisper.cpp model."));
            }
            let out_base = tmp.join("out");
            let status = std::process::Command::new(&cli)
                .args(["-m", path_hint, "-f", wav_path.to_str().unwrap_or(""), "-otxt", "-of", out_base.to_str().unwrap_or(""), "-nt"])
                .output().map_err(|e| ProviderError::new(format!("whisper.cpp failed: {}", e)))?;
            if !status.status.success() {
                let err = String::from_utf8_lossy(&status.stderr);
                return Err(ProviderError::new(format!("whisper.cpp failed: {}", err.chars().rev().take(200).collect::<String>().chars().rev().collect::<String>())));
            }
            let text = std::fs::read_to_string(out_base.with_extension("txt")).unwrap_or_default();
            Ok(text.trim().to_string())
        } else {
            let py = py.unwrap();
            let model = if path_hint.is_empty() { "base" } else { path_hint };
            let status = std::process::Command::new(&py)
                .args([wav_path.to_str().unwrap_or(""), "--model", model, "--output_format", "txt", "--output_dir", tmp.to_str().unwrap_or(""), "--fp16", "False"])
                .output().map_err(|e| ProviderError::new(format!("whisper failed: {}", e)))?;
            if !status.status.success() {
                let err = String::from_utf8_lossy(&status.stderr);
                return Err(ProviderError::new(format!("whisper failed: {}", err.chars().rev().take(200).collect::<String>().chars().rev().collect::<String>())));
            }
            let text = std::fs::read_to_string(tmp.join("speech.txt")).unwrap_or_default();
            Ok(text.trim().to_string())
        }
    })();
    let _ = std::fs::remove_dir_all(&tmp);
    result
}

pub async fn transcribe(
    store: &crate::config::ConfigStore,
    audio: Vec<u8>,
    active: &Runtime,
) -> Result<String, ProviderError> {
    let voice: VoiceCfg = store.voice_cfg();
    let wanted = if voice.stt_provider.is_empty() { "auto".to_string() } else { voice.stt_provider.clone() };
    if wanted == "local" {
        let hint = voice.stt_model.clone();
        return tokio::task::spawn_blocking(move || transcribe_local(&audio, &hint))
            .await.map_err(|e| ProviderError::new(e.to_string()))?;
    }
    if wanted == "custom" {
        if voice.stt_base_url.is_empty() {
            return Err(ProviderError::new("Set the custom speech server URL in settings.").with_hint("Settings → Voice → Speech-to-text provider."));
        }
        let model = if voice.stt_model.is_empty() { "whisper-1" } else { &voice.stt_model };
        let key = store.stt_key();
        return transcribe_with_api(&voice.stt_base_url, &key, model, audio, "Speech server", &[]).await;
    }
    let mut candidate: Option<Runtime> = None;
    if wanted != "auto" {
        if let Ok(rt) = store.runtime_with(Some(&wanted), None) {
            if rt.supports_transcription { candidate = Some(rt); }
        }
    }
    if candidate.is_none() {
        let mut order: Vec<String> = vec![active.id.clone(), "openai".into(), "groq".into(), "mistral".into()];
        order.dedup();
        for id in order {
            if let Ok(rt) = store.runtime_with(Some(&id), None) {
                if rt.supports_transcription && (!rt.api_key.is_empty() || !rt.needs_key) && !rt.base_url.is_empty() {
                    candidate = Some(rt);
                    break;
                }
            }
        }
    }
    if let Some(rt) = candidate {
        let model = if voice.stt_model.is_empty() {
            if rt.transcription_model.is_empty() { "whisper-1".to_string() } else { rt.transcription_model.clone() }
        } else { voice.stt_model.clone() };
        return transcribe_with_api(&rt.base_url, &rt.api_key, &model, audio, &rt.label, &rt.extra_headers).await;
    }
    let hint = voice.stt_model.clone();
    tokio::task::spawn_blocking(move || transcribe_local(&audio, &hint))
        .await.map_err(|e| ProviderError::new(e.to_string()))?
}

/* ------------------------------ Text to speech ----------------------------- */

pub async fn synthesize_speech(
    store: &crate::config::ConfigStore,
    voice: &VoiceCfg,
    active: &Runtime,
    text: &str,
) -> Option<Vec<u8>> {
    let clean: String = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if clean.is_empty() { return None; }
    let clean: String = clean.chars().take(600).collect();
    let wanted = if voice.tts_provider.is_empty() { "auto".to_string() } else { voice.tts_provider.clone() };
    if wanted == "system" { return None; }
    let mut rt: Option<Runtime> = None;
    if wanted == "auto" {
        if active.supports_tts && !active.base_url.is_empty() && (!active.api_key.is_empty() || !active.needs_key) {
            rt = Some(active.clone());
        } else {
            for id in ["openai", "custom"] {
                if let Ok(r) = store.runtime_with(Some(id), None) {
                    if r.supports_tts && !r.api_key.is_empty() && !r.base_url.is_empty() {
                        rt = Some(r);
                        break;
                    }
                }
            }
        }
    } else if let Ok(r) = store.runtime_with(Some(&wanted), None) {
        if r.supports_tts { rt = Some(r); }
    }
    let rt = rt?;
    let model = if rt.id == "openai" && rt.tts_model.is_empty() {
        "gpt-4o-mini-tts".to_string()
    } else if rt.tts_model.is_empty() {
        "tts-1".to_string()
    } else {
        rt.tts_model.clone()
    };
    let voice_name = if voice.tts_voice.is_empty() { "alloy" } else { &voice.tts_voice };
    let mut rb = http().post(join_url(&rt.base_url, "audio/speech")).timeout(Duration::from_secs(45))
        .json(&json!({ "model": model, "voice": voice_name, "input": clean, "response_format": "mp3" }));
    if !rt.api_key.is_empty() { rb = rb.bearer_auth(&rt.api_key); }
    for (k, v) in &rt.extra_headers { rb = rb.header(k.as_str(), v.as_str()); }
    let resp = rb.send().await.ok()?;
    if !resp.status().is_success() { return None; }
    let bytes = resp.bytes().await.ok()?;
    if bytes.is_empty() { None } else { Some(bytes.to_vec()) }
}

/// Re-export for callers that need an overlay helper.
#[allow(dead_code)]
pub fn runtime_for(store: &crate::config::ConfigStore, id: &str) -> Option<Runtime> {
    store.runtime_with(Some(id), None).ok()
}
