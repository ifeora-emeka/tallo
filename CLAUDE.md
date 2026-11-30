# CLAUDE.md — Tallo

Tallo is a desktop-first UI framework. Apps are written in React + TypeScript + JSX; a Rust runtime owns windows, layout (Taffy), text (Parley), rendering (wgpu + Vello), input, accessibility (AccessKit) and OS integration. No browser or webview. Desktop (Windows, macOS, Linux) ships first; mobile and web are future renderers protected by architecture rules, not by code.

## Source of truth (read the relevant one before changing behaviour)

Design and planning docs live in `docs/`; read them there rather than relying on memory or this summary.


- `docs/VISION.md` — why, scope, non-goals. `docs/ARCHITECTURE.md` — layers, threads, bridge, constraints P1–P9 (§17).
- `docs/FRAMEWORK-SPEC.md` + `docs/spec/*.md` — the public API. If code and spec disagree, stop and ask.
- `docs/ROADMAP.md` — current stage and its exit criteria. Don't build work from a later stage.
- `docs/decisions/` — ADRs. Don't reverse an accepted ADR without writing a new one.
- `docs/GOVERNANCE.md`, `.github/SECURITY.md`, `.github/CODE_OF_CONDUCT.md`, `CONTRIBUTING.md` — process and policy.

## Commands

- `pnpm install` — install JS deps (pnpm only; never npm or yarn). The JS side is a **Turborepo** monorepo (`turbo.json`).
- `pnpm check` — **full local gate** (`turbo run lint check-types test`, plus Rust + layering once `crates/` exists). Run before reporting done.
- `cargo nextest run -p <crate>` — fast Rust tests for one crate
- `cargo clippy --workspace --all-targets -- -D warnings`
- `cargo fmt --all` / `pnpm format` (Prettier) / `pnpm lint` (`turbo run lint`, ESLint via `@repo/eslint-config`)
- `pnpm -F <package> test` or `pnpm turbo run test --filter=<package>` — tests for one package; `pnpm typecheck` — `turbo run check-types` (`tsc --noEmit`) everywhere
- `cargo xtask check-layers` — Rust portability/dependency-direction rules (P1); `pnpm check:deps` — dependency-cruiser layering for JS (P2)
- `cargo xtask ci` — Rust half of the gate (fmt, clippy, tests, layers)
- `cargo xtask codegen` — regenerate the bridge protocol from `protocol/tallo.idl` (never hand-edit generated files)
- `cargo run -p tallo-runtime --example counter` — run an example on this OS
- `pnpm test:headless` — React app → runtime tree on the headless backend (no window, no GPU)

Prefer single-crate/single-package commands while iterating; run `pnpm check` once at the end.

## Repo map

- `crates/tallo-core` — tree, style, layout, text, events, focus, a11y model, scene. **No OS, GPU or JS-engine deps.**
- `crates/tallo-platform` — backend traits and capability model. No platform code.
- `crates/tallo-desktop` — the only crate allowed to touch winit/muda/rfd/arboard/OS APIs.
- `crates/tallo-render`, `tallo-js` (engine + bridge), `tallo-runtime` (wires it up), `tallo-test` (headless backend).
- `packages/ui` (`@tallo/ui`, public components), `react` (host renderer), `protocol` (generated), `styles`, `cli`, `testing`; internal `eslint-config` and `typescript-config` (`@repo/*`, private).
- `apps/` — runnable, unpublished apps (`devtools`). No web or Next.js apps.
- `turbo.json` — task graph; every JS package exposes `build`, `lint`, `check-types`, `test`.
- `tests/layout/*.json` — layout fixtures; `examples/` — runnable apps that double as integration tests.

Path-specific rules load automatically from `.claude/rules/` (Rust, TypeScript, platform backends, public API).

## Non-negotiable rules

1. **Dependencies point inward.** Core never imports a backend; `@tallo/ui` never imports DOM, Node or OS modules. If you need to break this, stop and ask.
2. **No browser assumptions.** No `document`, `window`, `react-dom`, HTML intrinsic elements or CSS strings in framework code.
3. **Don't claim what you didn't test.** Never say a platform works unless you ran it there or CI did. Say "untested on macOS/Windows" plainly.
4. **No fake completeness.** No stubs, `todo!()`, `unimplemented!()`, skipped tests or placeholder UI presented as done. If something is partial, say so in the report and open a follow-up.
5. **Never weaken a check to go green.** Don't delete or `#[ignore]` failing tests, loosen clippy/ESLint/TypeScript rules, add `// @ts-ignore`, `as any`, or `#[allow(...)]` without a comment explaining why and the user's approval.
6. **Public API changes update the spec in the same change** (`docs/FRAMEWORK-SPEC.md` or `docs/spec/`), plus types, docs and an example.
7. **Every new style property needs desktop, CSS and mobile mappings** in `docs/spec/style.md` (P3).
8. **"Native" means OS surfaces only.** Never describe framework-drawn controls as native widgets in code, docs or comments.
9. **Accessibility is part of the feature.** New or changed interactive components need roles, names, states, keyboard behaviour and a semantics test.
10. **`unsafe` only in backend FFI modules,** each block with a `// SAFETY:` comment stating the invariant.
11. **Never block the main thread or the JS thread** on I/O or on each other. Cross-thread work is messages/promises.
12. **Secrets:** never read `.env*`, signing certificates or credentials; never print tokens in logs or tests.

## Working with the project owner

The owner is not a technical person. When a decision is theirs (product direction, trade-offs, dependencies, anything in "Ask before you" below):

- **Ask instead of guessing.** If something is unclear or open, ask before acting.
- **Plain language.** Explain each option in a sentence a non-developer can follow: what it means for the product, cost and risk. No unexplained jargon.
- **Always recommend.** Put your recommended option first, mark it "(Recommended)", and say why in one line.
- **Few, batched questions.** Group related questions and ask them together. Don't ask about things you can decide safely yourself; decide, then mention what you chose.
- **Steps they must do themselves** (GitHub settings, testing on their machines): give exact, copy-paste instructions.

## Ask before you

- Add or upgrade a dependency (Rust or npm) — state licence, size and why existing deps don't cover it.
- Create a new crate or package, or move code across crate boundaries.
- Change `protocol/tallo.idl`, a public type in `@tallo/ui`, or an accepted ADR.
- Make an architectural choice the docs leave open (write an ADR draft instead of deciding silently).
- Delete files, rewrite git history, or touch CI workflows and release config.

## How to work

1. **Explore** — read the relevant spec section, ADR and existing code/tests. Find the stage in `docs/ROADMAP.md`.
2. **Plan** — for anything over ~30 lines or touching more than one crate/package, write a short plan (files, approach, tests, risks) and share it before coding.
3. **Test first where practical** — write the failing test or layout fixture, then implement.
4. **Implement** — small, focused diffs; match surrounding style; no drive-by refactors.
5. **Audit loop** — below. Not optional.
6. **Report** — template at the end.

## Audit loop

Run after implementing, before reporting. Repeat until a pass finds nothing, **max 3 passes**; if issues remain after 3, stop and report them as blockers rather than looping.

1. **Verify mechanically** — run the narrow tests, then `pnpm check`. Read failures fully; fix root causes, not symptoms.
2. **Re-read the diff as a reviewer** (`git diff`), checking:
   - Does it do what was asked — nothing more, nothing missing?
   - Spec conformance: names, defaults, types match `docs/FRAMEWORK-SPEC.md`.
   - Layering (rule 1) and portability (P1–P9) still hold.
   - Errors: actionable messages; no panics/unwraps on input that can come from JS, files or the OS.
   - Lifecycle: every created node/resource/subscription is disposed; no leaks across reloads.
   - Threads: nothing UI-related off the main thread; nothing blocking.
   - Accessibility and keyboard behaviour for anything interactive.
   - Tests cover the change, including one edge or failure case; tests would fail without the fix.
   - Docs, examples and types updated; no stale comments or dead code left behind.
3. **Try to break it** — think of 2–3 hostile inputs or sequences (empty, huge, rapid repeat, unmount mid-operation, RTL/CJK text, scale change) and test or reason through them.
4. **Fix and loop** — if anything was found, fix it and go back to step 1.

For deeper reviews run `/audit` (`.claude/skills/audit/`). For high-risk changes (bridge, text editing, unsafe, public API), suggest a review by a fresh subagent that hasn't seen the implementation.

## Definition of done

A change is done only when all applicable items hold:

- [ ] Behaviour matches the spec; spec updated in the same change if the public API moved
- [ ] `pnpm check` passes locally (state the OS you ran it on)
- [ ] New/changed behaviour has tests that fail without the change; layout changes have fixtures
- [ ] Headless integration test updated if the React ↔ runtime path changed
- [ ] Accessibility semantics and keyboard behaviour implemented and tested (interactive code)
- [ ] Errors are handled with clear messages; no new `unwrap()`/`expect()` on external input
- [ ] Docs and at least one example reflect the change; public items have doc comments
- [ ] Hot-path changes have a benchmark run before/after, numbers in the report
- [ ] No layering violations; no new warnings; no new dependencies without approval
- [ ] The audit loop finished clean (or remaining issues are reported as blockers)
- [ ] Platform coverage stated honestly: which OSes ran it, which rely on CI, which are untested

## Code conventions (short — details in `.claude/rules/`)

- Rust: edition 2024, `thiserror` for library errors, no `anyhow` in library crates, `tracing` for logs, no `println!`.
- TypeScript: strict mode, ESM only, no default exports in packages, named exports with explicit types for public APIs.
- Naming: components PascalCase nouns; events `onPress`/`onChangeText`/`onValueChange`; booleans without `is`.
- Comments explain *why* or invariants, not *what*. No commented-out code.

## Git and PRs

- **All work happens on `dev`.** Commit and push to `dev`; never commit to `main` or create other branches. `main` only receives PRs from `dev`, opened by a maintainer.
- Conventional Commits (`feat(core): add flex wrap`). Every commit has a DCO `Signed-off-by:` line (`git commit -s`).
- Add a Changeset (`pnpm changeset`) for npm package changes; release-plz handles crates.
- One logical change per PR; fill in the PR template including "Platforms actually tested".
- Only commit or push when the user asks.

## Gotchas

- macOS requires all windowing/AppKit calls on the main thread; winit enforces it — don't spawn UI work elsewhere.
- Text offsets: Rust stores UTF-8 byte offsets; JS-facing APIs use UTF-16 code units. Convert at the bridge, never in components.
- Linux has Wayland **and** X11; test window and IME changes on both (`WAYLAND_DISPLAY=` forces X11).
- JS event handlers are async relative to the runtime: DOM-style synchronous `preventDefault()` cannot work. Use the declarative props in FRAMEWORK-SPEC §8.4.
- Taffy defaults differ from Tallo's (`flexDirection: column`, `flexShrink: 1`); always go through `tallo-core::style`, never set Taffy styles directly.
- Turborepo caches task outputs: declare new outputs/inputs in `turbo.json` or cached results go stale. Don't enable remote caching in CI config without asking.
- Generated files (`packages/protocol/src/gen/`, `crates/tallo-core/src/protocol/gen/`) are overwritten by `cargo xtask codegen`.

## Task report template

```
Summary: what changed and why (1–3 sentences)
Files/areas: crates and packages touched
Spec/ADR: sections updated or "none"
Validation: commands run + results, OS used
Platforms: tested on … / relies on CI for … / untested on …
Audit loop: passes run, issues found and fixed
Limitations & follow-ups: anything partial, risky or deferred
```

## Compact instructions

When compacting, keep: the current task and its acceptance criteria, files changed so far, failing tests and their errors, decisions made with the user, and remaining audit-loop findings. Drop exploratory file dumps and resolved errors.

## Maintaining this file

Keep it under 200 lines. Add a rule only after a real mistake or repeated correction; prefer moving detail into `.claude/rules/` (path-scoped) or skills. Anything that must happen every time (formatting, secret protection) belongs in hooks or settings, not here.
