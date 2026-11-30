# POC E: React host renderer

**Question (ROADMAP §3.2):** does `react-reconciler` in mutation mode drive our tree with hooks, context, keys and StrictMode?
**Pass condition:** counter, keyed list reorder and context theme switch all work.

**Result: passes on Windows, macOS and Linux (GitHub Actions runners), and on a Linux laptop, for QuickJS-ng, V8 and V8 `--jitless`, in both production and development React builds, with `<StrictMode>` on.** Not yet run on real reference hardware for each OS.

## What it does

- [`js/host.js`](./js/host.js): a React 19.3 / `react-reconciler` 0.34 host config. Each React commit becomes exactly one binary mutation batch (wire format in [`../poc-d-js-engine/src/protocol.rs`](../poc-d-js-engine/src/protocol.rs)). Node ids are allocated in JS. Only changed, serialisable props cross the bridge; event handlers stay in JS, and only an event mask crosses (ARCHITECTURE §7.3). Raw text outside `<Text>` throws, as FRAMEWORK-SPEC §3 requires.
- [`js/runtime.js`](./js/runtime.js): the globals React needs (`console`, `setTimeout`, `queueMicrotask`). Timers are driven by Rust calling `__tallo_tick()`; there's no hidden event loop.
- [`js/app.jsx`](./js/app.jsx): the test app. It has a counter, a context theme switch, and a keyed list with reverse and remove-first buttons.
- [`src/main.rs`](./src/main.rs): boots each engine with the bundle, mounts it, then presses nodes through the real path (Rust checks the event mask → JS handler → React commit → batch → Rust tree). After every step it asserts on the tree:
  - text content and props (light/dark colour),
  - keyed reverse keeps node ids and only moves nodes (0 creates, 0 disposes),
  - counter state survives a context change,
  - removing a row disposes exactly its 3 nodes,
  - unmount leaves only the root,
  - after every batch: parent/child links agree, there are no cycles, and nothing is leaked.

## Running

```bash
cd prototypes/poc-e-react && pnpm install && pnpm bundle && cd ..
cargo run --release -p poc-e-react                                    # QuickJS-ng, 1,000 rows
cargo run --release -p poc-e-react --no-default-features --features v8 -- --rows 10000
POC_V8_FLAGS=--jitless cargo run --release -p poc-e-react --no-default-features --features v8
```

## Results: Linux x86_64, developer laptop (production React build)

Bundle: 151 KB minified for production, 882 KB for development. Each cell is a representative run out of 2–3.

**1,000 keyed rows (3,020 nodes)**

| Engine | Boot + bundle eval | First render (JS) | Apply (Rust) | Press round trip | Reverse 1,000 (JS + Rust) | Theme switch, all rows re-render (JS + Rust) |
|---|---|---|---|---|---|---|
| QuickJS-ng | 46–66 ms | 156–199 ms | 1.4–1.8 ms | 1.5–1.7 ms | 294–347 ms + 3 ms | 95–105 ms + 1 ms |
| V8 (JIT) | 46–51 ms | 39–55 ms | 1.3–2.7 ms | 1.2–1.8 ms | 27–39 ms + 2 ms | 9.5–14 ms + 1 ms |
| V8 `--jitless` | 43–49 ms | 86–109 ms | 1.6–1.7 ms | 1.2–1.5 ms | 124–151 ms + 2 ms | 42–99 ms + 1 ms |

**10,000 keyed rows (30,020 nodes)**

| Engine | First render (JS) | Reverse 10,000 (JS + Rust) | Theme switch (JS + Rust) |
|---|---|---|---|
| QuickJS-ng | 1.7–2.0 s | 18.6 s + 0.1 s | 1.2 s |
| V8 (JIT) | 0.22–0.55 s | 1.5–1.8 s + 0.2 s | 0.09–0.22 s |
| V8 `--jitless` | 0.77 s | 9.7 s + 0.1 s | 0.36 s |

The development build is 3–8× slower than production on every engine.

## Results on GitHub Actions runners (all three OSes)

From [Prototypes run 46419182730](https://github.com/ifeora-emeka/tallo/actions/runs/46419182730) on `dev`, production React build, 1,000 keyed rows. All POC E assertions and the V8 breakpoint test passed on every OS. Runners are 2–3× faster than the Linux laptop above, and they're shared VMs, so treat this as relative data, not targets.

| Engine | OS | Boot + bundle | First render | Press round trip | Reverse 1,000 (JS) | Re-render 1,000 (JS) | Binary |
|---|---|---|---|---|---|---|---|
| QuickJS-ng | macOS | 13 ms | 28 ms | 0.3 ms | 67 ms | 17 ms | — |
| QuickJS-ng | Linux | 18 ms | 58 ms | 0.4 ms | 134 ms | 35 ms | 1.8 MB |
| QuickJS-ng | Windows | 21 ms | 61 ms | 0.6 ms | 125 ms | 37 ms | 1.4 MB |
| V8 (JIT) | macOS | 34 ms | 25 ms | 0.3 ms | 11 ms | 2.7 ms | — |
| V8 (JIT) | Linux | 17 ms | 16 ms | 0.3 ms | 7 ms | 2.8 ms | 48.3 MB |
| V8 (JIT) | Windows | 18 ms | 17 ms | 0.5 ms | 10 ms | 3.1 ms | 43.9 MB |
| V8 `--jitless` | macOS | 41 ms | 19 ms | 0.3 ms | 40 ms | 10 ms | — |
| V8 `--jitless` | Linux | 14 ms | 20 ms | 0.3 ms | 28 ms | 8 ms | 48.3 MB |
| V8 `--jitless` | Windows | 25 ms | 25 ms | 0.6 ms | 34 ms | 9 ms | 43.9 MB |

On every OS, V8 re-renders about 6–13× faster than QuickJS-ng. QuickJS-ng exceeds a 16 ms frame for a 1,000-component re-render on Linux and Windows runners and is borderline on macOS; V8 with JIT stays under 4 ms.

## Findings

1. **The pass condition is met.** Hooks, context, keys, StrictMode and both React builds work through the real bridge on all three engine configurations. The custom-host-renderer approach (ADR-0002) holds.
2. **The bridge isn't the bottleneck.** A press round trip (event in, React commit, batch out, Rust apply) costs about 1.2–1.7 ms on every engine, and Rust apply is ≤ 3 ms for 1,000 rows. Engine speed dominates anything that re-renders many components.
3. **The host-config contract is wider than its README.** React 19.3 reads about 45 members: update priorities, suspensey-commit hooks, transitions and form reset all go beyond what the README documents. That confirms ARCHITECTURE §11's policy of pinning the reconciler version exactly and upgrading through a compatibility suite.
4. **`detachDeletedInstance` can't drive disposal.** It runs in the passive-effects phase, after the commit's batch has been flushed. It runs once per fiber *and* again for its alternate, and never for text instances. Disposal instead goes Remove + recursive `Dispose` in `removeChild`, in the same commit. That's safe because mutation-mode React only calls `removeChild` for deletions. This matches ARCHITECTURE §7.3 ("Dispose: recursive release") and should be recorded in ADR-0002.
5. **Reversing a keyed list is O(n²) inside React itself.** During commit, `getHostSibling` skips every sibling flagged as Placement, so each moved row walks the rest of the list (from 1k to 10k rows the cost grows about 60×). ReactDOM shares this code. This isn't a Tallo cost, but it makes the virtualised `List` (FRAMEWORK-SPEC §4.7) a requirement for large collections, not a nice-to-have.
6. **QuickJS-ng is borderline even for 1,000 rows.** About 100 ms for a re-render of 1,000 components misses a 16 ms frame by 6×. V8 with JIT stays within a frame at 1,000 rows.

## Limitations of this prototype

- No layout, rendering, focus or accessibility; nodes are props-only.
- Single-threaded harness; POC D measured the cross-thread hop separately.
- `Tree::apply` clones the whole tree for atomicity. That's a prototype shortcut, and it's most of the "Rust" cost for small updates at 10k rows (about 8–13 ms).
- Timers run in virtual time: React's scheduler never really yields.
- The RSS numbers in the harness output are in-process deltas, and they're unreliable for the second build in a run, so they're left out of the tables above.
- CI numbers come from shared runners; reference-hardware numbers are still to be taken.
