# ARCHITECTURE.md

# Tallo — System Architecture

| | |
|---|---|
| **Status** | Draft v2 — proposed; each foundational choice is confirmed by an ADR after its Stage 0 prototype |
| **Implementation scope** | Desktop (Windows, macOS, Linux) |
| **Designed-for scope** | Desktop, iOS, Android, Web |
| **Owns** | Layers, crates/packages, data flow, threading, contracts, dependency rules, future-backend design |
| **Related** | `VISION.md` (why), `FRAMEWORK-SPEC.md` (public API), `ROADMAP.md` (sequencing), `docs/decisions/` (ADRs) |

> **Reading guide.** Sections marked **[Now]** are built for desktop v1. Sections marked **[Foundation]** are built now *because* future targets need them. Sections marked **[Future]** describe designs that are documented but not implemented before desktop v1.

---

## 1. Architectural summary

```
┌─────────────────────────────────────────────────────────────────────┐
│  Application code: TypeScript + React + JSX (@tallo/ui components) │
├─────────────────────────────────────────────────────────────────────┤
│  @tallo/react — React host renderer (react-reconciler host config) │
│  Produces a batched mutation stream; owns node IDs and event props  │
├──────────────────────── JS ⇄ Rust bridge (binary, batched) ─────────┤
│  tallo-core (Rust, platform-independent)                           │
│   tree · style resolution · layout (Taffy) · text (Parley)          │
│   events & focus · accessibility model · animation · resources      │
│   scene building (display list)                                     │
├─────────────────────────────────────────────────────────────────────┤
│  tallo-platform — traits + capability model (no OS code)           │
├──────────────┬──────────────────────┬──────────────┬────────────────┤
│ tallo-desktop│ tallo-test (headless)│ [Future] mobile│ [Future] web  │
│ winit · wgpu/ │ deterministic, used   │ iOS / Android  │ DOM renderer  │
│ Vello · AccessKit│ in CI everywhere   │                │ (TS, no Rust  │
│ muda · rfd …  │                      │                │ required)     │
└──────────────┴──────────────────────┴──────────────┴────────────────┘
```

Key decisions (each has an ADR):

| # | Decision | Proposed default | Status |
|---|---|---|---|
| ADR-0001 | Licence | MIT OR Apache-2.0 | Accept on day one |
| ADR-0002 | React integration | Custom host renderer via `react-reconciler`, mutation mode | Prototype |
| ADR-0003 | Control rendering | Framework-drawn in-window controls; native OS surfaces (menus, dialogs, tray, notifications); native child widgets only as a later escape hatch | Prototype |
| ADR-0004 | Windowing | `winit` | Prototype |
| ADR-0005 | GPU / 2D rendering | `wgpu` + `vello`; CPU fallback via `vello_cpu`/`tiny-skia` | Prototype |
| ADR-0006 | Layout | `taffy` (flexbox + grid, block disabled) | Prototype |
| ADR-0007 | Text | `parley` + `fontique` (shaping via `swash`/HarfRust as Parley provides) | Prototype |
| ADR-0008 | Accessibility | `accesskit` with platform adapters | Prototype |
| ADR-0009 | JS engine | Evaluate V8 (`deno_core`/`rusty_v8`), Hermes, QuickJS-ng (`rquickjs`); pick for startup, debugging, size | Prototype |
| ADR-0010 | Bridge protocol | Binary, batched command buffer; JS-allocated node IDs | Prototype |
| ADR-0011 | Threading | Main/UI thread + dedicated JS thread + worker pool | Prototype |
| ADR-0012 | Bundler | Evaluate Rolldown, esbuild, Rspack; React Fast Refresh | Prototype |
| ADR-0013 | Style spec | Typed objects; every property CSS-mappable and mobile-mappable | Write spec |
| ADR-0014 | OS integrations | `muda` (menus), `rfd` (dialogs), `arboard` (clipboard), `tray-icon`, platform notification crates | Prototype |
| ADR-0015 | Future web renderer | DOM-backed, TypeScript-only, no WASM required | Documented, deferred |

Choosing ecosystem crates is deliberate (Vision principle 8). Each wrapper is internal: no crate type ever appears in the public TypeScript API, so any of them can be replaced.

---

## 2. Principles that constrain the design

1. **The core is a library, not a platform.** `tallo-core` must compile and pass its tests with no OS, no GPU and no JS engine.
2. **Dependencies point inward.** App → React renderer → bridge → core → platform traits. Backends depend on core and platform traits; core never depends on a backend.
3. **One source of truth per concern.** The runtime tree is owned by Rust; React owns component state; neither duplicates the other's responsibilities.
4. **Batched, asynchronous boundaries.** JS never blocks on Rust in the hot path. Reads that need layout (measurement) return promises.
5. **Everything has an ID and a lifecycle.** Nodes, resources, windows, subscriptions. Disposal is explicit and tested.
6. **Explicit capabilities.** Code asks `capabilities.has(...)`; it never sniffs OS names for behaviour.
7. **Portable by construction.** Constraints in §17 are enforced in CI, not just documented.

---

## 3. Terminology

| Term | Meaning |
|---|---|
| **Host component** | A primitive the renderer understands (`box`, `text`, `textfield`…). Public PascalCase components wrap them. |
| **Node** | A runtime-tree entry for one host component instance. Identified by `NodeId` (u32 + generation). |
| **Runtime tree** | Rust-owned tree of nodes, styles, layout results and semantics. Not a DOM. |
| **Root** | A tree attached to a surface. One window = one root. |
| **Surface** | A render target: a desktop window, later a mobile screen or a DOM container. |
| **Mutation batch** | Ordered list of tree operations produced by one React commit. |
| **Scene** | Platform-independent display list produced from the tree after layout. |
| **Backend** | Implementation of platform traits for one target (desktop, headless, future mobile/web). |
| **Capability** | A named, typed feature a backend may or may not provide (e.g. `tray`, `nativeMenuBar`). |
| **Bridge** | Transport and protocol between the JS engine and Rust. |
| **Frame** | One pass of: apply mutations → resolve styles → layout → build scene → present. |

---

## 4. Process and thread model **[Now]**

### 4.1 Threads

| Thread | Owns | Must never |
|---|---|---|
| **Main / UI thread** | OS event loop (`winit`), windows, native menus/dialogs, accessibility adapter, runtime tree, style, layout, scene build, GPU submission | Run application JS; block on I/O |
| **JS thread** | JS engine, React, app code, bridge encoder/decoder | Touch OS APIs directly |
| **Worker pool** | Image decode, font loading, file I/O, hashing, networking for native modules | Mutate the runtime tree |
| **Render thread** *(optional, later)* | GPU encoding/presentation if profiling shows main-thread contention | Exist before measurements justify it |

Rationale: macOS requires UI on the main thread; keeping JS off it means a slow React render never freezes window dragging, resizing or accessibility queries. The cost is that every JS↔UI interaction is a message, so the protocol (§7) is designed for batching.

### 4.2 Frame loop

```mermaid
sequenceDiagram
    participant OS
    participant Main as Main thread (Rust)
    participant JS as JS thread (React)

    OS->>Main: input event
    Main->>Main: hit-test, focus, gesture arbitration
    Main-->>JS: EventMessage(nodeId, type, payload)
    JS->>JS: React handler → setState → render → commit
    JS-->>Main: MutationBatch(commitId, ops[])
    Main->>Main: apply ops → mark dirty
    OS->>Main: frame callback / redraw requested
    Main->>Main: style → layout → a11y diff → scene → present
    Main-->>JS: CommitAck(commitId, layout events)
```

Rules:

- Mutation batches are applied atomically at the start of the next frame; a batch is never half-applied.
- If several batches arrive before a frame, they are applied in order and processed in one frame.
- Rendering is **on demand**: no frames are produced when nothing is dirty and no animation is running (idle CPU ≈ 0).
- Controlled text input uses a fast path (§9.4) so typing never waits for a JS round trip to show characters.

### 4.3 Startup sequence

1. Rust binary starts; parses config; initialises logging and crash handler.
2. Creates event loop and platform backend; reads system theme, scale and locale.
3. Starts JS thread; loads bytecode/snapshot (production) or connects to dev server (development).
4. App calls `render(<App/>)`; React emits the first mutation batch, including `window` host nodes.
5. Main thread creates windows lazily on first `window` node, applies tree, performs first layout and paints.
6. Window is shown only after the first frame is ready (no white flash).

Startup is a measured benchmark from the first prototype (see `ROADMAP.md`).

---

## 5. Rendering strategy **[Now]** (ADR-0003)

### 5.1 Decision

| Category | Implementation | Examples |
|---|---|---|
| **In-window controls** | Framework-drawn, themed per platform | Box, Text, Button, TextField, Checkbox, Switch, Slider, Select trigger, List, ScrollView, Tabs, Tooltip, Popover |
| **OS surfaces** | Real native APIs | Windows, title bars (unless custom chrome), menu bar, context menus, file/folder dialogs, message boxes, tray, notifications, drag-and-drop with the OS, clipboard |
| **Native child widgets** | Not in v1; designed as a `NativeView` escape hatch later | Embedded maps, video players, webviews, platform-specific pickers |

### 5.2 Why not native widgets for in-window controls

Embedding OS widgets inside a GPU-composited window creates hard, platform-specific problems: z-ordering with drawn content, clipping and rounded corners, transforms and animation, consistent focus rings, styling limits, and three different implementations of every control. Every mature cross-platform toolkit that draws its own surface (Flutter, Qt Quick, Slint, gpui, Avalonia) chose drawn controls for this reason. The user-facing "native" value — accessibility, IME, shortcuts, menus, dialogs — is delivered through platform integration, not through widget ownership.

### 5.3 How drawn controls still feel native

- **Accessibility** through AccessKit maps every node to UIA / NSAccessibility / AT-SPI.
- **Text input** uses platform IME through `winit` IME events and reports caret rectangles for candidate windows.
- **Platform themes** (`tallo-theme-macos`, `-windows`, `-linux`) set metrics, focus rings, corner radii, scrollbar behaviour, default fonts.
- **Platform behaviours** (e.g. macOS Cmd shortcuts, Windows Alt-key mnemonics, Linux middle-click paste) implemented per platform in the input layer.
- **System settings** (dark mode, accent colour, reduced motion, high contrast, text scale) observed live.

### 5.4 Escape hatch design **[Future]**

`NativeView` host component: reserves a layout rectangle; the backend positions a platform child view over it. Constraints documented up-front: no transforms, no clipping by rounded parents, always on top of drawn content in that rectangle. This keeps the door open without compromising the default path.

---

## 6. Repository and module structure

### 6.1 Repository layout

```text
tallo/
├── Cargo.toml                 # Rust workspace (crates/*)
├── package.json               # JS monorepo root: scripts delegate to Turborepo
├── pnpm-workspace.yaml        # apps/*, packages/*, examples/*, templates/*
├── turbo.json                 # Turborepo task graph (build, lint, check-types, test, dev)
├── pnpm-lock.yaml
├── rust-toolchain.toml
├── deny.toml                  # cargo-deny: licences, advisories, bans (incl. layering)
├── LICENSE-MIT, LICENSE-APACHE
├── README.md, CONTRIBUTING.md # what every developer needs first; everything else lives in docs/
├── AGENTS.md, CLAUDE.md       # agent instructions (AGENTS.md points to CLAUDE.md)
├── .github/                   # workflows, issue/PR templates, CODEOWNERS, CODE_OF_CONDUCT.md, SECURITY.md
├── docs/
│   ├── VISION.md, ARCHITECTURE.md, FRAMEWORK-SPEC.md, ROADMAP.md, GOVERNANCE.md
│   ├── decisions/             # ADRs: 0001-licence.md ...
│   ├── spec/                  # style spec, layout spec, event spec (normative)
│   ├── guides/
│   └── site/                  # docs website source
├── crates/
│   ├── tallo-core/           # tree, style, layout, text, events, a11y model, scene
│   ├── tallo-platform/       # traits, capability model, shared platform types
│   ├── tallo-render/         # scene → wgpu/Vello; CPU fallback
│   ├── tallo-desktop/        # winit + OS integrations; Win/macOS/Linux modules inside
│   ├── tallo-js/             # JS engine embedding + bridge codec
│   ├── tallo-runtime/        # app host binary/library: wires everything together
│   ├── tallo-test/           # headless backend + fixtures + test harness
│   └── tallo-cli-native/     # native helpers invoked by the CLI (packaging, signing)
├── apps/                      # runnable, non-published apps; no web/Next.js apps
│   └── devtools/              # @tallo/devtools — inspector UI (itself a Tallo app)
├── packages/
│   ├── ui/                    # @tallo/ui — public components, hooks, styles, types
│   ├── react/                 # @tallo/react — host config, root management, bridge client
│   ├── protocol/              # @tallo/protocol — generated codec + types shared with Rust
│   ├── styles/                # @tallo/styles — tokens, themes, utility compiler
│   ├── cli/                   # @tallo/cli (binary: `tallo`)
│   ├── create-tallo/         # `npm create tallo`
│   ├── bundler/               # @tallo/bundler — build/dev server plugins
│   ├── testing/               # @tallo/testing — render(), queries, events, a11y checks
│   ├── eslint-config/         # @repo/eslint-config — internal shared ESLint config (private)
│   └── typescript-config/     # @repo/typescript-config — internal shared tsconfig bases (private, no DOM lib)
├── templates/                 # minimal, app, multi-window
├── examples/                  # counter, forms, list-10k, menus-dialogs, theming, multi-window
├── xtask/                     # `cargo xtask`: ci, check-layers, codegen
├── benchmarks/
└── tests/                     # cross-language integration and layout fixtures
```

### 6.2 Monorepo tooling

- **Two workspaces, one repo.** Cargo owns `crates/`; pnpm owns `apps/`, `packages/`, `examples/` and `templates/`. **Turborepo** (`turbo.json`) orchestrates every JS task across the pnpm workspace with dependency-aware ordering and caching.
- Root scripts are thin wrappers: `pnpm build` → `turbo run build`, `pnpm lint` → `turbo run lint`, `pnpm typecheck` → `turbo run check-types`, `pnpm test` → `turbo run test`, `pnpm check` → `turbo run lint check-types test` (Rust gates are added to `pnpm check` alongside `cargo xtask ci` once `crates/` exists).
- Every JS package exposes the standard task names (`build`, `lint`, `check-types`, `test`, optionally `dev`) so Turborepo can run them uniformly; `turbo run <task> --filter=<package>` (or `pnpm -F <package> <task>`) targets one.
- `apps/` holds runnable workspace members that are never published to npm (devtools now; nothing web-based). `packages/` holds everything that is published (`@tallo/*`) plus private internal config packages (`@repo/*`).
- Shared configs: packages extend `@repo/typescript-config` (`base.json`, `react-library.json`; `lib` is `es2022` with **no DOM**, enforcing P2) and `@repo/eslint-config` (`base`, `react-internal`; no browser globals).
- Turborepo remote caching is optional and off by default; CI must pass without it.

### 6.3 Crate and package rules

- **Start small.** Stage 1 begins with `tallo-core`, `tallo-platform`, `tallo-desktop`, `tallo-js`, `tallo-runtime`, `tallo-test`. Split further only when a boundary is meaningful (compile time, ownership, platform isolation, publishability).
- `tallo-core` may depend on: `taffy`, `parley`, `accesskit` (schema types only), `tallo-platform`. It may **not** depend on: `winit`, `wgpu`, any JS engine, any OS crate.
- `tallo-platform` depends on nothing platform-specific.
- `tallo-desktop` is the only crate allowed to depend on `winit`, `muda`, `rfd`, `arboard`, `tray-icon`, `windows`, `objc2`, `zbus` etc.
- `@tallo/ui` may not import `@tallo/react` internals except through its public entry; it may never import Node, browser or OS modules.
- Enforcement: `cargo-deny` `bans` with wrappers lists, a `cargo xtask check-layers` script, and `dependency-cruiser` rules in TS (run as a Turborepo task). CI fails on violations.

### 6.4 Future crates/packages (not created until their stage)

`tallo-ios`, `tallo-android`, `@tallo/web` (DOM renderer, TS only), `tallo-native-module` (plugin SDK).

---

## 7. JS ⇄ Rust bridge **[Now]** (ADR-0009, ADR-0010)

### 7.1 Responsibilities

- Carry mutation batches JS → Rust.
- Carry events, layout notifications, async results and errors Rust → JS.
- Expose native module calls (typed, capability-checked).
- Never expose raw pointers, native handles or engine internals to app code.

### 7.2 JS engine selection criteria

| Criterion | Why it matters |
|---|---|
| Startup with precompiled bytecode/snapshot | Cold start is a headline metric |
| Debugging via Chrome DevTools Protocol | Developers expect breakpoints and profiles |
| Modern ECMAScript, `Intl` support | React and real apps need it |
| Binary size and memory | Tallo's pitch against Electron |
| Embedding quality from Rust; thread affinity | Dedicated JS thread design |
| Availability on iOS/Android later | JIT restrictions on iOS favour bytecode interpreters (Hermes, QuickJS) |
| Licence and maintenance | Long-term dependency |

Stage 0 builds the same counter + 10k-row list POC on each candidate and records startup, memory, size and debugging quality. The engine is internal; the app API never names it.

### 7.3 Protocol

**Transport:** shared byte buffers passed between threads via lock-free channels; zero-copy where the engine allows (`ArrayBuffer` backed by Rust memory).

**Encoding:** compact binary command stream. Command and property keys are small integers from a generated schema (`packages/protocol` and `tallo-core::protocol` are generated from one IDL file, so they cannot drift).

**Node IDs:** allocated in JS (`u32` counter + generation) so creating a subtree needs no round trip. Rust validates IDs and rejects use-after-dispose.

**Mutation commands** (one React commit → one batch):

| Op | Fields |
|---|---|
| `Create` | `id`, `hostType`, initial props |
| `CreateText` | `id`, string |
| `SetProps` | `id`, changed props only (diff computed in JS) |
| `SetText` | `id`, string |
| `AppendChild` | `parent`, `child` |
| `InsertBefore` | `parent`, `child`, `before` |
| `RemoveChild` | `parent`, `child` |
| `Dispose` | `id` (recursive release of resources/subscriptions) |
| `SetEventMask` | `id`, bitset of subscribed event types |
| `RootAttach` / `RootDetach` | `rootId`, surface descriptor |
| `Commit` | `commitId` (end of batch) |

**Rust → JS messages:**

| Message | Purpose |
|---|---|
| `Event` | `nodeId`, event type, payload, `eventSeq` |
| `CommitAck` | `commitId`, timing info (dev only) |
| `LayoutChanged` | for nodes with `onLayout` subscribed |
| `Reply` | result of async call (`measure`, native module), with `callId` |
| `Error` | structured error with code, message, node path |
| `DevMessage` | inspector, hot-reload control (dev only) |

**Event handlers stay in JS.** Rust only knows *which event types* a node subscribes to (bitset), so it can skip dispatch for nodes without handlers and avoid crossing the bridge.

**Versioning:** protocol has a version; runtime and JS package refuse to start on mismatch with an actionable error.

### 7.4 Error handling

- Invalid ops (unknown ID, cycle, wrong host type) are rejected; in development the runtime throws a JS error pointing to the component stack; in production it logs and skips the op, never corrupting the tree.
- JS exceptions in event handlers surface to React error boundaries; uncaught errors show the dev error overlay.
- Rust panics in a backend call are caught at the boundary, logged, and converted to `Error` messages; panics in the core abort the frame safely and report.

---

## 8. Runtime tree **[Now]**

### 8.1 Storage

- Slot map (generational arena) of `Node` records; children as `SmallVec<NodeId>`.
- Separate dense component tables for hot data: `StyleDecl`, `ComputedStyle`, `LayoutNode` (Taffy), `TextLayout`, `Semantics`, `PaintCache`.
- Each root (window) has its own tree and its own Taffy instance; nodes never move between roots.

### 8.2 Node record

```rust
pub struct Node {
    pub host: HostType,          // Box, Text, TextField, ScrollView, Image, Window...
    pub parent: Option<NodeId>,
    pub children: SmallVec<[NodeId; 4]>,
    pub props: HostProps,        // typed per host type
    pub dirty: DirtyFlags,
    pub event_mask: EventMask,
    pub debug: DebugInfo,        // component name, source location (dev only)
}
```

### 8.3 Dirty flags and pipeline

```rust
bitflags! {
    pub struct DirtyFlags: u16 {
        const STRUCTURE = 1 << 0;  // children changed
        const STYLE     = 1 << 1;  // declared style or state changed → recompute
        const LAYOUT    = 1 << 2;  // size/position affected
        const TEXT      = 1 << 3;  // text content or text style → reshape
        const PAINT     = 1 << 4;  // visual only (colour, opacity)
        const SEMANTICS = 1 << 5;  // accessibility tree update
        const RESOURCE  = 1 << 6;  // image/font readiness changed
    }
}
```

Pipeline per frame, each stage only visiting dirty nodes:

1. **Apply mutations** → set flags.
2. **Resolve styles** (`STYLE`): merge defaults → theme → variant → style prop → state styles (§10). Emits `LAYOUT`/`TEXT`/`PAINT` depending on which properties changed.
3. **Text shaping** (`TEXT`): Parley layout cached by (text, style, width bucket).
4. **Layout** (`LAYOUT`): Taffy with measure functions for text, images and controls.
5. **Semantics diff** (`SEMANTICS`): build AccessKit `TreeUpdate` of changed nodes only.
6. **Scene build** (`PAINT`): regenerate display-list fragments for dirty subtrees; reuse cached fragments otherwise.
7. **Present**.

### 8.4 Invariants (tested)

- The tree is always a forest of valid trees; no cycles; every child's `parent` matches.
- A disposed ID is never reused until its generation changes.
- After a frame, no node has dirty flags set.
- A node's resources are released exactly once.

---

## 9. Subsystems

### 9.1 Style resolution **[Now]**

Input: typed declarations from props (already validated in TS and re-validated in Rust in dev). Output: `ComputedStyle` (layout part fed to Taffy, paint part to scene, text part to Parley).

- Tokens are resolved in Rust from the active theme (theme is data sent once and on change).
- Interaction states (`hovered`, `pressed`, `focused`, `focusVisible`, `disabled`, `selected`, `checked`) are tracked in Rust and applied without JS, so hover styling never round-trips.
- Inheritance is explicit and limited to text properties inside `Text` subtrees and `color`/`fontFamily` from the theme (see `FRAMEWORK-SPEC.md` §5.8).
- No selectors, no cascade, no specificity.

### 9.2 Layout **[Now]** (ADR-0006)

- Engine: Taffy, flexbox and grid enabled; block layout disabled to avoid CSS-flow semantics.
- Units: logical pixels (`lp`, 1/96 inch at 100% scale). Backends multiply by scale factor.
- Measure functions: text (Parley), image intrinsic size, controls with intrinsic metrics.
- Layout is per root, incremental via Taffy's cache and dirty marking.
- RTL: layout direction per root and overridable per subtree; `start`/`end` edges preferred in the API.
- Layout fixtures (`tests/layout/*.json`): tree + styles + constraints → expected rects. Fixtures are also run, later, against the web renderer's CSS mapping to prove parity.

### 9.3 Text **[Now]** (ADR-0007)

- Parley for shaping, bidi, line breaking, font fallback; `fontique` for system font enumeration and fallback chains.
- Glyph rendering via Vello (GPU) with CPU fallback.
- Bundled default fonts per platform theme; app fonts registered from assets.
- Caching: shaped layouts keyed by content + style + max width; glyph atlas managed by the renderer.
- Selection model for selectable `Text`: ranges in UTF-8 byte offsets internally, UTF-16 offsets exposed to JS (matching JS string indexing).

### 9.4 Text editing **[Now]**

The hardest subsystem; treated as a release gate.

- Editable text model in Rust (rope or gap buffer), caret, selection, composition (pre-edit) range, undo stack.
- IME via `winit` `Ime` events (enable, preedit, commit) and `set_ime_cursor_area` for candidate window placement.
- **Controlled input fast path:** keystrokes update the Rust buffer and repaint immediately; Rust sends `ChangeText` to JS with a `revision`. If React responds with a different value (e.g. uppercase transform), Rust applies it if its revision matches the latest; stale responses are ignored. This avoids lost keystrokes and jank.
- Platform key bindings (word navigation, line start/end, Emacs-style on macOS) defined per platform table.
- Clipboard via `arboard`; secure fields disable copy and are exposed as password roles.
- Accessibility: text value, selection and caret exposed through AccessKit text APIs.

### 9.5 Input and events **[Now]**

- Backend translates OS input to `PlatformInput` (pointer: mouse/touch/pen with `pointerId`, buttons, pressure; keyboard: physical `code` + logical `key` + modifiers + repeat; text: commit/preedit; wheel/scroll: pixel or line deltas with phase; window events).
- Core performs hit-testing against layout + clip + transforms, determines target, runs capture → target → bubble dispatch, handles pointer capture, focus, hover tracking and gesture arbitration (press vs. drag vs. scroll).
- Default actions (button activation, checkbox toggle, scroll, focus move) run in Rust. Because JS handlers run asynchronously on another thread, they **cannot synchronously cancel** a default action the way DOM `preventDefault()` does. Instead, anything that must be cancellable is **declared up front** through props (`shortcuts`, `acceptsDropTypes`, `dismissOnEscape`, `onCloseRequested` returning a promise). This is a deliberate difference from the DOM, documented in `FRAMEWORK-SPEC.md` §8.
- Shortcut system: app-level and window-level accelerator tables registered declaratively, matched in Rust, delivered as `onShortcut`/menu actions.

### 9.6 Focus **[Now]**

- Focus tree per window: focusable nodes, tab order (document order + `tabIndex`-like `focusOrder` overrides within scopes), focus scopes for dialogs/popovers (trap and restore).
- `focusVisible` heuristics: keyboard-initiated focus shows a ring; pointer-initiated does not (platform-specific defaults).

### 9.7 Accessibility **[Now]** (ADR-0008)

- Each node has `Semantics { role, label, description, value, states, actions, relations, live }`.
- Defaults come from host types; app overrides via `accessibility*` props.
- Core produces AccessKit `TreeUpdate` diffs; `tallo-desktop` hands them to `accesskit_windows`, `accesskit_macos`, `accesskit_unix`.
- Actions from assistive tech (press, focus, set value, scroll into view) are routed back as framework events.
- Testing: `tallo-test` exposes the semantic tree for assertions; platform smoke tests run Narrator/UIA queries on Windows CI, AX API queries on macOS CI, AT-SPI on Linux CI.

### 9.8 Animation **[Now — baseline]**

- Animations are declared from JS (`useAnimatedValue`, `transition` style prop) and **run in Rust**: JS sends the target and timing; Rust interpolates per frame. No per-frame JS.
- Animatable: opacity, transform, colours, selected layout properties (width/height/padding) with explicit opt-in.
- Timing: duration + easing (cubic-bezier, named), springs (stiffness, damping, mass).
- Respects reduced motion: durations collapse to 0 or crossfade per component policy.
- Removing a node mid-animation cancels it; exit animations require explicit `Presence` wrapper (later).

### 9.9 Resources **[Now]**

- `ResourceId` handles for images, fonts and binary assets; reference-counted; loaded on worker threads.
- Asset URIs: `asset:` (bundled), `file:` (only paths granted by the user or app data dirs), `data:`; no implicit network fetches.
- Images decoded with the `image` crate (PNG, JPEG, WebP, GIF first frame; SVG via `resvg`), uploaded lazily to GPU, evicted under an LRU memory budget.
- Scale-aware variants (`@2x`) resolved by the bundler and runtime.

### 9.10 Scene and rendering **[Now]** (ADR-0005)

- Scene = per-root list of layers with display items (rect, rounded rect, border, shadow, image, glyph run, path, clip push/pop, opacity/transform groups).
- Built from the tree after layout; cached per subtree; invalidated by `PAINT`.
- `tallo-render` encodes scenes to Vello on wgpu (DX12/Vulkan/Metal); falls back to CPU raster when no suitable GPU is available, documented per platform.
- Scrolling uses layer offsets, not re-layout, for smoothness.

### 9.11 Windows and lifecycle **[Now]**

- `window` is a host node; its props drive window state (title, size, min/max, resizable, decorations, visibility).
- Window events (`closeRequested`, `resized`, `moved`, `focused`, `scaleFactorChanged`, `themeChanged`) flow to JS as events on the window node.
- `closeRequested` is cancellable through a declared `onCloseRequested` returning a promise; Rust waits (with timeout) before closing.
- App lifecycle: `ready`, `activated`, `deactivated`, `beforeQuit` (cancellable), `quit`.
- Multi-window: each window is a separate root sharing one JS realm, one React instance and one theme.

### 9.12 Navigation **[Foundation]**

- `@tallo/ui` provides a navigation state container (stack/tab/split concepts) implemented in TS, with no window or URL assumptions.
- Desktop maps navigation to in-window state and optionally to new windows.
- Future web renderer maps state ↔ URL; future mobile maps stacks to platform transitions and back gestures.
- Deep links arrive as app-lifecycle events with a parsed URL; the app decides routing.

### 9.13 Platform APIs and native modules **[Now]**

- Common APIs (`clipboard`, `dialog`, `menu`, `notifications`, `shell.openUrl`, `storage`, `paths`, `tray`, `app`, `system`) are implemented in `tallo-desktop` behind traits in `tallo-platform`, exposed via typed TS modules in `@tallo/ui`.
- Every call returns `Promise<Result>`-style values with typed errors (`Unsupported`, `PermissionDenied`, `Cancelled`, `Failed`).
- Capability manifest in `tallo.config.ts` declares which APIs an app uses; the runtime refuses calls not declared (least privilege, and mirrors future mobile permission manifests).
- Third-party native modules (later): a Rust crate implementing `NativeModule` + a TS package with generated bindings; declared capabilities; loaded at build time (static linking), no runtime dylib loading in v1.

---

## 10. Style system pipeline

```mermaid
flowchart LR
    A[Component defaults] --> M[Merge]
    B[Theme tokens] --> M
    C[Variant props] --> M
    D[style prop / compiled className] --> M
    E[State styles: hovered, pressed, focused...] --> M
    M --> V[Validate dev only]
    V --> R[Resolve tokens and units]
    R --> L[Layout style → Taffy]
    R --> P[Paint style → Scene]
    R --> T[Text style → Parley]
```

- `className` utilities are compiled at build time to the same typed objects (`@tallo/styles` compiler). There is no runtime class-name parser.
- Unknown properties: TypeScript error at compile time; dev runtime warning with component stack; production ignores safely.

---

## 11. React integration **[Now]** (ADR-0002)

- `react-reconciler` in **mutation mode** with a host config in `@tallo/react`.
- `createInstance`/`commitUpdate` encode ops into the current batch; `resetAfterCommit` flushes the batch.
- Host instances in JS are lightweight objects `{ id, type, props }` — enough for refs and devtools; no DOM.
- Props diffing happens in JS (`prepareUpdate` / `commitUpdate`), sending only changed keys.
- Event props (`onPress`…) are stored in a JS map keyed by node ID; only the event mask crosses the bridge.
- Supported: function components, hooks, context, fragments, keys, refs, error boundaries, `StrictMode`, concurrent rendering (transitions) once tested; Suspense for data in v1 (resource Suspense later). Portals only for overlays via `Portal` component targeting an overlay layer of the same root.
- Version policy: one React major per Tallo minor; reconciler version pinned; upgrade tested by a compatibility suite.
- Fast Refresh via `react-refresh` runtime in development.

---

## 12. Build, dev server and packaging **[Now]**

### 12.1 Build pipeline

```mermaid
flowchart LR
    SRC[TS/TSX + assets] --> B[Bundler: transform TSX, resolve platform files, compile className]
    B --> JSB[JS bundle]
    JSB --> BC[Bytecode / snapshot - production]
    SRC --> AS[Asset pipeline: images, fonts, icons]
    BC --> PK[Package: runtime binary + bundle + assets]
    AS --> PK
    PK --> INST[Installers: MSI/NSIS, .app/.dmg, AppImage/.deb/.rpm/Flatpak]
```

- **App developers do not compile Rust by default.** `tallo-runtime` ships as a prebuilt binary per target triple, downloaded by the CLI. The app's JS bundle and assets are attached at package time. Apps with native modules switch to a "custom runtime" build that compiles Rust (requires a toolchain; `tallo doctor` checks it).
- Platform file resolution: `File.desktop.tsx`, `File.macos.tsx`, `File.windows.tsx`, `File.linux.tsx`, later `.ios`, `.android`, `.web`, `.native` (mobile + desktop). Most specific wins; documented and shown in devtools.

### 12.2 Dev mode

- `tallo dev` starts the bundler in watch mode and launches the prebuilt runtime connected over a local socket.
- Reload categories: **Fast Refresh** (component code, preserves state) → **JS reload** (module graph change, state lost, window kept) → **runtime restart** (config, native modules, capabilities). The CLI prints which one happened and why.
- Error overlay drawn by the runtime itself (works even if React is broken).
- Devtools app connects over the same socket (inspector, layout overlay, semantics tree, performance).

### 12.3 Packaging

- Built on `cargo-packager`-style tooling or a custom implementation decided in ADR; signing with Authenticode (Windows), codesign + notarisation (macOS); Linux packages for declared distributions.
- Auto-update is out of scope for v1; the design reserves a hook.

---

## 13. Testing architecture

| Layer | Tool | What it proves |
|---|---|---|
| Rust unit | `cargo nextest` | Style resolution, tree invariants, event dispatch, focus, text editing ops |
| Property tests | `proptest` | Random mutation sequences keep tree invariants |
| Layout fixtures | JSON fixtures run by `tallo-test` | Expected geometry; reused for future web parity |
| Protocol | Round-trip encode/decode tests generated from IDL | Rust and TS codecs agree |
| Headless integration | `tallo-test` backend + JS engine | React app → tree → events → a11y without a GPU or window |
| Component tests (app devs) | `@tallo/testing` (Vitest-compatible) | `render`, `getByRole`, `press`, `type`, a11y assertions |
| Visual | Scene snapshots (structural) + pixel snapshots per OS with tolerance | Rendering regressions |
| Platform | GitHub Actions on Windows, macOS, Linux runners | Windows open, input, IME smoke, a11y APIs, packaging |
| Performance | `criterion` + app benchmarks; CI regression thresholds | No unnoticed regressions |
| Fuzzing | `cargo-fuzz` on bridge decoder | Malformed batches cannot crash or corrupt |

Rule: a platform is "supported" only when its CI job is green.

---

## 14. Performance architecture

- On-demand rendering; zero frames when idle.
- Incremental everything: dirty flags, Taffy caches, text layout caches, scene fragment caches, AccessKit diffs.
- One bridge crossing per React commit; event masks prevent useless crossings.
- Text input and scrolling never wait for JS.
- Animations run in Rust.
- Memory budgets for image and glyph caches; bounded by configuration; reported in devtools.
- Benchmarks from Stage 1: cold start, first frame, 10k-row list scroll, typing latency, idle CPU, memory, binary size.
- Targets are set from Stage 0 baselines on published reference machines (one per OS) — never invented ahead of measurement.

---

## 15. Security architecture

- Bridge decoder treats all input as untrusted; validated, fuzzed.
- Capability manifest gates native APIs; undeclared calls fail.
- File access limited to user-picked paths (with persisted grants) and app data dirs.
- No remote code loading in production; bundle is signed with the app.
- `unsafe` Rust limited to backend FFI modules; each block has a `// SAFETY:` comment; `cargo-geiger` report in CI.
- Dependencies audited with `cargo-deny` and `npm audit`/`osv-scanner`; Renovate for updates.
- Vulnerability disclosure via `.github/SECURITY.md` and GitHub private advisories.
- Diagnostics never send data off-device without explicit opt-in.

---

## 16. Future backends

### 16.1 Backend contract (designed now) **[Foundation]**

```rust
pub trait PlatformBackend {
    fn capabilities(&self) -> &Capabilities;
    fn create_surface(&mut self, desc: SurfaceDesc) -> Result<SurfaceId, PlatformError>;
    fn destroy_surface(&mut self, id: SurfaceId);
    fn surface_info(&self, id: SurfaceId) -> SurfaceInfo; // size, scale, insets, theme
    fn present(&mut self, id: SurfaceId, scene: &Scene) -> Result<(), PlatformError>;
    fn update_semantics(&mut self, id: SurfaceId, update: SemanticsUpdate);
    fn set_ime_state(&mut self, id: SurfaceId, state: ImeState);
    fn request_frame(&mut self, id: SurfaceId);
    fn services(&mut self) -> &mut dyn PlatformServices; // clipboard, dialogs, menus...
}
```

`SurfaceInfo` includes **safe-area insets** and **orientation** from day one (always zero/landscape on desktop) so layout code is already written against them. `PlatformInput` already models touch and pen. `Capabilities` already lists mobile-only features as `false`.

### 16.2 Mobile **[Future]**

- Same Rust core and JS runtime; `tallo-ios` (UIKit host view + Metal) and `tallo-android` (Activity + SurfaceView + Vulkan/GLES).
- Engine choice must support iOS (no JIT) — a Stage 0 criterion.
- Platform themes for iOS and Material; adaptive components (`Menu` → action sheet, `Dialog` → sheet where configured).
- Lifecycle events (background/foreground, memory warning) map to existing app lifecycle events plus new ones.
- Permissions map onto the existing capability manifest.
- Build via generated Xcode/Gradle projects managed by the CLI, with user-owned regions never overwritten.

### 16.3 Web **[Future]** (ADR-0015)

- `@tallo/web`: a second React host config in TypeScript that renders host components to DOM elements. No Rust or WASM is required.
- Style objects map to CSS (inline or atomic classes) using the documented mapping table — this is why every style property must be CSS-mappable now.
- Layout uses browser flexbox/grid; layout fixtures are run in a headless browser to verify parity and document differences.
- Accessibility uses native HTML semantics + ARIA from the same `Semantics` model.
- Text input uses real `<input>`/`<textarea>`.
- Platform APIs map to web equivalents or report `Unsupported`.
- Alternative canvas/WASM renderer reconsidered only if DOM parity proves insufficient — accessibility and text input costs are documented reasons to avoid it.

---

## 17. Portability constraints (enforced)

| # | Constraint | Enforcement |
|---|---|---|
| P1 | `tallo-core` has no OS, GPU or JS-engine dependency | `cargo-deny` bans + `xtask check-layers` |
| P2 | `@tallo/ui` imports no Node/DOM/OS module | `dependency-cruiser`, TS `lib` without `dom` |
| P3 | Every style property has desktop, CSS and mobile mappings documented | Spec lint: script checks mapping table completeness |
| P4 | Input types include touch/pen | Type definitions; tests use touch in headless backend |
| P5 | Layout reads safe-area insets and handles orientation change | Headless tests vary insets and size |
| P6 | Navigation API has no window/URL dependency | API review checklist; tests on headless backend |
| P7 | Platform APIs are capability-checked | Lint rule: no `platform.os ===` checks in `@tallo/ui` |
| P8 | Core tests run on the headless backend in CI | Required CI job |
| P9 | No public API exposes engine, crate or OS types | API extractor report reviewed in PRs |

---

## 18. Agent-friendly repository

- Root `AGENTS.md`: map of crates/packages, layering rules, commands (`pnpm check`, `cargo xtask ci`), definition of done, what not to touch.
- Each crate/package `README.md`: purpose, public surface, invariants, how to test.
- Single command to validate locally: `pnpm check` (Turborepo runs TS lint/typecheck/test across the workspace; Rust fmt/clippy/test and layer checks join it once `crates/` exists).
- Small, labelled issues with acceptance criteria; ADR template; PR template requiring "platforms actually tested".
- Agents (and humans) must report which checks ran and on which OS; never claim untested platform support; never leave placeholder implementations presented as complete.

---

## 19. Risks and mitigations

| Risk | Mitigation |
|---|---|
| IME / text editing on drawn controls is buggy per platform | Stage 0 POC on all OSes; dedicated test matrix (Chinese, Japanese, Korean, Vietnamese Telex, emoji picker); release gate |
| `react-reconciler` changes between React versions | Isolate host config; pin; compatibility suite; follow React release notes |
| JS engine choice hurts size or debugging | Engine hidden behind `tallo-js`; measured in Stage 0; switchable |
| Main-thread contention from layout/render | Profile; move GPU encoding to render thread if needed; incremental pipeline |
| Linux variability (Wayland compositors, X11, fonts, a11y bus) | Support matrix; CI on Ubuntu LTS + Fedora; documented limitations |
| Ecosystem crates change APIs or stall | Wrap behind internal traits; contribute upstream; pin versions |
| Accessibility gaps in custom-drawn controls | AccessKit from day one; per-component semantics tests; real screen reader checks per release |
| Bridge throughput for large lists | Virtualised `List` in Rust; batched ops; benchmarks with 10k/100k rows |
| Too many crates/packages early | Start with six crates; split only with justification |

---

## 20. Open questions (tracked as ADRs)

1. Final JS engine (V8 vs Hermes vs QuickJS-ng) and snapshot strategy.
2. Exact bridge IDL tool (custom generator vs FlatBuffers vs Cap'n Proto vs hand-rolled with codegen).
3. Packaging toolchain: adopt `cargo-packager` or build our own.
4. Linux packaging formats for v1 (AppImage + .deb minimum? Flatpak?).
5. Default font strategy per OS (system UI font vs bundled Inter-like font).
6. Whether `className` utilities ship in v1 or v1.1.
7. Custom window chrome support level in v1.
8. Governance once there are multiple maintainers.

---

## 21. Architectural definition of done

The architecture is validated when:

- A React/TSX app renders through the bridge into the Rust tree and onto the screen on Windows, macOS and Linux.
- The same app runs headlessly in CI with assertions on layout and semantics.
- Typing (including IME) in a controlled `TextField` has no dropped or reordered characters.
- A screen reader on each OS can navigate and operate the sample app.
- Layer constraints P1–P9 are enforced by CI.
- Swapping the JS engine or GPU renderer does not change any public TypeScript API.
