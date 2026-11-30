//! POC C (docs/ROADMAP.md §3.2): does Taffy cover the style spec's flex rules with Tallo's
//! defaults? Runs every JSON fixture in `fixtures/` (tree + styles + viewport → expected
//! rects) and reports mismatches. Pass condition: 30+ fixtures pass.
//!
//! Fixtures are engine-neutral on purpose: the same files will check the future web
//! renderer's CSS mapping (ARCHITECTURE §9.2). Text uses a deterministic stand-in measure
//! (8 lp per character, 16 lp per line, wraps at spaces) so results are identical on every
//! OS; real text shaping is POC B.
//!
//! `cargo run -p poc-c-layout` runs all; `-- --print <name>` dumps a fixture's actual layout.
//! Throwaway prototype code, not product code.

mod style;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde_json::Value;
use taffy::prelude::*;
use taffy::style::Direction;

const CHAR_W: f32 = 8.0;
const LINE_H: f32 = 16.0;
const EPS: f32 = 0.01;

/// Stand-in text measure: greedy word wrap at spaces.
fn measure_text(
    text: &str,
    known: Size<Option<f32>>,
    available: Size<AvailableSpace>,
) -> Size<f32> {
    let words: Vec<f32> = text
        .split(' ')
        .map(|w| w.chars().count() as f32 * CHAR_W)
        .collect();
    let single_line: f32 =
        words.iter().sum::<f32>() + (words.len().saturating_sub(1)) as f32 * CHAR_W;
    let longest = words.iter().copied().fold(0.0, f32::max);
    let max_w = match (known.width, available.width) {
        (Some(w), _) => w,
        (None, AvailableSpace::Definite(w)) => w.min(single_line),
        (None, AvailableSpace::MinContent) => longest,
        (None, AvailableSpace::MaxContent) => single_line,
    };
    let (mut lines, mut line, mut widest) = (1u32, 0.0f32, 0.0f32);
    for (i, w) in words.iter().enumerate() {
        let next = if line == 0.0 && i == 0 {
            *w
        } else {
            line + CHAR_W + w
        };
        if i > 0 && next > max_w + EPS {
            widest = widest.max(line);
            lines += 1;
            line = *w;
        } else {
            line = next;
        }
    }
    widest = widest.max(line);
    Size {
        width: known.width.unwrap_or(widest),
        height: known.height.unwrap_or(lines as f32 * LINE_H),
    }
}

struct Built {
    tree: TaffyTree<String>,
    root: NodeId,
    ids: Vec<(String, NodeId)>,
}

fn build(
    node: &Value,
    tree: &mut TaffyTree<String>,
    parent_dir: Direction,
    ids: &mut Vec<(String, NodeId)>,
) -> Result<NodeId, String> {
    let id = node
        .get("id")
        .and_then(Value::as_str)
        .ok_or("every node needs a string \"id\"")?
        .to_string();
    let empty = serde_json::Map::new();
    let style_json = node
        .get("style")
        .and_then(Value::as_object)
        .unwrap_or(&empty);
    let text = node.get("text").and_then(Value::as_str);
    let (style, dir) = style::to_taffy(style_json, parent_dir, text.is_some())
        .map_err(|e| format!("node {id:?}: {e}"))?;
    let n = match text {
        Some(t) => tree.new_leaf_with_context(style, t.to_string()),
        None => {
            let mut kids = Vec::new();
            for c in node
                .get("children")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
            {
                kids.push(build(c, tree, dir, ids)?);
            }
            tree.new_with_children(style, &kids)
        }
    }
    .map_err(|e| format!("node {id:?}: {e}"))?;
    if ids.iter().any(|(i, _)| *i == id) {
        return Err(format!("duplicate node id {id:?}"));
    }
    ids.push((id, n));
    Ok(n)
}

fn load(path: &Path) -> Result<(Value, Built), String> {
    let src = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let fx: Value =
        serde_json::from_str(&src).map_err(|e| format!("{}: invalid JSON: {e}", path.display()))?;
    let vw = fx
        .pointer("/viewport/width")
        .and_then(Value::as_f64)
        .ok_or("viewport.width missing")? as f32;
    let vh = fx
        .pointer("/viewport/height")
        .and_then(Value::as_f64)
        .ok_or("viewport.height missing")? as f32;
    let mut tree = TaffyTree::<String>::new();
    // Logical pixels stay fractional; snapping to device pixels happens at paint time,
    // after the scale factor is applied (Taffy's default rounding would round lp).
    tree.disable_rounding();
    let mut ids = Vec::new();
    let root = build(
        fx.get("tree").ok_or("tree missing")?,
        &mut tree,
        Direction::Ltr,
        &mut ids,
    )?;
    // The root is the window's content area.
    let mut root_style = tree.style(root).map_err(|e| e.to_string())?.clone();
    root_style.size = Size {
        width: Dimension::length(vw),
        height: Dimension::length(vh),
    };
    tree.set_style(root, root_style)
        .map_err(|e| e.to_string())?;
    tree.compute_layout_with_measure(
        root,
        Size {
            width: AvailableSpace::Definite(vw),
            height: AvailableSpace::Definite(vh),
        },
        |inputs, _id, ctx, style| {
            taffy::compute_leaf_layout(
                inputs,
                style,
                |_, _| 0.0,
                |known, available| match &ctx {
                    Some(text) => measure_text(text, known, available),
                    None => Size::ZERO,
                },
            )
        },
    )
    .map_err(|e| e.to_string())?;
    Ok((fx, Built { tree, root, ids }))
}

/// Absolute (window-relative) rects of every node.
fn rects(b: &Built) -> BTreeMap<String, [f32; 4]> {
    fn walk(
        b: &Built,
        n: NodeId,
        ox: f32,
        oy: f32,
        out: &mut std::collections::HashMap<NodeId, [f32; 4]>,
    ) {
        let Ok(l) = b.tree.layout(n) else { return };
        let (x, y) = (ox + l.location.x, oy + l.location.y);
        out.insert(n, [x, y, l.size.width, l.size.height]);
        for c in b.tree.children(n).unwrap_or_default() {
            walk(b, c, x, y, out);
        }
    }
    let mut by_node = std::collections::HashMap::new();
    walk(b, b.root, 0.0, 0.0, &mut by_node);
    b.ids
        .iter()
        .filter_map(|(id, n)| Some((id.clone(), *by_node.get(n)?)))
        .collect()
}

/// Runs one fixture; returns mismatch descriptions (empty = pass).
fn check(path: &Path) -> Result<Vec<String>, String> {
    let (fx, built) = load(path)?;
    let actual = rects(&built);
    let expected = fx
        .get("expected")
        .and_then(Value::as_object)
        .ok_or("expected missing")?;
    let mut problems = Vec::new();
    for (id, want) in expected {
        let want: Vec<f32> = want
            .as_array()
            .ok_or(format!("expected.{id}: not an array"))?
            .iter()
            .filter_map(|v| v.as_f64().map(|f| f as f32))
            .collect();
        let Some(got) = actual.get(id) else {
            problems.push(format!("{id}: no such node"));
            continue;
        };
        if want.len() != 4 || want.iter().zip(got).any(|(w, g)| (w - g).abs() > EPS) {
            problems.push(format!("{id}: expected {want:?}, got {got:?}"));
        }
    }
    Ok(problems)
}

fn fixtures() -> Vec<PathBuf> {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("fixtures");
    let mut v: Vec<PathBuf> = std::fs::read_dir(&dir)
        .map(|r| {
            r.filter_map(|e| e.ok().map(|e| e.path()))
                .filter(|p| p.extension().is_some_and(|x| x == "json"))
                .collect()
        })
        .unwrap_or_default();
    v.sort();
    v
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if let Some(i) = args.iter().position(|a| a == "--print") {
        let name = args.get(i + 1).cloned().unwrap_or_default();
        let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("fixtures")
            .join(format!("{name}.json"));
        match load(&path) {
            Ok((_, b)) => {
                for (id, r) in rects(&b) {
                    println!("{id:>12}: [{}, {}, {}, {}]", r[0], r[1], r[2], r[3]);
                }
            }
            Err(e) => eprintln!("{e}"),
        }
        return;
    }
    let all = fixtures();
    let mut failed = 0;
    for p in &all {
        let name = p
            .file_stem()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_default();
        match check(p) {
            Ok(v) if v.is_empty() => println!("  PASS  {name}"),
            Ok(v) => {
                failed += 1;
                println!("  FAIL  {name}");
                for m in v {
                    println!("          {m}");
                }
            }
            Err(e) => {
                failed += 1;
                println!("  ERROR {name}: {e}");
            }
        }
    }
    println!(
        "\n{} fixtures, {} passed, {} failed",
        all.len(),
        all.len() - failed,
        failed
    );
    if failed > 0 {
        std::process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_fixtures_pass() {
        let all = fixtures();
        assert!(
            all.len() >= 30,
            "pass condition needs 30+ fixtures, found {}",
            all.len()
        );
        let failures: Vec<String> = all
            .iter()
            .filter_map(|p| match check(p) {
                Ok(v) if v.is_empty() => None,
                Ok(v) => Some(format!("{}: {}", p.display(), v.join("; "))),
                Err(e) => Some(format!("{}: {e}", p.display())),
            })
            .collect();
        assert!(failures.is_empty(), "{}", failures.join("\n"));
    }

    #[test]
    fn unknown_properties_are_errors_not_ignored() {
        let mut m = serde_json::Map::new();
        m.insert("float".into(), Value::String("left".into()));
        let err = style::to_taffy(&m, Direction::Ltr, false).unwrap_err();
        assert!(err.contains("unknown style property"), "{err}");
        m.clear();
        m.insert("padding".into(), Value::String("huge".into()));
        assert!(style::to_taffy(&m, Direction::Ltr, false).is_err());
    }

    #[test]
    fn text_measure_wraps_at_spaces() {
        let s = measure_text(
            "hello world foo",
            Size::NONE,
            Size {
                width: AvailableSpace::Definite(100.0),
                height: AvailableSpace::MaxContent,
            },
        );
        assert_eq!((s.width, s.height), (88.0, 32.0));
        let s = measure_text("hello world foo", Size::NONE, Size::MAX_CONTENT);
        assert_eq!((s.width, s.height), (120.0, 16.0));
    }
}
