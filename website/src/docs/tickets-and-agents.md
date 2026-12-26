---
title: Tickets and agents
description: The ticket format, and how a coding agent works through the list.
order: 3
---

Every ticket is a folder. The number is its name:

```text
feedback/
├── README.md          explains the format to whoever works on the tickets
├── .gitignore         keeps tickets out of git
└── 0001/
    ├── ticket.toml    the comment, the elements and their source lines
    ├── element.png    the element with its surroundings
    └── window.png     the whole window
```

The `.gitignore` is there because screenshots show whatever was on screen. Delete it if you want to
commit your tickets.

## What a ticket says

**Copy for agent** copies this text, after a few sentences that tell the agent what to do:

```text
## #1 Wording: Typo: should be "Save changes"

**Element 1: Button “Save chagnes”**
- Position: x 212 y 399.5, size 101.2×27 pt
- Code: `examples/demo/app.rs:119` in `controls`
- Line: `if primary_button(ui, "Save chagnes").clicked() {`
  - shared helper `examples/demo/widgets.rs:9` in `primary_button`
  - called from `examples/demo/app.rs:105` in `bed`
  - called from `examples/demo/app.rs:73` in `ui`
- Nearby: Water now

Window: “”, 860×450 pt at 2×, light mode. App: Greenhouse 

Ticket file: `feedback/0001/ticket.toml`
Screenshot (element): `feedback/0001/element.png`
Screenshot (whole window): `feedback/0001/window.png`
```

Line numbers belong to the build that was running. If the code has moved since, search for the text of
the line, which is part of the ticket.

## Let an agent do the work

Your agent needs no plugin and no copied prompt. Ask it:

> Work through the open tickets in `feedback/`.

When a ticket is finished, the agent sets its status and writes a note in `ticket.toml`:

```toml
status = "done"
note = "Fixed the label in app.rs."
```

Both show up in the open ticket list of the running app within two seconds. Finished tickets are
hidden until you tick **Show finished**.

| `status` | Meaning |
|---|---|
| `open` | Nobody has started |
| `in_progress` | Someone is working on it |
| `done` | Finished, see `note` |
| `wont_do` | Stays as it is, `note` says why |

## Shared helpers

Many apps draw all their buttons through one function. List the files with such functions, and tickets
point to the code that calls them:

```toml
helper_files = ["src/theme.rs"]
```

The helper stays in the ticket as `shared helper`, for feedback that is meant for every place that uses
it.

## Pins

The open ticket list pins every ticket to its element. Clicket finds the element by its egui id. If a
code change alters that id, the ticket stays in the list but its pin disappears.
