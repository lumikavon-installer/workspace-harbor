use crate::assistant;
use crate::model::{AppError, Config, Result};
use aes_gcm::{
    aead::{Aead, Payload},
    Aes256Gcm, KeyInit, Nonce,
};
use base64::{engine::general_purpose::STANDARD, Engine};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{fs, path::PathBuf, time::Duration};

const AAD: &[u8] = b"ai-config-manager:api-key:v1";
const MAX_CONFIG: u64 = 2 * 1024 * 1024;
const MAX_REPLY_WAIT: Duration = Duration::from_secs(120);

struct AiConfig {
    base_url: String,
    model: String,
    api_key: String,
}

#[derive(Deserialize)]
struct AiFile {
    ai: AiSection,
}
#[derive(Deserialize)]
struct AiSection {
    openai: OpenAiSection,
}
#[derive(Deserialize, Default)]
struct OpenAiSection {
    #[serde(default)]
    base_url: String,
    #[serde(default)]
    model: String,
    #[serde(default)]
    api_key: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AiStatus {
    pub ready: bool,
    pub model: Option<String>,
    pub base_url: Option<String>,
    pub error: Option<AppError>,
    pub config_path: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AiReply {
    pub content: String,
    pub model: String,
    pub config: Option<Config>,
    pub operations: Vec<String>,
    pub actions: Vec<AiAction>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AiAction {
    pub kind: String,
    pub workspace_id: String,
    pub name: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ChatMessage {
    pub role: String,
    pub content: String,
}

fn config_path() -> Result<PathBuf> {
    #[cfg(windows)]
    let home = std::env::var_os("USERPROFILE");
    #[cfg(not(windows))]
    let home = std::env::var_os("HOME");
    home.map(|home| PathBuf::from(home).join(".config").join("ai.yml"))
        .ok_or_else(|| AppError::new("ai_config_missing", "The home directory is unavailable"))
}

fn valid_text(value: &str, max: usize) -> bool {
    !value.trim().is_empty() && value.len() <= max && !value.chars().any(|c| c.is_control())
}

fn decrypt_api_key(value: &str) -> Result<String> {
    if !value.starts_with("ENC(") {
        if !valid_text(value, 65536) {
            return Err(AppError::new("ai_invalid_config", "Invalid API key"));
        }
        return Ok(value.to_owned());
    }
    if !value.starts_with("ENC(v1:") || !value.ends_with(')') {
        return Err(AppError::new(
            "ai_decrypt_failed",
            "Unsupported key envelope",
        ));
    }
    let envelope = STANDARD
        .decode(&value[7..value.len() - 1])
        .map_err(|_| AppError::new("ai_decrypt_failed", "Invalid key envelope"))?;
    if envelope.len() < 28 {
        return Err(AppError::new("ai_decrypt_failed", "Invalid key envelope"));
    }
    let entry = keyring::Entry::new("ai-config-manager", "config-encryption-v1")
        .map_err(|_| AppError::new("ai_vault_unavailable", "Credential store unavailable"))?;
    let secret = match entry.get_secret() {
        Ok(secret) => secret,
        Err(keyring::Error::NoEntry) => {
            return Err(AppError::new(
                "ai_key_missing",
                "No encryption key in the system credential store",
            ))
        }
        Err(_) => {
            return Err(AppError::new(
                "ai_vault_unavailable",
                "The system credential store is locked or unavailable",
            ))
        }
    };
    if secret.len() != 32 {
        return Err(AppError::new("ai_decrypt_failed", "Invalid stored key"));
    }
    let cipher = Aes256Gcm::new_from_slice(&secret)
        .map_err(|_| AppError::new("ai_decrypt_failed", "Invalid stored key"))?;
    let plain = cipher
        .decrypt(
            Nonce::from_slice(&envelope[..12]),
            Payload {
                msg: &envelope[12..],
                aad: AAD,
            },
        )
        .map_err(|_| AppError::new("ai_decrypt_failed", "Could not decrypt the API key"))?;
    let text = String::from_utf8(plain)
        .map_err(|_| AppError::new("ai_decrypt_failed", "Invalid decrypted key"))?;
    if !valid_text(&text, 65536) {
        return Err(AppError::new("ai_invalid_config", "Invalid API key"));
    }
    Ok(text)
}

fn load_config() -> Result<AiConfig> {
    let path = config_path()?;
    let meta = fs::symlink_metadata(&path).map_err(|e| {
        if e.kind() == std::io::ErrorKind::NotFound {
            AppError::new("ai_config_missing", path.to_string_lossy())
        } else {
            AppError::new("ai_invalid_config", "Could not read ~/.config/ai.yml")
        }
    })?;
    if meta.file_type().is_symlink() || !meta.is_file() {
        return Err(AppError::new(
            "ai_unsafe_path",
            "~/.config/ai.yml must be a regular, non-symlink file",
        ));
    }
    if meta.len() > MAX_CONFIG {
        return Err(AppError::new("ai_invalid_config", "ai.yml is too large"));
    }
    let data = fs::read(&path)
        .map_err(|_| AppError::new("ai_invalid_config", "Could not read ~/.config/ai.yml"))?;
    let file: AiFile = serde_yaml::from_slice(&data)
        .map_err(|_| AppError::new("ai_invalid_config", "Invalid ai.yml structure"))?;
    let openai = file.ai.openai;
    if !openai.base_url.starts_with("http://") && !openai.base_url.starts_with("https://") {
        return Err(AppError::new(
            "ai_invalid_config",
            "Base URL must use HTTP(S)",
        ));
    }
    if openai.base_url.contains('@') || !valid_text(&openai.base_url, 8192) {
        return Err(AppError::new("ai_invalid_config", "Invalid base URL"));
    }
    let uri = url::Url::parse(&openai.base_url)
        .map_err(|_| AppError::new("ai_invalid_config", "Invalid base URL"))?;
    if uri.host_str().is_none()
        || !uri.username().is_empty()
        || uri.query().is_some()
        || uri.fragment().is_some()
    {
        return Err(AppError::new("ai_invalid_config", "Invalid base URL"));
    }
    if !valid_text(&openai.model, 1024) {
        return Err(AppError::new("ai_invalid_config", "Invalid model id"));
    }
    let api_key = decrypt_api_key(&openai.api_key)?;
    Ok(AiConfig {
        base_url: openai.base_url,
        model: openai.model,
        api_key,
    })
}

pub fn status() -> AiStatus {
    let path = config_path()
        .map(|p| p.to_string_lossy().into_owned())
        .unwrap_or_else(|_| "~/.config/ai.yml".into());
    match load_config() {
        Ok(config) => AiStatus {
            ready: true,
            model: Some(config.model),
            base_url: Some(config.base_url),
            error: None,
            config_path: path,
        },
        Err(error) => AiStatus {
            ready: false,
            model: None,
            base_url: None,
            error: Some(error),
            config_path: path,
        },
    }
}

fn message_content(message: &Value) -> Option<String> {
    let content = &message["content"];
    if let Some(text) = content.as_str() {
        return Some(text.to_owned());
    }
    let parts = content.as_array()?;
    let mut text = String::new();
    for part in parts {
        if let Some(piece) = part["text"].as_str() {
            text.push_str(piece);
        }
    }
    (!text.trim().is_empty()).then_some(text)
}

struct Completion {
    value: Value,
    tools_supported: bool,
}

async fn completion(
    client: &reqwest::Client,
    url: &str,
    config: &AiConfig,
    messages: &[Value],
    tools: Option<&Value>,
    allow_tools_fallback: bool,
) -> Result<Completion> {
    let mut body = json!({
        "model": config.model,
        "messages": messages,
        "temperature": 0.4,
        "stream": false
    });
    if let Some(tools) = tools {
        body["tools"] = tools.clone();
        body["tool_choice"] = json!("auto");
    }
    let mut response = client
        .post(url)
        .bearer_auth(&config.api_key)
        .json(&body)
        .send()
        .await
        .map_err(|e| AppError::new("ai_request_failed", e))?;
    let mut status = response.status();
    let mut tools_supported = true;
    // Some OpenAI-compatible endpoints reject the tools field. Retry once
    // without tools so ordinary chat still works; modifications then require
    // a provider with function-calling support.
    if !status.is_success() && allow_tools_fallback && status.as_u16() == 400 && tools.is_some() {
        if let Some(object) = body.as_object_mut() {
            object.remove("tools");
            object.remove("tool_choice");
        }
        response = client
            .post(url)
            .bearer_auth(&config.api_key)
            .json(&body)
            .send()
            .await
            .map_err(|e| AppError::new("ai_request_failed", e))?;
        status = response.status();
        tools_supported = false;
    }
    if !status.is_success() {
        let code = if matches!(status.as_u16(), 401 | 403) {
            "ai_unauthorized"
        } else {
            "ai_request_failed"
        };
        return Err(AppError::new(
            code,
            format!("The AI endpoint returned HTTP {}", status.as_u16()),
        ));
    }
    let value: Value = response
        .json()
        .await
        .map_err(|_| AppError::new("ai_invalid_response", "Expected a JSON chat response"))?;
    Ok(Completion {
        value,
        tools_supported,
    })
}

pub async fn chat(
    app: &tauri::AppHandle,
    messages: Vec<ChatMessage>,
    page_title: &str,
    language: &str,
) -> Result<AiReply> {
    if messages.len() > 40
        || messages.iter().any(|m| {
            !matches!(m.role.as_str(), "user" | "assistant")
                || m.content.trim().is_empty()
                || m.content.len() > 20000
        })
    {
        return Err(AppError::new("ai_invalid_config", "Invalid chat history"));
    }
    let config = load_config()?;
    let system = assistant::system_prompt(app, language, page_title);
    let mut payload = Vec::with_capacity(messages.len() + 1);
    payload.push(json!({ "role": "system", "content": system }));
    for message in messages {
        payload.push(json!({ "role": message.role, "content": message.content }));
    }
    let url = format!("{}/chat/completions", config.base_url.trim_end_matches('/'));
    let client = reqwest::Client::builder()
        .timeout(MAX_REPLY_WAIT)
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .map_err(|e| AppError::new("ai_request_failed", e))?;
    let mut tools = Some(assistant::tool_definitions());
    let mut operations = Vec::new();
    let mut actions = Vec::new();
    let mut updated_config: Option<Config> = None;
    let mut tool_calls_used = 0usize;
    for round in 0..7 {
        let result = match completion(
            &client,
            &url,
            &config,
            &payload,
            tools.as_ref(),
            round == 0 && tools.is_some(),
        )
        .await
        {
            Ok(result) => result,
            Err(_) if updated_config.is_some() => {
                return Ok(AiReply {
                    content: if language == "zh" {
                        "操作已执行，但助手回复中断。请检查上方更改。".into()
                    } else {
                        "The operations were applied, but the assistant reply was interrupted. Check the changes above.".into()
                    },
                    model: config.model,
                    config: updated_config,
                    operations,
                    actions,
                })
            }
            Err(error) => return Err(error),
        };
        if !result.tools_supported {
            tools = None;
        }
        let message = &result.value["choices"][0]["message"];
        let content = message_content(message);
        let calls = message["tool_calls"]
            .as_array()
            .cloned()
            .unwrap_or_default();
        if calls.is_empty() {
            let content = content
                .filter(|text| !text.trim().is_empty())
                .unwrap_or_else(|| {
                    if language == "zh" {
                        "已完成。".into()
                    } else {
                        "Done.".into()
                    }
                });
            return Ok(AiReply {
                content,
                model: config.model,
                config: updated_config,
                operations,
                actions,
            });
        }
        tool_calls_used += calls.len();
        if tool_calls_used > 40 {
            return Err(AppError::new(
                "ai_invalid_response",
                "The assistant requested too many operations",
            ));
        }
        let mut assistant_message = message.clone();
        if assistant_message.get("role").is_none() {
            assistant_message["role"] = json!("assistant");
        }
        payload.push(assistant_message);
        for (index, call) in calls.iter().enumerate() {
            let call_id = call["id"]
                .as_str()
                .map(|id| id.to_owned())
                .unwrap_or_else(|| format!("call_{round}_{index}"));
            let name = call["function"]["name"].as_str().unwrap_or_default();
            let arguments = match &call["function"]["arguments"] {
                Value::String(text) => serde_json::from_str(text).unwrap_or_else(|_| json!({})),
                value => value.clone(),
            };
            let outcome = assistant::execute_tool(app, name, &arguments, language);
            if let Some(config) = outcome.config {
                updated_config = Some(config);
            }
            if let Some(operation) = outcome.operation {
                operations.push(operation);
            }
            if let Some(action) = outcome.action {
                actions.push(action);
            }
            payload.push(json!({
                "role": "tool",
                "tool_call_id": call_id,
                "content": outcome.result.to_string()
            }));
        }
    }
    if updated_config.is_some() {
        return Ok(AiReply {
            content: if language == "zh" {
                "操作已执行，但助手达到了操作轮次上限。请检查上方更改。".into()
            } else {
                "The operations were applied, but the assistant reached the operation limit. Check the changes above.".into()
            },
            model: config.model,
            config: updated_config,
            operations,
            actions,
        });
    }
    Err(AppError::new(
        "ai_invalid_response",
        "The assistant did not finish within the operation limit",
    ))
}
