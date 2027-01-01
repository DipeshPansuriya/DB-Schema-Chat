//! The installed Ollama, on 127.0.0.1 unless another host was set at start. Every runtime option goes with each request, so nothing depends on the
//! server's own defaults. Only tags from the built-in list are ever sent. Reply bodies are never repeated to the user.

use std::collections::HashMap;
use std::net::IpAddr;
use std::sync::Arc;
use std::time::Duration;

use dbsc_core::{
    AiOptions, BoxFuture, DownloadProgress, DownloadReport, EngineStatus, InstalledModel, LlmError, LlmRequest, LlmResult,
    LlmUsage, LocalEngine, ModelEntry,
};
use serde::Serialize;
use serde_json::Value;
use tokio::time::timeout;

use crate::catalog;
use crate::outbound::{EngineHttp, Method, Response};

/// Characters of one answer.
const MAX_REPLY: usize = 200_000;
/// Bytes of one streamed line, or of a whole short reply.
const MAX_BYTES: usize = 1_000_000;
const STATUS_LIMIT: Duration = Duration::from_secs(3);
const CUT_OFF: &str = "The model reply was cut off. Raise the longest answer in Settings, Advanced.";
const NOT_JSON: &str = "The AI engine sent a reply that is not JSON.";
const DOWNLOAD_FAILED: &str = "The download failed. Check the internet connection and try again.";
const BROKE: &str = "The connection to the AI engine broke. Try again.";

fn failed(message: impl Into<String>) -> LlmError {
    LlmError::Failed(message.into())
}

#[derive(Serialize)]
struct Options {
    num_ctx: i32,
    /// 0 keeps the model on the CPU.
    #[serde(skip_serializing_if = "Option::is_none")]
    num_gpu: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    num_thread: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    temperature: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    num_predict: Option<i32>,
}

impl Options {
    fn new(o: &AiOptions) -> Self {
        Self { num_ctx: o.context_tokens, num_gpu: o.gpu_layers, num_thread: o.threads, temperature: None, num_predict: None }
    }
}

#[derive(Serialize)]
struct Message<'a> {
    role: &'static str,
    content: &'a str,
}

#[derive(Serialize)]
struct Chat<'a> {
    model: &'a str,
    messages: [Message<'a>; 2],
    stream: bool,
    think: bool,
    keep_alive: &'a str,
    /// Fail instead of silently cutting the schema or dropping it while generating.
    truncate: bool,
    shift: bool,
    options: Options,
    #[serde(skip_serializing_if = "Option::is_none")]
    format: Option<&'a Value>,
}

#[derive(Serialize)]
struct Unload<'a> {
    model: &'a str,
    keep_alive: i32,
}

/// No prompt: the engine only loads. The options must match the question's, or it loads a second time.
#[derive(Serialize)]
struct Load<'a> {
    model: &'a str,
    keep_alive: &'a str,
    options: Options,
}

#[derive(Serialize)]
struct Pull<'a> {
    model: &'a str,
    stream: bool,
}

/// The reply read line by line, never holding more than `MAX_BYTES` of an unfinished line.
struct Lines {
    response: Response,
    buffer: Vec<u8>,
    ended: bool,
}

impl Lines {
    fn new(response: Response) -> Self {
        Self { response, buffer: Vec::new(), ended: false }
    }

    async fn next(&mut self, too_long: &str) -> Result<Option<String>, LlmError> {
        let mut searched = 0;
        loop {
            if let Some(end) = self.buffer[searched..].iter().position(|&b| b == b'\n') {
                let mut line: Vec<u8> = self.buffer.drain(..=searched + end).collect();
                line.pop();
                return Ok(Some(text(line)));
            }
            searched = self.buffer.len();
            if self.buffer.len() > MAX_BYTES {
                return Err(failed(too_long));
            }
            if self.ended {
                return Ok((!self.buffer.is_empty()).then(|| text(std::mem::take(&mut self.buffer))));
            }
            match self.response.chunk().await.map_err(|_| failed(BROKE))? {
                Some(chunk) => self.buffer.extend_from_slice(&chunk),
                None => self.ended = true,
            }
        }
    }
}

fn text(mut line: Vec<u8>) -> String {
    if line.last() == Some(&b'\r') {
        line.pop();
    }
    String::from_utf8_lossy(&line).into_owned()
}

/// The start of a reply body, up to `MAX_BYTES`; `None` when there is more.
async fn body(response: &mut Response) -> Result<Option<Vec<u8>>, LlmError> {
    let mut all = Vec::new();
    while let Some(chunk) = response.chunk().await.map_err(|_| failed(BROKE))? {
        all.extend_from_slice(&chunk);
        if all.len() > MAX_BYTES {
            return Ok(None);
        }
    }
    Ok(Some(all))
}

fn models(reply: &Value) -> impl Iterator<Item = &serde_json::Map<String, Value>> {
    reply["models"].as_array().into_iter().flatten().filter_map(Value::as_object)
}

fn named(model: &serde_json::Map<String, Value>, field: &str) -> String {
    model.get(field).and_then(Value::as_str).unwrap_or_default().to_string()
}

/// Length as the reference counted it.
fn units(text: &str) -> usize {
    text.encode_utf16().count()
}

/// A rough estimate (4 characters to a token); truncate=false catches what it lets through.
fn ensure_fits(request: &LlmRequest) -> Result<(), LlmError> {
    let o = &request.options;
    let tokens = (request.system.iter().map(|s| units(s)).sum::<usize>() + units(&request.user)) / 4;
    if tokens as i64 + i64::from(o.max_output_tokens.min(512)) > i64::from(o.context_tokens) {
        return Err(failed(format!(
            "This question with its schema needs about {tokens} tokens, and the AI's context is {}. \
             Raise Context size in Settings, Advanced, or exclude tables you do not need.",
            o.context_tokens
        )));
    }
    Ok(())
}

const LOCAL: &str = "127.0.0.1";

/// Host and port are read once at start, never from a request. An IPv6 address goes in brackets.
fn origin(host: &str, port: u16) -> String {
    if host.contains(':') { format!("http://[{host}]:{port}") } else { format!("http://{host}:{port}") }
}

#[cfg(test)]
fn address(port: u16, path: &str) -> String {
    origin(LOCAL, port) + path
}

pub struct OllamaEngine {
    origin: String,
    remote: bool,
    options: Arc<dyn Fn() -> AiOptions + Send + Sync>,
    http: EngineHttp,
}

impl OllamaEngine {
    /// The engine on this computer. `options` is asked on every call, so a saved change applies at once.
    pub fn new(port: u16, options: Arc<dyn Fn() -> AiOptions + Send + Sync>) -> Self {
        Self::at(LOCAL, port, options)
    }

    /// The engine at `host`, a host name or an IP address; one that is not a loopback address is remote.
    pub fn at(host: &str, port: u16, options: Arc<dyn Fn() -> AiOptions + Send + Sync>) -> Self {
        let remote = !host.parse::<IpAddr>().is_ok_and(|address| address.is_loopback());
        let http = if remote { EngineHttp::for_host(host) } else { EngineHttp::new() };
        Self { origin: origin(host, port), remote, options, http }
    }

    /// A refused connection means the engine is not running.
    async fn send(&self, method: Method, path: &str, json: Option<&impl Serialize>) -> Result<Response, LlmError> {
        let url = format!("{}{path}", self.origin);
        let mut request = self.http.request(method, &url).map_err(|_| LlmError::EngineNotRunning)?;
        if let Some(json) = json {
            request = request.json(json);
        }
        let mut response = request.send().await.map_err(|_| LlmError::EngineNotRunning)?;
        let status = response.status();
        if status.is_success() {
            return Ok(response);
        }
        // The body is only looked at, never repeated: it can echo the prompt.
        let said = String::from_utf8_lossy(&body(&mut response).await?.unwrap_or_default()).to_lowercase();
        Err(failed(if said.contains("context length") || said.contains("context size") {
            "The question with its schema does not fit the AI's context. Raise Context size in Settings, Advanced, or use fewer tables."
                .to_string()
        } else if said.contains("memory") {
            "Not enough memory. Close other programs or choose the Light model.".to_string()
        } else {
            format!("The AI engine returned HTTP {}.", status.as_u16())
        }))
    }

    async fn get(&self, path: &str) -> Result<Value, LlmError> {
        limited(STATUS_LIMIT, async {
            let mut response = self.send(Method::GET, path, None::<&()>).await?;
            let bytes = body(&mut response).await?.ok_or_else(|| failed(NOT_JSON))?;
            serde_json::from_slice(&bytes).map_err(|_| failed(NOT_JSON))
        })
        .await
    }

    async fn loaded(&self) -> Result<Vec<String>, LlmError> {
        Ok(models(&self.get("/api/ps").await?).map(|m| named(m, "name")).collect())
    }

    /// A post whose answer is of no interest beyond having arrived.
    async fn tell(&self, seconds: i32, json: &impl Serialize) -> Result<(), LlmError> {
        limited(seconds_of(seconds), async {
            let mut response = self.send(Method::POST, "/api/generate", Some(json)).await?;
            body(&mut response).await.map(|_| ())
        })
        .await
    }

    async fn unload_others_and_load(&self, model: &ModelEntry) -> Result<(), LlmError> {
        let o = (self.options)();
        let ours = |tag: &String| tag != &model.ollama.tag && catalog::models().iter().any(|m| &m.ollama.tag == tag);
        for other in self.loaded().await?.iter().filter(|tag| ours(tag)) {
            self.tell(o.model_timeout_seconds, &Unload { model: other, keep_alive: 0 }).await?;
        }
        let load = Load { model: &model.ollama.tag, keep_alive: &o.keep_alive, options: Options::new(&o) };
        self.tell(o.model_timeout_seconds, &load).await
    }

    /// The time limit covers the whole exchange, the streamed reply included.
    async fn chat(&self, model: &ModelEntry, request: &LlmRequest, schema: Option<&Value>) -> Result<LlmResult, LlmError> {
        let o = &request.options;
        ensure_fits(request)?;
        let system = request.system.join("\n\n");
        let chat = Chat {
            model: &model.ollama.tag,
            messages: [Message { role: "system", content: &system }, Message { role: "user", content: &request.user }],
            stream: true,
            think: o.think,
            keep_alive: &o.keep_alive,
            truncate: false,
            shift: false,
            options: Options { temperature: Some(0), num_predict: Some(o.max_output_tokens), ..Options::new(o) },
            format: schema,
        };
        let (content, last) = limited(seconds_of(o.model_timeout_seconds), async {
            let response = self.send(Method::POST, "/api/chat", Some(&chat)).await?;
            read_answer(response, request).await
        })
        .await?;
        // A reply at the length limit is handed on: the caller decides whether what is there can be used.
        let cut_off = last["done_reason"] == "length";
        let number = |name: &str| last[name].as_i64();
        let ms = |name: &str| number(name).map(|nanoseconds| nanoseconds / 1_000_000);
        let usage = LlmUsage {
            prompt_tokens: number("prompt_eval_count"),
            output_tokens: number("eval_count"),
            load_ms: ms("load_duration"),
            prompt_ms: ms("prompt_eval_duration"),
            output_ms: ms("eval_duration"),
            cost_micro_usd: None,
        };
        Ok(LlmResult { text: content, model: model.ollama.tag.clone(), usage: Some(usage), cut_off })
    }

    /// Ollama resumes a stopped pull and checks every layer's digest itself. A download can take hours: the limit is
    /// on silence between two lines, not on the whole exchange.
    async fn pull(&self, model: &ModelEntry, progress: DownloadReport) -> Result<(), LlmError> {
        let idle = seconds_of((self.options)().model_timeout_seconds);
        let silent = |_| failed(DOWNLOAD_FAILED);
        let pull = Pull { model: &model.ollama.tag, stream: true };
        let response = timeout(idle, self.send(Method::POST, "/api/pull", Some(&pull))).await.map_err(silent)??;
        let mut lines = Lines::new(response);
        let mut layers: HashMap<String, (u64, u64)> = HashMap::new();
        while let Some(line) = timeout(idle, lines.next(DOWNLOAD_FAILED)).await.map_err(silent)?? {
            if line.is_empty() {
                continue;
            }
            let chunk: Value = serde_json::from_str(&line).map_err(|_| failed(NOT_JSON))?;
            if !chunk.is_object() {
                return Err(failed(DOWNLOAD_FAILED));
            }
            if let Some(error) = chunk["error"].as_str() {
                let full = error.to_lowercase().contains("space");
                return Err(failed(if full { "Not enough disk space for the download." } else { DOWNLOAD_FAILED }));
            }
            let status = chunk["status"].as_str().unwrap_or_default();
            if let (Some(digest), Some(total)) = (chunk["digest"].as_str(), chunk["total"].as_u64()) {
                layers.insert(digest.to_string(), (chunk["completed"].as_u64().unwrap_or(0), total));
            }
            let done = layers.values().fold(0u64, |sum, l| sum.saturating_add(l.0));
            // The first layer is the model; the built-in size keeps the bar from jumping when small ones appear.
            let all = model.ollama.bytes.max(layers.values().fold(0u64, |sum, l| sum.saturating_add(l.1)));
            if status.starts_with("verifying") {
                progress(DownloadProgress { completed: done, total: all, verifying: true });
            } else if status == "success" {
                return Ok(());
            } else if !chunk["total"].is_null() {
                progress(DownloadProgress { completed: done, total: all, verifying: false });
            }
        }
        Err(failed(DOWNLOAD_FAILED)) // ended without "success"
    }
}

fn seconds_of(seconds: i32) -> Duration {
    Duration::from_secs(u64::try_from(seconds).unwrap_or(0))
}

/// Dropping the work at the limit closes the connection, which stops the model.
async fn limited<T>(limit: Duration, work: impl Future<Output = Result<T, LlmError>>) -> Result<T, LlmError> {
    timeout(limit, work).await.unwrap_or_else(|_| {
        Err(failed(format!(
            "The AI did not finish within {} seconds. Raise the AI time limit in Settings, Advanced, or choose the Light model.",
            limit.as_secs()
        )))
    })
}

/// One JSON object per line; the last one has done=true and the counts.
async fn read_answer(response: Response, request: &LlmRequest) -> Result<(String, Value), LlmError> {
    let mut lines = Lines::new(response);
    let (mut content, mut length) = (String::new(), 0);
    while let Some(line) = lines.next(CUT_OFF).await? {
        if line.is_empty() {
            continue;
        }
        let chunk: Value = serde_json::from_str(&line).map_err(|_| failed(NOT_JSON))?;
        if !chunk.is_object() {
            return Err(failed(NOT_JSON));
        }
        if !chunk["error"].is_null() {
            return Err(failed("The AI engine reported an error while answering."));
        }
        if let Some(piece) = chunk["message"]["content"].as_str().filter(|p| !p.is_empty()) {
            content.push_str(piece);
            length += units(piece);
            if length > MAX_REPLY {
                return Err(failed(CUT_OFF));
            }
            if let Some(progress) = &request.progress {
                progress(length);
            }
        }
        if chunk["done"] == true {
            return Ok((content, chunk));
        }
    }
    Err(failed(CUT_OFF))
}

/// "choose the Light model" is no advice to who already has the lightest of the built-in ones: left out of the message.
fn advised<T>(model: &ModelEntry, result: Result<T, LlmError>) -> Result<T, LlmError> {
    let lightest = catalog::models().iter().min_by_key(|m| m.memory_mb);
    match result {
        Err(LlmError::Failed(said)) if lightest.is_some_and(|light| light.ollama.tag == model.ollama.tag) => {
            Err(failed(said.replace(", or choose the Light model", "").replace(" or choose the Light model", "")))
        }
        other => other,
    }
}

impl LocalEngine for OllamaEngine {
    fn id(&self) -> &'static str {
        "ollama"
    }

    fn remote(&self) -> bool {
        self.remote
    }

    fn status(&self) -> BoxFuture<'_, Result<EngineStatus, LlmError>> {
        Box::pin(async {
            let found = async {
                let version = self.get("/api/version").await?["version"].as_str().map(String::from);
                let loaded_model = self.loaded().await?.into_iter().next();
                Ok::<_, LlmError>(EngineStatus { running: true, version, loaded_model })
            };
            Ok(found.await.unwrap_or(EngineStatus { running: false, version: None, loaded_model: None }))
        })
    }

    fn installed(&self) -> BoxFuture<'_, Result<Vec<InstalledModel>, LlmError>> {
        Box::pin(async {
            let reply = self.get("/api/tags").await?;
            Ok(models(&reply).map(|m| InstalledModel { tag: named(m, "name"), digest: named(m, "digest") }).collect())
        })
    }

    fn download<'a>(&'a self, model: &'a ModelEntry, progress: DownloadReport) -> BoxFuture<'a, Result<(), LlmError>> {
        Box::pin(self.pull(model, progress))
    }

    fn load<'a>(&'a self, model: &'a ModelEntry) -> BoxFuture<'a, Result<(), LlmError>> {
        Box::pin(async move { advised(model, self.unload_others_and_load(model).await) })
    }

    fn generate<'a>(
        &'a self,
        model: &'a ModelEntry,
        request: &'a LlmRequest,
        schema: Option<&'a Value>,
    ) -> BoxFuture<'a, Result<LlmResult, LlmError>> {
        Box::pin(async move { advised(model, self.chat(model, request, schema).await) })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn another_host_is_asked_at_its_own_name_and_is_remote() {
        let options = || Arc::new(AiOptions::default) as Arc<dyn Fn() -> AiOptions + Send + Sync>;
        for (host, origin, remote) in [
            ("127.0.0.1", "http://127.0.0.1:11434", false),
            ("::1", "http://[::1]:11434", false),
            ("engine", "http://engine:11434", true),
            ("10.0.0.5", "http://10.0.0.5:11434", true),
        ] {
            let engine = OllamaEngine::at(host, 11434, options());
            assert_eq!((engine.origin.as_str(), LocalEngine::remote(&engine)), (origin, remote), "{host}");
        }
        assert!(!LocalEngine::remote(&OllamaEngine::new(11434, options())));
    }

    #[test]
    fn the_address_is_this_computer_and_ollamas_port_unless_set() {
        assert_eq!(address(11434, "/api/chat"), "http://127.0.0.1:11434/api/chat");
        assert_eq!(address(12345, "/api/tags"), "http://127.0.0.1:12345/api/tags");
    }
}
