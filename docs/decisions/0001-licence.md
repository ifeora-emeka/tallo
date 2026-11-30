# ADR-0001: Licence

| | |
|---|---|
| **Status** | Accepted |
| **Date** | 2026-11-30 |
| **Deciders** | @ifeora-emeka |

## Context

The licence must be chosen before the first outside contribution: relicensing later requires consent from every contributor. Tallo wraps Rust ecosystem crates (winit, wgpu, Vello, Taffy, Parley, AccessKit), most of which are `MIT OR Apache-2.0`, and it targets commercial app developers who need permissive terms.

## Options considered

1. **MIT OR Apache-2.0 (dual)**: the Rust ecosystem default (Rust itself, Tauri, Dioxus, Taffy). Apache-2.0 adds an explicit patent grant; MIT keeps GPLv2 compatibility.
2. **MIT only**: simplest, but has no patent grant.
3. **Apache-2.0 only**: patent grant, but incompatible with GPLv2 projects.
4. **MPL-2.0 / copyleft**: protects modifications, but discourages commercial adoption and departs from ecosystem norms.

## Decision

All Tallo crates and packages are licensed **MIT OR Apache-2.0**, at the user's option. Contributions are accepted under the same terms, with provenance recorded through a **DCO** `Signed-off-by:` line on every commit (no CLA), checked in CI.

## Consequences

- `LICENSE-MIT` and `LICENSE-APACHE` live at the repository root. Every `Cargo.toml` uses `license = "MIT OR Apache-2.0"` and every `package.json` uses `"license": "MIT OR Apache-2.0"`.
- `cargo-deny` allows only licences compatible with this choice.
- Without a CLA, the project cannot relicense unilaterally later.

## Reconsideration triggers

A foundation home requiring different terms, or a dependency whose licence forces a change.
