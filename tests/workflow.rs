//! Drives the tool the way a person does: real input events into a real egui
//! context, checked by what ends up on disk and what the host app noticed.

use std::{
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicU32, Ordering},
    },
    time::{Duration, Instant},
};

use egui::{
    Event, Key, Modifiers, PointerButton, Pos2, RawInput, Rect, ViewportCommand, ViewportId, pos2,
    vec2,
};
use egui_clicket::{
    Config, Feedback,
    store::{self, Store},
    ticket::{ELEMENT_IMAGE, Status, Ticket, WINDOW_IMAGE},
};

const SIZE: egui::Vec2 = vec2(800.0, 600.0);
const FEEDBACK_BUTTON: Pos2 = pos2(680.0, 543.0);

fn save_button(ui: &mut egui::Ui) -> egui::Response {
    ui.button("Save")
}

struct Harness {
    ctx: egui::Context,
    feedback: Feedback,
    dir: PathBuf,
    time: f64,
    /// Whether the fake backend answers screenshot requests.
    screenshots: bool,
    unanswered: Option<egui::ScreenshotCallback>,
    clicked: u32,
    keys: u32,
    save_rect: Rect,
    name_rect: Rect,
    copied: Option<String>,
    accessibility: Option<egui::accesskit::TreeUpdate>,
}

impl Harness {
    fn new() -> Self {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let dir = std::env::temp_dir().join(format!(
            "egui-clicket-test-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        let ctx = egui::Context::default();
        let mut config = Config::new("test", env!("CARGO_MANIFEST_DIR"));
        config.output_dir = dir.clone();
        let feedback = Feedback::install(&ctx, config);
        let mut this = Self {
            ctx,
            feedback,
            dir,
            time: 0.0,
            screenshots: true,
            unanswered: None,
            clicked: 0,
            keys: 0,
            save_rect: Rect::NOTHING,
            name_rect: Rect::NOTHING,
            copied: None,
            accessibility: None,
        };
        this.idle(3);
        this
    }

    fn frame(&mut self, mut events: Vec<Event>) {
        self.time += 0.05;
        let modifiers = events
            .iter()
            .find_map(|e| match e {
                Event::Key { modifiers, .. } | Event::PointerButton { modifiers, .. } => {
                    Some(*modifiers)
                }
                _ => None,
            })
            .unwrap_or_default();
        events.insert(0, Event::ModifiersChanged(modifiers));
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, SIZE)),
            time: Some(self.time),
            events,
            ..Default::default()
        };
        let (ctx, feedback) = (self.ctx.clone(), self.feedback.clone());
        let mut output = ctx.run_ui(input, |ui| {
            feedback.show(ui.ctx());
            ui.heading("Settings");
            let save = save_button(ui);
            self.clicked += u32::from(save.clicked());
            self.save_rect = save.rect;
            self.name_rect = ui.label("Name of the recording").rect;
            ui.input(|i| {
                for event in &i.events {
                    // Releases may pass: the app could be waiting for one.
                    self.keys += u32::from(matches!(
                        event,
                        Event::Key { pressed: true, .. } | Event::Text(_)
                    ));
                }
            });
        });
        output.textures_delta.clear(); // nothing is painted here
        self.accessibility = output.platform_output.accesskit_update;
        for command in output.platform_output.commands {
            if let egui::OutputCommand::CopyText(text) = command {
                self.copied = Some(text);
            }
        }
        for command in &output.viewport_output[&ViewportId::ROOT].commands {
            let ViewportCommand::Screenshot(callback) = command else {
                continue;
            };
            if self.screenshots {
                callback.clone().complete(Arc::new(egui::ColorImage::filled(
                    [1600, 1200],
                    egui::Color32::DARK_GRAY,
                )));
            } else {
                self.unanswered = Some(callback.clone());
            }
        }
    }

    fn idle(&mut self, frames: usize) {
        for _ in 0..frames {
            self.frame(vec![]);
        }
    }

    fn move_to(&mut self, pos: Pos2) {
        self.frame(vec![Event::PointerMoved(pos)]);
        self.idle(2);
    }

    fn button(&mut self, pos: Pos2, pressed: bool, modifiers: Modifiers) {
        self.frame(vec![Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
            modifiers,
        }]);
    }

    fn click(&mut self, pos: Pos2, modifiers: Modifiers) {
        self.move_to(pos);
        self.button(pos, true, modifiers);
        self.button(pos, false, modifiers);
    }

    fn key(&mut self, key: Key, modifiers: Modifiers) {
        for pressed in [true, false] {
            self.frame(vec![Event::Key {
                key,
                physical_key: None,
                pressed,
                repeat: false,
                modifiers,
            }]);
        }
    }

    fn start(&mut self) {
        self.key(Key::F, Modifiers::COMMAND | Modifiers::SHIFT);
        self.idle(2);
    }

    /// Type into the open dialog and save.
    fn comment(&mut self, text: &str) {
        self.idle(3);
        self.frame(vec![Event::Text(text.into())]);
        self.key(Key::Enter, Modifiers::NONE);
        self.idle(1);
    }

    /// Where the element with this text is, from the last frame's accessibility tree.
    fn find(&self, label: &str) -> Pos2 {
        let update = self.accessibility.as_ref().expect("accessibility is on");
        let node = update.nodes.iter().find(|(_, n)| n.label() == Some(label));
        let bounds = node.and_then(|(_, n)| n.bounds()).expect(label);
        let center = |a: f64, b: f64| ((a + b) / 2.0) as f32;
        pos2(center(bounds.x0, bounds.x1), center(bounds.y0, bounds.y1))
    }

    fn tickets(&self) -> Vec<(PathBuf, Ticket)> {
        let loaded = Store::new(&self.dir).load();
        assert_eq!(loaded.errors, Vec::<String>::new());
        loaded.tickets
    }

    fn wait_for(&self, what: &str, done: impl Fn() -> bool) {
        let start = Instant::now();
        while !done() {
            assert!(start.elapsed() < Duration::from_secs(20), "no {what}");
            std::thread::sleep(Duration::from_millis(10));
        }
    }
}

impl Drop for Harness {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

#[test]
fn a_click_becomes_a_ticket_and_never_reaches_the_app() {
    let mut h = Harness::new();
    let target = h.save_rect;
    h.start();
    h.click(target.center(), Modifiers::NONE);
    h.comment("Sits too low");

    assert_eq!(h.clicked, 0, "the app must not see the click");
    assert_eq!(h.keys, 0, "the app must not see shortcut or typing");

    let (dir, ticket) = h.tickets().remove(0);
    assert_eq!((ticket.id, ticket.status), (1, Status::Open));
    assert_eq!(ticket.comment, "Sits too low");
    let element = &ticket.elements[0];
    assert_eq!((&*element.role, &*element.label), ("Button", "Save"));
    assert_eq!(element.rect, target.into());
    assert!(element.nearby.contains(&"Name of the recording".to_owned()));
    if cfg!(debug_assertions) {
        let source = element.main_source().expect("debug builds know the line");
        assert_eq!(source.file, "tests/workflow.rs");
        assert_eq!(source.function, "workflow::save_button");
        assert_eq!(source.code, "ui.button(\"Save\")");
        assert!(element.source.len() > 1, "callers are listed as well");
    }
    h.wait_for("screenshot", || {
        dir.join(ELEMENT_IMAGE).exists() && dir.join(WINDOW_IMAGE).exists()
    });

    // Afterwards the app works as before.
    h.click(target.center(), Modifiers::NONE);
    assert_eq!(h.clicked, 1);
    h.key(Key::A, Modifiers::NONE);
    assert_eq!(h.keys, 1);
}

#[test]
fn shift_click_collects_several_elements() {
    let mut h = Harness::new();
    let (save, name) = (h.save_rect.center(), h.name_rect.center());
    h.start();
    h.click(save, Modifiers::SHIFT);
    h.click(name, Modifiers::NONE);
    h.comment("Not aligned with each other");
    let labels: Vec<_> = h.tickets()[0]
        .1
        .elements
        .iter()
        .map(|e| e.label.clone())
        .collect();
    assert_eq!(labels, ["Save", "Name of the recording"]);
}

#[test]
fn arrow_up_selects_the_surrounding_element() {
    let mut h = Harness::new();
    let save = h.save_rect;
    h.start();
    h.move_to(save.center());
    h.key(Key::ArrowUp, Modifiers::NONE);
    h.click(save.center(), Modifiers::NONE);
    h.comment("The whole block");
    let element = &h.tickets()[0].1.elements[0];
    assert!(element.rect.width > f64::from(save.width()));
    assert!(element.contains.contains(&"Save".to_owned()));
}

#[test]
fn dragging_marks_an_area_with_its_elements() {
    let mut h = Harness::new();
    let area = h.save_rect.union(h.name_rect).expand(3.0);
    h.start();
    h.move_to(area.min);
    h.button(area.min, true, Modifiers::NONE);
    h.move_to(area.max);
    h.button(area.max, false, Modifiers::NONE);
    h.comment("Spacing is off");
    let ticket = &h.tickets()[0].1;
    assert_eq!(ticket.area, Some(area.into()));
    let labels: Vec<_> = ticket.elements.iter().map(|e| e.label.as_str()).collect();
    assert!(labels.contains(&"Save") && labels.contains(&"Name of the recording"));
}

#[test]
fn escape_leaves_everything_untouched() {
    let mut h = Harness::new();
    h.start();
    h.key(Key::Escape, Modifiers::NONE);
    let save = h.save_rect.center();
    h.click(save, Modifiers::NONE);
    assert_eq!(h.clicked, 1);
    assert!(h.tickets().is_empty());
}

/// egui locks a plugin while its hook runs. If the tool ever drew widgets from
/// a hook, hovering them would hang here.
#[test]
fn own_button_starts_picking_without_deadlock() {
    let mut h = Harness::new();
    h.click(FEEDBACK_BUTTON, Modifiers::NONE);
    let save = h.save_rect.center();
    h.click(save, Modifiers::NONE);
    h.comment("Started with the button");
    assert_eq!(h.tickets().len(), 1);
    assert_eq!(h.clicked, 0);
}

#[test]
fn missing_screenshot_does_not_block_the_ticket() {
    let mut h = Harness::new();
    h.screenshots = false;
    h.start();
    let save = h.save_rect.center();
    h.click(save, Modifiers::NONE);
    std::thread::sleep(Duration::from_millis(2100));
    h.comment("No picture");
    let (dir, _) = h.tickets().remove(0);
    assert!(!dir.join(ELEMENT_IMAGE).exists());
}

#[test]
fn screenshots_of_the_app_are_left_alone() {
    let mut h = Harness::new();
    let taken = Arc::new(AtomicU32::new(0));
    let counter = Arc::clone(&taken);
    h.ctx.request_screenshot(move |_| {
        counter.fetch_add(1, Ordering::Relaxed);
    });
    h.idle(2);
    assert_eq!(taken.load(Ordering::Relaxed), 1);
    assert!(h.tickets().is_empty());
}

/// An answer that comes after the timeout must not end up in the next ticket.
#[test]
fn late_screenshots_are_dropped() {
    let mut h = Harness::new();
    h.screenshots = false;
    h.start();
    let save = h.save_rect.center();
    h.click(save, Modifiers::NONE);
    h.idle(2);
    std::thread::sleep(Duration::from_millis(2100));
    h.idle(2);
    let late = h.unanswered.take().expect("a screenshot was requested");
    late.complete(Arc::new(egui::ColorImage::filled(
        [1600, 1200],
        egui::Color32::RED,
    )));
    h.comment("Too late");
    let (dir, _) = h.tickets().remove(0);
    assert!(!dir.join(ELEMENT_IMAGE).exists());
}

#[test]
fn numbers_continue_and_broken_files_are_reported() {
    let h = Harness::new();
    let store = Store::new(&h.dir);
    let mut first = Ticket::default();
    let dir = store.create(&mut first).unwrap();
    store::update(&dir, |t| {
        t.status = Status::Done;
        t.note = "Moved 2 px up".into();
    })
    .unwrap();
    std::fs::create_dir(h.dir.join("0005")).unwrap();
    std::fs::write(h.dir.join("0005/ticket.toml"), "status = oops").unwrap();
    let mut next = Ticket::default();
    store.create(&mut next).unwrap();
    assert_eq!(next.id, 6);

    let loaded = store.load();
    assert_eq!(loaded.tickets.len(), 2);
    assert_eq!(loaded.tickets[0].1.note, "Moved 2 px up");
    assert_eq!(loaded.errors.len(), 1);
    assert!(h.dir.join(".gitignore").exists() && h.dir.join("README.md").exists());
}

/// Elements in secondary windows are picked there; the dialog opens in the main one.
#[test]
fn picking_works_in_a_second_window() {
    let mut h = Harness::new();
    let child = ViewportId::from_hash_of("histogram");
    let mut time = 100.0;
    let mut captured = false;
    let mut child_clicked = false;
    let mut button = Rect::NOTHING;
    let ctx = h.ctx.clone();
    let mut frame = |events: Vec<Event>| {
        time += 0.05;
        let info = egui::ViewportInfo {
            title: Some("Histogram".into()),
            ..Default::default()
        };
        let input = RawInput {
            viewport_id: child,
            viewports: [(ViewportId::ROOT, Default::default()), (child, info)]
                .into_iter()
                .collect(),
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(300.0, 200.0))),
            time: Some(time),
            events,
            ..Default::default()
        };
        let mut output = ctx.run_ui(input, |ui| {
            let response = ui.button("Log scale");
            child_clicked |= response.clicked();
            button = response.rect;
        });
        output.textures_delta.clear();
        for viewport in output.viewport_output.values() {
            for command in &viewport.commands {
                if let ViewportCommand::Screenshot(callback) = command {
                    captured = true;
                    callback.clone().complete(Arc::new(egui::ColorImage::filled(
                        [300, 200],
                        egui::Color32::BLACK,
                    )));
                }
            }
        }
        button.center()
    };
    let target = frame(vec![]);
    h.start();
    frame(vec![Event::PointerMoved(target)]);
    frame(vec![]);
    for pressed in [true, false] {
        frame(vec![Event::PointerButton {
            pos: target,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        }]);
    }
    frame(vec![]);
    frame(vec![]);
    frame(vec![]);
    assert!(!child_clicked);
    assert!(captured, "the second window is captured, not the main one");
    h.comment("Label unclear");
    let ticket = &h.tickets()[0].1;
    assert_eq!(ticket.window.title, "Histogram");
    assert_eq!(ticket.elements[0].label, "Log scale");
}

#[test]
fn enter_saves_and_shift_enter_adds_a_line() {
    let mut h = Harness::new();
    h.start();
    let save = h.save_rect.center();
    h.click(save, Modifiers::NONE);
    h.idle(3);
    h.key(Key::Enter, Modifiers::NONE);
    assert!(h.tickets().is_empty(), "nothing to save yet");
    h.frame(vec![Event::Text("First".into())]);
    h.key(Key::Enter, Modifiers::SHIFT);
    assert!(h.tickets().is_empty());
    h.frame(vec![Event::Text("Second".into())]);
    h.key(Key::Enter, Modifiers::COMMAND);
    assert_eq!(h.tickets()[0].1.comment, "First\nSecond");

    // Command+Enter went straight on to the next element.
    h.click(save, Modifiers::NONE);
    h.comment("Another one");
    assert_eq!(h.tickets().len(), 2);
    assert_eq!((h.clicked, h.keys), (0, 0));
}

/// A comment that ends with a new line used to abort the app on macOS as soon as
/// an accessibility client asked what is under the pointer:
/// <https://github.com/AccessKit/accesskit/issues/836>
#[test]
fn trailing_new_line_survives_accessibility_queries() {
    let mut h = Harness::new();
    h.ctx.enable_accesskit();
    h.idle(1);
    h.start();
    let save = h.save_rect.center();
    h.click(save, Modifiers::NONE);
    h.idle(3);
    for text in ["", "First", "\n", "\n"] {
        h.frame(vec![Event::Paste(text.into())]);
        h.idle(1);
        let update = h.accessibility.take().expect("accessibility is on");
        let tree = accesskit_consumer::Tree::new(update, true);
        let mut fields = vec![tree.state().root()];
        let mut seen = 0;
        while let Some(node) = fields.pop() {
            fields.extend(node.children());
            if !node.is_text_input() || !node.supports_text_ranges() {
                continue;
            }
            seen += 1;
            let bounds = node.raw_bounds().expect("a text field has bounds");
            for step in 0..400 {
                let point = grid_point(&bounds, step);
                // What accesskit_macos does for `accessibilityRangeForPosition:`.
                let pos = node.text_position_at_point(point);
                let mut range = pos.to_degenerate_range();
                if !pos.is_document_end() {
                    range.set_end(pos.forward_to_character_end());
                }
                range.end().to_global_utf16_index();
            }
        }
        assert_eq!(seen, 1, "the comment field");
    }
}

/// Point `step` of a 20×20 grid over the field, relative to it.
fn grid_point(bounds: &egui::accesskit::Rect, step: u32) -> egui::accesskit::Point {
    egui::accesskit::Point::new(
        bounds.x0 + bounds.width() * f64::from(step % 20) / 19.0,
        bounds.y0 + bounds.height() * f64::from(step / 20) / 19.0,
    )
}

#[test]
fn choosing_a_kind_keeps_the_cursor_in_the_comment() {
    let mut h = Harness::new();
    h.ctx.enable_accesskit();
    h.idle(1);
    h.start();
    let save = h.save_rect.center();
    h.click(save, Modifiers::NONE);
    h.idle(3);
    h.frame(vec![Event::Text("Too ".into())]);
    let wording = h.find("Wording");
    h.click(wording, Modifiers::NONE);
    h.comment("long");
    let ticket = h.tickets().remove(0).1;
    assert_eq!((&*ticket.kind, &*ticket.comment), ("Wording", "Too long"));
}
