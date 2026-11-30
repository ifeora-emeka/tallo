//! POC D (docs/ROADMAP.md §3.2): JS engine and bridge cost.
//!
//! Each candidate runs on a dedicated "JS thread" (ARCHITECTURE §4.1). It boots,
//! encodes a commit that creates a list of rows, and ships the bytes to the
//! "main thread" over a channel, where Rust decodes and validates them. Rust then
//! delivers press events back into JS handlers. Throwaway code, not product code.

mod engine;
mod protocol;
#[cfg(feature = "quickjs")]
mod quickjs;
#[cfg(feature = "v8")]
mod v8_engine;

use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

use engine::{Engine, take_batches};
use protocol::Tree;

const ROWS: u32 = 10_000;
const RUNS: usize = 7;
const EVENTS: u32 = 10_000;

struct Report {
    engine: &'static str,
    boot: Duration,
    rss_after_boot: Option<usize>,
    encode: Duration,
    transfer_decode: Duration,
    batch_bytes: usize,
    nodes: usize,
    event_round_trip: Duration,
    rss_peak: Option<usize>,
}

fn rss() -> Option<usize> {
    memory_stats::memory_stats().map(|m| m.physical_mem)
}

fn median(mut v: Vec<Duration>) -> Duration {
    v.sort();
    v[v.len() / 2]
}

fn bench<E: Engine>() -> Result<Report, String> {
    let rss_before = rss();
    let (tx, rx) = mpsc::channel::<(Vec<u8>, Instant)>();

    // JS thread: owns the engine for its whole life, like tallo-js will.
    let js = thread::spawn(move || -> Result<_, String> {
        let t = Instant::now();
        let mut engine = E::boot()?;
        let boot = t.elapsed();
        let rss_after_boot = rss();

        let mut encode = Vec::with_capacity(RUNS);
        for _ in 0..RUNS {
            let t = Instant::now();
            engine.build_tree(ROWS)?;
            let batches = take_batches();
            encode.push(t.elapsed());
            for b in batches {
                tx.send((b, Instant::now())).map_err(|e| e.to_string())?;
            }
        }
        drop(tx);

        // Event delivery Rust -> JS handler; ids 2, 4, 6... are rows from the first commit.
        let t = Instant::now();
        let mut count = 0;
        for i in 0..EVENTS {
            count = engine.dispatch(2 + 2 * (i % ROWS), 1)?;
        }
        let events = t.elapsed();
        if count != EVENTS {
            return Err(format!(
                "{}: expected {EVENTS} presses, JS counted {count}",
                E::NAME
            ));
        }
        Ok((boot, rss_after_boot, median(encode), events, rss()))
    });

    // Main thread: receive and apply each commit to a fresh tree.
    let mut decode = Vec::with_capacity(RUNS);
    let (mut batch_bytes, mut nodes) = (0, 0);
    for (run, (bytes, sent)) in rx.into_iter().enumerate() {
        let mut tree = Tree::default();
        tree.apply(&bytes)
            .map_err(|e| format!("decode failed: {e:?}"))?;
        decode.push(sent.elapsed());
        // Each commit's root id is the first id it allocates.
        let root = 1 + run as u32 * (2 * ROWS + 1);
        if !tree.is_list_of(root, ROWS as usize) {
            return Err(format!(
                "{}: commit {run} decoded to the wrong tree",
                E::NAME
            ));
        }
        batch_bytes = bytes.len();
        nodes = tree.len();
    }
    let (boot, rss_after_boot, encode, events, rss_end) =
        js.join().map_err(|_| "JS thread panicked".to_string())??;

    let delta = |after: Option<usize>| Some(after?.saturating_sub(rss_before?));
    Ok(Report {
        engine: E::NAME,
        boot,
        rss_after_boot: delta(rss_after_boot),
        encode,
        transfer_decode: median(decode),
        batch_bytes,
        nodes,
        event_round_trip: events / EVENTS,
        rss_peak: delta(rss_end),
    })
}

fn ms(d: Duration) -> String {
    format!("{:.2} ms", d.as_secs_f64() * 1e3)
}

fn mib(b: Option<usize>) -> String {
    b.map_or("n/a".into(), |b| {
        format!("{:.1} MiB", b as f64 / 1_048_576.0)
    })
}

// Entries are cfg-gated per engine feature, so they can't be a single `vec![]`.
#[allow(clippy::vec_init_then_push)]
fn main() {
    let mut reports = Vec::new();
    #[cfg(feature = "quickjs")]
    reports.push(bench::<quickjs::QuickJs>());
    #[cfg(feature = "v8")]
    reports.push(bench::<v8_engine::V8>());

    println!("POC D — {ROWS} rows per commit (median of {RUNS}), {EVENTS} events");
    println!("OS: {} {}\n", std::env::consts::OS, std::env::consts::ARCH);
    println!(
        "| Engine | Boot + bridge eval | RSS after boot | Encode {ROWS} rows (JS) | Transfer + decode (Rust) | Batch size | Nodes | Event round trip | RSS after run |"
    );
    println!("|---|---|---|---|---|---|---|---|---|");
    let mut failed = false;
    for r in reports {
        match r {
            Ok(r) => println!(
                "| {} | {} | {} | {} | {} | {:.0} KiB | {} | {:.2} µs | {} |",
                r.engine,
                ms(r.boot),
                mib(r.rss_after_boot),
                ms(r.encode),
                ms(r.transfer_decode),
                r.batch_bytes as f64 / 1024.0,
                r.nodes,
                r.event_round_trip.as_secs_f64() * 1e6,
                mib(r.rss_peak),
            ),
            Err(e) => {
                eprintln!("error: {e}");
                failed = true;
            }
        }
    }
    if failed {
        std::process::exit(1);
    }
}
