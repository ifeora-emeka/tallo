---
paths:
  - "packages/ui/src/**"
  - "packages/react/src/index.ts"
  - "packages/styles/src/**"
  - "packages/testing/src/**"
  - "packages/cli/src/**"
  - "protocol/**"
  - "docs/FRAMEWORK-SPEC.md"
  - "docs/spec/**"
---

# Public API rules

- `docs/FRAMEWORK-SPEC.md` (or `docs/spec/*.md`) is the source of truth. If code and spec disagree, stop and ask.
- Any public API change updates the spec, types, docs and at least one example in the same change, and the PR is labelled `public-api`.
- Every component states a portability class and has a §4.12 reference page before it counts as released.
- Naming: PascalCase noun components; `onPress`/`onChangeText`/`onValueChange` events; booleans without `is`.
- Every new style property gets desktop, CSS and mobile mappings in `docs/spec/style.md` (P3).
- No engine, crate or OS types in public signatures (P9).
- Interactive components ship with roles, names, states, keyboard behaviour and a semantics test.
- Ask before changing `protocol/tallo.idl` or any public type in `@tallo/ui`. Regenerate with `cargo xtask codegen` and never hand-edit generated files.
