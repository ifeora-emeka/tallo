# ADR-0002: React integration

| | |
|---|---|
| **Status** | Proposed: POC E passes on Windows, macOS and Linux (CI) with all three engine configurations |
| **Date** | 2026-11-30 |
| **Deciders** | @ifeora-emeka |
| **Stage 0 POC** | [prototypes/poc-e-react](../../prototypes/poc-e-react/) |

## Context

Apps are written in React (VISION principle 3), but there's no DOM. React has to drive a Rust-owned runtime tree across the JS ⇄ Rust bridge (ARCHITECTURE §7, §11).

## Options considered

1. **Custom host renderer via `react-reconciler`, mutation mode.** The reconciler calls host methods that we encode into one batch per commit. This is what React Native and react-three-fiber do.
2. **Persistent mode** (immutable host trees, React Native Fabric). It gives structural sharing, but every update clones host instances, and the bridge would carry whole child sets.
3. **Our own reconciler or a React fork.** Full control, but an enormous maintenance burden, and we'd lose React's semantics guarantees.

## Decision (proposed)

Option 1, as prototyped:

- One mutation batch per React commit, flushed in `resetAfterCommit`. Node ids are allocated in JS.
- Only changed, serialisable props cross the bridge. Event handlers stay in JS, and only an event mask crosses.
- Disposal is driven by `removeChild` → `RemoveChild` + recursive `Dispose` in the same batch. `detachDeletedInstance` only does JS-side cleanup, because it runs after the batch is flushed, runs twice per instance, and skips text instances.
- Events are dispatched at discrete priority, followed by `flushSyncWork()`.
- `react-reconciler` is pinned to an exact version (0.34.0 with React 19.3.1 in the POC), and every upgrade goes through a compatibility suite. React 19 reads about 45 host-config members, many of them undocumented in the README.

## Consequences

- Hooks, context, keys, StrictMode, and both production and development builds work unchanged (POC E).
- Keyed reorders of very long lists are O(n²) inside React's commit (`getHostSibling`). Large collections must use the virtualised `List`.
- Host-config changes between React versions are the main maintenance risk; keep the host config isolated in `@tallo/react`.

## Reconsideration triggers

React removing or restricting `react-reconciler`; a React major that breaks the mutation-mode contract; or bridge cost per commit exceeding JS render cost on reference hardware.
