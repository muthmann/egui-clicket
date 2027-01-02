//! The program as an agent uses it: in a package, without a terminal, and with a small
//! server that stands for the inbox. Needs no network.

use std::{
    fs,
    io::{BufRead as _, BufReader, Read as _, Write as _},
    net::TcpListener,
    path::{Path, PathBuf},
    process::Command,
    sync::{Arc, Mutex},
    thread,
};

const KEY: &str = "ck_AAAAAAAAAAbbbbbbbbbbCCCCCCCCCC0123456789-_x";

/// What the server was asked, and what it says to `GET /v1/connect`.
#[derive(Clone, Default)]
struct Inbox {
    requests: Arc<Mutex<Vec<String>>>,
    answer: Arc<Mutex<(u16, String)>>,
}

impl Inbox {
    fn start() -> (Self, String) {
        let inbox = Self::default();
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        let (this, here) = (inbox.clone(), url.clone());
        thread::spawn(move || {
            for stream in listener.incoming() {
                let mut stream = stream.unwrap();
                let mut reader = BufReader::new(stream.try_clone().unwrap());
                let (mut head, mut length) = (String::new(), 0);
                loop {
                    let mut line = String::new();
                    reader.read_line(&mut line).unwrap();
                    if let Some(n) = line.to_lowercase().strip_prefix("content-length:") {
                        length = n.trim().parse().unwrap();
                    }
                    if line.trim().is_empty() {
                        break;
                    }
                    head += &line;
                }
                let mut body = vec![0; length];
                reader.read_exact(&mut body).unwrap();
                let (status, answer) = match head.lines().next().unwrap_or_default() {
                    l if l.starts_with("POST /v1/connect") => (
                        201,
                        format!(
                            r#"{{"url":"{here}/connect/BCDF-GHJK","code":"BCDF-GHJK","secret":"cd_hidden","expires_in":900,"interval":1}}"#
                        ),
                    ),
                    l if l.starts_with("GET /v1/connect") => this.answer.lock().unwrap().clone(),
                    _ => (201, format!(r#"{{"url":"{here}/team/app/1"}}"#)),
                };
                let seen = format!("{head}\n{}", String::from_utf8_lossy(&body));
                this.requests.lock().unwrap().push(seen);
                write!(
                    stream,
                    "HTTP/1.1 {status} X\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{answer}",
                    answer.len()
                )
                .unwrap();
            }
        });
        (inbox, url)
    }

    fn say(&self, status: u16, answer: impl Into<String>) {
        *self.answer.lock().unwrap() = (status, answer.into());
    }

    fn agree(&self, url: &str) {
        self.say(
            200,
            format!(
                r#"{{"status":"connected","team":"Plants","project":"My \"app\"","key":"{KEY}","tickets_url":"{url}/v1/tickets","inbox_url":"{url}/plants/app"}}"#
            ),
        );
    }

    fn count(&self, start: &str) -> usize {
        let requests = self.requests.lock().unwrap();
        requests.iter().filter(|r| r.starts_with(start)).count()
    }
}

/// An app, and next to it empty crates with the names that matter.
fn app(name: &str, egui: &str) -> PathBuf {
    let root = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = fs::remove_dir_all(&root);
    let package = |dir: &str, rest: &str| {
        let src = root.join(dir).join("src");
        fs::create_dir_all(&src).unwrap();
        fs::write(src.join("lib.rs"), "").unwrap();
        let text = format!("[workspace]\n[package]\nedition = \"2024\"\nname = \"{dir}\"\n{rest}");
        fs::write(root.join(dir).join("Cargo.toml"), text).unwrap();
    };
    package("egui", &format!("version = \"{egui}\"\n"));
    package(
        "egui-clicket",
        "version = \"0.2.0\"\n[features]\nwebhook = []\n",
    );
    package(
        "app",
        "version = \"1.0.0\"\n[dependencies]\n\
         egui = { path = \"../egui\" }\negui-clicket = { path = \"../egui-clicket\" }\n",
    );
    root.join("app")
}

/// Returns whether it worked, and everything it printed.
fn clicket(dir: &Path, arguments: &[&str]) -> (bool, String) {
    let output = Command::new(env!("CARGO_BIN_EXE_clicket"))
        .args(arguments)
        .current_dir(dir)
        .env("CARGO_NET_OFFLINE", "true")
        .env_remove("CARGO_TARGET_DIR")
        .env_remove("CLICKET_SERVER")
        .output()
        .unwrap();
    let text = [output.stdout, output.stderr].concat();
    (output.status.success(), String::from_utf8(text).unwrap())
}

#[test]
fn an_agent_sets_up_an_app() {
    let (inbox, url) = Inbox::start();
    let app = app("setup", "0.38.2");
    let init = ["init", "--server", &url];

    let (ok, text) = clicket(&app, &["test"]);
    assert!(!ok && text.contains("clicket init"), "{text}");

    // The first time it ends at once, or the agent would never see the link.
    let (ok, text) = clicket(&app, &init);
    assert!(ok && text.contains("/connect/BCDF-GHJK"), "{text}");
    assert!(text.contains("show the link") && !text.contains("cd_hidden"));
    assert!(!app.join("src/clicket.rs").exists());

    // Then it waits for the answer to the same request.
    inbox.say(200, r#"{"status":"waiting"}"#);
    let later = {
        let (inbox, url) = (inbox.clone(), url.clone());
        thread::spawn(move || {
            while inbox.count("GET /v1/connect") < 2 {
                thread::sleep(std::time::Duration::from_millis(20));
            }
            inbox.agree(&url);
        })
    };
    let (ok, text) = clicket(&app, &init);
    later.join().unwrap();
    assert!(
        ok && text.contains("team “Plants”") && text.contains("mod clicket;"),
        "{text}"
    );
    assert!(!text.contains("cd_hidden") && !text.contains(KEY), "{text}");
    assert_eq!(inbox.count("POST /v1/connect"), 1);

    let module = fs::read_to_string(app.join("src/clicket.rs")).unwrap();
    assert!(module.contains(&format!("\"{KEY}\"")) && module.contains(r#""My \"app\"""#));
    let manifest = fs::read_to_string(app.join("Cargo.toml")).unwrap();
    assert!(manifest.contains("webhook"), "{manifest}");
    assert!(!app.join("target/clicket/app.json").exists());

    // Again changes nothing and asks nobody.
    let (ok, text) = clicket(&app, &init);
    assert!(ok && text.contains("already is a key"), "{text}");
    assert_eq!(inbox.count("POST /v1/connect"), 1);
    assert_eq!(
        fs::read_to_string(app.join("src/clicket.rs")).unwrap(),
        module
    );

    let (ok, text) = clicket(&app, &["test"]);
    assert!(ok && text.contains("/team/app/1"), "{text}");
    let requests = inbox.requests.lock().unwrap();
    let sent = requests.last().unwrap();
    assert!(
        sent.contains(&format!("Bearer {KEY}")) && sent.contains("setup-test"),
        "{sent}"
    );
}

#[test]
fn a_no_is_a_no() {
    let (inbox, url) = Inbox::start();
    let app = app("declined", "0.38.0");
    let init = ["init", "--server", &url];
    clicket(&app, &init);
    inbox.say(410, r#"{"error":"Somebody declined."}"#);
    let (ok, text) = clicket(&app, &init);
    assert!(!ok && text.contains("Somebody declined."), "{text}");
    // Only whoever runs it again asks again.
    assert_eq!(inbox.count("POST /v1/connect"), 1);
    let (ok, _) = clicket(&app, &init);
    assert!(ok);
    assert_eq!(inbox.count("POST /v1/connect"), 2);
}

#[test]
fn nobody_is_asked_if_it_cannot_work() {
    let (inbox, url) = Inbox::start();
    let init = ["init", "--server", &url];

    let old = app("old", "0.35.0");
    let (ok, text) = clicket(&old, &init);
    assert!(!ok && text.contains("uses egui 0.35.0"), "{text}");

    let taken = app("taken", "0.38.0");
    fs::write(taken.join("src/clicket.rs"), "// mine").unwrap();
    let (ok, text) = clicket(&taken, &init);
    assert!(!ok && text.contains("clicket.rs exists"), "{text}");

    let (ok, text) = clicket(&taken.join("../egui"), &init);
    assert!(!ok && text.contains("no package here"), "{text}");

    let (ok, text) = clicket(
        &app("open", "0.38.0"),
        &["init", "--server", "http://x.test"],
    );
    assert!(!ok && text.contains("https://"), "{text}");
    assert!(inbox.requests.lock().unwrap().is_empty());
}
