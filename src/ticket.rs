//! The ticket file format and its Markdown rendering.
//!
//! One directory per ticket: `0007/ticket.toml`, plus `element.png` and
//! `window.png` when a screenshot was available. `ticket.toml` is the only
//! source of truth; people and agents may edit it.

use std::{
    fmt::Write as _,
    path::{Path, PathBuf},
};

use serde::{Deserialize, Serialize};

pub const TICKET_FILE: &str = "ticket.toml";
pub const ELEMENT_IMAGE: &str = "element.png";
pub const WINDOW_IMAGE: &str = "window.png";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    #[default]
    Open,
    InProgress,
    Done,
    WontDo,
}

impl Status {
    pub const ALL: [Self; 4] = [Self::Open, Self::InProgress, Self::Done, Self::WontDo];

    pub fn label(self) -> &'static str {
        match self {
            Self::Open => "Open",
            Self::InProgress => "In progress",
            Self::Done => "Done",
            Self::WontDo => "Won't do",
        }
    }

    pub fn is_open(self) -> bool {
        matches!(self, Self::Open | Self::InProgress)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Ticket {
    pub id: u32,
    #[serde(default)]
    pub status: Status,
    pub kind: String,
    pub comment: String,
    /// Answer from whoever worked on the ticket.
    #[serde(default)]
    pub note: String,
    pub created: String,
    pub app: String,
    #[serde(default)]
    pub app_version: String,
    #[serde(default)]
    pub window: Window,
    /// Set when an area was dragged instead of a single element clicked.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub area: Option<Rect>,
    #[serde(default)]
    pub elements: Vec<Element>,
    /// Issue URLs and servers this ticket was sent to.
    #[serde(default)]
    pub sent_to: Vec<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Window {
    pub title: String,
    pub width: f64,
    pub height: f64,
    pub pixels_per_point: f64,
    pub dark_mode: bool,
}

/// Position and size in egui points, from the window's top left corner.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

impl From<egui::Rect> for Rect {
    fn from(r: egui::Rect) -> Self {
        let round = |v: f32| (f64::from(v) * 10.0).round() / 10.0;
        Self {
            x: round(r.min.x),
            y: round(r.min.y),
            width: round(r.width()),
            height: round(r.height()),
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Element {
    /// What kind of widget it is, e.g. `Button`.
    pub role: String,
    /// Its visible or accessible text, if it has any.
    #[serde(default)]
    pub label: String,
    /// egui's id, used to find the element again in the running app.
    pub widget_id: String,
    pub enabled: bool,
    pub rect: Rect,
    /// Texts inside the element.
    #[serde(default)]
    pub contains: Vec<String>,
    /// Texts next to it, which identify elements that have no text themselves.
    #[serde(default)]
    pub nearby: Vec<String>,
    /// Call chain in your code, innermost first.
    #[serde(default)]
    pub source: Vec<Source>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Source {
    pub file: String,
    pub line: u32,
    pub function: String,
    /// In one of [`crate::Config::helper_files`]: changing it affects every use.
    #[serde(default)]
    pub shared_helper: bool,
    /// The line's text when the ticket was written, in case line numbers moved.
    #[serde(default)]
    pub code: String,
}

impl Element {
    /// The place to look first: the innermost call outside shared helpers.
    pub fn main_source(&self) -> Option<&Source> {
        self.source
            .iter()
            .find(|s| !s.shared_helper)
            .or(self.source.first())
    }

    pub fn title(&self) -> String {
        if self.label.is_empty() {
            self.role.clone()
        } else {
            format!("{} “{}”", self.role, shorten(&self.label, 60))
        }
    }
}

impl Ticket {
    pub fn headline(&self) -> String {
        shorten(self.comment.lines().next().unwrap_or_default(), 80)
    }

    /// Render for an agent or an issue. `dir` adds the local file paths; leave
    /// it out for text that leaves this machine.
    pub fn to_markdown(&self, dir: Option<&Path>) -> String {
        let mut out = String::new();
        let _ = writeln!(out, "## #{} {}: {}\n", self.id, self.kind, self.headline());
        if self.comment.trim() != self.headline() {
            let _ = writeln!(out, "{}\n", self.comment.trim());
        }
        self.write_details(&mut out);
        if let Some(dir) = dir {
            let _ = writeln!(out, "\nTicket file: `{}`", dir.join(TICKET_FILE).display());
            for (name, what) in [(ELEMENT_IMAGE, "element"), (WINDOW_IMAGE, "whole window")] {
                let path = dir.join(name);
                if path.exists() {
                    let _ = writeln!(out, "Screenshot ({what}): `{}`", path.display());
                }
            }
        }
        out
    }

    /// Render for an issue, which has a title of its own. The ticket number is left
    /// out, because GitHub and GitLab would link `#7` to their own issue 7.
    pub(crate) fn to_issue_body(&self) -> String {
        let mut out = format!("{}\n\n", self.comment.trim());
        self.write_details(&mut out);
        out
    }

    /// Elements, area and window.
    fn write_details(&self, out: &mut String) {
        for (i, e) in self.elements.iter().enumerate() {
            let _ = writeln!(
                out,
                "**Element {}: {}**{}",
                i + 1,
                e.title(),
                if e.enabled { "" } else { " (disabled)" }
            );
            let r = e.rect;
            let _ = writeln!(
                out,
                "- Position: x {} y {}, size {}×{} pt",
                r.x, r.y, r.width, r.height
            );
            if let Some(main) = e.main_source() {
                let _ = writeln!(
                    out,
                    "- Code: `{}:{}` in `{}`",
                    main.file, main.line, main.function
                );
                if !main.code.is_empty() {
                    let _ = writeln!(out, "- Line: `{}`", main.code.replace('`', "'"));
                }
                for s in e.source.iter().filter(|s| *s != main) {
                    let _ = writeln!(
                        out,
                        "  - {} `{}:{}` in `{}`",
                        if s.shared_helper {
                            "shared helper"
                        } else {
                            "called from"
                        },
                        s.file,
                        s.line,
                        s.function
                    );
                }
            }
            if !e.contains.is_empty() {
                let _ = writeln!(out, "- Contains: {}", e.contains.join(" | "));
            }
            if !e.nearby.is_empty() {
                let _ = writeln!(out, "- Nearby: {}", e.nearby.join(" | "));
            }
            out.push('\n');
        }
        if let Some(a) = self.area {
            let _ = writeln!(
                out,
                "Marked area: x {} y {}, size {}×{} pt\n",
                a.x, a.y, a.width, a.height
            );
        }
        let w = &self.window;
        let _ = writeln!(
            out,
            "Window: “{}”, {}×{} pt at {}×, {} mode. App: {} {}",
            w.title,
            w.width,
            w.height,
            w.pixels_per_point,
            if w.dark_mode { "dark" } else { "light" },
            self.app,
            self.app_version
        );
    }
}

/// Everything an agent needs to work through `tickets`.
pub fn prompt(tickets: &[(PathBuf, Ticket)]) -> String {
    let mut out = String::from(
        "Please work through this UI feedback. Each ticket names the element that was clicked \
         and the source line that created it. A \"shared helper\" is used in many places, so \
         change it only if the feedback is meant for all of them. When a ticket is finished, \
         set `status = \"done\"` in its ticket file and describe the change in `note`.\n\n",
    );
    for (dir, ticket) in tickets {
        out.push_str(&ticket.to_markdown(Some(dir)));
        out.push('\n');
    }
    out
}

pub(crate) fn shorten(text: &str, max: usize) -> String {
    let text = text.trim();
    if text.chars().count() <= max {
        return text.to_owned();
    }
    let mut short: String = text.chars().take(max - 1).collect();
    short.push('…');
    short
}
