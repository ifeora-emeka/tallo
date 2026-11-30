# Architecture Decision Records

Each foundational choice gets an ADR that lists the alternatives considered and the triggers for reconsidering it. Copy [0000-template.md](./0000-template.md) to start one. An accepted ADR is never edited to reverse it; a new ADR supersedes it.

| ADR | Decision | Status |
|---|---|---|
| [0001](./0001-licence.md) | Licence: MIT OR Apache-2.0, DCO | Accepted |
| [0002](./0002-react-integration.md) | React integration: `react-reconciler` mutation mode | Proposed (POC E passes on all 3 OSes) |
| 0003 | Control rendering: framework-drawn controls, native OS surfaces | Pending Stage 0 POCs A, G |
| 0004 | Windowing: `winit` | Pending Stage 0 POC A |
| 0005 | GPU / 2D rendering: `wgpu` + `vello`, CPU fallback | Pending Stage 0 POC A |
| 0006 | Layout: `taffy` | Pending Stage 0 POC C |
| 0007 | Text: `parley` + `fontique` | Pending Stage 0 POC B |
| 0008 | Accessibility: `accesskit` | Pending Stage 0 POC G |
| [0009](./0009-js-engine.md) | JS engine: V8 for desktop v1 (Hermes dropped) | Proposed (3-OS CI data) |
| 0010 | Bridge protocol: binary batched command buffer | Pending Stage 0 POC D |
| 0011 | Threading: main + JS thread + workers | Pending Stage 0 POC D |
| 0012 | Bundler: Rolldown / esbuild / Rspack | Pending Stage 0 POC I |
| 0013 | Style spec: typed, CSS- and mobile-mappable | To write |
| 0014 | OS integrations: muda, rfd, arboard, tray-icon | Pending Stage 0 POC H |
| 0015 | Future web renderer: DOM-backed, TS only | Documented, deferred |

The proposed defaults for each are in [ARCHITECTURE.md §1](../ARCHITECTURE.md).
