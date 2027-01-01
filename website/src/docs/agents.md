---
title: Set up by an agent
description: What to tell your coding agent so that it connects your app to the inbox.
order: 7
---

Your coding agent can connect your egui app to [the inbox](/docs/inbox/). Start it in the folder of your app
and give it this:

> Set up Clicket in this app. The steps are at https://clicket.dev/docs/agents.md

You do one thing yourself: open the link that the agent shows you, sign in, and compare the code.

If you already have a project, **Copy for agent** on its setup page gives you a text with the key and every
step. Then there is nothing to install and nothing to confirm.

## Steps for the agent

The app needs egui 0.38. If it uses another version, stop and say so. Do not change the version of egui
without being asked.

1. Install the command, then run it in the package of the app:

   ```sh
   cargo install clicket
   clicket init
   ```

2. It prints a link and a code, and ends. Show both to the person you work for, and wait until they have
   confirmed it. Do not open the link yourself. It works for 15 minutes.

3. Run `clicket init` again. It writes `src/clicket.rs`, which has the key of the project, and adds
   `egui-clicket` with the feature `webhook` to `Cargo.toml`. If nobody has confirmed yet, it waits up to 90
   seconds and can be run again.

4. Connect the module to the app. With eframe that looks like this:

   ```rust
   mod clicket;

   struct MyApp {
       feedback: egui_clicket::Feedback,
   }

   impl MyApp {
       fn new(cc: &eframe::CreationContext) -> Self {
           Self { feedback: clicket::install(&cc.egui_ctx) }
       }
   }

   impl eframe::App for MyApp {
       fn ui(&mut self, ui: &mut egui::Ui, _: &mut eframe::Frame) {
           self.feedback.show(ui.ctx()); // before the app's own UI
       }
   }
   ```

5. Build the app and run `clicket test`. It sends a test ticket and prints its address.

6. Report this address. Ask the person to start the app, click **Feedback**, pick something and write a
   comment, because the test did not go through the app itself.

## What the agent gets

Only the key of the project you chose. It can add tickets and cannot read any. It is part of every app you
ship, so it may be in your repository. The command never signs in, and your agent cannot see your inbox. To let
it work on tickets, [release them one by one](/docs/inbox/#coding-agents).
