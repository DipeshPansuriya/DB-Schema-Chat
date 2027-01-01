//! The real cloud client against listeners on this computer. Both provider names are pointed at the listener by a
//! DNS override, so nothing here leaves the computer. No key here is real.

use std::sync::{Arc, Mutex};
use std::time::Duration;

use dbsc_ai::{CloudClient, cloud_catalog};
use dbsc_core::{AiOptions, CloudEngine, CloudModelEntry, CloudProvider, LlmError, LlmRequest, ReplyProfile, SendTables};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};

const KEY: &str = "sk-fake-test-key-0000";
const QUESTION: &str = "a-question-that-must-not-travel-in-clear";

/// A self-signed certificate for openrouter.ai and ollama.com, made for this test; its private key was not kept.
const SELF_SIGNED: &[&str] = &[
    "308202fd308201e5a003020102020900a50e47885686c573300d06092a864886f70d01010b05003018311630140603550403",
    "0c0d6f70656e726f757465722e61693020170d3236313233313038353531305a180f32313236313230373038353531305a30",
    "183116301406035504030c0d6f70656e726f757465722e616930820122300d06092a864886f70d01010105000382010f0030",
    "82010a0282010100e21d3ab1c27a5d909bd7e4ef188e965491f7df4cb9957f35da0ffb7d4ffceceaf43ec88d7e21e140c822",
    "da2e818f3f790b07161cc1119a1dfbb5dc704002ec375c4960b9b188db863e5f5fe907afae2116a3361cd3d9947a8bdc693a",
    "7c02bcd1350a6a0a1af735ef52efad47ae35f449259766d1dc4adbc7a9a9ee480e822dfe649b332189c2e7b02bf725061d1c",
    "139fddc18a27282ae67efd4595f6b0e04a1592148cdd6e8a57c69f89c28a772e55a35940d071cf1e2a0fcec168a9f263de75",
    "9b4338e1e093abe541117c30ba8f66da271046fb3d275be50202bd185e95a1a5df67e163eaef3ab241620e4ec2f9903311ee",
    "a6e5548294322cd9ec3b9480b5dd0203010001a348304630240603551d11041d301b820d6f70656e726f757465722e616982",
    "0a6f6c6c616d612e636f6d30090603551d130402300030130603551d25040c300a06082b06010505070301300d06092a8648",
    "86f70d01010b050003820101000a42c28c148d00068ecfa83575668c09a086bf8ad42b78dd02a84568726d8538968dacf7de",
    "543ba9228aa713d9b3fefff05afdb12c86e12ad17927cd148de1f4b97a1e589efe3e3f672d156809468301fdd666f8c0394b",
    "3f4514fe5bfc5a54f7910d76457f283f6188faa44a123d07aaa6f495790fb651abfc3116c6d53187137cd30b78405935ead6",
    "fe119d2ae45423916a3ff30d7133ad79caf6053293a04ea5edb0e3621b08dc399d3449261e7cd86bf4ff8f3842173eb329d2",
    "24bc1c0ca3a9674c8a7f3e0a4ea81d8b975eb554e714149741e04d75bf2bb04fd1f6c40bec3df9038c51ba5452d1be42dda5",
    "dc4a528daeb82f6edd1cb0544071aee036be43",
];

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

fn question() -> LlmRequest {
    LlmRequest { system: vec!["rules".into()], user: QUESTION.into(), options: AiOptions::default(), progress: None }
}

fn unreachable(provider: CloudProvider) -> LlmError {
    let name = provider.name();
    LlmError::Failed(format!("{name} cannot be reached over a secure connection. Check the internet connection."))
}

/// One TLS record: its type and its content.
async fn record(socket: &mut TcpStream) -> Option<(u8, Vec<u8>)> {
    let mut head = [0; 5];
    socket.read_exact(&mut head).await.ok()?;
    let mut body = vec![0; usize::from(u16::from_be_bytes([head[3], head[4]]))];
    socket.read_exact(&mut body).await.ok()?;
    Some((head[0], body))
}

/// Accepts one connection after another, hands the first record to `seen` and runs `answer`.
async fn listener<A, F>(answer: A) -> (std::net::SocketAddr, Arc<Mutex<Vec<Vec<u8>>>>)
where
    A: Fn(TcpStream, Arc<Mutex<Vec<Vec<u8>>>>) -> F + Send + 'static,
    F: Future<Output = ()> + Send + 'static,
{
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    let seen = Arc::new(Mutex::new(Vec::new()));
    let shared = seen.clone();
    tokio::spawn(async move {
        while let Ok((socket, _)) = listener.accept().await {
            tokio::spawn(answer(socket, shared.clone()));
        }
    });
    (address, seen)
}

fn contains(all: &[u8], part: &str) -> bool {
    all.windows(part.len()).any(|w| w == part.as_bytes())
}

async fn each_call(client: &CloudClient, provider: CloudProvider) -> [LlmError; 2] {
    let work = async {
        [
            client.check_key(provider, KEY).await.expect_err("the key check must fail"),
            client.generate(&entry(provider), KEY, &question()).await.expect_err("the call must fail"),
        ]
    };
    tokio::time::timeout(Duration::from_secs(30), work).await.expect("the calls end")
}

/// Rule 2: the connection starts as TLS with the provider's name, and nothing is readable on the way.
#[tokio::test]
async fn the_cloud_client_speaks_tls_to_the_named_host() {
    let (address, seen) = listener(|mut socket, seen| async move {
        if let Some((kind, body)) = record(&mut socket).await {
            let mut whole = vec![kind];
            whole.extend(body);
            seen.lock().unwrap().push(whole);
        }
    })
    .await;
    let client = CloudClient::with_dns(address);
    for (provider, host) in [(CloudProvider::OpenRouter, "openrouter.ai"), (CloudProvider::OllamaCloud, "ollama.com")] {
        assert_eq!(each_call(&client, provider).await, [unreachable(provider), unreachable(provider)]);
        let got: Vec<_> = seen.lock().unwrap().drain(..).collect();
        assert_eq!(got.len(), 2, "one connection a call, no retry by the client");
        for hello in got {
            assert_eq!(hello[0], 22, "a TLS handshake record");
            assert!(contains(&hello, host));
            assert!(!contains(&hello, KEY) && !contains(&hello, QUESTION));
        }
    }
}

fn server_flight() -> Vec<u8> {
    let certificate: Vec<u8> = {
        let hex = SELF_SIGNED.concat();
        (0..hex.len()).step_by(2).map(|i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap()).collect()
    };
    let message = |kind: u8, body: &[u8]| {
        let mut all = vec![kind];
        all.extend_from_slice(&(body.len() as u32).to_be_bytes()[1..]);
        all.extend_from_slice(body);
        all
    };
    // ServerHello: TLS 1.2, no session, ECDHE-RSA-AES128-GCM-SHA256, an empty renegotiation_info.
    let mut hello = vec![3, 3];
    hello.extend([7; 32]);
    hello.extend([0, 0xc0, 0x2f, 0, 0, 5, 0xff, 0x01, 0, 1, 0]);
    let mut chain = (certificate.len() as u32).to_be_bytes()[1..].to_vec();
    chain.extend(&certificate);
    let mut certificates = (chain.len() as u32).to_be_bytes()[1..].to_vec();
    certificates.extend(chain);
    // ServerKeyExchange: x25519 and a signature that is never reached, because the certificate is checked first.
    let mut exchange = vec![3, 0, 29, 32];
    exchange.extend([9; 32]);
    exchange.extend([0x08, 0x04, 1, 0]);
    exchange.extend([1; 256]);

    let mut all = Vec::new();
    for part in [message(2, &hello), message(11, &certificates), message(12, &exchange), message(14, &[])] {
        all.extend([22, 3, 3]);
        all.extend((part.len() as u16).to_be_bytes());
        all.extend(part);
    }
    all
}

/// Rule 2: a certificate the computer does not trust ends the connection, with the alert that says so.
#[tokio::test]
async fn a_bad_certificate_is_not_accepted() {
    let (address, seen) = listener(|mut socket, seen| async move {
        record(&mut socket).await;
        socket.write_all(&server_flight()).await.unwrap();
        while let Some((kind, body)) = record(&mut socket).await {
            if kind == 21 {
                seen.lock().unwrap().push(body);
                break;
            }
        }
    })
    .await;
    let client = CloudClient::with_dns(address);
    for provider in CloudProvider::ALL {
        assert_eq!(each_call(&client, provider).await, [unreachable(provider), unreachable(provider)]);
    }
    tokio::time::sleep(Duration::from_millis(200)).await;
    let alerts = seen.lock().unwrap().clone();
    assert_eq!(alerts.len(), 4, "{alerts:?}");
    for alert in alerts {
        // Fatal, and one of: bad_certificate, unsupported_certificate, certificate_unknown, unknown_ca.
        assert_eq!(alert[0], 2);
        assert!([42, 43, 46, 48].contains(&alert[1]), "alert {}", alert[1]);
    }
}

#[tokio::test]
async fn a_key_that_cannot_be_a_key_is_not_sent() {
    let (address, seen) = listener(|mut socket, seen| async move {
        if let Some((_, body)) = record(&mut socket).await {
            seen.lock().unwrap().push(body);
        }
    })
    .await;
    let client = CloudClient::with_dns(address);
    let refused = LlmError::Failed("OpenRouter did not accept the key. Type it again in AI setup.".into());
    assert_eq!(client.check_key(CloudProvider::OpenRouter, "two words").await, Err(refused));
    assert!(seen.lock().unwrap().is_empty());
}

#[test]
fn the_built_in_cloud_list_offers_nothing_yet() {
    assert!(cloud_catalog::models().iter().all(|m| !m.offered));
    assert!(cloud_catalog::find(CloudProvider::OpenRouter, "maker/fake-model").is_none());
}

#[test]
fn a_cloud_list_line_is_the_adrs_form_and_takes_no_host() {
    let line = r#"{"provider":"ollama-cloud","model":"m","name":"M","profile":"sql-block",
                   "sendTables":"wide","sendViews":false,"offered":false}"#;
    let entry: CloudModelEntry = serde_json::from_str(line).unwrap();
    assert_eq!(entry.provider, CloudProvider::OllamaCloud);
    for provider in CloudProvider::ALL {
        assert_eq!(serde_json::to_value(provider).unwrap(), provider.id());
    }
    let with_host = line.replace(r#""offered":false"#, r#""offered":false,"host":"example.com""#);
    assert!(serde_json::from_str::<CloudModelEntry>(&with_host).is_err());
    let other_provider = line.replace("ollama-cloud", "example");
    assert!(serde_json::from_str::<CloudModelEntry>(&other_provider).is_err());
}
