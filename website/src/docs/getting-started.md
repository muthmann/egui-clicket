---
title: Getting started
description: Add Clicket to an egui app and write the first ticket.
order: 1
---

Clicket is a library for desktop apps built with [egui](https://github.com/emilk/egui). It adds a
Feedback button to your app. You click it, point at an element, write a comment, and get a ticket on
disk.

![Picking a button with a typo in the demo app, writing a comment, and the saved ticket pinned to the button](../../../assets/demo.webp)

To see it before you add it to anything, run the demo app:

```sh
git clone https://github.com/muthmann/egui-clicket
cd egui-clicket
cargo run --example demo
```

## Add it to your app

```sh
cargo add egui-clicket
```

It takes two calls, one at startup and one per frame:

```rust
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

The first argument of `Config::new` is the name that appears in tickets. The second is the folder of
your project: source files below it count as your code, and tickets are saved there in `feedback/`.

## Write a ticket

1. Start your app with `cargo run`.
2. Click **Feedback**, or press <kbd>Cmd</kbd> <kbd>Shift</kbd> <kbd>F</kbd> on macOS and
   <kbd>Ctrl</kbd> <kbd>Shift</kbd> <kbd>F</kbd> elsewhere.
3. Click the element you want to comment on.
4. Write what should change and press <kbd>Enter</kbd>.

The ticket is now in `feedback/0001/`. Click **1 open** next to the Feedback button to see it in the
app.

## Keep it out of your releases

The Feedback button is for you and your testers. To leave it out of release builds, install it only in
debug builds:

```rust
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
