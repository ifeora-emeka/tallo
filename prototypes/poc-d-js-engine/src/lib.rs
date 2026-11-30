//! Shared POC runtime pieces: engine adapters and the mutation protocol.
//! Used by POC D (engine/bridge benchmark) and POC E (React host renderer).
//! Throwaway prototype code (docs/ROADMAP.md §3.2), not product code.

pub mod engine;
pub mod protocol;
#[cfg(feature = "quickjs")]
pub mod quickjs;
#[cfg(feature = "v8")]
pub mod v8_engine;
