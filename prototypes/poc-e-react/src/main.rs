//! POC E (docs/ROADMAP.md §3.2): does `react-reconciler` mutation mode drive the Rust tree
//! with hooks, context, keys and StrictMode?
//!
//! Boots each engine with the bundled React app (js/ → dist/ via `pnpm bundle`), mounts it,
//! then plays a script of presses through the real bridge (Rust → JS event → React commit →
//! binary batch → Rust tree) and asserts the tree after each step. Also records the numbers
//! POC D could not: bundle eval, first render and update cost with real React.
//!
//! Single-threaded on purpose: POC D measured the cross-thread hop (~ms for 20k nodes);
//! here the harness needs the tree and the engine in lockstep to assert between steps.

use std::path::PathBuf;
use std::time::{Duration, Instant};

use poc_d_js_engine::engine::{Engine, take_batches, take_logs};
use poc_d_js_engine::protocol::{BatchStats, Prop, Tree};
#[cfg(feature = "quickjs")]
use poc_d_js_engine::quickjs;
#[cfg(feature = "v8")]
use poc_d_js_engine::v8_engine;

const RUNTIME_JS: &str = include_str!("../js/runtime.js");
const PRESSES: usize = 20;

struct Harness<E: Engine> {
    engine: E,
    tree: Tree,
    last: BatchStats,
}

impl<E: Engine> Harness<E> {
    /// Runs microtasks and timers until React is idle. Returns the JS time spent.
    fn pump(&mut self) -> Result<Duration, String> {
        let t = Instant::now();
        for _ in 0..100_000 {
            self.engine.run_jobs()?;
            if self.engine.call("__tallo_pending", &[])? == 0 {
                break;
            }
            self.engine.call("__tallo_tick", &[])?;
        }
        self.engine.run_jobs()?;
        Ok(t.elapsed())
    }

    /// Applies every batch JS produced (timed: real runtime work), then verifies the
    /// tree (untimed: harness-only work).
    fn apply_and_verify(&mut self) -> Result<Duration, String> {
        let t = Instant::now();
        let mut total = BatchStats::default();
        for bytes in take_batches() {
            let s = self
                .tree
                .apply(&bytes)
                .map_err(|e| format!("bad batch: {e:?}"))?;
            total.ops += s.ops;
            total.creates += s.creates;
            total.moves += s.moves;
            total.removes += s.removes;
            total.prop_sets += s.prop_sets;
            total.text_sets += s.text_sets;
            total.disposes += s.disposes;
        }
        let apply = t.elapsed();
        self.last = total;
        let leaks = self.tree.check_invariants()?;
        if leaks != 0 {
            return Err(format!(
                "{leaks} nodes are live but unreachable from a root (leak)"
            ));
        }
        Ok(apply)
    }

    fn id(&self, test_id: &str) -> Result<u32, String> {
        self.tree
            .find_by_prop("testID", test_id)
            .ok_or_else(|| format!("no node with testID={test_id}"))
    }

    fn text(&self, test_id: &str) -> Result<String, String> {
        Ok(self.tree.text_content(self.id(test_id)?))
    }

    /// Presses a node the way the runtime will: only if its event mask says JS listens.
    fn press(&mut self, test_id: &str) -> Result<Timing, String> {
        let id = self.id(test_id)?;
        let node = self.tree.node(id).ok_or("vanished")?;
        if node.event_mask & 1 == 0 {
            return Err(format!("{test_id} has no press handler in its event mask"));
        }
        let t = Instant::now();
        self.engine.call("__tallo_dispatch", &[id, 1])?;
        let js = t.elapsed() + self.pump()?;
        let apply = self.apply_and_verify()?;
        Ok(Timing { js, apply })
    }

    fn row_order(&self) -> Result<Vec<u32>, String> {
        Ok(self
            .tree
            .node(self.id("rows")?)
            .ok_or("rows vanished")?
            .children
            .clone())
    }
}

#[derive(Clone, Copy)]
struct Timing {
    js: Duration,
    apply: Duration,
}

impl Timing {
    fn total(self) -> Duration {
        self.js + self.apply
    }
}

fn check(cond: bool, what: &str) -> Result<(), String> {
    if cond {
        Ok(())
    } else {
        Err(format!("assertion failed: {what}"))
    }
}

struct Report {
    boot: Duration,
    rss_boot: Option<usize>,
    mount_js: Duration,
    mount_apply: Duration,
    mount_bytes: u32,
    nodes: usize,
    press_median: Duration,
    reverse: Timing,
    reverse_moves: usize,
    theme: Timing,
    rss_end: Option<usize>,
    warnings: Vec<String>,
}

fn rss() -> Option<usize> {
    memory_stats::memory_stats().map(|m| m.physical_mem)
}

fn scenario<E: Engine>(bundle: &str, rows: u32) -> Result<Report, String> {
    let mut step = "boot";
    scenario_inner::<E>(bundle, rows, &mut step).map_err(|e| format!("[step: {step}] {e}"))
}

fn scenario_inner<E: Engine>(
    bundle: &str,
    rows: u32,
    step: &mut &'static str,
) -> Result<Report, String> {
    let rss0 = rss();
    let t = Instant::now();
    let engine = E::boot(&[("runtime.js", RUNTIME_JS), ("app.js", bundle)])?;
    let boot = t.elapsed();
    let rss_boot = rss();
    let mut h = Harness {
        engine,
        tree: Tree::default(),
        last: BatchStats::default(),
    };

    *step = "first render";
    // 1. First render.
    let t = Instant::now();
    h.engine.call("__tallo_mount", &[rows])?;
    let mount_js = t.elapsed() + h.pump()?;
    let mount_apply = h.apply_and_verify()?;
    let mount_bytes = h.engine.call("__tallo_stat", &[1])?;
    check(h.text("count")? == "Count: 0", "initial count")?;
    check(h.text("themed")? == "Theme: light", "initial theme text")?;
    let themed = h.tree.node(h.id("themed")?).ok_or("themed")?;
    check(
        themed.props.get("color") == Some(&Prop::Str("#111111".into())),
        "light theme colour prop",
    )?;
    let order = h.row_order()?;
    check(order.len() == rows as usize, "all rows mounted")?;
    check(
        h.text("row-0")? == "Item 0 · élément",
        "UTF-16 → UTF-8 text survives the bridge",
    )?;

    *step = "counter";
    // 2. Counter: hooks + events. Each press is one Rust → JS → React → Rust round trip.
    let mut presses = Vec::with_capacity(PRESSES);
    for _ in 0..PRESSES {
        presses.push(h.press("increment")?.total());
    }
    check(
        h.text("count")? == format!("Count: {PRESSES}"),
        "counter after presses",
    )?;
    check(
        h.last.creates == 0 && h.last.text_sets == 1,
        "a press changes exactly one text node",
    )?;
    presses.sort();

    *step = "keyed reorder";
    // 3. Keyed reorder: same node ids, moved not recreated.
    let reverse = h.press("reverse")?;
    let reversed = h.row_order()?;
    let mut expected = order.clone();
    expected.reverse();
    check(
        reversed == expected,
        "keyed reverse keeps node identity and reverses order",
    )?;
    check(
        h.last.creates == 0 && h.last.disposes == 0,
        "reorder creates/disposes nothing",
    )?;
    let reverse_moves = h.last.moves;

    *step = "theme switch";
    // 4. Context: theme switch updates consumers; unrelated state survives.
    let theme = h.press("toggle-theme")?;
    check(h.text("themed")? == "Theme: dark", "dark theme text")?;
    let themed = h.tree.node(h.id("themed")?).ok_or("themed")?;
    check(
        themed.props.get("color") == Some(&Prop::Str("#eeeeee".into())),
        "dark theme colour prop",
    )?;
    check(
        h.text("count")? == format!("Count: {PRESSES}"),
        "counter state survives theme switch",
    )?;

    *step = "remove row";
    // 5. Removal disposes exactly the row's host instances (box, text, string).
    let before = h.tree.len();
    h.press("remove-first")?;
    check(
        h.last.disposes == 3 && h.tree.len() == before - 3,
        "removing a row disposes its 3 nodes",
    )?;
    check(
        h.row_order()?.len() == rows as usize - 1,
        "row count after removal",
    )?;

    *step = "unmount";
    // 6. Unmount releases everything except the root container.
    let nodes = h.tree.len();
    h.engine.call("__tallo_unmount", &[])?;
    h.pump()?;
    h.apply_and_verify()?;
    check(
        h.tree.len() == 1,
        "unmount disposes every node but the root",
    )?;

    let logs = take_logs();
    if let Some(err) = logs.iter().find(|l| l.starts_with("[error]")) {
        return Err(format!("JS reported an error: {err}"));
    }
    Ok(Report {
        boot,
        rss_boot: delta(rss0, rss_boot),
        mount_js,
        mount_apply,
        mount_bytes,
        nodes,
        press_median: presses[presses.len() / 2],
        reverse,
        reverse_moves,
        theme,
        rss_end: delta(rss0, rss()),
        warnings: logs,
    })
}

fn delta(before: Option<usize>, after: Option<usize>) -> Option<usize> {
    Some(after?.saturating_sub(before?))
}

fn ms(d: Duration) -> String {
    format!("{:.2} ms", d.as_secs_f64() * 1e3)
}

fn mib(b: Option<usize>) -> String {
    b.map_or("n/a".into(), |b| {
        format!("{:.1} MiB", b as f64 / 1_048_576.0)
    })
}

fn run<E: Engine + 'static>(rows: u32, failed: &mut bool) {
    let dist = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("dist");
    for mode in ["prod", "dev"] {
        let path = dist.join(format!("app.{mode}.js"));
        let Ok(bundle) = std::fs::read_to_string(&path) else {
            eprintln!(
                "error: {} missing; run `pnpm install && pnpm bundle` in poc-e-react first",
                path.display()
            );
            *failed = true;
            return;
        };
        // Fresh thread per run: engines keep thread-local state, like the real JS thread.
        let result = std::thread::Builder::new()
            .stack_size(64 * 1024 * 1024)
            .spawn(move || scenario::<E>(&bundle, rows))
            .map_err(|e| e.to_string())
            .and_then(|h| h.join().map_err(|_| "JS thread panicked".to_string()))
            .and_then(|r| r);
        match result {
            Ok(r) => {
                println!(
                    "| {} | {mode} | {} | {} | {} | {} | {:.0} KiB | {} | {:.2} ms | {} JS + {} Rust ({} moves) | {} JS + {} Rust | {} |",
                    E::NAME,
                    ms(r.boot),
                    mib(r.rss_boot),
                    ms(r.mount_js),
                    ms(r.mount_apply),
                    r.mount_bytes as f64 / 1024.0,
                    r.nodes,
                    r.press_median.as_secs_f64() * 1e3,
                    ms(r.reverse.js),
                    ms(r.reverse.apply),
                    r.reverse_moves,
                    ms(r.theme.js),
                    ms(r.theme.apply),
                    mib(r.rss_end),
                );
                for w in r.warnings {
                    eprintln!("  {} {mode}: {w}", E::NAME);
                }
            }
            Err(e) => {
                eprintln!("FAIL {} {mode}: {e}", E::NAME);
                *failed = true;
            }
        }
    }
}

fn main() {
    let rows: u32 = std::env::args()
        .skip_while(|a| a != "--rows")
        .nth(1)
        .and_then(|s| s.parse().ok())
        .unwrap_or(1000);
    println!(
        "POC E — React 19.3 + react-reconciler 0.34, {rows} keyed rows, all assertions passed for listed rows"
    );
    println!("OS: {} {}\n", std::env::consts::OS, std::env::consts::ARCH);
    println!(
        "| Engine | Build | Boot + bundle eval | RSS after boot | First render (JS) | Apply (Rust) | Batch | Nodes | Press round trip (median of {PRESSES}) | Reverse {rows} | Theme switch | RSS after run |"
    );
    println!("|---|---|---|---|---|---|---|---|---|---|---|---|");
    let mut failed = false;
    #[cfg(feature = "quickjs")]
    run::<quickjs::QuickJs>(rows, &mut failed);
    #[cfg(feature = "v8")]
    run::<v8_engine::V8>(rows, &mut failed);
    if failed {
        std::process::exit(1);
    }
}
