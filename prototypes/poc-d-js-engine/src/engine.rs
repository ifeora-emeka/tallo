//! The engine-neutral contract each candidate implements. Everything engine-specific
//! stays behind this trait, mirroring how `tallo-js` will hide the engine (P9).

use std::cell::RefCell;

pub const BRIDGE_JS: &str = include_str!("../js/bridge.js");

thread_local! {
    /// Batches handed to Rust by `__tallo_commit`, drained by the JS thread loop.
    pub static OUTBOX: RefCell<Vec<Vec<u8>>> = const { RefCell::new(Vec::new()) };
}

pub fn push_batch(bytes: Vec<u8>) {
    OUTBOX.with(|o| o.borrow_mut().push(bytes));
}

pub fn take_batches() -> Vec<Vec<u8>> {
    OUTBOX.with(|o| std::mem::take(&mut *o.borrow_mut()))
}

pub trait Engine {
    const NAME: &'static str;
    /// Creates the engine and evaluates the bridge script.
    fn boot() -> Result<Self, String>
    where
        Self: Sized;
    /// Runs `buildTree(rows)`; the resulting batch lands in [`OUTBOX`].
    fn build_tree(&mut self, rows: u32) -> Result<(), String>;
    /// Delivers one event to JS and returns the handler's counter.
    fn dispatch(&mut self, node_id: u32, event_type: u32) -> Result<u32, String>;
}
