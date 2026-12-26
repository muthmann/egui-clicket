---
title: Builds and limits
description: Which builds know their source lines, and what Clicket cannot do.
order: 6
---

## Builds that know their source lines

Clicket needs debug assertions and line tables to find source lines. `cargo run` has both. In other
builds, tickets contain everything except the code.

If your app is too slow in a debug build, raise the optimisation of the dev profile instead of using
`--release`:

```toml
[profile.dev]
opt-level = 2
```

## Limits

- **Desktop only.** Tickets are files, so in a web app (`wasm32`) Clicket does nothing and stays
  invisible. Your web build still compiles.
- **Painted shapes are not elements.** [Drag an area](/docs/picking/#areas) over them instead.
- **Pins follow egui's widget ids.** If a code change alters an id, the ticket loses its pin.
- **`keys_down` is not hidden.** While you type a comment, your app does not see key events, but it can
  still see which keys are held down.
