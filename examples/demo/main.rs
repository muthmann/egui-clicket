//! A small app to try Clicket on: `cargo run --example demo`
//!
//! It has a few flaws on purpose. Press the Feedback button, click one of them and
//! describe it. The ticket lands in `feedback/`.

mod app;

use eframe::egui;
use egui_clicket::{Config, Feedback};

fn main() -> eframe::Result {
    let mut config = Config::new("Greenhouse", env!("CARGO_MANIFEST_DIR"));
    config.helper_files = vec!["examples/demo/widgets.rs".into()];
    config.app_version = env!("CARGO_PKG_VERSION").into();
    eframe::run_native(
        "Greenhouse",
        eframe::NativeOptions {
            viewport: egui::ViewportBuilder::default().with_inner_size([860.0, 540.0]),
            ..Default::default()
        },
        Box::new(|cc| {
            app::style(&cc.egui_ctx);
            Ok(Box::new(Demo {
                feedback: Feedback::install(&cc.egui_ctx, config),
                greenhouse: Default::default(),
            }))
        }),
    )
}

struct Demo {
    feedback: Feedback,
    greenhouse: app::Greenhouse,
}

impl eframe::App for Demo {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.feedback.show(ui.ctx());
        self.greenhouse.ui(ui);
    }
}
