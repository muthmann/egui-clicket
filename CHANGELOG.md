# Changelog

## 0.2.0

- Works with egui 0.38 and needs Rust 1.95, like egui itself. Stay on 0.1 for egui 0.35.
- `Config::for_testers`: every ticket goes to your server by itself, waits if there is no connection, and your
  answer shows up in the app it came from.
- `Feedback::show_with`: your app adds what it knows at the moment of the click, such as its mode or the end of its
  log. The dialog shows it and lets people leave it out.
- `Feedback::set_enabled` switches the tool off and on while the app runs.
- The message of a server that refuses a ticket is shown.
- Long messages no longer wrap after every word.

## 0.1.0

First version, for egui 0.35:

- Pick elements and areas in a running app, also in secondary windows and open menus.
- Local tickets with source lines and screenshots, in a format that coding agents can work through.
- A ticket list in the app, with pins on the elements.
- Send a ticket to GitHub, to GitLab (gitlab.com or your own server) or as JSON to a webhook.
