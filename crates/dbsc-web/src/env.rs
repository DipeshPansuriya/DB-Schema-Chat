//! The project's `.env` (RULES `credential-storage`): read by name, never written into the process.

use std::net::{IpAddr, Ipv4Addr};
use std::path::{Path, PathBuf};

/// The folder whose `Cargo.toml` has `[workspace]`, searching from `from` upwards. No `.env` outside it is read.
pub fn find_project_root(from: &Path) -> Option<PathBuf> {
    from.ancestors()
        .find(|dir| {
            std::fs::read_to_string(dir.join("Cargo.toml"))
                .is_ok_and(|toml| toml.lines().any(|line| line.trim() == "[workspace]"))
        })
        .map(Path::to_path_buf)
}

/// Where the local AI engine listens unless `EnginePort` says otherwise.
const DEFAULT_ENGINE_PORT: u16 = 11434;

/// Where the app listens, and the one host name it is served under in public mode (ADR 0005, 3).
pub struct Network {
    pub bind: IpAddr,
    pub public_host: Option<String>,
}

/// A host name alone: no scheme, port, path, list or wildcard, and not an address.
fn is_host_name(text: &str) -> bool {
    let label = |part: &str| !part.is_empty() && part.chars().all(|c| c.is_ascii_alphanumeric() || c == '-');
    text.split('.').all(label) && text.parse::<IpAddr>().is_err()
}

/// Settings by name: the process environment first, then the project's `.env`. Never sets variables.
pub struct Settings {
    file: Vec<(String, String)>,
}

impl Settings {
    pub fn load(project_root: Option<&Path>) -> Self {
        let text = project_root.and_then(|root| std::fs::read_to_string(root.join(".env")).ok()).unwrap_or_default();
        let file = text
            .trim_start_matches('\u{feff}')
            .lines()
            .filter(|line| !line.trim_start().starts_with('#'))
            .filter_map(|line| line.split_once('='))
            .map(|(name, value)| (name.trim().to_string(), value.trim().to_string()))
            .filter(|(name, value)| !name.is_empty() && !value.is_empty())
            .collect();
        Self { file }
    }

    pub fn get(&self, name: &str) -> Option<String> {
        match std::env::var(name) {
            Ok(value) => Some(value),
            Err(_) => self.file.iter().find(|(n, _)| n == name).map(|(_, value)| value.clone()),
        }
    }

    /// `BindAddress`, else `127.0.0.1`, and `PublicHost`, which turns public mode on. Without it only this computer may
    /// be listened on; with it `AllowRegistration` may not be on (ADR 0005, 3).
    pub fn network(&self) -> Result<Network, String> {
        let bind = match self.get("BindAddress").as_deref().map(str::trim) {
            None | Some("") => IpAddr::V4(Ipv4Addr::LOCALHOST),
            Some(text) => text.parse().map_err(|_| "BindAddress must be an IP address.")?,
        };
        let public_host = match self.get("PublicHost").as_deref().map(str::trim) {
            None | Some("") => None,
            Some(text) if is_host_name(text) => Some(text.to_ascii_lowercase()),
            Some(_) => return Err("PublicHost must be one host name, without scheme, port or path.".into()),
        };
        if public_host.is_none() && !bind.is_loopback() {
            return Err("BindAddress is not an address of this computer alone: set PublicHost too.".into());
        }
        if public_host.is_some() && self.allow_registration() {
            return Err("AllowRegistration must not be true when PublicHost is set.".into());
        }
        Ok(Network { bind, public_host })
    }

    /// `AllowRegistration=true` lets more accounts be made after the first; anything else does not (ADR 0004, M2).
    pub fn allow_registration(&self) -> bool {
        self.get("AllowRegistration").is_some_and(|text| text.trim().eq_ignore_ascii_case("true"))
    }

    /// `CloudDailyLimit`, else 100: cloud model calls per day, 0 to 10000. Not settable from the app (ADR 0002).
    pub fn cloud_daily_limit(&self) -> Result<u32, String> {
        match self.get("CloudDailyLimit").as_deref().map(str::trim) {
            None | Some("") => Ok(100),
            Some(text) => text.parse().ok().filter(|&n| n <= 10_000).ok_or_else(|| "CloudDailyLimit must be 0 to 10000.".into()),
        }
    }

    /// `EngineHost`, else `127.0.0.1`: a host name or an IP address alone. Not settable from the app (ADR 0005, 4).
    pub fn engine_host(&self) -> Result<String, String> {
        let bad = || "EngineHost must be one host name or IP address, without scheme, port or path.".to_string();
        let text = self.get("EngineHost").unwrap_or_default().trim().to_ascii_lowercase();
        if text.is_empty() || text == "localhost" {
            return Ok(Ipv4Addr::LOCALHOST.to_string());
        }
        if let Ok(address) = text.parse::<IpAddr>() {
            return if address.is_unspecified() { Err(bad()) } else { Ok(address.to_string()) };
        }
        // A last part that begins with a digit would be read as an address written short.
        let named = text.rsplit('.').next().is_some_and(|last| last.starts_with(|c: char| c.is_ascii_alphabetic()));
        if is_host_name(&text) && named { Ok(text) } else { Err(bad()) }
    }

    /// `EnginePort`, else 11434. A setting and not an AI option, so that no request can move the engine (ADR 0004, N1).
    pub fn engine_port(&self) -> Result<u16, String> {
        match self.get("EnginePort").as_deref().map(str::trim) {
            None | Some("") => Ok(DEFAULT_ENGINE_PORT),
            Some(text) => text.parse().ok().filter(|&port| port > 0).ok_or_else(|| "EnginePort must be 1 to 65535.".into()),
        }
    }
}
