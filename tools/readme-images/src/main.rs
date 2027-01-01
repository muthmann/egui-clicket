//! Plays one round of feedback in the demo app and records it.

#[path = "../../../examples/demo/app.rs"]
mod app;

use std::{path::Path, process::Command};

use egui::{Event, Key, Modifiers, PointerButton, Pos2, pos2, vec2};
use egui_clicket::{Config, Feedback, GithubConfig, GitlabConfig};
use egui_kittest::{Harness, kittest::Queryable};

const FPS: usize = 20;
const SCALE: f32 = 1.5;
const REPOSITORY: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");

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

struct Recorder<'a> {
    harness: Harness<'a, Demo>,
    frames: std::path::PathBuf,
    count: usize,
    pointer: Pos2,
}

impl Recorder<'_> {
    fn frame(&mut self) {
        self.harness.step();
        let image = self.harness.render().expect("rendering needs a GPU");
        let path = self.frames.join(format!("{:04}.png", self.count));
        image.save(path).expect("frame can be written");
        self.count += 1;
    }

    fn hold(&mut self, seconds: f32) {
        for _ in 0..(seconds * FPS as f32) as usize {
            self.frame();
        }
    }

    fn glide(&mut self, to: Pos2, seconds: f32) {
        let from = self.pointer;
        let steps = (seconds * FPS as f32) as usize;
        for i in 1..=steps {
            let t = i as f32 / steps as f32;
            let eased = t * t * (3.0 - 2.0 * t);
            self.pointer = from + (to - from) * eased;
            self.harness.event(Event::PointerMoved(self.pointer));
            self.frame();
        }
    }

    fn glide_to(&mut self, label: &str, seconds: f32) {
        let target = self.harness.get_by_label(label).rect().center();
        self.glide(target, seconds);
    }

    fn click(&mut self) {
        for pressed in [true, false] {
            self.harness.event(Event::PointerButton {
                pos: self.pointer,
                button: PointerButton::Primary,
                pressed,
                modifiers: Modifiers::NONE,
            });
            self.frame();
        }
    }

    fn write(&mut self, text: &str) {
        for c in text.chars() {
            self.harness.event(Event::Text(c.to_string()));
            self.frame();
        }
    }

    fn still(&mut self, name: &str) {
        let path = Path::new(REPOSITORY).join("assets").join(name);
        let image = self.harness.render().expect("rendering needs a GPU");
        image.save(path).expect("assets/ can be written");
    }
}

fn main() {
    let work = std::env::temp_dir().join(format!("clicket-readme-{}", std::process::id()));
    let frames = work.join("frames");
    std::fs::create_dir_all(&frames).expect("temp dir can be written");

    let mut config = Config::new("Greenhouse", REPOSITORY);
    config.helper_files = vec!["examples/demo/widgets.rs".into()];
    config.output_dir = work.join("feedback");
    // For their buttons in the ticket list. Nothing is sent.
    config.github = Some(GithubConfig {
        repo: "greenhouse/app".into(),
        labels: Vec::new(),
        method: Default::default(),
    });
    config.gitlab = Some(GitlabConfig {
        project: "greenhouse/app".into(),
        url: "https://gitlab.com".into(),
        labels: Vec::new(),
        method: Default::default(),
        include_screenshot: false,
    });
    let harness = Harness::builder()
        .with_size(vec2(860.0, 540.0))
        .with_pixels_per_point(SCALE)
        .with_theme(egui::Theme::Light)
        .with_step_dt(1.0 / FPS as f32)
        // The demo is flawed on purpose, and its slider has no name.
        .with_accessibility_check(false)
        .wgpu()
        .build_eframe(|cc| {
            app::style(&cc.egui_ctx);
            Demo {
                feedback: Feedback::install(&cc.egui_ctx, config),
                greenhouse: Default::default(),
            }
        });
    let mut r = Recorder {
        harness,
        frames,
        count: 0,
        pointer: pos2(600.0, 300.0),
    };
    // Settle the layout before the first recorded frame.
    r.harness.run_steps(5);
    r.glide(pos2(600.0, 300.0), 0.4);

    r.glide_to("Feedback", 0.8);
    r.click();
    r.glide(pos2(420.0, 280.0), 0.7);
    r.glide_to("Save chagnes", 0.7);
    r.hold(0.7);
    r.click();
    r.hold(0.4);
    r.glide_to("Wording", 0.5);
    r.click();
    r.glide(r.pointer + vec2(320.0, 40.0), 0.4);
    r.write("Typo: should be \"Save changes\"");
    r.hold(0.5);
    r.harness.key_press(Key::Enter);
    r.hold(0.8);
    r.glide_to("1 open", 0.7);
    r.click();
    r.hold(0.5);
    r.glide_to("#1 Wording: Typo: should be \"Save changes\"", 0.6);
    r.click();
    r.glide(r.pointer + vec2(0.0, 230.0), 0.5);
    r.still("tickets.png");
    r.hold(1.2);

    let animation = Path::new(REPOSITORY).join("assets/demo.webp");
    let milliseconds = (1000 / FPS).to_string();
    let status = Command::new("img2webp")
        .args(["-loop", "0", "-min_size", "-lossless", "-d", &milliseconds])
        .args((0..r.count).map(|i| r.frames.join(format!("{i:04}.png"))))
        .arg("-o")
        .arg(&animation)
        .stdout(std::process::Stdio::null())
        .status()
        .expect("img2webp is installed");
    assert!(status.success(), "img2webp failed");
    std::fs::remove_dir_all(&work).expect("temp dir can be removed");
    println!("{} frames in {}", r.count, animation.display());
}
