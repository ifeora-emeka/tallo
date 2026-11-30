# Contributing to Tallo

Thanks for your interest. Tallo is in **Stage 0** (see [docs/ROADMAP.md](./docs/ROADMAP.md)), so the most useful contributions right now are reviews of the design documents and help with the risk prototypes.

## Before you start

- Read [docs/VISION.md](./docs/VISION.md) and the relevant parts of [docs/ARCHITECTURE.md](./docs/ARCHITECTURE.md) and [docs/FRAMEWORK-SPEC.md](./docs/FRAMEWORK-SPEC.md).
- For anything non-trivial, open an issue first so the approach can be agreed before you write code.
- Coding agents follow [CLAUDE.md](./CLAUDE.md), which is also the strictest statement of the house rules for humans.

## Setup

```bash
corepack enable
pnpm install
pnpm check
cargo xtask ci
```

## Workflow

1. Work on `dev` (the integration branch). Contributors without push access fork, branch from `dev`, and open PRs into `dev`. `main` only receives release PRs from `dev`.
2. Use [Conventional Commits](https://www.conventionalcommits.org/) for commits and PR titles, for example `feat(core): add flex wrap`.
3. **Sign off every commit** (Developer Certificate of Origin, <https://developercertificate.org/>): `git commit -s`. CI rejects PRs that contain unsigned commits.
4. Add a Changeset (`pnpm changeset`) for any change to a published npm package. Rust crates are versioned by release-plz.
5. Open a PR, fill in the template, and list the platforms you actually tested on.
6. PRs are squash-merged once CI is green on Windows, macOS and Linux and a maintainer approves.

## Rules that reviews enforce

- Dependencies point inward: core never imports a backend, and `@tallo/ui` never imports DOM, Node or OS modules.
- Don't claim untested platform support, and don't present stubs as finished work.
- Any public API change updates the spec in the same PR.
- New dependencies need a stated licence, size and reason.

## API review checklist (PRs labelled `public-api`)

- [ ] `docs/FRAMEWORK-SPEC.md` or `docs/spec/` updated
- [ ] Portability class stated (Portable / Adapted / Desktop / Platform / Experimental)
- [ ] Names follow §1.4 naming conventions
- [ ] Style properties have desktop, CSS and mobile mappings
- [ ] Accessibility semantics and keyboard behaviour defined
- [ ] No engine, crate or OS types exposed (P9)
- [ ] Example and docs updated

## Decisions

Foundational choices are recorded as ADRs in [docs/decisions/](./docs/decisions/). To propose one, copy `0000-template.md`.
