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

## Early reading (not a decision)

- **The bridge itself is cheap.** Decode, validation and a cross-thread hop cost about 9 ms for 20k nodes on every engine, and an event round trip is about 1 µs. Bridge design isn't the bottleneck; JS execution speed is.
- **JS speed is the big gap.** V8 with JIT encodes 12–17× faster than QuickJS-ng. Even V8 without JIT is about 2× faster. With QuickJS, a 10k-row first render would spend about 300 ms in the encoder alone, before React's own work.
- **Size and footprint favour QuickJS by a lot:** a 1.7 MB vs 48 MB binary, and 1.3 vs 11 MiB at boot. A 48 MB runtime undermines the "small download" promise (VISION §7.3), though it's still well below Electron.
- **The encoder is naive.** It writes byte by byte through method calls. A real encoder (bulk `TextEncoder`-style string writes, a preallocated buffer, fewer calls) could narrow the QuickJS gap a lot. Measure that before ruling QuickJS out.

## Not yet measured (blocks ADR-0009)

- [ ] macOS and Windows numbers: run the **Prototypes** workflow, then confirm on reference hardware.
- [ ] **Hermes:** no maintained Rust embedding crate was found; it needs a C++/CMake build. Decide whether to build a minimal FFI shim or drop it with a recorded reason.
- [ ] **DevTools debugging:** V8 inspector over CDP and QuickJS-ng's debugger options. This is part of the pass condition.
- [ ] Startup with a real React + reconciler bundle, plus bytecode/snapshot loading (V8 snapshots, QuickJS bytecode). Shared with POC E.
- [ ] Optimised encoder and zero-copy transfer (`ArrayBuffer` backed by Rust memory).
- [ ] Memory under GC pressure, and binary size after linking the full runtime.
