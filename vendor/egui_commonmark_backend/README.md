# egui_commonmark_backend, patched for Aguin

This is [egui_commonmark_backend](https://crates.io/crates/egui_commonmark_backend) 0.26.0 by
Erlend Walstad, under the MIT or Apache-2.0 license, with one change in `src/misc.rs`:

- Bold text and headings take the font family of the text style named `strong`, when the app
  defines one. Upstream only changes their colour, because egui has no bold text of its own.

`[patch.crates-io]` in Aguin's `Cargo.toml` uses this copy in place of the published crate.
Remove it when egui_commonmark can set the font of bold text.
