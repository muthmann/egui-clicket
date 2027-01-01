//! `clicket init` connects an egui app to an inbox. Somebody has to agree in the browser,
//! everything else a coding agent can do alone.
//!
//! An agent sees what a command printed only after it ended. So without a terminal the
//! first run shows the link and ends, and the next one waits for the answer.
#![forbid(unsafe_code)]

mod package;
mod server;

use std::{
    fs,
    io::IsTerminal as _,
    path::Path,
    process::ExitCode,
    thread,
    time::{Duration, Instant},
};

use clap::{Args, Parser, Subcommand};

use package::Package;
use server::{Answer, Connected, Request, Server};

type Result<T = ()> = std::result::Result<T, String>;

/// Agents often stop commands after two minutes.
const PATIENCE: Duration = Duration::from_secs(90);

/// Connect an egui app to a Clicket inbox, where tickets from its testers arrive
#[derive(Parser)]
#[command(version)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Get a key for this app, and add Clicket to it
    ///
    /// Shows a link that a person has to open. Run it again afterwards: it goes on where
    /// it stopped, and never does anything twice.
    Init {
        #[command(flatten)]
        which: Which,
        /// Name of a new project in the inbox [default: the name of the package]
        #[arg(long)]
        name: Option<String>,
        /// Address of the inbox
        #[arg(
            long,
            env = "CLICKET_SERVER",
            default_value = "https://app.clicket.dev"
        )]
        server: String,
    },
    /// Send a test ticket with the key that is in the code
    Test {
        #[command(flatten)]
        which: Which,
    },
}

#[derive(Args)]
struct Which {
    /// The package of the app, if the workspace has several with egui
    #[arg(short, long)]
    package: Option<String>,
}

fn main() -> ExitCode {
    let done = match Cli::parse().command {
        Command::Init {
            which,
            name,
            server,
        } => init(which.package.as_deref(), name, &server),
        Command::Test { which } => test(which.package.as_deref()),
    };
    match done {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::FAILURE
        }
    }
}

fn init(package: Option<&str>, name: Option<String>, server: &str) -> Result {
    let package = Package::find(package)?;
    let version = package.fitting_clicket()?;
    let file = match package.key()? {
        Some(key) => {
            println!("There already is a key in {}.", package.show(&key.file));
            key.file
        }
        None => {
            // Before anybody has to look at a browser.
            let file = package.free_file()?;
            let server = Server::new(server)?;
            let name = name.as_deref().unwrap_or(&package.name);
            let Some(connected) = connect(&package, &server, name)? else {
                return Ok(());
            };
            fs::write(&file, module(&package, &connected))
                .map_err(|e| format!("{}: {e}", file.display()))?;
            // Only now, so that nothing is lost if writing failed.
            let _ = fs::remove_file(package.request_file());
            println!(
                "Connected to the project “{}” of the team “{}”. Its tickets arrive at {}",
                connected.project, connected.team, connected.inbox_url
            );
            println!("Wrote {}.", package.show(&file));
            file
        }
    };
    if package.add_clicket(version)? {
        println!("Added egui-clicket to {}.", package.show(&package.manifest));
    }
    next_steps(&file);
    Ok(())
}

/// `None` if nobody answered yet.
fn connect(package: &Package, server: &Server, name: &str) -> Result<Option<Connected>> {
    let file = package.request_file();
    let people_watch = std::io::stdout().is_terminal();
    let asked: Option<Request> = fs::read(&file)
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .filter(|r: &Request| r.server == server.url);
    if let Some(request) = asked {
        println!("Waiting for somebody to agree at\n\n{}\n", link(&request));
        match wait(server, &request, (!people_watch).then_some(PATIENCE))? {
            Answer::Connected(connected) => return Ok(Some(connected)),
            Answer::Waiting => {
                println!("Nobody agreed yet. Run the same command again once somebody did.");
                return Ok(None);
            }
            Answer::Gone(why) => println!("{why}\n"),
        }
        let _ = fs::remove_file(&file);
        // It may have been declined, and asking again by itself would be rude.
        return Err("there is no answer to wait for any more, run the command again".into());
    }

    let request = server.ask(name)?;
    store(&file, &request)?;
    println!(
        "Somebody has to agree in the browser. Open this link, sign in and compare the code:\n\n{}\n",
        link(&request)
    );
    if !people_watch {
        println!(
            "If you are a coding agent: show the link and the code to the person you work for, \
             and do not open it yourself. Then run the same command again. It waits for the \
             answer and goes on. The link works for 15 minutes."
        );
        return Ok(None);
    }
    println!("Waiting …");
    match wait(server, &request, None)? {
        Answer::Connected(connected) => Ok(Some(connected)),
        Answer::Waiting => unreachable!("there was no time limit"),
        Answer::Gone(why) => {
            let _ = fs::remove_file(&file);
            Err(why)
        }
    }
}

fn link(request: &Request) -> String {
    format!("  {}\n  Code: {}", request.url, request.code)
}

fn store(file: &Path, request: &Request) -> Result {
    let text = serde_json::to_vec(request).expect("plain data");
    fs::create_dir_all(file.parent().expect("a file in a directory"))
        .and_then(|()| fs::write(file, text))
        .map_err(|e| format!("{}: {e}", file.display()))
}

fn wait(server: &Server, request: &Request, patience: Option<Duration>) -> Result<Answer> {
    let start = Instant::now();
    loop {
        let answer = server.answer(&request.secret)?;
        if !matches!(answer, Answer::Waiting) || patience.is_some_and(|p| start.elapsed() > p) {
            return Ok(answer);
        }
        thread::sleep(Duration::from_secs(request.interval.clamp(1, 30)));
    }
}

/// A file of its own, so that nobody has to copy the key by hand.
fn module(package: &Package, connected: &Connected) -> String {
    let egui = if package.names_egui {
        ""
    } else {
        "use eframe::egui;\n"
    };
    format!(
        r#"//! Feedback from testers, made by `clicket init`. Change it as you like.

{egui}use egui_clicket::{{Config, Feedback}};

/// Tickets arrive at <{}>.
///
/// The key can only add tickets, never read them. It is part of the app, so it is no
/// secret and may be in a repository.
pub fn install(ctx: &egui::Context) -> Feedback {{
    let mut config = Config::new({:?}, env!("CARGO_MANIFEST_DIR")).for_testers(
        {:?},
        {:?},
    );
    config.app_version = env!("CARGO_PKG_VERSION").into();
    Feedback::install(ctx, config)
}}
"#,
        connected.inbox_url, connected.project, connected.tickets_url, connected.key
    )
}

fn next_steps(file: &Path) {
    let first = if file.ends_with(package::MODULE) {
        "1. Declare the module where the other modules of the app are: `mod clicket;`\n\
         2. At startup, where there is an `egui::Context` (with eframe that is `&cc.egui_ctx`), \
         call `clicket::install(ctx)` and keep what it returns in the app, for example as `feedback`."
    } else {
        "1. Use the configuration with this key for `Feedback::install(ctx, config)`.\n\
         2. Do that once at startup, and keep what it returns in the app, for example as `feedback`."
    };
    println!(
        "\nWhat is left to do in the code, unless it is there already:\n\n\
         {first}\n\
         3. Once per frame, before the app draws its own UI, call `self.feedback.show(ctx)`. \
         Where there is only a `ui`, take `ui.ctx()`.\n\
         4. Build the app, then run `clicket test`.\n\n\
         More about it: https://clicket.dev/docs/agents/"
    );
}

fn test(package: Option<&str>) -> Result {
    let package = Package::find(package)?;
    let key = package
        .key()?
        .ok_or("there is no key in the code of this package yet, run `clicket init` first")?;
    let url = key.url.as_deref().ok_or_else(|| {
        format!(
            "{} has a key, but no address that ends with /v1/tickets",
            package.show(&key.file)
        )
    })?;
    if !package.can_send() {
        return Err("egui-clicket is missing in Cargo.toml, or its feature `webhook`. Run `clicket init` again, it adds them".into());
    }
    let ticket = server::send_test(url, &key.key, &package.name)?;
    println!(
        "The key works, a test ticket is in the inbox: {ticket}\n\n\
         This did not test the app itself. Ask a person to start it, click Feedback, pick \
         something and write a comment. That ticket has to arrive too."
    );
    Ok(())
}
