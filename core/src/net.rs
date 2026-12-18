//! Network state check and offline labels.
//! The check probes only the configured provider host (a TCP connect).
//! It does not contact any other host.

use std::net::{SocketAddr, TcpStream, ToSocketAddrs};
use std::time::Duration;

pub const DEFAULT_PROBE_TIMEOUT_MS: u64 = 1500;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NetState {
    Online,
    Offline,
}

impl NetState {
    pub fn is_online(self) -> bool {
        matches!(self, Self::Online)
    }
}

/// Parse the host and port to probe from a provider base URL.
/// Only http and https URLs are accepted.
pub fn probe_target(base_url: &str) -> Option<(String, u16)> {
    let trimmed = base_url.trim();
    let (scheme, rest) = trimmed.split_once("://")?;
    let default_port = match scheme.to_ascii_lowercase().as_str() {
        "http" => 80,
        "https" => 443,
        _ => return None,
    };
    let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
    if authority.is_empty() {
        return None;
    }
    let hostport = authority.rsplit('@').next().unwrap_or(authority);
    if let Some(rest) = hostport.strip_prefix('[') {
        let end = rest.find(']')?;
        let host = &rest[..end];
        let port = rest[end + 1..]
            .strip_prefix(':')
            .and_then(|p| p.parse::<u16>().ok())
            .unwrap_or(default_port);
        if host.is_empty() {
            return None;
        }
        return Some((host.to_string(), port));
    }
    match hostport.rsplit_once(':') {
        Some((host, port))
            if !host.is_empty() && !port.is_empty() && port.chars().all(|c| c.is_ascii_digit()) =>
        {
            Some((host.to_string(), port.parse::<u16>().ok()?))
        }
        _ => {
            if hostport.is_empty() {
                None
            } else {
                Some((hostport.to_string(), default_port))
            }
        }
    }
}

/// Probe the configured provider host with a TCP connect.
/// Returns Offline when the host cannot be reached within the timeout.
pub fn probe_host(base_url: &str, timeout: Duration) -> NetState {
    let Some((host, port)) = probe_target(base_url) else {
        return NetState::Offline;
    };
    let addrs: Vec<SocketAddr> = match (host.as_str(), port).to_socket_addrs() {
        Ok(iter) => iter.collect(),
        Err(_) => return NetState::Offline,
    };
    for addr in addrs {
        if TcpStream::connect_timeout(&addr, timeout).is_ok() {
            return NetState::Online;
        }
    }
    NetState::Offline
}

/// Short network label for the UI.
pub fn offline_label(provider: &str, online: bool, local_model_set: bool) -> &'static str {
    if online {
        "Online"
    } else if crate::gateway::is_local_provider(provider) {
        "Offline — local model"
    } else if local_model_set {
        "Offline — local model available"
    } else {
        "Offline"
    }
}

/// Clear message for an answer request while offline.
/// Returns None when the request can go ahead.
pub fn offline_block(
    provider: &str,
    base_url: &str,
    online: bool,
) -> Option<(&'static str, String, &'static str)> {
    if online {
        return None;
    }
    if crate::gateway::is_local_provider(provider) {
        Some((
            "no_internet",
            format!(
                "The local model server is not reachable at {base_url}. Start your local model server, or check the Local base URL in Settings."
            ),
            "Start the local server (for example llama.cpp server), then retry.",
        ))
    } else {
        Some((
            "no_internet",
            "You are offline. Notes, question bank, STAR stories, templates, and history still work. Set a local model in Settings to get answers offline.".to_string(),
            "Connect to the internet, or switch to the Local provider in Settings.",
        ))
    }
}

/// Help text for the local model path setting.
pub fn local_model_hint(path: Option<&str>, base_url: &str) -> String {
    let port = probe_target(base_url).map(|(_, p)| p).unwrap_or(8080);
    match path.map(str::trim).filter(|p| !p.is_empty()) {
        Some(path) => format!(
            "Local model file: {path}. Start your local OpenAI-compatible server (for example: llama-server -m \"{path}\" --port {port}) and set the Local base URL to {base_url}. GreenRoom does not start the server for you."
        ),
        None => format!(
            "No local model file is set. Set the path to a GGUF model file for your local server. GreenRoom connects to a local OpenAI-compatible server at {base_url} and does not start the server for you."
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn probe_target_parses_urls() {
        assert_eq!(
            probe_target("https://openrouter.ai/api/v1"),
            Some(("openrouter.ai".to_string(), 443))
        );
        assert_eq!(
            probe_target("http://127.0.0.1:8787/v1"),
            Some(("127.0.0.1".to_string(), 8787))
        );
        assert_eq!(
            probe_target("http://localhost/v1"),
            Some(("localhost".to_string(), 80))
        );
        assert_eq!(
            probe_target("https://user:pass@example.com:8443/v1?x=1"),
            Some(("example.com".to_string(), 8443))
        );
        assert_eq!(
            probe_target("http://[::1]:9000/v1"),
            Some(("::1".to_string(), 9000))
        );
        assert_eq!(probe_target("ftp://example.com"), None);
        assert_eq!(probe_target("not a url"), None);
        assert_eq!(probe_target("http://"), None);
    }

    #[test]
    fn offline_labels_match_prd() {
        assert_eq!(offline_label("openrouter", true, false), "Online");
        assert_eq!(offline_label("local", false, true), "Offline — local model");
        assert_eq!(
            offline_label("local", false, false),
            "Offline — local model"
        );
        assert_eq!(offline_label("openrouter", false, false), "Offline");
        assert_eq!(
            offline_label("openrouter", false, true),
            "Offline — local model available"
        );
    }

    #[test]
    fn offline_block_messages_are_clear() {
        assert!(offline_block("openrouter", "https://openrouter.ai/api/v1", true).is_none());
        let (code, msg, action) =
            offline_block("openrouter", "https://openrouter.ai/api/v1", false).unwrap();
        assert_eq!(code, "no_internet");
        assert!(msg.contains("You are offline"));
        assert!(msg.contains("local model"));
        assert!(!action.is_empty());
        let (_, msg, _) = offline_block("local", "http://127.0.0.1:8787/v1", false).unwrap();
        assert!(msg.contains("http://127.0.0.1:8787/v1"));
    }

    #[test]
    fn local_model_hint_mentions_path_and_port() {
        let hint = local_model_hint(Some("C:/models/model.gguf"), "http://127.0.0.1:8787/v1");
        assert!(hint.contains("C:/models/model.gguf"));
        assert!(hint.contains("--port 8787"));
        assert!(hint.contains("does not start the server"));
        let hint = local_model_hint(None, "http://127.0.0.1:8787/v1");
        assert!(hint.contains("No local model file is set"));
    }

    #[test]
    fn probe_closed_local_port_is_offline() {
        // Port 1 on localhost is closed, so the probe must return Offline quickly.
        let state = probe_host("http://127.0.0.1:1/v1", Duration::from_millis(200));
        assert_eq!(state, NetState::Offline);
    }

    #[test]
    fn probe_open_local_port_is_online() {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let url = format!("http://127.0.0.1:{port}/v1");
        assert_eq!(
            probe_host(&url, Duration::from_millis(500)),
            NetState::Online
        );
        drop(listener);
        assert_eq!(
            probe_host(&url, Duration::from_millis(200)),
            NetState::Offline
        );
    }
}
