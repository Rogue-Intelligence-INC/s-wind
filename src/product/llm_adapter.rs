//! Optional **OpenAI-compatible** LLM adapter over a delivery directory.
//!
//! Generic: any host with Chat Completions (`/v1/chat/completions`) works.
//! Always runs [`crate::product::verify_pending`] before accepting the model answer.
//!
//! Env:
//! - `SWIND_LLM_URL` — e.g. `https://api.openai.com/v1/chat/completions`
//! - `SWIND_LLM_KEY` — bearer token
//! - `SWIND_LLM_MODEL` — default `gpt-4o-mini`
//!
//! Offline: `--write-request` / `--read-response` round-trip without network.

use super::ai_host::AiHost;
use super::ai_verify::verify_pending;
use serde_json::{json, Value};
use std::path::Path;

#[derive(Debug, Clone, serde::Serialize)]
pub struct LlmAdapterResult {
    pub ok: bool,
    pub mode: String,
    pub model_answer: Option<String>,
    pub gated_answer: String,
    pub verify_pending_ok: bool,
    pub verify_violations: Vec<String>,
    pub pending_reminders: Vec<String>,
    pub request_path: Option<String>,
    pub response_path: Option<String>,
}

/// Build OpenAI-shaped chat request from delivery AI context + user question.
pub fn build_chat_request(host: &AiHost, question: &str, model: &str) -> Value {
    let mut messages = host.delivery.channels.ai.messages.clone();
    messages.push(json!({
        "role": "user",
        "content": question
    }));
    json!({
        "model": model,
        "messages": messages,
        "tools": host.delivery.channels.ai.tools,
        "temperature": 0.2
    })
}

pub fn write_request_file(host: &AiHost, question: &str, path: &Path) -> Result<Value, String> {
    let model = std::env::var("SWIND_LLM_MODEL").unwrap_or_else(|_| "gpt-4o-mini".into());
    let req = build_chat_request(host, question, &model);
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    std::fs::write(
        path,
        serde_json::to_string_pretty(&req).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())?;
    Ok(req)
}

/// Extract assistant text from a Chat Completions response JSON.
pub fn extract_assistant_text(resp: &Value) -> Option<String> {
    if let Some(s) = resp
        .pointer("/choices/0/message/content")
        .and_then(|v| v.as_str())
    {
        return Some(s.to_string());
    }
    // Anthropic-ish
    if let Some(arr) = resp.get("content").and_then(|v| v.as_array()) {
        for part in arr {
            if part.get("type").and_then(|t| t.as_str()) == Some("text") {
                if let Some(s) = part.get("text").and_then(|t| t.as_str()) {
                    return Some(s.to_string());
                }
            }
        }
    }
    resp.get("answer").and_then(|v| v.as_str()).map(str::to_string)
}

/// Gate a model answer with verify_pending; on failure substitute deterministic host.ask.
pub fn gate_answer(host: &AiHost, model_answer: &str) -> LlmAdapterResult {
    let pending = host.delivery.channels.algebraic.pending_scope.clone();
    let v = verify_pending(model_answer, &pending);
    if v.ok {
        LlmAdapterResult {
            ok: true,
            mode: "model_accepted".into(),
            model_answer: Some(model_answer.into()),
            gated_answer: model_answer.into(),
            verify_pending_ok: true,
            verify_violations: vec![],
            pending_reminders: pending,
            request_path: None,
            response_path: None,
        }
    } else {
        let fallback = host.ask("compliance status");
        LlmAdapterResult {
            ok: false,
            mode: "model_rejected_verify_pending".into(),
            model_answer: Some(model_answer.into()),
            gated_answer: format!(
                "MODEL ANSWER REJECTED (verify_pending): {}. Falling back to deterministic host.\n\n{}",
                v.violations.join("; "),
                fallback.answer
            ),
            verify_pending_ok: false,
            verify_violations: v.violations,
            pending_reminders: pending,
            request_path: None,
            response_path: None,
        }
    }
}

/// Offline: read response file and gate.
pub fn apply_response_file(host: &AiHost, response_path: &Path) -> Result<LlmAdapterResult, String> {
    let text = std::fs::read_to_string(response_path)
        .map_err(|e| format!("{}: {}", response_path.display(), e))?;
    let resp: Value = serde_json::from_str(&text).map_err(|e| e.to_string())?;
    let answer = extract_assistant_text(&resp)
        .ok_or_else(|| "response JSON missing assistant content".to_string())?;
    let mut r = gate_answer(host, &answer);
    r.response_path = Some(response_path.display().to_string());
    r.mode = if r.verify_pending_ok {
        "offline_response_accepted".into()
    } else {
        "offline_response_rejected".into()
    };
    Ok(r)
}

/// Optional live call when `SWIND_LLM_URL` + `SWIND_LLM_KEY` are set.
/// Uses `curl` for TLS portability (no extra crate). Generic OpenAI-compatible POST.
pub fn live_ask(host: &AiHost, question: &str) -> Result<LlmAdapterResult, String> {
    let url = std::env::var("SWIND_LLM_URL")
        .map_err(|_| "SWIND_LLM_URL not set (use --write-request for offline)".to_string())?;
    let key = std::env::var("SWIND_LLM_KEY")
        .map_err(|_| "SWIND_LLM_KEY not set".to_string())?;
    let model = std::env::var("SWIND_LLM_MODEL").unwrap_or_else(|_| "gpt-4o-mini".into());
    let req = build_chat_request(host, question, &model);
    let body = serde_json::to_string(&req).map_err(|e| e.to_string())?;
    let tmp = host.dir.join("_llm_request.json");
    std::fs::write(&tmp, &body).map_err(|e| e.to_string())?;
    let out = host.dir.join("_llm_response.json");

    let status = std::process::Command::new("curl")
        .args([
            "-sS",
            "-X",
            "POST",
            &url,
            "-H",
            "Content-Type: application/json",
            "-H",
            &format!("Authorization: Bearer {}", key),
            "-d",
            &format!("@{}", tmp.display()),
            "-o",
            out.to_str().unwrap_or("_llm_response.json"),
        ])
        .status()
        .map_err(|e| format!("curl spawn failed: {} (install curl or use --write-request)", e))?;
    if !status.success() {
        return Err(format!("curl failed with status {:?}", status.code()));
    }
    let mut r = apply_response_file(host, &out)?;
    r.request_path = Some(tmp.display().to_string());
    r.mode = if r.verify_pending_ok {
        "live_llm_accepted".into()
    } else {
        "live_llm_rejected".into()
    };
    Ok(r)
}
