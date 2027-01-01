---
title: Configuration
description: Every setting of Clicket, with its default.
order: 4
---

Set the fields of `Config` in code, or load them from a file:

```rust
let config = Config::from_file("egui-clicket.toml")?;
```

Every setting has a default, so the file only needs the lines that differ. A misspelled setting is an
error.

```toml
app = "my-app"
project_root = "."
output_dir = "feedback"
helper_files = ["src/theme.rs"]
shortcut = "Cmd+Shift+F"
kinds = ["Bug", "Wording", "Layout", "Idea"]
show_button = true
```

| Setting | Default | What it does |
|---|---|---|
| `app` | `"app"` | Name shown in tickets, so that one inbox can serve several apps |
| `app_version` | empty | Version or commit of the running app |
| `project_root` | `"."` | Source files below this folder count as your code. In a file, relative paths start at the file |
| `output_dir` | `"feedback"` | Where tickets are saved, relative to `project_root` |
| `helper_files` | none | Files with [shared widget helpers](/docs/tickets-and-agents/#shared-helpers) |
| `shortcut` | `"Cmd+Shift+F"` | Starts and stops picking. `Cmd` means Ctrl outside macOS |
| `kinds` | Bug, Wording, Layout, Idea | Categories offered in the dialog |
| `show_button` | `true` | Shows the Feedback button. The shortcut works either way |

The sections `[github]`, `[gitlab]` and `[webhook]` are described under
[Sending tickets](/docs/sending/).
