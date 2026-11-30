# Security Policy

## Supported versions

Tallo is pre-release (Stage 0). No version is supported for production use yet. Once `0.x` releases begin, the latest minor release receives security fixes.

## Reporting a vulnerability

**Do not open a public issue.** Report vulnerabilities privately through GitHub's [private vulnerability reporting](https://github.com/ifeora-emeka/tallo/security/advisories/new).

Please include the affected component (bridge, runtime, a specific crate or package), steps to reproduce, and the impact you expect. You can expect a first response within 5 working days. We coordinate disclosure with you and credit you unless you ask us not to.

## Scope

Areas of particular interest: the JS ↔ Rust bridge decoder, the capability manifest and its enforcement, file-access scoping, `unsafe` code in backend FFI modules, and supply-chain issues in dependencies.
