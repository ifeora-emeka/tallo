---
paths:
  - "packages/**/*.{ts,tsx}"
  - "apps/**/*.{ts,tsx}"
  - "examples/**/*.{ts,tsx}"
  - "**/package.json"
  - "turbo.json"
---

# TypeScript rules

- Strict mode, ESM only. Extend `@repo/typescript-config` (`base.json` or `react-library.json`), whose `lib` is `es2022` with no DOM. Never add `"DOM"` to `lib`.
- No default exports in packages. Public APIs are named exports with explicit types.
- No `document`, `window`, `localStorage`, `react-dom`, HTML intrinsic elements (`div`, `span`) or CSS strings in framework code.
- `@tallo/ui` imports no Node built-ins and imports `@tallo/react` only through its public entry (`.dependency-cruiser.cjs`).
- No `// @ts-ignore`, `as any` or eslint-disable without a comment explaining why and the user's approval.
- Every package defines the standard Turborepo tasks it supports (`build`, `lint`, `check-types`, `test`). Declare new build outputs in `turbo.json` so caching stays correct.
- pnpm only. Internal deps use `workspace:*`. Adding a dependency needs approval (licence, size, reason).
- Before reporting: `pnpm -F <package> test`, `pnpm -F <package> check-types`, then `pnpm check` and `pnpm check:deps`.
