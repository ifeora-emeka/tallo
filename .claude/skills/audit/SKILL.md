---
name: audit
description: Deep review of the current diff against Tallo's spec, layering, portability, accessibility, lifecycle and threading rules. Use before reporting a non-trivial change as done, or when asked to /audit.
---

# Tallo audit

Review `git diff main...HEAD` (plus uncommitted changes) as a strict reviewer who did not write the code. Report findings ranked by severity, each with file:line, the rule broken and a concrete fix. Say "no findings" only after every section has been checked.

## 1. Mechanical gates
- [ ] `pnpm check`, `pnpm check:deps` and `cargo xtask ci` pass; note the OS they ran on.
- [ ] No new warnings; no checks weakened (`#[ignore]`, `@ts-ignore`, `as any`, loosened lint config).

## 2. Scope and spec
- [ ] Does exactly what was asked, nothing more and nothing missing.
- [ ] Names, defaults and types match `docs/FRAMEWORK-SPEC.md` / `docs/spec/`; spec updated if the public API moved.
- [ ] Work belongs to the current ROADMAP stage.
- [ ] No reversal of an accepted ADR without a new ADR.

## 3. Layering and portability (ARCHITECTURE §17)
- [ ] P1: core crates have no OS/GPU/JS-engine deps. P2: `@tallo/ui` has no Node/DOM/OS imports.
- [ ] P3: new style properties have desktop/CSS/mobile mappings. P7: no OS-name checks for behaviour.
- [ ] P9: no engine, crate or OS types in public APIs.
- [ ] Dependencies point inward; no new deps without approval.

## 4. Correctness and robustness
- [ ] No `unwrap`/`expect`/panic on input from JS, files or the OS; errors are actionable.
- [ ] Every node, resource and subscription is disposed exactly once; nothing leaks across reloads.
- [ ] Nothing blocks the main or JS thread; UI work stays on the main thread.
- [ ] UTF-8 ↔ UTF-16 conversion happens only at the bridge.
- [ ] `unsafe` only in backend FFI, each block with a `// SAFETY:` invariant.

## 5. Accessibility and input
- [ ] Interactive code has role, name, states, keyboard behaviour and a semantics test.
- [ ] Focus order, focus-visible and focus restore are correct.

## 6. Tests and docs
- [ ] Tests fail without the change and cover at least one edge or failure case; layout changes have fixtures.
- [ ] Headless integration test updated if the React ↔ runtime path changed.
- [ ] Docs, examples and doc comments updated; no dead code, stale comments or placeholder presented as done.

## 7. Try to break it
Pick 2–3 hostile inputs or sequences (empty, huge, rapid repeat, unmount mid-operation, RTL/CJK, scale change, Wayland vs X11) and test or reason through each.

## 8. Honesty
- [ ] Platform coverage stated accurately: ran on / CI only / untested.
