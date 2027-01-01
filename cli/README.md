# clicket

Connects an [egui](https://github.com/emilk/egui) app to a [Clicket](https://clicket.dev) inbox, so that its
testers can send tickets. Made for coding agents, and just as good for people.

```sh
cargo install clicket
cd my-app
clicket init
```

1. `clicket init` shows a link and a code. Somebody opens the link, signs in, compares the code and chooses a
   project.
2. Run without a terminal, as agents do, it then ends. The next `clicket init` waits for the answer.
3. It writes `src/clicket.rs` with the address and the key of the project, adds
   [egui-clicket](https://crates.io/crates/egui-clicket) to `Cargo.toml`, and says which lines are left to write.
4. `clicket test` sends a test ticket with the key that is in the code.

Running `clicket init` again never does anything twice. It needs egui 0.38.

## What it can and cannot do

It never signs in. The only thing it gets is the key of the chosen project, which can add tickets but not read any.
That key is part of every app you ship, so it may be in a public repository. Nothing else stays on the computer.

`--server`, or the variable `CLICKET_SERVER`, names another inbox than `https://app.clicket.dev`. What such a server
has to answer is at the top of `src/server.rs`.

## Development

```sh
cargo test
cargo clippy --all-targets -- -D warnings
```

`VERSIONS` in `src/package.rs` says which egui-clicket belongs to which egui. Add a line with every new version.
