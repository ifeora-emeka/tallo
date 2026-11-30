# Prototypes (Stage 0)

Throwaway risk prototypes from [docs/ROADMAP.md §3.2](../docs/ROADMAP.md). Each one answers a single question and ends in an ADR in [docs/decisions/](../docs/decisions/).

Rules:

- **Not product code.** Nothing here is shipped, published or imported by `crates/` or `packages/`. Good ideas get rewritten properly in Stage 1.
- **Separate Cargo workspace** (`prototypes/Cargo.toml`), excluded from the root workspace, so heavy builds (V8) and prototype shortcuts don't touch the main CI gates.
- **Honest results.** Every POC README states the machine and OS each number came from, what was *not* measured, and the pass condition from the roadmap.
- Run on all three OSes through the manual **Prototypes** workflow (`.github/workflows/prototypes.yml`).

| POC | Question | Status |
|---|---|---|
| [D: JS engine & bridge](./poc-d-js-engine/) | Which engine gives the best startup, size and debugging? What does the bridge cost for 10k nodes? | Measured on all 3 OSes (CI). Leaning V8 (draft [ADR-0009](../docs/decisions/0009-js-engine.md)) |
| [E: React host renderer](./poc-e-react/) | Does `react-reconciler` mutation mode drive the tree? | **Passes on Windows, macOS, Linux** (all engines); draft [ADR-0002](../docs/decisions/0002-react-integration.md) |
| F: Text input + IME | | Not started |
| [G: Accessibility](./poc-g-accessibility/) | Can screen readers read and operate drawn controls? | Linux: automated AT-SPI check passes 12/12; Orca listening test pending. Windows/macOS: untested (no machines) |
| [A: Window + GPU](./poc-a-window/) | Stable GPU surface with resize and scale on every OS? | Linux passes (Wayland + X11, 0 dropped frames). First frame ~1.2 s (shader compile). Windows/macOS: builds only |
| [F: Text input + IME](./poc-f-text-input/) | Can a drawn text field handle IME, selection, clipboard, undo? | Editing + IME event sequences + controlled-mode stress (no dropped chars) pass in tests; window runs on Linux. Real IME checklist pending |
| [C: Layout](./poc-c-layout/) | Does Taffy cover the flex rules with Tallo's defaults? | **Passes: 55/55 fixtures** (incl. RTL and grid), all OSes via CI |
| B, H, I | Text, OS surfaces, bundler | Not started |
