//! The only outbound HTTP client of the app (PLAN.md 9.9). It refuses any host that is not this computer or the one
//! engine host set at start, follows no redirect and uses no proxy. These checks are code, never settings.

use std::net::{IpAddr, SocketAddr};
use std::time::Duration;

use dbsc_core::CloudProvider;
use reqwest::header::{AUTHORIZATION, HeaderValue};
use reqwest::{Client, ClientBuilder, RequestBuilder, Url, redirect, retry};
pub(crate) use reqwest::{Method, Response};

/// For the engine, over plain http: an IP address of this computer, or exactly the one host set at start (`EngineHost`,
/// ADR 0005, 4). No other name is accepted.
pub(crate) struct EngineHttp {
    client: Option<Client>,
    host: Option<String>,
}

#[derive(Debug)]
pub(crate) struct Refused;

impl EngineHttp {
    pub(crate) fn new() -> Self {
        // No client-wide time limit: each call has its own. A client that cannot be built reaches nothing.
        let client = Client::builder().redirect(redirect::Policy::none()).no_proxy().referer(false).build().ok();
        Self { client, host: None }
    }

    /// Also `host`, a name or an address as `EngineHost` gives it: lower case, no brackets.
    pub(crate) fn for_host(host: &str) -> Self {
        Self { host: Some(host.to_string()), ..Self::new() }
    }

    pub(crate) fn request(&self, method: Method, url: &str) -> Result<RequestBuilder, Refused> {
        let url = Url::parse(url).map_err(|_| Refused)?;
        // `host_str` writes an IPv6 address in brackets.
        let host = url.host_str().map(|host| host.trim_start_matches('[').trim_end_matches(']'));
        let allowed = host.is_some_and(|host| {
            host.parse::<IpAddr>().is_ok_and(|address| address.is_loopback()) || self.host.as_deref() == Some(host)
        });
        let plain = url.scheme() == "http" && url.username().is_empty() && url.password().is_none();
        match &self.client {
            Some(client) if allowed && plain => Ok(client.request(method, url)),
            _ => Err(Refused),
        }
    }
}

/// The two things asked of a cloud provider.
#[derive(Debug, Clone, Copy)]
pub(crate) enum CloudCall {
    KeyCheck,
    Chat,
}

/// For the cloud providers (ADR 0002): https to two fixed hosts, the certificate checked by the system, no redirect,
/// no proxy, no retry. Nothing here is a setting, and no caller can name a host, port or path.
pub(crate) struct CloudHttp(Option<Client>);

const CONNECT_LIMIT: Duration = Duration::from_secs(10);

fn host(provider: CloudProvider) -> &'static str {
    match provider {
        CloudProvider::OpenRouter => "openrouter.ai",
        CloudProvider::OllamaCloud => "ollama.com",
    }
}

fn endpoint(provider: CloudProvider, call: CloudCall) -> (Method, &'static str) {
    match (provider, call) {
        (CloudProvider::OpenRouter, CloudCall::KeyCheck) => (Method::GET, "/api/v1/key"),
        (CloudProvider::OpenRouter, CloudCall::Chat) => (Method::POST, "/api/v1/chat/completions"),
        (CloudProvider::OllamaCloud, CloudCall::KeyCheck) => (Method::GET, "/api/balance"),
        (CloudProvider::OllamaCloud, CloudCall::Chat) => (Method::POST, "/api/chat"),
    }
}

fn cloud_builder() -> ClientBuilder {
    Client::builder()
        .https_only(true)
        .redirect(redirect::Policy::none())
        .no_proxy()
        .referer(false)
        .retry(retry::never())
        .connect_timeout(CONNECT_LIMIT)
}

impl CloudHttp {
    pub(crate) fn new() -> Self {
        // A client that cannot be built reaches nothing.
        Self(cloud_builder().build().ok())
    }

    /// For tests: DNS only, and only towards this computer. The name in the URL and in the certificate check stays.
    pub(crate) fn with_dns(address: SocketAddr) -> Self {
        let build = || CloudProvider::ALL.into_iter().fold(cloud_builder(), |b, p| b.resolve(host(p), address)).build();
        Self(address.ip().is_loopback().then(build).and_then(Result::ok))
    }

    /// The only place a key leaves this process: the `Authorization` header of a request to its own provider.
    pub(crate) fn request(&self, provider: CloudProvider, call: CloudCall, key: &str) -> Result<RequestBuilder, Refused> {
        if key.len() > 512 || key.is_empty() || !key.bytes().all(|b| b.is_ascii_graphic()) {
            return Err(Refused);
        }
        let mut bearer = HeaderValue::from_str(&format!("Bearer {key}")).map_err(|_| Refused)?;
        bearer.set_sensitive(true);
        let client = self.0.as_ref().ok_or(Refused)?;
        let (method, path) = endpoint(provider, call);
        Ok(client.request(method, format!("https://{}{path}", host(provider))).header(AUTHORIZATION, bearer))
    }
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};

    use super::*;

    #[test]
    fn any_host_but_loopback_is_refused() {
        let http = EngineHttp::new();
        for url in [
            "http://example.com/api/tags",
            "http://localhost.example.com:11434/",
            "http://192.168.1.10:11434/",
            "http://0.0.0.0:11434/",
            "http://localhost:11434/",
            "http://127.0.0.1@example.com/",
            "http://user@127.0.0.1:11434/",
            "http://[::2]:11434/",
            "not a url",
        ] {
            assert!(http.request(Method::GET, url).is_err(), "{url}");
        }
    }

    #[test]
    fn only_the_one_named_host_is_added_to_loopback() {
        let http = EngineHttp::for_host("engine");
        for url in ["http://engine:11434/api/tags", "http://ENGINE:1/x", "http://127.0.0.1:1/x"] {
            assert!(http.request(Method::GET, url).is_ok(), "{url}");
        }
        for url in [
            "http://engine.example.com/",
            "http://engine2:11434/",
            "http://example.com/",
            "http://192.168.1.10:11434/",
            "https://engine:11434/",
            "http://user@engine:11434/",
            "http://engine@example.com/",
        ] {
            assert!(http.request(Method::GET, url).is_err(), "{url}");
        }
        let by_address = EngineHttp::for_host("fd00::5");
        assert!(by_address.request(Method::GET, "http://[fd00::5]:11434/x").is_ok());
        assert!(by_address.request(Method::GET, "http://[fd00::6]:11434/x").is_err());
    }

    #[test]
    fn loopback_addresses_are_allowed() {
        let http = EngineHttp::new();
        for url in ["http://127.0.0.1:1/x", "http://[::1]:1/x"] {
            assert!(http.request(Method::GET, url).is_ok(), "{url}");
        }
    }

    const KEY: &str = "sk-fake-test-key-0000";

    #[test]
    fn cloud_urls_are_the_two_fixed_hosts() {
        let http = CloudHttp::new();
        let built: Vec<String> = CloudProvider::ALL
            .into_iter()
            .flat_map(|provider| [CloudCall::KeyCheck, CloudCall::Chat].map(|call| (provider, call)))
            .map(|(provider, call)| {
                let request = http.request(provider, call, KEY).unwrap().build().unwrap();
                format!("{} {}", request.method(), request.url())
            })
            .collect();
        assert_eq!(
            built,
            [
                "GET https://openrouter.ai/api/v1/key",
                "POST https://openrouter.ai/api/v1/chat/completions",
                "GET https://ollama.com/api/balance",
                "POST https://ollama.com/api/chat",
            ]
        );
    }

    #[test]
    fn the_key_is_only_in_the_header() {
        let http = CloudHttp::new();
        for provider in CloudProvider::ALL {
            for call in [CloudCall::KeyCheck, CloudCall::Chat] {
                let request = http.request(provider, call, KEY).unwrap().build().unwrap();
                assert!(!request.url().as_str().contains(KEY));
                assert_eq!(request.headers().len(), 1, "no other header is added");
                let header = &request.headers()["authorization"];
                assert!(header.is_sensitive());
                assert_eq!(header.to_str().unwrap(), format!("Bearer {KEY}"));
                assert!(!format!("{request:?}").contains(KEY), "a printed request hides the key");
            }
        }
    }

    #[test]
    fn a_key_that_cannot_be_a_key_builds_no_request() {
        let http = CloudHttp::new();
        let long = "k".repeat(513);
        for key in ["", "a b", "a\r\nX-Other: 1", "cl\u{e9}", long.as_str()] {
            assert!(http.request(CloudProvider::OpenRouter, CloudCall::KeyCheck, key).is_err(), "{key:?}");
        }
        assert!(http.request(CloudProvider::OpenRouter, CloudCall::KeyCheck, &"k".repeat(512)).is_ok());
    }

    #[tokio::test]
    async fn the_cloud_client_refuses_plain_http() {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        listener.set_nonblocking(true).unwrap();
        let url = format!("http://{}/", listener.local_addr().unwrap());
        let client = CloudHttp::new().0.expect("the cloud client is built");
        let error = client.get(url).timeout(Duration::from_secs(5)).send().await.unwrap_err();
        assert!(error.is_builder(), "{error:?}");
        assert!(listener.accept().is_err(), "nothing was opened");
    }

    #[test]
    fn the_cloud_client_follows_no_redirect() {
        // The client prints nothing about its proxies, referer or a redirect policy that is left as it comes.
        for printed in [format!("{:?}", cloud_builder()), format!("{:?}", CloudHttp::new().0.expect("it is built"))] {
            assert!(printed.contains("redirect_policy: ") && printed.contains("Policy(None)"), "{printed}");
            assert!(!printed.contains("proxies") && !printed.contains("referer"), "{printed}");
        }
        assert!(format!("{:?}", cloud_builder()).contains("connect_timeout: 10s"));
    }

    #[test]
    fn a_dns_override_can_only_point_at_this_computer() {
        assert!(CloudHttp::with_dns("192.0.2.1:443".parse().unwrap()).0.is_none());
        assert!(CloudHttp::with_dns("127.0.0.1:1".parse().unwrap()).0.is_some());
    }

    fn sources(folder: &Path, found: &mut Vec<PathBuf>) {
        for entry in std::fs::read_dir(folder).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                sources(&path, found);
            } else if path.extension().is_some_and(|e| e == "rs") {
                found.push(path);
            }
        }
    }

    #[test]
    fn the_app_has_no_other_outbound_http_client() {
        let crates = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
        let mut found = Vec::new();
        for folder in std::fs::read_dir(crates).unwrap() {
            let source = folder.unwrap().path().join("src");
            if source.is_dir() {
                sources(&source, &mut found);
            }
        }
        let using: Vec<_> = found
            .iter()
            .filter(|path| std::fs::read_to_string(path).unwrap().contains("reqwest::"))
            .map(|path| path.strip_prefix(crates).unwrap().to_string_lossy().replace('\\', "/"))
            .collect();
        assert_eq!(using, ["dbsc-ai/src/outbound.rs"]);
    }
}
