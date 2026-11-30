//! The engine-neutral contract each candidate implements. Everything engine-specific
//! stays behind this trait, mirroring how `tallo-js` will hide the engine (P9).
//!
//! Host functions every engine installs before evaluating scripts:
//! - `__tallo_commit(buf: ArrayBuffer)`: hand one mutation batch to Rust.
//! - `__tallo_log(level: number, msg: string)`: console output.

use std::cell::RefCell;

pub const BRIDGE_JS: &str = include_str!("../js/bridge.js");

thread_local! {
    /// Batches handed to Rust by `__tallo_commit`, drained by the JS thread loop.
    static OUTBOX: RefCell<Vec<Vec<u8>>> = const { RefCell::new(Vec::new()) };
    static LOGS: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
}

pub fn push_batch(bytes: Vec<u8>) {
    OUTBOX.with(|o| o.borrow_mut().push(bytes));
}

pub fn take_batches() -> Vec<Vec<u8>> {
    OUTBOX.with(|o| std::mem::take(&mut *o.borrow_mut()))
}

pub fn push_log(level: u32, msg: String) {
    let tag = match level {
        2 => "warn",
        3 => "error",
        _ => "log",
    };
    LOGS.with(|l| l.borrow_mut().push(format!("[{tag}] {msg}")));
}

pub fn take_logs() -> Vec<String> {
    LOGS.with(|l| std::mem::take(&mut *l.borrow_mut()))
}

pub trait Engine {
    const NAME: &'static str;
    /// Creates the engine, installs host functions and evaluates `scripts` in order.
    fn boot(scripts: &[(&str, &str)]) -> Result<Self, String>
    where
        Self: Sized;
    /// Calls a global function with integer arguments; returns its result as u32 (0 if not a number).
    fn call(&mut self, name: &str, args: &[u32]) -> Result<u32, String>;
    /// Runs queued promise jobs / microtasks until none remain.
    fn run_jobs(&mut self) -> Result<(), String>;
}
