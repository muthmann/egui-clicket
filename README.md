<div align="center">

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="https://raw.githubusercontent.com/muthmann/egui-clicket/main/assets/logo-dark.svg">
  <img src="assets/logo-light.svg" alt="Clicket" width="320">
</picture>

**Click it. Ticket.**

Point at anything in your running [egui](https://github.com/emilk/egui) app and say what is wrong.
Clicket writes a ticket with the widget, a screenshot and the line of code that drew it,
ready for you, your team on GitHub or GitLab, or your coding agent.

[![crates.io](https://img.shields.io/crates/v/egui-clicket?color=FF5C35)](https://crates.io/crates/egui-clicket)
[![docs.rs](https://img.shields.io/docsrs/egui-clicket)](https://docs.rs/egui-clicket)
[![CI](https://github.com/muthmann/egui-clicket/actions/workflows/ci.yml/badge.svg)](https://github.com/muthmann/egui-clicket/actions/workflows/ci.yml)
[![egui 0.38](https://img.shields.io/badge/egui-0.38-FF5C35)](https://github.com/emilk/egui)
[![MIT license](https://img.shields.io/badge/license-MIT-FF5C35)](LICENSE)

<img src="assets/demo.webp" alt="Picking a button with a typo, writing a comment, and the saved ticket pinned to the button" width="860">

</div>

## Why

"The button at the bottom is misspelled" makes a coding agent, or a colleague, search for the button
first. A Clicket ticket already says where it is:

```text
## #1 Wording: Typo: should be "Save changes"

**Element 1: Button “Save chagnes”**
- Position: x 212 y 398, size 101.2×26.7 pt
- Code: `examples/demo/app.rs:119` in `ui`
- Line: `if primary_button(ui, "Save chagnes").clicked() {`
  - shared helper `examples/demo/widgets.rs:9` in `primary_button`
- Nearby: Water now

Screenshot (element): `feedback/0001/element.png`
```

- **No changes to your widgets.** No ids, no wrappers, no macros.
- **Finds the right line.** Shared helpers are recognised, so you get the code that called
  `primary_button`, not the helper every button goes through.
- **Safe to click.** While you pick, your app sees no clicks and no keys. Picking "Delete" deletes nothing.
- **Local first.** Tickets are plain files next to your code. Nothing leaves your machine by itself, unless you
  [set it up for testers](#get-tickets-from-your-testers).
- **Fits your tracker.** One click turns a ticket into a GitHub or GitLab issue, also on
  [your own GitLab server](#send-tickets-to-github-gitlab-or-your-own-server).
- **Made for coding agents.** Say "work through the open tickets" and watch them turn to done in the running app.

## Try it

```sh
git clone https://github.com/muthmann/egui-clicket
cd egui-clicket
cargo run --example demo
```

## Add it to your app

```sh
cargo add egui-clicket
```

Two calls, one at startup and one per frame:

```rust,no_run
use egui_clicket::{Config, Feedback};

struct MyApp {
    feedback: Feedback,
}

impl MyApp {
    fn new(ctx: &egui::Context) -> Self {
        let config = Config::new("my-app", env!("CARGO_MANIFEST_DIR"));
        Self { feedback: Feedback::install(ctx, config) }
    }

    fn ui(&mut self, ui: &mut egui::Ui) {
        self.feedback.show(ui.ctx()); // before your own UI
        ui.label("Hello");
    }
}
```

| egui | egui-clicket |
|---|---|
| 0.38 | 0.2 |
| 0.35 | 0.1 |

### Keep it out of your releases

The Feedback button is for you and your testers. To leave it out of release builds, install it only in
debug builds:

```rust,no_run
use egui_clicket::{Config, Feedback};

struct MyApp {
    feedback: Option<Feedback>,
}

impl MyApp {
    fn new(ctx: &egui::Context) -> Self {
        let config = Config::new("my-app", env!("CARGO_MANIFEST_DIR"));
        Self { feedback: cfg!(debug_assertions).then(|| Feedback::install(ctx, config)) }
    }

    fn ui(&mut self, ui: &mut egui::Ui) {
        if let Some(feedback) = &self.feedback {
            feedback.show(ui.ctx());
        }
        ui.label("Hello");
    }
}
```

### Switch it off while the app runs

In an app that everybody uses, feedback can be a setting:

```rust,no_run
use egui_clicket::Feedback;

/// Call it when the setting changes, and right after `install` to start switched off.
fn apply_setting(ctx: &egui::Context, feedback: &Feedback, wanted: bool) {
    feedback.set_enabled(ctx, wanted);
}
```

Switched off, Clicket shows nothing, leaves the shortcut and every click to your app, and sends nothing. Picking
ends at once. Tickets that wait for a connection go out when it is switched on again.

### Add what your app knows

"The picture is too dark" is easier to solve with the camera and the mode next to it. Call `show_with` instead of
`show`, and every ticket gets them:

```rust,no_run
use egui_clicket::Feedback;

struct MyApp {
    feedback: Feedback,
    camera: String,
    log: Vec<String>,
}

impl MyApp {
    fn ui(&mut self, ui: &mut egui::Ui) {
        self.feedback.show_with(ui.ctx(), || {
            [("Camera", self.camera.clone()), ("Log", self.log.join("\n"))]
        });
        ui.label("Hello");
    }
}
```

Your app is only asked when somebody has picked something. The dialog shows every entry, and each one can be left
out before the ticket is saved. A ticket takes 32 entries with 20,000 characters together; longer ones lose their
beginning, because the end of a log says the most.

A log can hold names, file paths or addresses. Add only what you need, and say so in your privacy policy if other
people use your app.

## Controls

| Action | Effect |
|---|---|
| **Feedback** button or <kbd>Cmd/Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>F</kbd> | start or stop picking |
| Click | pick the highlighted element |
| <kbd>Shift</kbd>+click | collect several elements for one ticket |
| Drag | mark an area |
| <kbd>↑</kbd> / <kbd>↓</kbd> | go to the surrounding / inner element |
| <kbd>Esc</kbd> | cancel |
| <kbd>Enter</kbd> | save the ticket |
| <kbd>Shift</kbd>+<kbd>Enter</kbd> | new line in the comment |
| <kbd>Cmd/Ctrl</kbd>+<kbd>Enter</kbd> | save and pick the next element |

Use the shortcut to pick something inside an open menu. Elements in other native windows work too; the
dialog then opens in the main window.

## Work through the tickets

<img src="assets/tickets.png" alt="The ticket list, with a numbered pin on the element in the app" width="640">

The list pins every ticket to its element and copies tickets as a prompt. An agent does not need the
prompt, though. This is enough:

> Work through the open tickets in `feedback/`.

Every ticket is a directory with a `ticket.toml` and two screenshots, and a generated
`feedback/README.md` explains the format. When the agent sets `status = "done"` and writes a `note`, both
show up in the running app within two seconds.

A generated `.gitignore` keeps tickets out of git, because screenshots show whatever was on screen.

## Configuration

Set the fields of `Config` in code, or load them with `Config::from_file("egui-clicket.toml")`. Everything
is optional:

```toml
app = "my-app"
project_root = "."               # files below it count as your code
output_dir = "feedback"
helper_files = ["src/theme.rs"]  # shared widget helpers: report their caller instead
shortcut = "Cmd+Shift+F"
kinds = ["Bug", "Wording", "Layout", "Idea"]
show_button = true
```

## Send tickets to GitHub, GitLab or your own server

Each target you configure adds a button to every ticket. It sends that one ticket, and only when you
click it.

| Target | How | Screenshot |
|---|---|---|
| **GitHub** | pre-filled page in the browser, or directly with [`gh`](https://cli.github.com) | no, GitHub has no public upload API |
| **GitLab**, gitlab.com or self-managed | pre-filled page in the browser, or directly with [`glab`](https://docs.gitlab.com/cli/) | with `glab`, if you want |
| **Any server** | JSON over HTTPS | if you want |

The browser way needs no token, and you review the text before anyone else sees it.

### GitHub

```toml
[github]
repo = "owner/name"
labels = ["ui-feedback"]
method = "browser"               # or "gh"
```

### GitLab

```toml
[gitlab]
project = "group/subgroup/name"
url = "https://gitlab.example.com"  # your own server; leave it out for gitlab.com
labels = ["ui-feedback"]
method = "glab"                  # or "browser", the default
include_screenshot = true        # upload the picture of the element, only with "glab"
```

For `glab`, sign in once with `glab auth login --hostname gitlab.example.com`. It keeps the token and knows
the certificates of your server, so Clicket never sees either.

### Your own server

```toml
[webhook]                        # needs the `webhook` cargo feature
url = "https://example.org/tickets"
token_env = "FEEDBACK_TOKEN"     # name of the variable that holds a bearer token
include_screenshot = false
```

The server receives `{"ticket": …, "markdown": "…", "element_png_base64": "…"}` as a `POST` and may answer
with `{"url": "…"}`, which is stored in the ticket.

## Get tickets from your testers

Testers have no code and no tracker account, and they should not need either. Give them a build that sends
every ticket to your server by itself (needs the `webhook` cargo feature):

```rust,no_run
use egui_clicket::Config;

let config = Config::new("my-app", env!("CARGO_MANIFEST_DIR"))
    .for_testers("https://example.org/tickets", "the key of your project");
```

- The dialog says where the ticket goes, and testers can leave out the picture and
  [what your app added](#add-what-your-app-knows).
- Without a connection, a ticket waits and goes out later, also after a restart.
- When you answer, the app shows "1 new answer" next to the Feedback button.
- Tickets are kept in the user's data directory, not next to your code. Each address and key has a directory
  of its own, so a ticket never goes to another project. With a new key, the list in the app starts empty.

The key is part of the app, and whoever has the app can find it. Use one that allows nothing but sending
tickets.

Tickets still name the line of code if the build keeps that information. For a fast build that does, add
this to `Cargo.toml` and run `cargo build --profile testers`:

```toml
[profile.testers]
inherits = "release"
debug-assertions = true
debug = "line-tables-only"
```

On Linux the lines are inside the program, which makes it large. On Windows, ship the `.pdb` file next to
it; on macOS, the `.dSYM` directory, which needs `split-debuginfo = "packed"`.

<details>
<summary>What the server has to do</summary>

It gets the same `POST` as above, plus a `client_id`. The same `client_id` twice is the same ticket: its
first answer got lost. Comments have up to 10,000 characters, pictures up to 4 MB and 3840 pixels a side. What
the app added is in `ticket.context`, a list of `{"key": "…", "value": "…"}` with up to 20,000 characters. All fields of the answer are optional:

| Field | Meaning |
|---|---|
| `number` | the number your team knows the ticket by |
| `status_url` | where the app asks for news, every five minutes and whenever the list is opened |
| `receipt` | the bearer token for `status_url` |

`status_url` answers a `GET` with `{"status": "done", "note": "…"}`. The status is `open`, `in_progress`,
`done` or `wont_do`. An answer other than 2xx may explain itself with `{"error": "…"}`; the app shows that
text and tries again later.

</details>

## Limits

- **Desktop only.** Tickets are files, so in a web app (`wasm32`) Clicket does nothing and stays invisible.
- **Source lines need a debug build**, more precisely debug assertions and line tables. `cargo run` has
  both. For a fast build that keeps them, raise `opt-level` in the dev profile instead of using
  `--release`. Without them, everything else still works.
- **Painted shapes are not elements.** A line inside a custom canvas cannot be picked on its own. Drag an
  area over it instead.
- **Pins follow egui's widget ids.** If a code change alters an id, the ticket stays in the list but its
  pin disappears.
- **`keys_down` is not hidden** from your app while you type a comment. Key events are.

## Development

```sh
cargo test --all-features
cargo clippy --all-targets --all-features -- -D warnings
```

The pictures above are rendered from the demo app, without opening a window. After a change to the
interface, renew them with `cargo run --release --manifest-path tools/readme-images/Cargo.toml`.

`cargo test --release` needs `--lib --tests`: rustdoc switches debug assertions on while egui is built
without them.

## License

[MIT](LICENSE)
