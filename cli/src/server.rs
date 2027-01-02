//! Talking to the inbox.
//!
//! `POST /v1/connect` with `{"name": "…"}` answers with a [`Request`]. `GET /v1/connect`,
//! with its secret as the bearer token, answers with `{"status": "waiting"}`, or with
//! `{"status": "connected"}` and the fields of [`Connected`], or with the code 410 if
//! nobody will answer any more. Errors say why in `{"error": "…"}`.

use std::time::Duration;

use serde::{Deserialize, Serialize, de::DeserializeOwned};
use serde_json::{Value, json};
use ureq::{
    Agent, Body,
    http::Response,
    tls::{RootCerts, TlsConfig},
};

use crate::{Result, package};

pub struct Server {
    pub url: String,
    agent: Agent,
}

/// Waits in the target directory for its answer. The secret can get the key of one
/// project for 15 minutes, and that key is public once the app is.
#[derive(Serialize, Deserialize)]
pub struct Request {
    #[serde(default)]
    pub server: String,
    pub url: String,
    pub code: String,
    pub secret: String,
    /// Seconds between two questions.
    pub interval: u64,
}

#[derive(Deserialize)]
pub struct Connected {
    pub team: String,
    pub project: String,
    pub key: String,
    pub tickets_url: String,
    pub inbox_url: String,
}

pub enum Answer {
    Waiting,
    Connected(Connected),
    /// Declined or too old, with the reason.
    Gone(String),
}

fn agent() -> Agent {
    let tls = TlsConfig::builder()
        .root_certs(RootCerts::PlatformVerifier)
        .build();
    Agent::config_builder()
        .tls_config(tls)
        .timeout_global(Some(Duration::from_secs(20)))
        // The body says what is wrong.
        .http_status_as_error(false)
        .build()
        .into()
}

/// Keys and tickets do not travel in the open.
fn check_address(url: &str) -> Result {
    let host = |rest: &str| {
        let host = rest.split(['/', '?', '#']).next().unwrap_or_default();
        host.rsplit_once(':')
            .map_or(host, |(host, _)| host)
            .to_owned()
    };
    let fine = match url.split_once("://") {
        Some(("https", rest)) => !host(rest).is_empty(),
        Some(("http", rest)) => matches!(&*host(rest), "localhost" | "127.0.0.1" | "[::1]"),
        _ => false,
    };
    let plain = !url.contains(|c: char| c.is_whitespace() || c.is_control());
    (fine && plain)
        .then_some(())
        .ok_or_else(|| format!("{url:?} is not an address that starts with https://"))
}

fn read<T: DeserializeOwned>(mut answer: Response<Body>) -> Result<T> {
    let status = answer.status();
    let body: std::result::Result<Value, _> = answer.body_mut().read_json();
    if status.is_success() {
        let body = body.map_err(|e| format!("the server sent an answer without sense: {e}"))?;
        return serde_json::from_value(body)
            .map_err(|e| format!("the server sent an answer without sense: {e}"));
    }
    let reason = body
        .ok()
        .and_then(|b| Some(b["error"].as_str()?.to_owned()));
    Err(match reason {
        Some(reason) => format!("the server says: {reason}"),
        None => format!("the server answered {status}"),
    })
}

fn unreachable(e: &ureq::Error) -> String {
    format!("the server cannot be reached: {e}")
}

impl Server {
    pub fn new(url: &str) -> Result<Self> {
        let url = url.trim_end_matches('/').to_owned();
        check_address(&url)?;
        Ok(Self {
            url,
            agent: agent(),
        })
    }

    pub fn ask(&self, name: &str) -> Result<Request> {
        let answer = self
            .agent
            .post(format!("{}/v1/connect", self.url))
            .send_json(json!({ "name": name }))
            .map_err(|e| unreachable(&e))?;
        let request: Request = read(answer)?;
        Ok(Request {
            server: self.url.clone(),
            ..request
        })
    }

    pub fn answer(&self, secret: &str) -> Result<Answer> {
        let answer = self
            .agent
            .get(format!("{}/v1/connect", self.url))
            .header("Authorization", format!("Bearer {secret}"))
            .call()
            .map_err(|e| unreachable(&e))?;
        if answer.status() == 410 {
            return Ok(Answer::Gone(read::<Value>(answer).unwrap_err()));
        }
        let answer: Value = read(answer)?;
        if answer["status"] != "connected" {
            return Ok(Answer::Waiting);
        }
        let connected: Connected = serde_json::from_value(answer)
            .map_err(|e| format!("the server sent an answer without sense: {e}"))?;
        // Both become part of the code of the app.
        check_address(&connected.tickets_url)?;
        check_address(&connected.inbox_url)?;
        if package::find_key(&connected.key) != Some(&*connected.key) {
            return Err("the server sent a key that is none".into());
        }
        Ok(Answer::Connected(connected))
    }
}

/// Returns the address of the ticket. The same one each time, so that testing often does
/// not fill the inbox.
pub fn send_test(url: &str, key: &str, app: &str) -> Result<String> {
    check_address(url)?;
    let answer = agent()
        .post(url)
        .header("Authorization", format!("Bearer {key}"))
        .send_json(json!({
            "client_id": "setup-test",
            "ticket": { "kind": "Test", "comment": "Test of the setup", "app": app },
        }))
        .map_err(|e| unreachable(&e))?;
    let sent: Value = read(answer)?;
    Ok(sent["url"].as_str().unwrap_or("(no address)").to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_safe_addresses() {
        for fine in [
            "https://x.test",
            "http://localhost:8080",
            "http://127.0.0.1/v1",
        ] {
            assert!(check_address(fine).is_ok(), "{fine}");
        }
        for wrong in [
            "",
            "x.test",
            "http://x.test",
            "http://localhost.x.test",
            "https://",
            "https://x\n",
        ] {
            assert!(check_address(wrong).is_err(), "{wrong}");
        }
    }
}
