//! Sending a ticket somewhere else: after a click on its button, or by itself in an app
//! for testers (see `delivery`).

use std::{
    io::Write as _,
    path::Path,
    process::{Command, Stdio},
};

use crate::{
    config::{GithubConfig, GitlabConfig, WebhookConfig},
    ticket::{ELEMENT_IMAGE, Status, Ticket, shorten},
};

/// Browsers, GitHub and GitLab reject much longer addresses.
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
    append_text(url, &ticket.to_issue_body(), "")
}

/// Add as much of `text` as fits into an address, and all of `end`.
fn append_text(mut url: String, text: &str, end: &str) -> String {
    let end = encode(end);
    let shortened = encode("\n\n(shortened)");
    for c in text.chars() {
        let next = encode(c.encode_utf8(&mut [0; 4]));
        if url.len() + next.len() + shortened.len() + end.len() > MAX_URL {
            url += &shortened;
            break;
        }
        url += &next;
    }
    url + &end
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
    run(command, &ticket.to_issue_body())
}

/// Address of a pre-filled "new issue" page.
pub(crate) fn gitlab_url(config: &GitlabConfig, ticket: &Ticket) -> Result<String, String> {
    let (server, _) = gitlab_server(config)?;
    let url = format!(
        "{server}/{}/-/issues/new?issue%5Btitle%5D={}&issue%5Bdescription%5D=",
        config.project.trim_matches('/'),
        encode(&title(ticket))
    );
    // The page has no parameter for label names, but GitLab runs this line on saving.
    let labels: Vec<_> = config
        .labels
        .iter()
        .map(|label| format!("~\"{}\"", label.replace('"', "")))
        .collect();
    let labels = if labels.is_empty() {
        String::new()
    } else {
        format!("\n\n/label {}", labels.join(" "))
    };
    Ok(append_text(url, &gitlab_body(ticket), &labels))
}

/// Create the issue with the `glab` tool and return its address. `glab` knows the
/// token, certificates and proxy of each server, so none of that is our business.
pub(crate) fn gitlab_cli(
    glab: &Path,
    config: &GitlabConfig,
    ticket: &Ticket,
    dir: &Path,
) -> Result<String, String> {
    let (_, host) = gitlab_server(config)?;
    let project = encode(config.project.trim_matches('/'));
    let post = |endpoint: &str| {
        let mut command = Command::new(glab);
        // Not `--hostname`, which refuses a server with a port.
        command
            .env("GITLAB_HOST", host)
            .args(["api", "--method", "POST"])
            .arg(format!("projects/{project}/{endpoint}"));
        command
    };
    let answer = |command: Command, input: &str, field: &str| {
        let text = run(command, input)?;
        serde_json::from_str::<serde_json::Value>(&text)
            .ok()
            .and_then(|v| v.get(field)?.as_str().map(str::to_owned))
            .ok_or_else(|| format!("glab: unexpected answer: {}", shorten(&text, 200)))
    };

    let mut description = gitlab_body(ticket);
    let picture = dir.join(ELEMENT_IMAGE);
    if config.include_screenshot && picture.exists() {
        let mut upload = post("uploads");
        upload
            .arg("--form")
            .arg(format!("file=@{}", picture.display()));
        description += &format!("\n{}\n", answer(upload, "", "markdown")?);
    }
    let mut create = post("issues");
    create.args(["--header", "Content-Type: application/json", "--input", "-"]);
    let issue = serde_json::json!({
        "title": title(ticket),
        "description": description,
        "labels": config.labels.join(","),
    });
    answer(create, &issue.to_string(), "web_url")
}

/// The configured address without a final slash, and its host.
fn gitlab_server(config: &GitlabConfig) -> Result<(&str, &str), String> {
    let url = config.url.trim_end_matches('/');
    url.strip_prefix("https://")
        .or_else(|| url.strip_prefix("http://"))
        .and_then(|rest| rest.split('/').next())
        .filter(|host| !host.is_empty())
        .map(|host| (url, host))
        .ok_or_else(|| format!("{:?}: a GitLab address starts with https://", config.url))
}

/// GitLab runs lines like `/close` as commands. A comment is only ever text.
fn gitlab_body(ticket: &Ticket) -> String {
    let mut out = String::new();
    for line in ticket.to_issue_body().lines() {
        let text = line.trim_start();
        if text.starts_with('/') {
            out += &line[..line.len() - text.len()];
            out.push('\\');
            out += text;
        } else {
            out += line;
        }
        out.push('\n');
    }
    out
}

/// Run a command-line tool with `input` on its stdin and return what it prints.
fn run(mut command: Command, input: &str) -> Result<String, String> {
    let name = Path::new(command.get_program())
        .file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned();
    let mut child = command
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("could not start {name}: {e}"))?;
    if let Some(mut stdin) = child.stdin.take() {
        stdin
            .write_all(input.as_bytes())
            .map_err(|e| format!("{name}: {e}"))?;
    }
    let output = child
        .wait_with_output()
        .map_err(|e| format!("{name}: {e}"))?;
    if output.status.success() {
        Ok(String::from_utf8_lossy(&output.stdout).trim().to_owned())
    } else {
        Err(format!(
            "{name}: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        ))
    }
}

/// What a server said to a ticket. Everything in it is optional for the server.
pub(crate) struct Answer {
    /// The address of what it created, or else its own.
    pub target: String,
    pub number: Option<u32>,
    /// Where to ask for the [`State`], and the secret to do it with.
    pub status_url: Option<String>,
    pub receipt: Option<String>,
}

/// How far the team is with a ticket.
#[derive(serde::Deserialize)]
pub(crate) struct State {
    pub status: Status,
    #[serde(default)]
    pub note: String,
}

#[cfg_attr(not(feature = "webhook"), allow(dead_code))]
pub(crate) enum Failure {
    /// Worth another try soon.
    Unreachable(String),
    /// The server got the request and does not want it.
    Refused(String),
}

impl From<Failure> for String {
    fn from(failure: Failure) -> Self {
        match failure {
            Failure::Unreachable(e) | Failure::Refused(e) => e,
        }
    }
}

/// Send one ticket and return the address of what was created.
pub(crate) fn webhook(
    config: &WebhookConfig,
    ticket: &Ticket,
    dir: &Path,
) -> Result<String, String> {
    Ok(Server::new(config).post(ticket, dir, None)?.target)
}

pub(crate) struct Server {
    #[cfg(feature = "webhook")]
    config: WebhookConfig,
    #[cfg(feature = "webhook")]
    agent: ureq::Agent,
}

#[cfg(feature = "webhook")]
impl Server {
    pub fn new(config: &WebhookConfig) -> Self {
        let agent = ureq::Agent::config_builder()
            .timeout_global(Some(std::time::Duration::from_secs(20)))
            // The reason is in the body.
            .http_status_as_error(false)
            .build();
        Self {
            config: config.clone(),
            agent: ureq::Agent::new_with_config(agent),
        }
    }

    /// The same `client_id` twice asks the server to keep only one ticket.
    pub fn post(
        &self,
        ticket: &Ticket,
        dir: &Path,
        client_id: Option<&str>,
    ) -> Result<Answer, Failure> {
        use base64::Engine as _;

        let config = &self.config;
        check_url(&config.url).map_err(Failure::Refused)?;
        let mut payload = serde_json::json!({
            "ticket": ticket,
            "markdown": ticket.to_markdown(None),
        });
        if let Some(id) = client_id {
            payload["client_id"] = id.into();
        }
        if config.include_screenshot
            && let Ok(png) = std::fs::read(dir.join(ELEMENT_IMAGE))
        {
            payload["element_png_base64"] =
                base64::engine::general_purpose::STANDARD.encode(png).into();
        }
        let mut request = self.agent.post(&config.url);
        let token = match (&config.token, &config.token_env) {
            (Some(token), _) => Some(token.clone()),
            (None, Some(name)) => Some(
                std::env::var(name).map_err(|_| Failure::Refused(format!("{name} is not set")))?,
            ),
            (None, None) => None,
        };
        if let Some(token) = token {
            request = request.header("Authorization", format!("Bearer {token}"));
        }
        // Any answer will do, also none.
        let answer = read(request.send_json(&payload))?;
        let text = |name: &str| Some(answer.get(name)?.as_str()?.to_owned());
        Ok(Answer {
            target: text("url")
                .unwrap_or_else(|| config.url.split('?').next().unwrap_or_default().to_owned()),
            number: answer
                .get("number")
                .and_then(|n| n.as_u64()?.try_into().ok()),
            status_url: text("status_url"),
            receipt: text("receipt"),
        })
    }

    pub fn state(&self, url: &str, receipt: &str) -> Result<State, Failure> {
        check_url(url).map_err(Failure::Refused)?;
        let request = self
            .agent
            .get(url)
            .header("Authorization", format!("Bearer {receipt}"));
        serde_json::from_value(read(request.call())?).map_err(|e| Failure::Refused(e.to_string()))
    }
}

/// The JSON of a successful answer, `Null` if it has none.
#[cfg(feature = "webhook")]
fn read(
    response: Result<ureq::http::Response<ureq::Body>, ureq::Error>,
) -> Result<serde_json::Value, Failure> {
    let unreachable = |e| Failure::Unreachable(format!("no connection to the server ({e})"));
    let mut response = response.map_err(unreachable)?;
    let status = response.status();
    let body = response.body_mut().read_to_string().map_err(unreachable)?;
    let body: serde_json::Value = serde_json::from_str(&body).unwrap_or_default();
    if status.is_success() {
        return Ok(body);
    }
    let reason = body.get("error").and_then(|e| e.as_str());
    let message = reason.map_or_else(|| status.to_string(), |r| shorten(r, 200));
    if status.is_server_error() && reason.is_none()
        || matches!(status.as_u16(), 408 | 429 | 500 | 503)
    {
        Err(Failure::Unreachable(message))
    } else {
        Err(Failure::Refused(message))
    }
}

#[cfg(not(feature = "webhook"))]
impl Server {
    const MISSING: &str =
        "this build has no server support; enable the `webhook` feature of egui-clicket";

    pub fn new(_: &WebhookConfig) -> Self {
        Self {}
    }

    pub fn post(&self, _: &Ticket, _: &Path, _: Option<&str>) -> Result<Answer, Failure> {
        Err(Failure::Refused(Self::MISSING.into()))
    }

    pub fn state(&self, _: &str, _: &str) -> Result<State, Failure> {
        Err(Failure::Refused(Self::MISSING.into()))
    }
}

/// The part of an address that says who gets the ticket.
pub(crate) fn host(url: &str) -> &str {
    let rest = url.split_once("://").map_or(url, |(_, rest)| rest);
    rest.split(['/', '?', '#']).next().unwrap_or_default()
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

    fn gitlab() -> GitlabConfig {
        GitlabConfig {
            project: "group/sub/app".into(),
            url: "https://git.example.test:8443/".into(),
            labels: vec!["ui".into(), "needs triage".into()],
            method: Default::default(),
            include_screenshot: true,
        }
    }

    #[test]
    fn issues_do_not_link_to_a_foreign_ticket_number() {
        let ticket = Ticket {
            id: 7,
            comment: "Too low".into(),
            ..Default::default()
        };
        let body = ticket.to_issue_body();
        assert!(body.starts_with("Too low\n") && !body.contains("#7"));
        assert!(!github_url(&config(), &ticket).contains("%237"));
    }

    #[test]
    fn gitlab_page_is_prefilled_and_keeps_its_labels() {
        let mut ticket = Ticket {
            kind: "Bug".into(),
            comment: "Too low".into(),
            ..Default::default()
        };
        let labels = encode("\n\n/label ~\"ui\" ~\"needs triage\"");
        let url = gitlab_url(&gitlab(), &ticket).unwrap();
        assert!(url.starts_with(
            "https://git.example.test:8443/group/sub/app/-/issues/new?issue%5Btitle%5D=Bug%3A%20Too%20low&issue%5Bdescription%5D=Too%20low"
        ));
        assert!(url.ends_with(&labels));
        ticket.comment = "ä".repeat(20_000);
        let url = gitlab_url(&gitlab(), &ticket).unwrap();
        assert!(url.len() <= MAX_URL && url.ends_with(&labels));

        let mut config = gitlab();
        config.url = "git.example.test".into();
        assert!(gitlab_url(&config, &ticket).is_err());
    }

    #[test]
    fn gitlab_never_runs_a_comment_as_a_command() {
        let ticket = Ticket {
            comment: "/close\n  /assign me\na/b".into(),
            ..Default::default()
        };
        assert!(gitlab_body(&ticket).starts_with("\\/close\n  \\/assign me\na/b\n"));
    }

    /// A stand-in for `glab` that notes its calls and answers like GitLab does.
    #[cfg(unix)]
    #[test]
    fn glab_uploads_the_picture_and_creates_the_issue() {
        use std::os::unix::fs::PermissionsExt as _;

        let dir = std::env::temp_dir().join(format!("egui-clicket-glab-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join(ELEMENT_IMAGE), "png").unwrap();
        let glab = dir.join("glab");
        std::fs::write(
            &glab,
            "#!/bin/sh\n\
             cd \"$(dirname \"$0\")\"\n\
             echo \"$GITLAB_HOST $*\" >> calls\n\
             case \"$*\" in\n\
             */uploads*) cat > /dev/null; echo '{\"markdown\":\"![element](/uploads/1/element.png)\"}';;\n\
             *) cat > issue; echo '{\"web_url\":\"https://git.example.test/-/issues/3\"}';;\n\
             esac\n",
        )
        .unwrap();
        std::fs::set_permissions(&glab, std::fs::Permissions::from_mode(0o755)).unwrap();
        let ticket = Ticket {
            kind: "Bug".into(),
            comment: "Too low".into(),
            ..Default::default()
        };

        let created = gitlab_cli(&glab, &gitlab(), &ticket, &dir);
        let read = |name: &str| std::fs::read_to_string(dir.join(name)).unwrap();
        let (calls, issue) = (read("calls"), read("issue"));
        std::fs::remove_dir_all(&dir).unwrap();

        assert_eq!(created.unwrap(), "https://git.example.test/-/issues/3");
        let calls: Vec<_> = calls.lines().collect();
        assert_eq!(calls.len(), 2);
        let start = "git.example.test:8443 api --method POST projects/group%2Fsub%2Fapp/";
        assert!(calls[0].starts_with(&format!("{start}uploads --form file=@")));
        assert!(calls[1].starts_with(&format!("{start}issues ")));
        let issue: serde_json::Value = serde_json::from_str(&issue).unwrap();
        assert_eq!(issue["title"], "Bug: Too low");
        assert_eq!(issue["labels"], "ui,needs triage");
        let description = issue["description"].as_str().unwrap();
        assert!(description.contains("![element](/uploads/1/element.png)"));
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
            ..Default::default()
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
