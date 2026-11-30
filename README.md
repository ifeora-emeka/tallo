# Tallo

**Write React. Ship a real app. No browser inside.**

Tallo is a desktop-first UI framework. You write apps in React + TypeScript + JSX. A Rust runtime handles windows, layout, text, rendering, input, accessibility and OS integration, with no webview or browser engine. Windows, macOS and Linux come first. Mobile and web are planned as future renderers.

> **Status: Stage 0, pre-alpha.** There is no framework code yet. This repository contains the design documents and the project infrastructure. Nothing here is usable for building apps.

## Documents

| Document | Answers |
|---|---|
| [docs/VISION.md](./docs/VISION.md) | Why, for whom, scope and non-goals |
| [docs/ARCHITECTURE.md](./docs/ARCHITECTURE.md) | Layers, crates, threads, bridge, portability constraints |
| [docs/FRAMEWORK-SPEC.md](./docs/FRAMEWORK-SPEC.md) | The public API developers will write against |
| [docs/ROADMAP.md](./docs/ROADMAP.md) | Stages, exit criteria and release gates |
| [docs/decisions/](./docs/decisions/) | Architecture Decision Records |
| [docs/GOVERNANCE.md](./docs/GOVERNANCE.md) | How decisions are made |
| [.github/SECURITY.md](./.github/SECURITY.md) | Reporting vulnerabilities |
| [.github/CODE_OF_CONDUCT.md](./.github/CODE_OF_CONDUCT.md) | Community standards |
| [CONTRIBUTING.md](./CONTRIBUTING.md) | How to contribute (humans and agents: also [AGENTS.md](./AGENTS.md)) |

## Repository layout

- `crates/`: Rust workspace (Cargo). Framework crates arrive in Stage 1.
- `packages/`: JS packages (pnpm + [Turborepo](https://turborepo.dev)).
- `apps/`: runnable, unpublished apps such as devtools.
- `docs/`: design docs (vision, architecture, spec, roadmap), ADRs and, later, normative sub-specs and guides.
- `xtask/`: repository automation (`cargo xtask ci`, `cargo xtask check-layers`).
- `scripts/github-settings.sh`: one-time GitHub settings (labels, branch protection, security reporting).

## Development

Requirements: Rust (pinned in `rust-toolchain.toml`), Node 24 (`.nvmrc`), and pnpm via Corepack (`corepack enable`).

```bash
pnpm install
pnpm check        # lint, typecheck and test across the JS workspace (Turborepo)
cargo xtask ci    # Rust fmt, clippy, tests and layering checks
```

## Licence

Dual-licensed under [MIT](./LICENSE-MIT) or [Apache-2.0](./LICENSE-APACHE), at your option. Contributions are accepted under the same terms and must carry a DCO sign-off (see [CONTRIBUTING.md](./CONTRIBUTING.md)).
