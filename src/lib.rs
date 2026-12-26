//! Click any element of a running [egui](https://github.com/emilk/egui) app, write a
//! comment, and get a ticket that names the widget and the source line that created it.
//!
//! [`Feedback`] is the entry point, [`Config`] holds every setting. Tickets are plain
//! files, which [`store`] reads and writes. Controls, the ticket format and the limits
//! are described in the [README](https://github.com/muthmann/egui-clicket#readme).
//!
//! # Cargo features
//!
//! - `webhook`: send tickets as JSON to your own server, also on their own from the apps
//!   of your testers ([`Config::for_testers`])
#![forbid(unsafe_code)]

/// Compiles the examples in the README.
#[cfg(doctest)]
#[doc = include_str!("../README.md")]
struct Readme;

mod config;
mod delivery;
mod picker;
mod screenshot;
mod send;
mod source;
pub mod store;
pub mod ticket;
mod ui;

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

pub use config::{Config, GithubConfig, GithubMethod, GitlabConfig, GitlabMethod, WebhookConfig};

/// Tickets are files, and a web page has no file system. Rather than crash there, the
/// tool does nothing, so an app can keep the same code for desktop and web.
const SUPPORTED: bool = !cfg!(target_arch = "wasm32");

/// Handle to the installed tool. Cheap to clone.
///
/// ```no_run
/// # let ctx = egui::Context::default();
/// // Once, at startup:
/// let config = egui_clicket::Config::new("my-app", env!("CARGO_MANIFEST_DIR"));
/// let feedback = egui_clicket::Feedback::install(&ctx, config);
///
/// // Every frame, before your own UI:
/// feedback.show(&ctx);
/// ```
#[derive(Clone)]
pub struct Feedback {
    // Two locks on purpose. egui calls the picker's hook while a widget is being
    // created, and that includes our own widgets, so the lock the hook takes must
    // never be held while drawing.
    picker: Arc<Mutex<picker::Picker>>,
    ui: Arc<Mutex<ui::UiState>>,
}

impl Feedback {
    /// Register the tool with an egui context.
    ///
    /// An invalid shortcut in the config is reported on stderr and replaced by
    /// the default one. In a web app (`wasm32`), the tool stays invisible.
    pub fn install(ctx: &egui::Context, config: Config) -> Self {
        let config = Arc::new(config);
        let picker = Arc::new(Mutex::new(picker::Picker::new(&config)));
        if SUPPORTED {
            ctx.add_plugin(picker::Hooks(Arc::clone(&picker)));
        }
        Self {
            picker,
            ui: Arc::new(Mutex::new(ui::UiState::new(config))),
        }
    }

    /// Draw the button, the dialog and the ticket list.
    ///
    /// Call this once per frame in the main window, before your own UI. Picking
    /// works in every window; the dialog always opens in this one.
    pub fn show(&self, ctx: &egui::Context) {
        if SUPPORTED {
            lock(&self.ui).show(ctx, &self.picker);
        }
    }

    /// Start picking, for hosts that want their own menu entry.
    pub fn start(&self, ctx: &egui::Context) {
        if SUPPORTED {
            lock(&self.picker).start(ctx);
        }
    }
}

/// A panic elsewhere must not take the feedback tool down as well.
fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}
