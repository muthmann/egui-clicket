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
///
/// [`Self::show_with`] adds what your app knows to each ticket, and
/// [`Self::set_enabled`] switches the tool off and on while the app runs.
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
        self.show_with(ctx, || None::<(String, String)>);
    }

    /// Like [`Self::show`], and adds to each ticket what your app knows about that
    /// moment: names and values, such as the mode it is in or the end of its log.
    ///
    /// `context` is only called in the frame after something was picked. The dialog shows
    /// every entry before the ticket is saved, and each one can be left out there.
    ///
    /// A ticket takes up to 32 entries with 20,000 characters together. If they have more,
    /// the longest values lose their beginning, as the end of a log says the most. Entries
    /// without a value are skipped.
    ///
    /// ```no_run
    /// # let ctx = egui::Context::default();
    /// # let config = egui_clicket::Config::default();
    /// # let feedback = egui_clicket::Feedback::install(&ctx, config);
    /// # let (camera, log) = ("front", "started");
    /// feedback.show_with(&ctx, || [("Camera", camera), ("Log", log)]);
    /// ```
    pub fn show_with<K, V, C>(&self, ctx: &egui::Context, context: impl FnOnce() -> C)
    where
        K: Into<String>,
        V: Into<String>,
        C: IntoIterator<Item = (K, V)>,
    {
        if !SUPPORTED {
            return;
        }
        // No lock is held while the app's code runs: it may call us.
        let wanted = lock(&self.picker).wants_context();
        if wanted {
            let entries = context().into_iter().map(|(k, v)| (k.into(), v.into()));
            let entries = ticket::context(entries.collect());
            lock(&self.picker).selection.context = Some(entries);
        }
        if self.is_enabled() {
            lock(&self.ui).show(ctx, &self.picker);
        }
    }

    /// Switch the tool off or on again while the app runs, for example from a setting of
    /// your app. It is on after [`Self::install`].
    ///
    /// Switched off, it shows nothing, leaves the shortcut, all clicks and all keys to the
    /// app, and sends nothing. Picking ends, and an open dialog closes without saving. A
    /// ticket that is being sent at that moment still arrives; others wait until the tool
    /// is switched on again.
    pub fn set_enabled(&self, ctx: &egui::Context, enabled: bool) {
        let mut picker = lock(&self.picker);
        if picker.enabled == enabled {
            return;
        }
        picker.enabled = enabled;
        if !enabled {
            picker.stop(ctx);
            // `show` takes the locks in the other order.
            drop(picker);
            lock(&self.ui).switch_off();
        }
        ctx.request_repaint();
    }

    /// Whether the tool is switched on, see [`Self::set_enabled`].
    pub fn is_enabled(&self) -> bool {
        lock(&self.picker).enabled
    }

    /// Start picking, for hosts that want their own menu entry. Does nothing while the
    /// tool is switched off.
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
