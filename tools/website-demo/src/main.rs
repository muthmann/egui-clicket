//! Clicks through the demo app and exports what the website shows.

#[path = "../../../examples/demo/app.rs"]
mod app;

use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
};

use egui::{Event, Key, Modifiers, PointerButton, Pos2, Rect, Vec2, pos2, vec2};
use egui_clicket::{
    Config, Feedback,
    store::{self, Store},
    ticket::{self, ELEMENT_IMAGE, Status, Ticket},
};
use egui_kittest::{
    Harness,
    kittest::{NodeT, Queryable},
};
use serde::Serialize;

const REPOSITORY: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");
const SCALE: f32 = 2.0;
const COMMENT: &str = "COMMENT";
const TYPO: &str = "Typo: should be \"Save changes\"";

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

/// One window size of the demo app.
#[derive(Serialize)]
struct Scene {
    width: f32,
    height: f32,
    /// Largest first, so that later ones lie on top.
    elements: Vec<Pick>,
}

#[derive(Serialize)]
struct Pick {
    title: String,
    ticket: Ticket,
    /// What "Copy for agent" copies, with `COMMENT` in place of the comment.
    text: String,
    /// Picture of the element, relative to the output directory.
    image: String,
    image_width: u32,
    image_height: u32,
}

fn harness(size: Vec2, config: Config) -> Harness<'static, Demo> {
    let mut harness = Harness::builder()
        .with_size(size)
        .with_pixels_per_point(SCALE)
        .with_theme(egui::Theme::Light)
        .wgpu()
        .build_eframe(|cc| {
            app::style(&cc.egui_ctx);
            Demo {
                feedback: Feedback::install(&cc.egui_ctx, config),
                greenhouse: Default::default(),
            }
        });
    // Settle the layout.
    harness.run_steps(5);
    harness
}

fn click(harness: &mut Harness<'_, Demo>, pos: Pos2) {
    harness.event(Event::PointerMoved(pos));
    harness.run_steps(3);
    for pressed in [true, false] {
        harness.event(Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        });
        harness.step();
    }
}

fn pick(harness: &mut Harness<'_, Demo>, pos: Pos2, kind: &str, comment: &str) {
    harness.key_press_modifiers(Modifiers::COMMAND | Modifiers::SHIFT, Key::F);
    harness.run_steps(2);
    click(harness, pos);
    // The screenshot arrives, then the dialog opens.
    harness.run_steps(4);
    let kind = (harness.get_by_label(kind).rect() / SCALE).center();
    click(harness, kind);
    harness.event(Event::Text(comment.into()));
    harness.run_steps(2);
    harness.key_press(Key::Enter);
    harness.run_steps(3);
}

fn config(tickets: &Path) -> Config {
    let mut config = Config::new("Greenhouse", REPOSITORY);
    config.helper_files = vec!["examples/demo/widgets.rs".into()];
    config.output_dir = tickets.to_owned();
    config.show_button = false;
    config
}

/// Pick everything the app shows, once.
fn scene(name: &str, size: Vec2, work: &Path, out: &Path) -> Scene {
    let tickets = work.join(name);
    let mut harness = harness(size, config(&tickets));
    let picture = harness.render().expect("rendering needs a GPU");
    picture
        .save(out.join(format!("{name}.png")))
        .expect("picture can be written");

    let window = Rect::from_min_size(Pos2::ZERO, size);
    let mut points: Vec<Pos2> = harness
        .root()
        .children_recursive()
        // The root has no place of its own.
        .filter(|node| node.accesskit_node().raw_bounds().is_some())
        .map(|node| node.rect() / SCALE)
        .filter(|rect| rect.is_positive() && window.contains_rect(*rect))
        .map(|rect| rect.center())
        .collect();
    points.push(pos2(size.x * 0.6, 275.0)); // the chart, which has no accessible name
    for point in points {
        pick(&mut harness, point, "Bug", COMMENT);
    }
    drop(harness); // waits for the pictures

    let mut found = BTreeMap::new();
    for (dir, ticket) in Store::new(&tickets).load().tickets {
        if let [element] = ticket.elements.as_slice() {
            found
                .entry(element.widget_id.clone())
                .or_insert((dir, ticket));
        }
    }
    let mut elements: Vec<Pick> = found
        .into_values()
        .enumerate()
        .map(|(i, (dir, mut ticket))| {
            let image = format!("{name}-{i:02}.png");
            let from = dir.join(ELEMENT_IMAGE);
            let (image_width, image_height) =
                image::image_dimensions(&from).expect("ticket has a picture");
            fs::copy(from, out.join(&image)).expect("picture can be copied");
            ticket.id = 1;
            let text = ticket::prompt(&[(dir.clone(), ticket.clone())])
                .replace(&dir.display().to_string(), "feedback/0001");
            // Not part of the example, and different on every run.
            ticket.comment.clear();
            ticket.created.clear();
            Pick {
                title: ticket.elements[0].title(),
                text,
                ticket,
                image,
                image_width,
                image_height,
            }
        })
        .collect();
    elements.sort_by(|a, b| {
        let area = |p: &Pick| p.ticket.elements[0].rect.width * p.ticket.elements[0].rect.height;
        area(b).total_cmp(&area(a))
    });
    println!("{name}: {} elements", elements.len());
    Scene {
        width: size.x,
        height: size.y,
        elements,
    }
}

/// The ticket list after an agent has answered.
fn answered(work: &Path, out: &Path) {
    let tickets = work.join("answered");
    let mut config = config(&tickets);
    config.show_button = true;
    let mut harness = harness(vec2(860.0, 450.0), config);
    let button = harness.get_by_label("Save chagnes").rect() / SCALE;
    pick(&mut harness, button.center(), "Wording", TYPO);
    let (dir, _): (PathBuf, Ticket) = Store::new(&tickets).load().tickets.remove(0);
    store::update(&dir, |t| {
        t.status = Status::Done;
        t.note = "Fixed the label in app.rs.".into();
    })
    .expect("ticket can be changed");

    for label in ["0 open", "1 open"] {
        if let Some(node) = harness.query_by_label(label) {
            let center = (node.rect() / SCALE).center();
            click(&mut harness, center);
            break;
        }
    }
    harness.run_steps(3);
    for label in ["Show finished", &format!("#1 Wording: {TYPO}")] {
        let center = (harness.get_by_label(label).rect() / SCALE).center();
        click(&mut harness, center);
        harness.run_steps(20); // the row opens slowly
    }
    harness.event(Event::PointerMoved(pos2(520.0, 415.0)));
    // "Saved ticket #1" goes away after five seconds.
    std::thread::sleep(std::time::Duration::from_secs(5));
    harness.run_steps(5);
    let mut picture = harness.render().expect("rendering needs a GPU");
    // Without the sidebar, so that the list can be shown larger.
    let left = (190.0 * SCALE) as u32;
    let (width, height) = picture.dimensions();
    image::imageops::crop(&mut picture, left, 0, width - left, height)
        .to_image()
        .save(out.join("answered.png"))
        .expect("picture can be written");
}

fn main() {
    let work = std::env::temp_dir().join(format!("clicket-website-{}", std::process::id()));
    let out = Path::new(REPOSITORY).join("website/src/demo");
    fs::create_dir_all(&out).expect("website/ can be written");
    for old in fs::read_dir(&out).expect("website/ can be read").flatten() {
        if old.path().extension().is_some_and(|e| e == "png") {
            fs::remove_file(old.path()).expect("old picture can be removed");
        }
    }

    let scenes = BTreeMap::from([
        ("wide", scene("wide", vec2(860.0, 450.0), &work, &out)),
        ("narrow", scene("narrow", vec2(600.0, 450.0), &work, &out)),
    ]);
    answered(&work, &out);
    let json = serde_json::to_string_pretty(&scenes).expect("tickets are plain data");
    fs::write(out.join("scenes.json"), json + "\n").expect("website/ can be written");
    fs::remove_dir_all(&work).expect("temp dir can be removed");
}
