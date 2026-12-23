//! Sending a ticket somewhere else. Only ever done for one ticket at a time,
//! after a click on its button.

use std::{
    io::Write as _,
    path::Path,
    process::{Command, Stdio},
};

use crate::{
    config::{GithubConfig, WebhookConfig},
    ticket::Ticket,
};

/// Browsers and GitHub reject much longer addresses.
const MAX_URL: usize = 7500;

fn title(ticket: &Ticket) -> String {
    format!("{}: {}", ticket.kind, ticket.headline())
}

/// Address of a pre-filled "new issue" page.
pub(crate) fn github_url(config: &GithubConfig, ticket: &Ticket) -> String {
    let mut url = format!(
        "https://github.com/{}/issues/new?title={}",
        config.repo,
        encode(&title(ticket))
    );
    if !config.labels.is_empty() {
        url += &format!("&labels={}", encode(&config.labels.join(",")));
    }
    url += "&body=";
    let body = ticket.to_markdown(None);
    let shortened = encode("\n\n(shortened)");
    for c in body.chars() {
        let next = encode(c.encode_utf8(&mut [0; 4]));
        if url.len() + next.len() + shortened.len() > MAX_URL {
            return url + &shortened;
        }
        url += &next;
    }
    url
}

/// Create the issue with the `gh` tool and return its address.
pub(crate) fn github_cli(config: &GithubConfig, ticket: &Ticket) -> Result<String, String> {
    let mut command = Command::new("gh");
    command
        .args(["issue", "create", "--repo", &config.repo])
        .args(["--title", &title(ticket), "--body-file", "-"]);
    for label in &config.labels {
        command.args(["--label", label]);
    }
    let mut child = command
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("could not start gh: {e}"))?;
    if let Some(mut stdin) = child.stdin.take() {
        stdin
            .write_all(ticket.to_markdown(None).as_bytes())
            .map_err(|e| format!("gh: {e}"))?;
    }
    let output = child.wait_with_output().map_err(|e| format!("gh: {e}"))?;
    if output.status.success() {
        Ok(String::from_utf8_lossy(&output.stdout).trim().to_owned())
    } else {
        Err(format!(
            "gh: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        ))
    }
}

#[cfg(feature = "webhook")]
pub(crate) fn webhook(
    config: &WebhookConfig,
    ticket: &Ticket,
    dir: &Path,
) -> Result<String, String> {
    use base64::Engine as _;

    check_url(&config.url)?;
    let mut payload = serde_json::json!({
        "ticket": ticket,
        "markdown": ticket.to_markdown(None),
    });
    if config.include_screenshot
        && let Ok(png) = std::fs::read(dir.join(crate::ticket::ELEMENT_IMAGE))
    {
        payload["element_png_base64"] =
            base64::engine::general_purpose::STANDARD.encode(png).into();
    }
    let agent = ureq::Agent::new_with_config(
        ureq::Agent::config_builder()
            .timeout_global(Some(std::time::Duration::from_secs(20)))
            .build(),
    );
    let mut request = agent.post(&config.url);
    if let Some(name) = &config.token_env {
        let token = std::env::var(name).map_err(|_| format!("{name} is not set"))?;
        request = request.header("Authorization", format!("Bearer {token}"));
    }
    let mut response = request.send_json(&payload).map_err(|e| e.to_string())?;
    // A server may answer with the address of what it created.
    let created = response
        .body_mut()
        .read_json::<serde_json::Value>()
        .ok()
        .and_then(|v| v.get("url")?.as_str().map(str::to_owned));
    Ok(created.unwrap_or_else(|| config.url.split('?').next().unwrap_or_default().to_owned()))
}

#[cfg(not(feature = "webhook"))]
pub(crate) fn webhook(_: &WebhookConfig, _: &Ticket, _: &Path) -> Result<String, String> {
    Err("this build has no server support; enable the `webhook` feature of egui-clicket".into())
}

/// Tickets and tokens must not cross the network in the clear.
#[cfg_attr(not(feature = "webhook"), allow(dead_code))]
fn check_url(url: &str) -> Result<(), String> {
    if url.starts_with("https://") {
        return Ok(());
    }
    let host = url
        .strip_prefix("http://")
        .and_then(|rest| rest.split(['/', '?', '#']).next())
        .unwrap_or_default();
    let host = host.strip_prefix("[::1]").map_or_else(
        || host.split(':').next().unwrap_or_default(),
        |_| "localhost",
    );
    if matches!(host, "localhost" | "127.0.0.1") && !url.contains('@') {
        Ok(())
    } else {
        Err(format!("{url}: use https:// for anything but localhost"))
    }
}

fn encode(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for byte in text.bytes() {
        if byte.is_ascii_alphanumeric() || b"-_.~".contains(&byte) {
            out.push(byte as char);
        } else {
            out += &format!("%{byte:02X}");
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn config() -> GithubConfig {
        GithubConfig {
            repo: "me/app".into(),
            labels: vec!["ui".into()],
            method: Default::default(),
        }
    }

    #[test]
    fn github_page_is_prefilled_and_bounded() {
        let mut ticket = Ticket {
            kind: "Bug".into(),
            comment: "Größe & Farbe".into(),
            ..Default::default()
        };
        let url = github_url(&config(), &ticket);
        assert!(url.starts_with(
            "https://github.com/me/app/issues/new?title=Bug%3A%20Gr%C3%B6%C3%9Fe%20%26%20Farbe&labels=ui&body="
        ));
        ticket.comment = format!("x\n{}", "ä".repeat(20_000));
        let url = github_url(&config(), &ticket);
        assert!(url.len() <= MAX_URL && url.ends_with("%28shortened%29"));
    }

    #[test]
    fn only_localhost_may_use_plain_http() {
        for ok in [
            "https://x.test/a",
            "http://localhost:80/a",
            "http://[::1]:8/",
            "http://127.0.0.1",
        ] {
            assert!(check_url(ok).is_ok(), "{ok}");
        }
        for bad in [
            "http://x.test",
            "http://localhost.evil.test/",
            "http://localhost@evil.test",
            "http://localhost:x@evil.test",
            "ftp://localhost",
        ] {
            assert!(check_url(bad).is_err(), "{bad}");
        }
    }

    #[cfg(feature = "webhook")]
    #[test]
    fn webhook_posts_json_and_returns_the_created_address() {
        use std::io::{BufRead as _, BufReader, Read as _};

        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let config = WebhookConfig {
            url: format!("http://{}/tickets", listener.local_addr().unwrap()),
            token_env: None,
            include_screenshot: false,
        };
        let server = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut reader = BufReader::new(stream.try_clone().unwrap());
            let mut length = 0;
            loop {
                let mut line = String::new();
                reader.read_line(&mut line).unwrap();
                let line = line.trim().to_ascii_lowercase();
                if let Some(v) = line.strip_prefix("content-length:") {
                    length = v.trim().parse().unwrap();
                }
                if line.is_empty() {
                    break;
                }
            }
            let mut body = vec![0; length];
            reader.read_exact(&mut body).unwrap();
            let answer = "{\"url\":\"https://tracker.test/7\"}";
            write!(
                stream,
                "HTTP/1.1 201 Created\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{answer}",
                answer.len()
            )
            .unwrap();
            serde_json::from_slice::<serde_json::Value>(&body).unwrap()
        });
        let ticket = Ticket {
            id: 7,
            comment: "Too low".into(),
            ..Default::default()
        };
        let created = webhook(&config, &ticket, Path::new(".")).unwrap();
        assert_eq!(created, "https://tracker.test/7");
        let body = server.join().unwrap();
        assert_eq!(body["ticket"]["comment"], "Too low");
        assert!(body["markdown"].as_str().unwrap().contains("#7"));
    }
}
