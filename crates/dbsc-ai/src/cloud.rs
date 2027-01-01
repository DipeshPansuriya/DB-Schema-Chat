//! OpenRouter and Ollama Cloud (ADR 0002). What a provider answers is untrusted: its error bodies are only used to
//! choose a sentence, and the answer text goes to the same parser and guard as a local one.

use std::net::SocketAddr;
use std::time::Duration;

use dbsc_core::{BoxFuture, CloudEngine, CloudModelEntry, CloudProvider, LlmError, LlmRequest, LlmResult, LlmUsage};
use serde_json::{Value, json};
use tokio::time::timeout;

use crate::outbound::{CloudCall, CloudHttp, Response};

/// Characters of one request body.
const MAX_REQUEST: usize = 100_000;
/// Bytes of one reply body.
const MAX_BYTES: usize = 1_000_000;
/// Characters of one answer.
const MAX_ANSWER: usize = 200_000;
const KEY_CHECK_LIMIT: Duration = Duration::from_secs(10);
const ANSWER_LIMIT: Duration = Duration::from_secs(120);

const TOO_LONG: &str = "This question with its schema is too long to send to a cloud model. Exclude tables you do not need.";
/// Longest answer asked for.
const MAX_TOKENS: u32 = 2048;

fn failed(message: impl Into<String>) -> LlmError {
    LlmError::Failed(message.into())
}

fn request_body(entry: &CloudModelEntry, request: &LlmRequest) -> Result<String, LlmError> {
    let messages = json!([
        {"role": "system", "content": request.system.join("\n\n")},
        {"role": "user", "content": request.user},
    ]);
    let body = match entry.provider {
        CloudProvider::OpenRouter => json!({
            "model": entry.model, "messages": messages, "temperature": 0, "max_tokens": MAX_TOKENS, "stream": false,
            "provider": {"zdr": true, "data_collection": "deny", "require_parameters": true},
        }),
        CloudProvider::OllamaCloud => json!({
            "model": entry.model, "messages": messages, "stream": false,
            "options": {"temperature": 0, "num_predict": MAX_TOKENS},
        }),
    }
    .to_string();
    if body.chars().count() > MAX_REQUEST {
        return Err(failed(TOO_LONG));
    }
    Ok(body)
}

fn unreachable(provider: CloudProvider) -> LlmError {
    failed(format!("{} cannot be reached over a secure connection. Check the internet connection.", provider.name()))
}

fn reported(provider: CloudProvider, status: u16) -> LlmError {
    failed(format!("{} reported an error (HTTP {status}).", provider.name()))
}

/// The sentence for a status (ADR 0002, section 3). Nothing the provider wrote goes into it, but the seconds of
/// `Retry-After` when that is a plain number.
fn refusal(provider: CloudProvider, status: u16, retry_after: Option<&str>) -> LlmError {
    let name = provider.name();
    match status {
        300..=399 => unreachable(provider),
        401 => failed(format!("{name} did not accept the key. Type it again in AI setup.")),
        402 => failed(format!("{name} says the account has no credit left.")),
        403 => failed(format!("{name} refused the request. Check the account.")),
        404 => failed(format!("{name} no longer offers this model. Choose another in AI setup.")),
        429 => failed(match retry_after.and_then(|s| s.parse::<u32>().ok()) {
            Some(seconds) => format!("{name} says too many requests. Try again in {seconds} seconds."),
            None => format!("{name} says too many requests. Try again later."),
        }),
        503 if provider == CloudProvider::OpenRouter => {
            failed("No provider of this model meets the privacy settings right now. Try again later.")
        }
        _ => reported(provider, status),
    }
}

/// `body` is `None` when it was longer than `MAX_BYTES`.
fn read_reply(
    entry: &CloudModelEntry,
    status: u16,
    retry_after: Option<&str>,
    body: Option<&[u8]>,
) -> Result<LlmResult, LlmError> {
    let provider = entry.provider;
    if !(200..300).contains(&status) {
        return Err(refusal(provider, status, retry_after));
    }
    let odd = || reported(provider, status);
    let reply: Value = body.and_then(|b| serde_json::from_slice(b).ok()).ok_or_else(odd)?;
    let (content, reason, usage) = match provider {
        CloudProvider::OpenRouter => {
            let choice = &reply["choices"][0];
            let error = [&reply["error"], &choice["error"]].into_iter().find(|e| !e.is_null());
            if let Some(error) = error {
                let code = error["code"].as_u64().and_then(|c| u16::try_from(c).ok()).filter(|c| *c >= 300);
                return Err(code.map_or_else(odd, |code| refusal(provider, code, retry_after)));
            }
            if choice["finish_reason"] == "error" {
                return Err(odd());
            }
            let usage = &reply["usage"];
            let cost = usage["cost"].as_f64().filter(|c| *c >= 0.0).map(|dollars| (dollars * 1e6).round() as i64);
            let usage = LlmUsage {
                prompt_tokens: usage["prompt_tokens"].as_i64(),
                output_tokens: usage["completion_tokens"].as_i64(),
                cost_micro_usd: cost,
                ..LlmUsage::default()
            };
            (&choice["message"]["content"], &choice["finish_reason"], usage)
        }
        CloudProvider::OllamaCloud => {
            if !reply["error"].is_null() || reply["done"] != true {
                return Err(odd());
            }
            let usage = LlmUsage {
                prompt_tokens: reply["prompt_eval_count"].as_i64(),
                output_tokens: reply["eval_count"].as_i64(),
                ..LlmUsage::default()
            };
            (&reply["message"]["content"], &reply["done_reason"], usage)
        }
    };
    let text = content.as_str().filter(|t| t.chars().count() <= MAX_ANSWER).ok_or_else(odd)?;
    Ok(LlmResult { text: text.to_string(), model: entry.model.clone(), usage: Some(usage), cut_off: reason == "length" })
}

/// Adds a piece of the reply body; `false` when that makes it too long.
fn take(all: &mut Vec<u8>, piece: &[u8]) -> bool {
    let fits = all.len() + piece.len() <= MAX_BYTES;
    if fits {
        all.extend_from_slice(piece);
    }
    fits
}

/// Dropping the work at the limit closes the connection.
async fn within<T>(
    provider: CloudProvider,
    limit: Duration,
    work: impl Future<Output = Result<T, LlmError>>,
) -> Result<T, LlmError> {
    let late = || failed(format!("{} did not answer within {} seconds.", provider.name(), limit.as_secs()));
    timeout(limit, work).await.unwrap_or_else(|_| Err(late()))
}

fn retry_after(response: &Response) -> Option<String> {
    response.headers().get("retry-after").and_then(|v| v.to_str().ok()).map(String::from)
}

/// The only way to a cloud model. The key is given with each call and is not kept here.
pub struct CloudClient(CloudHttp);

impl CloudClient {
    #[allow(clippy::new_without_default)]
    pub fn new() -> Self {
        Self(CloudHttp::new())
    }

    /// For tests: both provider names resolve to `address`, on this computer only. The URL, https and the check of
    /// the certificate's name stay as they are.
    #[doc(hidden)]
    pub fn with_dns(address: SocketAddr) -> Self {
        Self(CloudHttp::with_dns(address))
    }

    /// One request, never repeated. A key that cannot be a header is one the provider would not accept.
    async fn send(
        &self,
        provider: CloudProvider,
        call: CloudCall,
        key: &str,
        body: Option<String>,
    ) -> Result<Response, LlmError> {
        let mut request = self.0.request(provider, call, key).map_err(|_| refusal(provider, 401, None))?;
        if let Some(body) = body {
            request = request.header("content-type", "application/json").body(body);
        }
        request.send().await.map_err(|_| unreachable(provider))
    }
}

impl CloudEngine for CloudClient {
    fn check_key<'a>(&'a self, provider: CloudProvider, key: &'a str) -> BoxFuture<'a, Result<(), LlmError>> {
        Box::pin(within(provider, KEY_CHECK_LIMIT, async move {
            let response = self.send(provider, CloudCall::KeyCheck, key, None).await?;
            let status = response.status().as_u16();
            match status {
                200..300 => Ok(()),
                // No model is named by a key check.
                404 => Err(reported(provider, status)),
                _ => Err(refusal(provider, status, retry_after(&response).as_deref())),
            }
        }))
    }

    fn generate<'a>(
        &'a self,
        entry: &'a CloudModelEntry,
        key: &'a str,
        request: &'a LlmRequest,
    ) -> BoxFuture<'a, Result<LlmResult, LlmError>> {
        let provider = entry.provider;
        Box::pin(within(provider, ANSWER_LIMIT, async move {
            let body = request_body(entry, request)?;
            let mut response = self.send(provider, CloudCall::Chat, key, Some(body)).await?;
            let (status, after) = (response.status().as_u16(), retry_after(&response));
            let mut all = Some(Vec::new());
            // An error status needs no body: its sentence comes from the status alone.
            if response.status().is_success() {
                while let Some(piece) = response.chunk().await.map_err(|_| unreachable(provider))? {
                    if !all.as_mut().is_some_and(|all| take(all, &piece)) {
                        all = None;
                        break;
                    }
                }
            }
            read_reply(entry, status, after.as_deref(), all.as_deref())
        }))
    }
}

#[cfg(test)]
mod tests {
    use dbsc_core::{AiOptions, ReplyProfile, SendTables};

    use super::*;

    const OR: CloudProvider = CloudProvider::OpenRouter;
    const OC: CloudProvider = CloudProvider::OllamaCloud;

    fn entry(provider: CloudProvider) -> CloudModelEntry {
        CloudModelEntry {
            provider,
            model: "maker/fake-model".into(),
            name: "Fake".into(),
            profile: ReplyProfile::SqlBlock,
            send_tables: SendTables::Wide,
            send_views: false,
            offered: true,
        }
    }

    fn request(user: &str) -> LlmRequest {
        // Options of the local engine that must not reach a provider.
        let options = AiOptions { max_output_tokens: 700, context_tokens: 4096, ..AiOptions::default() };
        LlmRequest { system: vec!["rules".into(), "schema".into()], user: user.into(), options, progress: None }
    }

    fn sent(provider: CloudProvider) -> Value {
        serde_json::from_str(&request_body(&entry(provider), &request("how many?")).unwrap()).unwrap()
    }

    fn said(result: Result<impl std::fmt::Debug, LlmError>) -> String {
        match result.unwrap_err() {
            LlmError::Failed(message) => message,
            other => panic!("{other:?}"),
        }
    }

    fn reply(provider: CloudProvider, status: u16, body: &str) -> Result<LlmResult, LlmError> {
        read_reply(&entry(provider), status, None, Some(body.as_bytes()))
    }

    #[test]
    fn the_openrouter_request_is_the_adrs() {
        let messages = json!([{"role": "system", "content": "rules\n\nschema"}, {"role": "user", "content": "how many?"}]);
        assert_eq!(
            sent(OR),
            json!({"model": "maker/fake-model", "messages": messages, "temperature": 0, "max_tokens": 2048, "stream": false,
                   "provider": {"zdr": true, "data_collection": "deny", "require_parameters": true}})
        );
    }

    #[test]
    fn the_ollama_cloud_request_is_the_adrs() {
        let messages = json!([{"role": "system", "content": "rules\n\nschema"}, {"role": "user", "content": "how many?"}]);
        assert_eq!(
            sent(OC),
            json!({"model": "maker/fake-model", "messages": messages, "stream": false,
                   "options": {"temperature": 0, "num_predict": 2048}})
        );
    }

    #[test]
    fn a_request_over_the_size_limit_is_not_built() {
        for provider in CloudProvider::ALL {
            let empty = request_body(&entry(provider), &request("")).unwrap().chars().count();
            // Two bytes each: the limit counts characters.
            let fits = "\u{e9}".repeat(MAX_REQUEST - empty);
            assert!(request_body(&entry(provider), &request(&fits)).is_ok());
            let message = said(request_body(&entry(provider), &request(&format!("{fits}x"))));
            assert!(message.contains("too long"), "{message}");
        }
    }

    #[test]
    fn an_openrouter_reply_is_read_with_its_usage_and_cost() {
        let body = r#"{"choices":[{"message":{"content":"```sql\nSELECT 1\n```"},"finish_reason":"stop"}],
                       "usage":{"prompt_tokens":12,"completion_tokens":5,"cost":0.000123}}"#;
        let result = reply(OR, 200, body).unwrap();
        assert_eq!(
            (result.text.as_str(), result.model.as_str(), result.cut_off),
            ("```sql\nSELECT 1\n```", "maker/fake-model", false)
        );
        let usage =
            LlmUsage { prompt_tokens: Some(12), output_tokens: Some(5), cost_micro_usd: Some(123), ..LlmUsage::default() };
        assert_eq!(result.usage, Some(usage));

        let cut = reply(OR, 200, r#"{"choices":[{"message":{"content":"SELECT"},"finish_reason":"length"}]}"#).unwrap();
        assert!(cut.cut_off);
        assert_eq!(cut.usage, Some(LlmUsage::default()));
    }

    #[test]
    fn an_ollama_cloud_reply_is_read_with_its_usage() {
        let body = r#"{"message":{"content":"SELECT 1"},"done":true,"done_reason":"stop","prompt_eval_count":12,"eval_count":5}"#;
        let result = reply(OC, 200, body).unwrap();
        assert_eq!((result.text.as_str(), result.cut_off), ("SELECT 1", false));
        let usage = LlmUsage { prompt_tokens: Some(12), output_tokens: Some(5), ..LlmUsage::default() };
        assert_eq!(result.usage, Some(usage));

        let cut = reply(OC, 200, r#"{"message":{"content":"SEL"},"done":true,"done_reason":"length"}"#).unwrap();
        assert!(cut.cut_off);
    }

    #[test]
    fn a_reply_that_is_not_as_expected_is_a_plain_error() {
        for (provider, body) in [
            (OR, "not json"),
            (OR, "{}"),
            (OR, r#"{"choices":[]}"#),
            (OR, r#"{"choices":[{"message":{"content":null}}]}"#),
            (OR, r#"{"choices":[{"message":{"content":"SELECT 1"},"finish_reason":"error"}]}"#),
            (OR, r#"{"choices":[{"message":{"content":"SELECT 1"},"error":{"message":"x"}}]}"#),
            (OC, "not json"),
            (OC, r#"{"message":{"content":"SELECT 1"}}"#),
            (OC, r#"{"message":{"content":"SELECT 1"},"done":false}"#),
            (OC, r#"{"done":true}"#),
            (OC, r#"{"message":{"content":"SELECT 1"},"done":true,"error":"x"}"#),
        ] {
            let expected = format!("{} reported an error (HTTP 200).", provider.name());
            assert_eq!(said(reply(provider, 200, body)), expected, "{body}");
        }
    }

    #[test]
    fn an_error_code_inside_a_200_reply_is_read() {
        let credit = "OpenRouter says the account has no credit left.";
        assert_eq!(said(reply(OR, 200, r#"{"error":{"code":402,"message":"x"}}"#)), credit);
        assert_eq!(said(reply(OR, 200, r#"{"choices":[{"error":{"code":402}}]}"#)), credit);
    }

    #[test]
    fn every_provider_status_has_its_sentence() {
        for provider in CloudProvider::ALL {
            let name = provider.name();
            let unreachable = format!("{name} cannot be reached over a secure connection. Check the internet connection.");
            for (status, expected) in [
                (401, format!("{name} did not accept the key. Type it again in AI setup.")),
                (402, format!("{name} says the account has no credit left.")),
                (403, format!("{name} refused the request. Check the account.")),
                (404, format!("{name} no longer offers this model. Choose another in AI setup.")),
                (429, format!("{name} says too many requests. Try again later.")),
                (301, unreachable.clone()),
                (307, unreachable.clone()),
                (500, format!("{name} reported an error (HTTP 500).")),
            ] {
                assert_eq!(said(Err::<(), _>(refusal(provider, status, None))), expected);
                assert_eq!(said(reply(provider, status, "{}")), expected);
            }
        }
        assert_eq!(
            said(Err::<(), _>(refusal(OR, 503, None))),
            "No provider of this model meets the privacy settings right now. Try again later."
        );
        assert_eq!(said(Err::<(), _>(refusal(OC, 503, None))), "Ollama Cloud reported an error (HTTP 503).");
    }

    #[test]
    fn retry_after_is_shown_only_as_a_number() {
        assert_eq!(
            said(Err::<(), _>(refusal(OR, 429, Some("30")))),
            "OpenRouter says too many requests. Try again in 30 seconds."
        );
        for other in ["Thu, 31 Dec 2026 10:00:00 GMT", "soon", "-1", "3.5", "", "99999999999999999999"] {
            let message = said(Err::<(), _>(refusal(OR, 429, Some(other))));
            assert_eq!(message, "OpenRouter says too many requests. Try again later.", "{other}");
        }
    }

    #[test]
    fn a_provider_body_is_never_shown() {
        const MARK: &str = "SECRET-IN-BODY";
        let bodies = [
            MARK.to_string(),
            format!(r#"{{"error":"{MARK}"}}"#),
            format!(r#"{{"error":{{"code":"{MARK}","message":"{MARK}"}}}}"#),
            format!(r#"{{"choices":[{{"error":{{"message":"{MARK}"}}}}]}}"#),
        ];
        for provider in CloudProvider::ALL {
            for status in [200, 401, 402, 403, 404, 429, 500, 503] {
                for body in &bodies {
                    let error = read_reply(&entry(provider), status, Some(MARK), Some(body.as_bytes())).unwrap_err();
                    assert!(!format!("{error} {error:?}").contains(MARK), "{status} {body}");
                }
            }
        }
    }

    #[test]
    fn a_reply_over_the_size_limits_is_an_error() {
        let mut all = Vec::new();
        assert!(take(&mut all, &vec![b'x'; MAX_BYTES]));
        assert!(!take(&mut all, b"x"));
        assert!(all.len() <= MAX_BYTES);
        for provider in CloudProvider::ALL {
            let expected = format!("{} reported an error (HTTP 200).", provider.name());
            assert_eq!(said(read_reply(&entry(provider), 200, None, None)), expected);
        }
        assert_eq!(
            said(read_reply(&entry(OR), 401, None, None)),
            "OpenRouter did not accept the key. Type it again in AI setup."
        );

        let answer = |length: usize| {
            let body = json!({"message": {"content": "x".repeat(length)}, "done": true}).to_string();
            reply(OC, 200, &body)
        };
        assert_eq!(answer(MAX_ANSWER).unwrap().text.len(), MAX_ANSWER);
        assert_eq!(said(answer(MAX_ANSWER + 1)), "Ollama Cloud reported an error (HTTP 200).");
    }

    #[tokio::test]
    async fn the_time_limit_has_its_sentence() {
        let never = std::future::pending::<Result<(), LlmError>>();
        let waited = tokio::time::timeout(Duration::from_secs(5), within(OC, Duration::from_millis(20), never)).await;
        assert_eq!(said(waited.expect("the limit ends the wait")), "Ollama Cloud did not answer within 0 seconds.");
        assert_eq!((KEY_CHECK_LIMIT.as_secs(), ANSWER_LIMIT.as_secs()), (10, 120));
    }
}
