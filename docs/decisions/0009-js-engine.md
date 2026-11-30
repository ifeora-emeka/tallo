# ADR-0009: JS engine

| | |
|---|---|
| **Status** | Proposed: measured on Windows, macOS and Linux CI runners plus a Linux laptop; awaiting reference hardware and the Chrome DevTools WebSocket check |
| **Date** | 2026-11-30 |
| **Deciders** | @ifeora-emeka |
| **Stage 0 POC** | [prototypes/poc-d-js-engine](../../prototypes/poc-d-js-engine/), [prototypes/poc-e-react](../../prototypes/poc-e-react/) |

## Context

The engine runs all app JS on a dedicated thread (ARCHITECTURE §4.1). The criteria are in ARCHITECTURE §7.2: startup, debugging over CDP, modern ECMAScript, size and memory, embedding quality, later iOS/Android availability, and licence. The engine is internal: no public API names it (P9).

## Options considered (Linux x86_64 measurements; see the POC READMEs)

| | QuickJS-ng 0.18 (rquickjs) | V8 152 (`v8` crate) | Hermes |
|---|---|---|---|
| Stripped binary (POC) | **1.7 MB** | 48 MB | — |
| Boot, bare / with the 151 KB React bundle | **1.2 ms** / ~50 ms | 7 ms / ~47 ms | — |
| First render, 1,000 rows (React prod) | 156–199 ms | **39–55 ms** (86–109 ms jitless) | — |
| Re-render of 1,000 components | ~100 ms | **~12 ms** (~45 ms jitless) | — |
| Press round trip | ~1.6 ms | ~1.4 ms | — |
| DevTools breakpoints | **No debugger** | **Yes** (CDP inspector, tested in-process) | — |
| iOS (no JIT) | Interpreter by design | `--jitless` mode, ~2× slower than JIT | — |
| Embedding | Good, small C | Good, mature (Deno) | No maintained Rust crate; dropped |

### Cross-OS check (CI runners, 1,000-row re-render)

| | macOS | Linux | Windows |
|---|---|---|---|
| QuickJS-ng | 17 ms | 35 ms | 37 ms |
| V8 (JIT) | 2.7 ms | 2.8 ms | 3.1 ms |
| V8 `--jitless` | 10 ms | 8 ms | 9 ms |

The ranking is identical on all three OSes ([run 46419182730](https://github.com/ifeora-emeka/tallo/actions/runs/46419182730)). The V8 binary is 48.3 MB on Linux and 43.9 MB on Windows.

## Decision (proposed)

**Use V8 for desktop v1**, behind `tallo-js`:

- With V8, re-rendering 1,000 components fits within a frame, and DevTools debugging works (VISION principle 9). QuickJS-ng misses a frame by about 6× and has no debugger.
- The cost is binary size: about 48 MB versus 1.7 MB. That's still a fraction of Electron, but it weakens the "small download" message. Startup snapshots (to be measured) should recover some of the boot time.
- Keep the engine behind the `Engine` trait boundary proven in POC D, and keep the QuickJS-ng adapter building in CI, so mobile feasibility (ROADMAP §15) can revisit the choice with data.

## Consequences

- The runtime binary is dominated by V8 (about 45 MB); installer size targets must be set from this baseline.
- The CI build has to download V8's prebuilt static library per target (the build script does this).
- iOS later needs `--jitless`, or a switch to QuickJS-ng; the trait boundary keeps that possible.

## Reconsideration triggers

macOS/Windows numbers contradicting Linux; binary size becoming a blocking adoption complaint; QuickJS-ng gaining a debugger and closing the speed gap; or V8 embedding becoming unmaintained.
