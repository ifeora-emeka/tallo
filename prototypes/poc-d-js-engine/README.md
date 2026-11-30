# POC D: JS engine and bridge cost

**Question (ROADMAP §3.2):** which engine (V8, Hermes, QuickJS-ng) gives the best startup, size and debugging, and what does the bridge cost for 10k-node creation?
**Pass condition:** a measured table for ADR-0009, plus a working DevTools breakpoint with the chosen engine.

## What it does

Each engine runs on a dedicated JS thread (ARCHITECTURE §4.1) and evaluates [`js/bridge.js`](./js/bridge.js), a plain-ES2020 mutation encoder modelled on ARCHITECTURE §7.3:

1. **Boot:** create the engine, register `__tallo_commit`, evaluate the bridge script.
2. **Encode:** `buildTree(10000)` encodes one commit (a root plus 10,000 rows, each with a UTF-8 text child: 20,001 nodes) into one `ArrayBuffer` and hands it to Rust. Median of 7 commits.
3. **Transfer + decode:** the bytes cross an `mpsc` channel to the "main thread", which decodes them, applies them to a tree and checks the tree's shape. Malformed input returns errors and never panics (unit-tested on every truncation).
4. **Events:** Rust delivers 10,000 press events into JS handlers stored in a `Map`; JS's count is checked against the expected total.

## Running

```bash
cd prototypes
cargo run --release                                          # QuickJS-ng
cargo run --release --no-default-features --features v8      # V8 (downloads a prebuilt static lib)
POC_V8_FLAGS=--jitless cargo run --release --no-default-features --features v8
cargo test
```

## Results: Linux x86_64 (developer laptop, not yet a reference machine)

Release builds, 3 runs each; representative run shown.

| Engine | Boot + bridge eval | RSS after boot | Encode 10k rows (JS) | Transfer + decode (Rust) | Event round trip | RSS after run | Stripped binary |
|---|---|---|---|---|---|---|---|
| QuickJS-ng (rquickjs 0.15) | **1.2 ms** | **1.3 MiB** | 305–310 ms | 8.4–9.9 ms | 0.9–1.4 µs | **34 MiB** | **1.7 MB** |
| V8 152 (JIT) | 6.8–7.2 ms | 10.6–11.1 MiB | **18–25 ms** | 8.5–12.7 ms | 1.1–1.7 µs | 64 MiB | 48.2 MB |
| V8 152 `--jitless` (iOS proxy) | 6.3–6.6 ms | 10.9–11.6 MiB | 147–150 ms | 8.6–9.0 ms | 1.3–1.6 µs | 45–54 MiB | 48.2 MB |

Batch size: 565 KiB for 20,001 nodes (about 29 bytes per node, text included).

## Follow-up: optimised encoder (same wire format)

`buildTreeFast` writes into a reused module-level buffer with manual little-endian writes, an ASCII fast path and no per-byte method calls.

| Engine | Encode 10k rows: naive | Optimised |
|---|---|---|
| QuickJS-ng | ~300 ms | **115–122 ms** |
| V8 (JIT) | ~18 ms | 12–19 ms |
| V8 `--jitless` | ~148 ms | 71–72 ms |

The encoder recovered about 2.5× on QuickJS, but the gap is real: QuickJS-ng is still about 9× slower than V8 with JIT, and about 1.7× slower than V8 without JIT. POC E uses this encoder.

## Follow-up: debugging (pass condition)

- **V8: passes (in-process).** [`tests/v8_inspector.rs`](./tests/v8_inspector.rs) drives V8's inspector over the Chrome DevTools Protocol. It enables the debugger, sets a breakpoint by URL and line, runs a script, and asserts V8 pauses inside `add()` on the right line with `hitBreakpoints`, then resumes and the script completes. Still to do: the WebSocket transport (`/json/list` + a WebSocket server) so Chrome DevTools can connect interactively. That's well-trodden (Deno does exactly this), but it hasn't been demonstrated here yet.
- **QuickJS-ng: fails.** Version 0.18, as bundled by rquickjs 0.15, has no debugger. Its parser says `/* currently no debugger, so just skip the keyword */`, and the only hook is an interrupt handler. Breakpoints would mean adopting a fork or writing a debugger, which is a large unplanned project.

## Hermes: dropped

There's no maintained Rust embedding for Hermes; using it would need a C++/CMake build and our own FFI shim. QuickJS-ng already covers the "small bytecode interpreter that works on iOS" role in this comparison, and V8 `--jitless` covers "V8 under iOS rules". Dropping Hermes doesn't block the project: two engines already work end to end. Revisit it only if both fail the mobile feasibility stage (ROADMAP §15).

## Early reading (not a decision)

- **The bridge itself is cheap.** Decode, validation and a cross-thread hop cost about 9 ms for 20k nodes on every engine, and an event round trip is about 1 µs. Bridge design isn't the bottleneck; JS execution speed is.
- **JS speed is the big gap.** V8 with JIT encodes 12–17× faster than QuickJS-ng. Even V8 without JIT is about 2× faster. With QuickJS, a 10k-row first render would spend about 300 ms in the encoder alone, before React's own work.
- **Size and footprint favour QuickJS by a lot:** a 1.7 MB vs 48 MB binary, and 1.3 vs 11 MiB at boot. A 48 MB runtime undermines the "small download" promise (VISION §7.3), though it's still well below Electron.
- **The encoder is naive.** It writes byte by byte through method calls. A real encoder (bulk `TextEncoder`-style string writes, a preallocated buffer, fewer calls) could narrow the QuickJS gap a lot. Measure that before ruling QuickJS out.

## Status of open items

- [x] Optimised encoder (above).
- [x] Debugging: V8 passes in-process; QuickJS-ng has no debugger (above).
- [x] Hermes: dropped, with reason (above).
- [x] Startup with a real React bundle: see [POC E](../poc-e-react/). Boot + eval of the 151 KB production bundle is about 45–65 ms on every engine.
- [x] macOS and Windows: all tests pass on the three OS runners ([run 46419182730](https://github.com/ifeora-emeka/tallo/actions/runs/46419182730)); numbers are in the POC E README.
- [ ] Reference-hardware numbers (one machine per OS).
- [ ] Chrome DevTools connecting interactively over WebSocket (V8).
- [ ] Bytecode/snapshot loading (V8 startup snapshots, QuickJS bytecode) to cut the ~45 ms bundle eval.
- [ ] Zero-copy transfer (`ArrayBuffer` backed by Rust memory); memory under GC pressure; size of the full runtime binary.
