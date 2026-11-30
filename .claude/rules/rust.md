---
paths:
  - "crates/**/*.rs"
  - "xtask/**/*.rs"
  - "**/Cargo.toml"
---

# Rust rules

- Edition 2024; inherit `edition`, `license`, `rust-version` and `[lints]` from the workspace.
- Library crates: `thiserror` for errors, no `anyhow`; binaries and xtask may use plain `String`/`anyhow` errors.
- Logging via `tracing`; no `println!`/`eprintln!` (clippy `print_stdout`/`print_stderr` warn; CI denies warnings).
- No `unwrap()`/`expect()` on anything that can come from JS, files or the OS. Tests may use them.
- `unsafe` is denied workspace-wide. Backend FFI modules opt in with a scoped `#[allow(unsafe_code)]` plus a `// SAFETY:` comment on every block.
- `tallo-core` and `tallo-platform` never depend on winit, wgpu, vello, a JS engine or OS crates. `cargo xtask check-layers` and `deny.toml` enforce this.
- Never set Taffy styles directly; go through `tallo-core::style` (Tallo's defaults differ).
- Text offsets: UTF-8 bytes internally, UTF-16 code units at the bridge only.
- Before reporting: `cargo fmt --all`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo nextest run -p <crate>`, then `cargo xtask ci`.
