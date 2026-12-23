//! The app that gets commented on. It knows nothing about Clicket.

#[path = "widgets.rs"]
mod widgets;

use egui::{Color32, CornerRadius, Frame, RichText, Sense, Shape, Stroke, Ui, pos2, vec2};

use widgets::{card, primary_button, reading};

const LEAF: Color32 = Color32::from_rgb(46, 125, 91);
const INK: Color32 = Color32::from_rgb(32, 43, 38);
const MUTED: Color32 = Color32::from_rgb(110, 124, 116);
const PAGE: Color32 = Color32::from_rgb(243, 246, 242);
const LINE: Color32 = Color32::from_rgb(222, 229, 222);

const BEDS: [(&str, &str, f32); 4] = [
    ("Tomatoes", "12 plants", 23.4),
    ("Basil", "30 plants", 21.8),
    ("Chillies", "8 plants", 25.1),
    ("Seedlings", "2 trays", 22.6),
];

pub struct Greenhouse {
    bed: usize,
    target: f32,
    vents: bool,
    lamps: bool,
    status: String,
}

impl Default for Greenhouse {
    fn default() -> Self {
        Self {
            bed: 0,
            target: 23.0,
            vents: true,
            lamps: false,
            status: String::new(),
        }
    }
}

pub fn style(ctx: &egui::Context) {
    ctx.set_theme(egui::Theme::Light);
    ctx.all_styles_mut(|style| {
        style.spacing.item_spacing = vec2(10.0, 8.0);
        style.spacing.button_padding = vec2(12.0, 6.0);
        let v = &mut style.visuals;
        v.panel_fill = PAGE;
        v.override_text_color = Some(INK);
        v.selection.bg_fill = Color32::from_rgb(205, 230, 216);
        v.selection.stroke = Stroke::new(1.0, LEAF);
        v.slider_trailing_fill = true;
        for w in [
            &mut v.widgets.inactive,
            &mut v.widgets.hovered,
            &mut v.widgets.active,
        ] {
            w.corner_radius = CornerRadius::same(7);
        }
    });
}

impl Greenhouse {
    pub fn ui(&mut self, ui: &mut Ui) {
        egui::Panel::left("beds")
            .exact_size(190.0)
            .resizable(false)
            .frame(Frame::new().fill(Color32::WHITE).inner_margin(16))
            .show(ui, |ui| self.sidebar(ui));
        egui::CentralPanel::default()
            .frame(Frame::new().fill(PAGE).inner_margin(22))
            .show(ui, |ui| self.bed(ui));
    }

    fn sidebar(&mut self, ui: &mut Ui) {
        ui.label(RichText::new("Greenhouse").size(19.0).strong().color(LEAF));
        ui.add_space(14.0);
        ui.label(RichText::new("Beds").color(MUTED));
        for (i, (name, _, _)) in BEDS.iter().enumerate() {
            let entry = egui::Button::selectable(self.bed == i, *name)
                .min_size(vec2(ui.available_width(), 32.0));
            if ui.add(entry).clicked() {
                self.bed = i;
            }
        }
    }

    fn bed(&mut self, ui: &mut Ui) {
        let (name, plants, temperature) = BEDS[self.bed];
        ui.label(RichText::new(name).size(26.0).strong());
        ui.label(RichText::new(plants).color(MUTED));
        ui.add_space(8.0);
        ui.columns(3, |columns| {
            reading(&mut columns[0], "Temperature", &format!("{temperature} °C"));
            reading(&mut columns[1], "Humidity", "64 %");
            reading(&mut columns[2], "Soil", "Moist");
        });
        ui.add_space(4.0);
        card().show(ui, |ui| {
            ui.label(RichText::new("Last 24 hours").color(MUTED));
            chart(ui, temperature);
        });
        ui.add_space(4.0);
        self.controls(ui);
    }

    fn controls(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            ui.label("Target");
            ui.add(egui::Slider::new(&mut self.target, 15.0..=30.0).suffix(" °C"));
            ui.add_space(12.0);
            ui.checkbox(&mut self.vents, "Vents");
            ui.checkbox(&mut self.lamps, "Lamps");
        });
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            // One of the flaws that wait for a ticket.
            if primary_button(ui, "Save chagnes").clicked() {
                self.status = "Saved".into();
            }
            if ui.button("Water now").clicked() {
                self.status = "Watering for 2 minutes".into();
            }
            ui.label(RichText::new(&self.status).color(MUTED));
        });
    }
}

fn chart(ui: &mut Ui, temperature: f32) {
    let size = vec2(ui.available_width(), 120.0);
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    let painter = ui.painter_at(rect);
    for i in 0..4 {
        let y = rect.top() + 1.0 + (rect.height() - 2.0) * i as f32 / 3.0;
        painter.hline(rect.x_range(), y, Stroke::new(1.0, LINE));
    }
    let points = (0..=96)
        .map(|i| {
            let t = i as f32 / 96.0;
            let day = (t * std::f32::consts::TAU - 2.2).sin();
            let wobble = (t * 31.0 + temperature).sin() * 0.07 + (t * 73.0).sin() * 0.03;
            pos2(
                rect.left() + t * rect.width(),
                rect.center().y - (day * 0.62 + wobble) * rect.height() * 0.5,
            )
        })
        .collect();
    painter.add(Shape::line(points, Stroke::new(2.5, LEAF)));
}
