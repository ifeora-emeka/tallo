# ROADMAP.md

# Tallo — Roadmap to Desktop v1 (and beyond)

| | |
|---|---|
| **Status** | Draft v2 |
| **Owns** | Order of work, milestone outcomes, exit criteria, release gates, open-source timeline |
| **Not** | A calendar commitment. Estimates are rough, for one experienced full-time engineer, and MUST be recalibrated after Stage 0. Part-time work roughly doubles them. |
| **Related** | `VISION.md`, `ARCHITECTURE.md`, `FRAMEWORK-SPEC.md`, `docs/decisions/` |

---

## 1. Strategy in five rules

1. **Vertical slice first.** React → bridge → Rust tree → layout → pixels → input → back to React, on all three OSes, before any breadth. React integration is *not* a late stage; it is the riskiest assumption and is proven in Stage 0–1.
2. **Hardest risks first.** Text input/IME, accessibility and the JS↔Rust bridge are validated before building component breadth.
3. **Open early.** The repository goes public at the end of Stage 2 (developer preview), not at v1. Feedback and contributors arrive only if people can see the work.
4. **Three OSes always.** Every stage's exit criteria are met on Windows, macOS and Linux CI and on real machines. No "we'll port it later".
5. **Future targets via constraints, not code.** Mobile and web are protected by the portability constraints (Architecture §17) from Stage 1. No mobile or web renderer code before the post-v1 health gate.

---

## 2. Stage overview

| Stage | Name | Outcome | Rough solo estimate |
|---|---|---|---|
| 0 | Foundations & risk prototypes | Repo, governance, CI on 3 OSes; POCs for every high-risk area; ADRs accepted | 6–10 weeks |
| 1 | Walking skeleton | A React counter app renders and responds on 3 OSes through the real architecture | 6–8 weeks |
| 2 | Layout, text & styling core | Real screens: flex layout, text, images, scrolling, style system, themes | 8–12 weeks |
| — | **Developer Preview (public, 0.1)** | Repo public; early adopters try examples | — |
| 3 | Input, focus, text editing & accessibility | Keyboard, IME, focus, screen readers work for core controls | 10–14 weeks |
| 4 | Developer experience | CLI, templates, dev server, Fast Refresh, error overlay, devtools MVP, testing library | 8–10 weeks |
| — | **Alpha (0.3)** | External devs build small apps unaided | — |
| 5 | Application components | Lists, selects, menus, dialogs, overlays, navigation, forms, animation baseline | 10–14 weeks |
| 6 | Desktop platform APIs | Multi-window, native menus, dialogs, clipboard, notifications, tray, storage, capabilities | 6–8 weeks |
| 7 | Build, packaging & distribution | Production bundles, prebuilt runtime, installers, signing/notarisation | 6–8 weeks |
| — | **Beta (0.8)** | Feature-complete for v1; real apps in use | — |
| 8 | Hardening | Performance targets, reliability, accessibility audit, compatibility matrix | 8–10 weeks |
| 9 | Release candidates | Frozen API, docs complete, release gates pass | 4–6 weeks |
| 10 | **Desktop v1.0** | Stable release | — |
| 11 | Post-v1 maintenance & health gate | Stabilise; decide on next target | ongoing |
| 12 | Mobile feasibility | iOS/Android prototype + separate roadmap | after gate |
| 13 | Web feasibility | DOM renderer prototype + separate roadmap | after gate |

Total to v1 is roughly 18–26 months solo full-time; much less with 2–4 regular contributors. Treat this as a planning signal, not a promise.

---

## 3. Stage 0 — Foundations & risk prototypes

### 3.1 Repository and collaboration setup (week 1–2)

Do these before writing framework code; each is cheap now and expensive later.

| Item | Why now |
|---|---|
| `LICENSE-MIT` + `LICENSE-APACHE` (dual); ADR-0001 | Relicensing later needs every contributor's consent |
| DCO sign-off (`Signed-off-by`) enforced by a GitHub app/check | Clear provenance without a heavy CLA |
| `README.md`, `CONTRIBUTING.md`, `CODE_OF_CONDUCT.md` (Contributor Covenant), `SECURITY.md`, `GOVERNANCE.md` (BDFL → maintainers path) | First impressions and trust |
| `AGENTS.md` + `docs/decisions/` with ADR template | Humans and coding agents follow the same rules |
| Cargo workspace + pnpm workspace orchestrated by Turborepo (`turbo.json`); `rust-toolchain.toml`; `packageManager` + `.nvmrc` | Reproducible setup on every machine; cached, dependency-ordered JS tasks |
| CI matrix (Windows, macOS, Ubuntu): `cargo fmt --check`, `clippy -D warnings`, `cargo nextest`, `turbo run lint check-types test` (ESLint, `tsc --noEmit`, Vitest) | Cross-platform breakage caught on the commit that causes it |
| `cargo-deny` (licences, advisories, bans incl. layering) + `dependency-cruiser` | Enforces portability constraints P1–P2 from day one |
| Branch protection: PRs required, CI green, squash merge; Conventional Commits check | Clean history → automated changelogs |
| `release-plz` (crates) + Changesets (npm) configured (no releases yet) | Versioning discipline from the first release |
| Renovate/Dependabot; GitHub private vulnerability reporting | Supply-chain hygiene |
| Issue templates (bug, feature, platform report), PR template ("platforms actually tested"), `CODEOWNERS`, labels (`good first issue`, `platform:*`, `area:*`, `public-api`) | Makes contribution predictable |
| Single local check: `pnpm check` / `cargo xtask ci` | Contributors run what CI runs |

### 3.2 Risk prototypes (POCs)

Throwaway code in `prototypes/` (not shipped). Each POC ends with an ADR.

| POC | Question to answer | Pass condition |
|---|---|---|
| A. Window + GPU surface | Does winit + wgpu + Vello give a stable surface with resize/scale on all 3 OSes (incl. Wayland and X11)? | Rounded rects, image, text; resize without flicker; scale change handled |
| B. Text & fonts | Can Parley shape Latin, Arabic (RTL), Devanagari, CJK, emoji with system fallback? | Visual check + measurement matches expectations; fallback works on each OS |
| C. Layout | Does Taffy cover the style spec's flex rules with our defaults? | 30+ layout fixtures pass |
| D. JS engine & bridge | Which engine (V8 / Hermes / QuickJS-ng) gives best startup, size and debugging? What is bridge cost for 10k node creation? | Measured table in ADR-0009; DevTools breakpoint works with chosen engine |
| E. React host renderer | Does `react-reconciler` mutation mode drive our tree with hooks, context, keys, StrictMode? | Counter + keyed list reorder + context theme switch work |
| F. Text input + IME | Can a drawn text field handle IME (Chinese Pinyin, Japanese, Korean), selection, clipboard, undo on all 3 OSes? | Manual test matrix passes; no dropped characters in controlled mode |
| G. Accessibility | Does AccessKit expose a drawn button, checkbox, text field and list to Narrator/NVDA, VoiceOver and Orca? | Each screen reader can read and operate them |
| H. Native OS surfaces | muda menus, rfd dialogs, arboard clipboard, tray-icon integrate with our event loop | Works on all 3 OSes |
| I. Bundler + Fast Refresh | Can Rolldown/esbuild/Rspack + `react-refresh` hot-update components in the running runtime? | State-preserving refresh of a component edit |

### 3.3 Deliverables

- Accepted ADRs 0001–0014 (Architecture §1 table).
- Risk register with owners and mitigations.
- Reference hardware list (one machine per OS) and baseline measurements: cold start, first frame, memory, binary size, 10k-node creation, typing latency.
- OS support matrix draft (versions, architectures, Linux distros, Wayland/X11).
- Stage 1–2 issue backlog with acceptance criteria.

### 3.4 Exit criteria

- All POCs pass or have an accepted mitigation; POC F (IME) and G (accessibility) are not waived.
- Every foundational choice has an ADR with alternatives and reconsideration triggers.
- CI is green on all three OSes for the empty workspace.
- **Go/no-go review:** if POCs show the core promise cannot be delivered (e.g. IME or accessibility on drawn controls is unworkable on a target OS), revise the vision before continuing.

---

## 4. Stage 1 — Walking skeleton

### Objective

The thinnest end-to-end path through the real architecture, on all three OSes.

### Scope

- Crates: `tallo-core`, `tallo-platform`, `tallo-desktop`, `tallo-js`, `tallo-runtime`, `tallo-test`.
- Packages: `@tallo/react`, `@tallo/ui` (Box, Text, Button only), `@tallo/protocol`.
- Runtime: event loop on main thread, JS thread, startup sequence, shutdown (Architecture §4).
- Bridge: IDL + codegen for Rust and TS; mutation batches; events back; protocol version check.
- Tree: node storage, dirty flags, invariants, disposal.
- Layout: Taffy integration with minimal style props (direction, padding, gap, size).
- Text: single-style text via Parley.
- Rendering: rects, rounded rects, text via Vello; on-demand frames.
- Input: pointer press → hit test → `onPress` in React.
- Accessibility: AccessKit tree with button and text roles (proves the pipe).
- Headless backend running the same app in CI.
- Window: one window from a `<Window>` node; title, size, close.
- Benchmarks wired into CI (record, don't gate yet).

### Exit criteria

- `examples/counter` (React state + button + text) runs on Windows, macOS and Linux.
- Same example passes a headless integration test asserting tree, layout and semantics.
- Screen reader announces the button and text on all 3 OSes.
- Fuzzer runs on the bridge decoder in CI.
- Layer constraints P1, P2, P8 enforced and green.
- Baseline benchmark numbers published in the repo.

---

## 5. Stage 2 — Layout, text & styling core

### Scope

- Full layout spec (FRAMEWORK-SPEC §6.1) incl. absolute positioning, min/max, aspect ratio, wrap, RTL; `Grid` experimental.
- Layout fixture suite (target 200+ cases) — also the future web-parity suite.
- Style system: typed style objects, `createStyles`, arrays, precedence rules (§6.7), validation and dev diagnostics; mapping-table lint (P3).
- Visual styles: borders, radii, shadows, gradients, opacity, transforms, clipping, z-order.
- Text: variants, nested spans, wrapping, truncation, `maxLines`, line height, alignment, bidi, font registration, OS text scale.
- Images: assets, decode on workers, fit modes, caching with memory budget, error states.
- `ScrollView`: vertical/horizontal, wheel/trackpad with momentum where the OS provides it, scrollbars per platform, scroll APIs.
- Components: `Box`, `Row`, `Column`, `Stack`, `Spacer`, `Divider`, `SafeArea`, `Text`, `Image`, `Icon`, `ScrollView`.
- Theme system: tokens, light/dark, system scheme, live switching, platform themes (first pass).
- Docs site skeleton with style and layout reference.

### Exit criteria

- `examples/layout-gallery` and `examples/theming` render correctly on all 3 OSes; visual snapshots approved per OS.
- All fixtures pass; style mapping lint green.
- Theme switch at runtime with no React re-render.
- Docs for every shipped component meet FRAMEWORK-SPEC §4.12.

### 🚀 Developer Preview (0.1) — go public

- Repository made public; packages published as `0.1.0` to npm (`@tallo/*`) and crates.io (`tallo-*`).
- README with honest status table, demo GIF, comparison with Electron/Tauri/React Native desktop/Lynx.
- GitHub Discussions on; roadmap and "how to contribute" pinned; 20+ `good first issue`s ready.
- Announce: r/rust, r/reactjs, This Week in Rust, Rust users forum, a short "Show HN" only when the demo is compelling.

---

## 6. Stage 3 — Input, focus, text editing & accessibility

### Scope

- Event system complete: pointer (mouse/touch/pen), keyboard (`key`/`code`), capture/bubble, pointer capture, hover tracking, gesture arbitration (press vs drag vs scroll), declarative cancellation (§8.4), shortcuts.
- Focus system: tab order, focus scopes, traps, restore, focus-visible heuristics per OS.
- Text editing: `TextField`, `TextArea` with selection, caret, IME, clipboard, undo/redo, platform key bindings, password fields, controlled fast path.
- Controls: `Button`, `IconButton`, `Pressable`, `Link`, `Checkbox`, `Switch`, `RadioGroup`, `Slider`.
- Interaction state styles (`hovered`, `pressed`, `focusVisible`, …) resolved in runtime.
- Accessibility: roles, names, states, actions, live regions, headings; AT-initiated actions; `useAnnounce`.
- Utility classes compiler (`className`) — ship if stable, else defer to v1.1.

### Exit criteria

- IME test matrix (Chinese Pinyin, Japanese, Korean, Vietnamese, emoji picker, dead keys) passes on all 3 OSes.
- Keyboard-only walkthrough of `examples/forms` succeeds on all 3 OSes.
- NVDA + Narrator, VoiceOver and Orca can read and operate every Stage 3 control.
- No dropped/reordered characters in a typing-stress test (controlled and uncontrolled).

---

## 7. Stage 4 — Developer experience

### Scope

- `create-tallo` with templates `minimal`, `app`, `multi-window` (tests, lint, formatting included; no placeholder folders).
- `tallo` CLI: `dev`, `build` (dev-quality), `test`, `doctor`, `info`.
- Dev server: bundler integration, platform file resolution, Fast Refresh, reload categories reported, runtime-drawn error overlay, console forwarding.
- Prebuilt runtime binaries for dev (downloaded per target triple).
- `@tallo/testing`: render, queries, user events (incl. IME simulation), layout and a11y matchers, platform mocks.
- `@tallo/eslint-plugin`: portability, accessibility and unsupported-pattern rules.
- Devtools MVP (a Tallo app): component/host tree, node selection overlay, computed styles with precedence explanation, layout boxes, semantics tree, frame timings.
- JS debugging via Chrome DevTools Protocol.
- Docs: install, quickstart, tutorial ("build a notes app"), troubleshooting.

### Exit criteria

- A developer with no prior Tallo knowledge goes from `npm create` to a running edited app in under 10 minutes on each OS (timed with 3+ external testers).
- Fast Refresh preserves state for component edits; other changes report the reload type.
- Template test suites pass in CI on all 3 OSes.

### 🚀 Alpha (0.3)

- Invite 10–20 external developers; structured feedback form (setup friction, API ergonomics, React compatibility, styling, errors, docs).
- Weekly or fortnightly releases; public changelog.

---

## 8. Stage 5 — Application components

### Scope

- `List` (virtualised, selection models, keyboard, type-ahead, a11y counts), `Table` (experimental).
- `Select`, `Form`, `Field`, validation integration examples (React Hook Form, Zod).
- Overlays: `Dialog`, `AlertDialog`, `Popover`, `Tooltip`, `Toast`, `Portal`; focus management; collision-aware positioning.
- Navigation: `Navigator`, `Screen`, `Tabs`, `Sidebar`, typed routes, desktop back shortcuts.
- Drag and drop within the app (`draggable`, `acceptsDropTypes`).
- Animation baseline: transitions, `useAnimatedValue`, springs, reduced motion.
- `ProgressBar`, `Spinner`, `Badge`.
- Reference apps begin: **Notes** (forms, list, dialogs), **Data Explorer** (100k-row list, filter/sort), **Settings** (navigation, theming).

### Exit criteria

- 100k-row list scrolls smoothly on reference hardware (target set from Stage 0 baselines).
- All overlays pass keyboard and screen reader checks.
- Reference apps used daily by maintainers for a week without blocking bugs.

---

## 9. Stage 6 — Desktop platform APIs

### Scope

- Multi-window: `Window` lifecycle, `openWindow`, window state persistence, display selection.
- Native `MenuBar`, `Menu`, `MenuItem` with roles, shortcuts, state; native `ContextMenu`.
- `dialog` (open/save/directory/message), `clipboard` (text, image), `notifications`, `shell`, `fs` (scoped handles), `paths`, `storage.kv`, `secureStorage`, `tray`, `globalShortcuts`, `system` preferences, app lifecycle (`onOpenUrl`, `onOpenFiles`, `beforeQuit`).
- OS drag-and-drop (files, text) in and out.
- Capability manifest enforcement; typed errors.
- Security documentation: capability model, file access, JS↔native boundary.
- Platform capability matrix page.

### Exit criteria

- Every API has integration tests on each OS's CI runner (or documented manual tests where CI cannot reach, e.g. notifications).
- Undeclared capability use fails with an actionable error.
- `examples/multi-window` and `examples/menus-dialogs` behave per platform conventions (reviewed by a daily user of each OS).

---

## 10. Stage 7 — Build, packaging & distribution

### Scope

- `tallo build` production mode: minified bundle, bytecode/snapshot, asset optimisation, scale variants, reproducible output.
- `tallo package`:
  - Windows: MSI or NSIS installer, Start menu entry, uninstall, Authenticode signing; x64 + arm64.
  - macOS: `.app` + `.dmg`, codesign, notarisation, universal or per-arch.
  - Linux: AppImage + `.deb` (minimum), `.rpm`/Flatpak if time allows; desktop entry, icons; declared distro support.
- Custom runtime builds for apps with native modules (`runtime: "custom"`), with `tallo doctor` toolchain checks.
- Native module SDK (preview): Rust trait + TS binding codegen + capability declaration.
- Release CI template for app developers (GitHub Actions) producing signed artefacts on 3 OS runners.
- Docs: packaging, signing, distribution, troubleshooting.

### Exit criteria

- All reference apps produce installable, signed packages on all 3 OSes from CI.
- Installed apps start, run and uninstall cleanly on fresh VMs of each supported OS version.
- Installer sizes and cold start measured and published.

### 🚀 Beta (0.8)

- Feature set frozen for v1 except blockers.
- Public call for beta apps; showcase page.

---

## 11. Stage 8 — Hardening

### Scope

- Performance targets set from baselines and met (or explicitly waived with reasons):
  - cold start, first frame, idle CPU, memory for each reference app;
  - input-to-frame latency; 95th/99th percentile frame times while scrolling;
  - typing latency; bridge overhead per commit; build and Fast Refresh times.
- Reliability: long-running soak tests (24h), window open/close loops, resource leak detection, crash reporting (local, opt-in upload hooks), graceful GPU loss and fallback.
- Accessibility audit of every component on every OS; high contrast; text scaling 200%; reduced motion.
- Compatibility matrix finalised (OS versions, arch, GPU backends, distros, Wayland/X11).
- Security review: bridge fuzzing, dependency audit, unsafe-code review, capability bypass tests.
- Docs completeness pass; API reference generated and reviewed.

### Exit criteria

- No open P0/P1 bugs.
- Performance gates enforced in CI.
- Accessibility checklist passes on all platforms for all v1 components.

---

## 12. Stage 9 — Release candidates

- API freeze; public API report reviewed; deprecations removed or documented.
- RC builds weekly; beta apps upgraded and verified.
- Release notes, migration guide from 0.x, upgrade codemods.
- Support and triage process operational (issue SLAs, labels, maintainer rota if >1 maintainer).

Exit: two consecutive RCs with no release blockers.

---

## 13. Stage 10 — Desktop v1.0

### 13.1 v1 scope (summary)

Runtime, bridge, layout, styling, themes, text, images, scrolling, events, focus, text editing with IME, accessibility, core and application components, navigation, animation baseline, multi-window, native menus and dialogs, OS APIs with capabilities, CLI, templates, dev server with Fast Refresh, devtools, testing library, production builds, signed installers for Windows/macOS/Linux, documentation, examples, compatibility matrix.

### 13.2 Release checklist

**Framework**
- [ ] Public API frozen and documented (FRAMEWORK-SPEC + generated reference)
- [ ] Every component page meets §4.12
- [ ] Unsupported features and platform differences documented
- [ ] Versioning and deprecation policy published

**Quality**
- [ ] CI green on Windows, macOS, Linux (unit, fixtures, headless, platform, packaging)
- [ ] Performance gates pass
- [ ] Accessibility checklist passes on all OSes
- [ ] Bridge fuzzing clean; dependency and unsafe review complete
- [ ] No open release blockers

**Tooling**
- [ ] `create`, `dev`, `build`, `package`, `test`, `doctor`, `info`, `upgrade` tested on each OS
- [ ] Templates tested; devtools tested

**Docs**
- [ ] Install, quickstart, tutorial, guides (styling, layout, events, navigation, platform APIs, testing, packaging, accessibility, performance), troubleshooting, migration, known limitations

**Release assets**
- [ ] npm packages, crates, prebuilt runtimes, templates, docs site, examples, release notes, compatibility matrix, security policy

### 13.3 Launch

- Blog post with demo video and reference apps; honest comparison table; benchmark methodology.
- Show HN, r/rust, r/reactjs, This Week in Rust, JavaScript Weekly, Lobsters, Bluesky/X, dev.to.
- Conference talk submissions (Rust Nation UK, RustWeek, React Summit, App.js Conf).
- Sponsorship: GitHub Sponsors and Open Collective live; consider EU open-source grants (e.g. NLnet) and a foundation home once there are multiple maintainers.

---

## 14. Stage 11 — Post-v1 maintenance and health gate

### Priorities

1. Security fixes
2. Crashes and data loss
3. Platform regressions (new OS versions)
4. Layout/text/input/accessibility correctness
5. Packaging reliability
6. Performance regressions
7. Developer experience improvements
8. API gaps found by real apps
9. Scoped enhancements: rich text, Grid maturity, `NativeView`, `Presence`, sticky positioning, auto-update hook, more themes

### Health gate before any new target

Review and record (in an ADR) before starting Stage 12:

- Adoption: apps in production built by people outside the core team.
- Stability: defect trend, crash rate, time-to-fix for P1s.
- API maturity: breaking-change frequency since v1.
- Maintainer capacity: at least two regular maintainers besides the founder.
- Demand: evidence (issues, sponsors, surveys) for mobile vs web.
- Architecture fitness: portability constraints have held; headless backend proves the boundary.
- Competitive check: has another project already filled the gap better?

---

## 15. Stage 12 — Mobile feasibility (deferred)

- Validate JS engine on iOS (no JIT) and Android; startup and memory.
- `tallo-ios` / `tallo-android` POCs: surface, input (touch, gestures), IME/soft keyboard, safe areas, lifecycle, accessibility (VoiceOver iOS, TalkBack).
- Adapted components: menus → action sheets, dialogs → sheets, navigation transitions and back gesture.
- Project generation (Xcode/Gradle) with user-owned regions preserved; signing.
- Run the existing headless and fixture suites against mobile backends.
- Output: proof-of-concept app + separate mobile roadmap. No stable timeline until feasibility is proven.

## 16. Stage 13 — Web feasibility (deferred)

- `@tallo/web` DOM host renderer in TypeScript; style → CSS mapping from the spec tables.
- Run layout fixtures in headless browsers; document any parity gaps.
- Semantics → native HTML + ARIA; real `<input>` for text.
- Navigation ↔ URL; platform APIs mapped or `Unsupported`.
- Output: proof-of-concept + web compatibility matrix + separate roadmap.

---

## 17. Cross-stage practices

### 17.1 Definition of done (every feature)

- [ ] Behaviour and public API specified (FRAMEWORK-SPEC updated in same PR)
- [ ] Works on all platforms in its declared scope — **tested**, not assumed
- [ ] Unit + integration tests; layout fixtures where relevant
- [ ] Accessibility semantics and keyboard behaviour implemented and tested
- [ ] Errors handled with actionable messages
- [ ] Performance measured if on a hot path
- [ ] Docs and an example updated
- [ ] Portability constraints still green
- [ ] Reviewed for security and maintainability

### 17.2 Prioritisation when choosing the next task

1. Blockers to the current stage's exit criteria
2. Correctness (tree, layout, text, input, a11y)
3. Contributor experience (CI speed, docs for contributors, good first issues)
4. Developer workflow
5. Performance
6. Breadth (more components/APIs)
7. Future targets (only via constraints)

### 17.3 Scope rules

- No browser compatibility chasing; no arbitrary CSS.
- No mobile/web renderer code before the health gate.
- No "native" claims for drawn controls; no platform claims without CI.
- No new crate/package without a stated boundary reason.
- No feature additions during beta/RC except to fix blockers.

### 17.4 Community cadence (from Developer Preview onward)

- Releases: fortnightly `0.x` releases with Changesets/release-plz changelogs.
- Monthly public update (Discussions post): progress vs roadmap, help wanted.
- Triage twice weekly; first response on issues and PRs within 3 working days.
- Every merged PR from a new contributor gets a thank-you and a follow-up issue suggestion.

---

## 18. Milestone tracker

| Milestone | Demonstrable outcome | Public? |
|---|---|---|
| M0 Foundations | Repo, CI × 3 OS, POCs, ADRs | Private (or public, optional) |
| M1 Skeleton | React counter on 3 OSes + headless + screen reader | Private |
| M2 Core UI | Layout, text, styles, themes, images, scroll | **Developer Preview 0.1 — public** |
| M3 Interaction | Input, focus, IME, a11y, core controls | 0.2 |
| M4 DX | CLI, templates, Fast Refresh, devtools, testing | **Alpha 0.3** |
| M5 App components | Lists, overlays, navigation, forms, animation | 0.5 |
| M6 Platform APIs | Multi-window, menus, dialogs, OS APIs | 0.6 |
| M7 Packaging | Signed installers on 3 OSes | **Beta 0.8** |
| M8 Hardening | Perf, reliability, a11y audit, matrix | 0.9 |
| M9 RC | Frozen API, docs, gates | 1.0-rc |
| M10 v1.0 | Stable desktop framework | **1.0** |
| M11 Health gate | Decision on mobile/web | — |

---

## 19. Roadmap status rules

- This roadmap is a baseline; stages may be split or reordered when dependencies require, with the change recorded in the changelog of this file.
- Release gates are never bypassed to hit a date.
- Estimates are revised after Stage 0 and at each milestone.
- Mobile and web stay deferred until the Stage 11 health gate passes.

**First commitment: an excellent desktop v1. The cross-platform future guides the architecture; desktop quality and shipping discipline guide the work.**
