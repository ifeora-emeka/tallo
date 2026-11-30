# AGENTS.md

Instructions for all coding agents working in the Tallo repository live in **[CLAUDE.md](./CLAUDE.md)**. Read it fully before making changes; it contains the commands, non-negotiable rules, audit loop and definition of done.

The JS side is a pnpm + Turborepo monorepo (`apps/`, `packages/`, `turbo.json`); the Rust side is a Cargo workspace (`crates/`). Run `pnpm check` before reporting done.

Path-specific rules are in `.claude/rules/` (Rust, TypeScript, platform backends, public API) — read the ones matching the files you touch. The deep review checklist is `.claude/skills/audit/SKILL.md`.
