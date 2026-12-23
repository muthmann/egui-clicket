//! Helpers shared by the whole app. `helper_files` lists this file, so tickets
//! point to the code that calls them.

use egui::{Color32, Frame, Margin, RichText, Stroke, Ui};

use super::{LEAF, LINE, MUTED};

pub fn primary_button(ui: &mut Ui, text: &str) -> egui::Response {
    ui.add(egui::Button::new(RichText::new(text).color(Color32::WHITE)).fill(LEAF))
}

pub fn card() -> Frame {
    Frame::new()
        .fill(Color32::WHITE)
        .stroke(Stroke::new(1.0, LINE))
        .corner_radius(10)
        .inner_margin(Margin::symmetric(16, 12))
}

pub fn reading(ui: &mut Ui, name: &str, value: &str) {
    card().show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.label(RichText::new(name).color(MUTED));
        ui.label(RichText::new(value).size(22.0).strong());
    });
}
