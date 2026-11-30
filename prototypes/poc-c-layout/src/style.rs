//! Tallo style objects (FRAMEWORK-SPEC §6.1) → Taffy styles, with Tallo's defaults:
//! every node is a flex container, `flexDirection: column`, `alignItems: stretch`,
//! `alignContent: start`, `flexShrink: 1`, and an automatic minimum size for text only.
//! `start`/`end` edges resolve against the node's (inherited) direction here, so Taffy
//! only ever sees physical edges plus its own `direction` for flex/grid ordering.
//!
//! The real version lives in `tallo-core::style`; nothing outside it sets Taffy styles.

use serde_json::{Map, Value};
use taffy::geometry::Point;
use taffy::prelude::*;
use taffy::style::{
    AlignContent, AlignItems, Direction, GridPlacement, GridTemplateComponent, JustifyContent,
    Overflow,
};

/// Theme spacing tokens (FRAMEWORK-SPEC §5.3); the fixture theme.
fn space_token(t: &str) -> Option<f32> {
    Some(match t {
        "none" => 0.0,
        "xs" => 4.0,
        "sm" => 8.0,
        "md" => 12.0,
        "lg" => 16.0,
        "xl" => 24.0,
        "2xl" => 32.0,
        _ => return None,
    })
}

pub type Result<T> = std::result::Result<T, String>;

fn num(v: &Value, key: &str) -> Result<f32> {
    v.as_f64()
        .map(|n| n as f32)
        .ok_or_else(|| format!("{key}: expected a number, got {v}"))
}

/// A length, percentage or token: `16`, `"50%"`, `"md"`.
fn length_pct(v: &Value, key: &str) -> Result<LengthPercentage> {
    match v {
        Value::Number(_) => Ok(LengthPercentage::length(num(v, key)?)),
        Value::String(s) => {
            if let Some(p) = s.strip_suffix('%') {
                let p: f32 = p
                    .parse()
                    .map_err(|_| format!("{key}: bad percentage {s:?}"))?;
                Ok(LengthPercentage::percent(p / 100.0))
            } else if let Some(t) = space_token(s) {
                Ok(LengthPercentage::length(t))
            } else {
                Err(format!("{key}: unknown value or token {s:?}"))
            }
        }
        _ => Err(format!("{key}: expected length, % or token, got {v}")),
    }
}

fn length_pct_auto(v: &Value, key: &str) -> Result<LengthPercentageAuto> {
    if v.as_str() == Some("auto") {
        return Ok(LengthPercentageAuto::auto());
    }
    Ok(length_pct(v, key)?.into())
}

fn dimension(v: &Value, key: &str) -> Result<Dimension> {
    match v.as_str() {
        Some("auto") => Ok(Dimension::auto()),
        _ => Ok(length_pct(v, key)?.into()),
    }
}

/// max* accept `"none"` as well.
fn max_dimension(v: &Value, key: &str) -> Result<LengthPercentageAuto> {
    match v.as_str() {
        Some("none") | Some("auto") => Ok(LengthPercentageAuto::auto()),
        _ => length_pct_auto(v, key),
    }
}

fn align_items(v: &str, key: &str) -> Result<AlignItems> {
    Ok(match v {
        "start" => AlignItems::FLEX_START,
        "center" => AlignItems::CENTER,
        "end" => AlignItems::FLEX_END,
        "stretch" => AlignItems::STRETCH,
        "baseline" => AlignItems::BASELINE,
        _ => return Err(format!("{key}: unknown alignment {v:?}")),
    })
}

fn align_content(v: &str, key: &str) -> Result<AlignContent> {
    Ok(match v {
        "start" => AlignContent::FLEX_START,
        "center" => AlignContent::CENTER,
        "end" => AlignContent::FLEX_END,
        "stretch" => AlignContent::STRETCH,
        "between" => AlignContent::SPACE_BETWEEN,
        "around" => AlignContent::SPACE_AROUND,
        "evenly" => AlignContent::SPACE_EVENLY,
        _ => return Err(format!("{key}: unknown alignment {v:?}")),
    })
}

fn track(v: &Value, key: &str) -> Result<GridTemplateComponent<String>> {
    let s = match v {
        Value::Number(n) => return Ok(length(n.as_f64().unwrap_or(0.0) as f32)),
        Value::String(s) => s.as_str(),
        _ => return Err(format!("{key}: bad track {v}")),
    };
    if let Some(f) = s.strip_suffix("fr") {
        return f
            .parse::<f32>()
            .map(fr)
            .map_err(|_| format!("{key}: bad track {s:?}"));
    }
    if s == "auto" {
        return Ok(auto());
    }
    s.parse::<f32>()
        .map(length)
        .map_err(|_| format!("{key}: bad track {s:?}"))
}

fn tracks(v: &Value, key: &str) -> Result<Vec<GridTemplateComponent<String>>> {
    match v {
        Value::Number(n) => Ok((0..n.as_u64().unwrap_or(0)).map(|_| fr(1.0)).collect()),
        Value::Array(a) => a.iter().map(|t| track(t, key)).collect(),
        _ => Err(format!("{key}: expected a count or a track list")),
    }
}

/// `"1 / 3"` (lines) or `{ "start": 1, "span": 2 }`.
fn placement(v: &Value, key: &str) -> Result<Line<GridPlacement<String>>> {
    match v {
        Value::String(s) => {
            let parts: Vec<&str> = s.split('/').map(str::trim).collect();
            let line = |p: &str| {
                p.parse::<i16>()
                    .map(GridPlacement::from_line_index)
                    .map_err(|_| format!("{key}: bad line {p:?}"))
            };
            match parts.as_slice() {
                [a] => Ok(Line {
                    start: line(a)?,
                    end: GridPlacement::Auto,
                }),
                [a, b] => Ok(Line {
                    start: line(a)?,
                    end: line(b)?,
                }),
                _ => Err(format!("{key}: bad placement {s:?}")),
            }
        }
        Value::Object(o) => {
            let start = match o.get("start") {
                Some(s) => GridPlacement::from_line_index(
                    s.as_i64().ok_or(format!("{key}.start: expected integer"))? as i16,
                ),
                None => GridPlacement::Auto,
            };
            let end = match o.get("span") {
                Some(s) => GridPlacement::from_span(
                    s.as_u64().ok_or(format!("{key}.span: expected integer"))? as u16,
                ),
                None => GridPlacement::Auto,
            };
            Ok(Line { start, end })
        }
        _ => Err(format!("{key}: bad placement {v}")),
    }
}

/// Converts one node's Tallo style. `parent_dir` is the resolved direction of the parent.
/// Returns the Taffy style and this node's resolved direction (for its children).
pub fn to_taffy(
    style: &Map<String, Value>,
    parent_dir: Direction,
    is_text: bool,
) -> Result<(Style<String>, Direction)> {
    let dir = match style.get("direction").and_then(Value::as_str) {
        None | Some("inherit") => parent_dir,
        Some("ltr") => Direction::Ltr,
        Some("rtl") => Direction::Rtl,
        Some(other) => return Err(format!("direction: unknown value {other:?}")),
    };
    let rtl = dir == Direction::Rtl;
    let mut s = Style::<String> {
        display: Display::Flex,
        direction: dir,
        flex_direction: FlexDirection::Column,
        align_items: AlignItems::STRETCH,
        align_content: AlignContent::FLEX_START,
        justify_content: JustifyContent::FLEX_START,
        flex_shrink: 1.0,
        ..Default::default()
    };
    // Tallo: automatic minimum size applies to text only; containers may shrink to zero.
    if !is_text {
        s.min_size = Size {
            width: LengthPercentageAuto::length(0.0),
            height: LengthPercentageAuto::length(0.0),
        };
    }

    // Edge resolution: logical props first, then physical ones override (more specific).
    let mut padding = [None::<LengthPercentage>; 4]; // top, right, bottom, left
    let mut margin = [None::<LengthPercentageAuto>; 4];
    let mut inset = [None::<LengthPercentageAuto>; 4];
    let (start_i, end_i) = if rtl { (1, 3) } else { (3, 1) };
    let order = [
        "padding",
        "paddingHorizontal",
        "paddingVertical",
        "paddingStart",
        "paddingEnd",
        "paddingTop",
        "paddingRight",
        "paddingBottom",
        "paddingLeft",
        "margin",
        "marginHorizontal",
        "marginVertical",
        "marginStart",
        "marginEnd",
        "marginTop",
        "marginRight",
        "marginBottom",
        "marginLeft",
        "inset",
        "start",
        "end",
        "top",
        "right",
        "bottom",
        "left",
    ];
    for key in order {
        let Some(v) = style.get(key) else { continue };
        let sides: &[usize] = match key {
            "padding" | "margin" | "inset" => &[0, 1, 2, 3],
            "paddingHorizontal" | "marginHorizontal" => &[1, 3],
            "paddingVertical" | "marginVertical" => &[0, 2],
            "paddingStart" | "marginStart" | "start" => &[start_i],
            "paddingEnd" | "marginEnd" | "end" => &[end_i],
            "paddingTop" | "marginTop" | "top" => &[0],
            "paddingRight" | "marginRight" | "right" => &[1],
            "paddingBottom" | "marginBottom" | "bottom" => &[2],
            _ => &[3],
        };
        for &i in sides {
            if key.starts_with("padding") {
                padding[i] = Some(length_pct(v, key)?);
            } else if key.starts_with("margin") {
                margin[i] = Some(length_pct_auto(v, key)?);
            } else {
                inset[i] = Some(length_pct_auto(v, key)?);
            }
        }
    }
    let zero = LengthPercentage::length(0.0);
    s.padding = Rect {
        top: padding[0].unwrap_or(zero),
        right: padding[1].unwrap_or(zero),
        bottom: padding[2].unwrap_or(zero),
        left: padding[3].unwrap_or(zero),
    };
    let zero_a = LengthPercentageAuto::length(0.0);
    s.margin = Rect {
        top: margin[0].unwrap_or(zero_a),
        right: margin[1].unwrap_or(zero_a),
        bottom: margin[2].unwrap_or(zero_a),
        left: margin[3].unwrap_or(zero_a),
    };
    let auto_a = LengthPercentageAuto::auto();
    s.inset = Rect {
        top: inset[0].unwrap_or(auto_a),
        right: inset[1].unwrap_or(auto_a),
        bottom: inset[2].unwrap_or(auto_a),
        left: inset[3].unwrap_or(auto_a),
    };

    for (key, v) in style {
        let key = key.as_str();
        let str_v = || {
            v.as_str()
                .ok_or_else(|| format!("{key}: expected a string, got {v}"))
        };
        match key {
            "display" => {
                s.display = match str_v()? {
                    "flex" => Display::Flex,
                    "grid" => Display::Grid,
                    "none" => Display::None,
                    other => {
                        return Err(format!(
                            "display: {other:?} is not supported (flex, grid, none)"
                        ));
                    }
                }
            }
            "flexDirection" => {
                s.flex_direction = match str_v()? {
                    "row" => FlexDirection::Row,
                    "column" => FlexDirection::Column,
                    "row-reverse" => FlexDirection::RowReverse,
                    "column-reverse" => FlexDirection::ColumnReverse,
                    other => return Err(format!("flexDirection: unknown value {other:?}")),
                }
            }
            "flexWrap" => {
                s.flex_wrap = match str_v()? {
                    "nowrap" => FlexWrap::NoWrap,
                    "wrap" => FlexWrap::Wrap,
                    "wrap-reverse" => FlexWrap::WrapReverse,
                    other => return Err(format!("flexWrap: unknown value {other:?}")),
                }
            }
            // `flex: n` = grow n, shrink 1, basis 0 (FRAMEWORK-SPEC §6.1).
            "flex" => {
                s.flex_grow = num(v, key)?;
                s.flex_shrink = 1.0;
                s.flex_basis = Dimension::length(0.0);
            }
            "flexGrow" => s.flex_grow = num(v, key)?,
            "flexShrink" => s.flex_shrink = num(v, key)?,
            "flexBasis" => s.flex_basis = dimension(v, key)?,
            "alignItems" => s.align_items = align_items(str_v()?, key)?,
            "alignSelf" => {
                s.align_self = if str_v()? == "auto" {
                    None
                } else {
                    Some(align_items(str_v()?, key)?)
                }
            }
            "alignContent" => s.align_content = align_content(str_v()?, key)?,
            "justifyContent" => s.justify_content = align_content(str_v()?, key)?,
            "gap" => {
                let g = length_pct(v, key)?;
                s.gap = Size {
                    width: g,
                    height: g,
                };
            }
            "rowGap" => s.gap.height = length_pct(v, key)?,
            "columnGap" => s.gap.width = length_pct(v, key)?,
            "width" => s.size.width = dimension(v, key)?,
            "height" => s.size.height = dimension(v, key)?,
            "minWidth" => s.min_size.width = length_pct_auto(v, key)?,
            "minHeight" => s.min_size.height = length_pct_auto(v, key)?,
            "maxWidth" => s.max_size.width = max_dimension(v, key)?,
            "maxHeight" => s.max_size.height = max_dimension(v, key)?,
            "aspectRatio" => s.aspect_ratio = Some(num(v, key)?),
            "position" => {
                s.position = match str_v()? {
                    "relative" => Position::Relative,
                    "absolute" => Position::Absolute,
                    other => {
                        return Err(format!(
                            "position: {other:?} is not supported (relative, absolute)"
                        ));
                    }
                }
            }
            "overflow" => {
                let o = match str_v()? {
                    "visible" => Overflow::Visible,
                    "hidden" => Overflow::Hidden,
                    "clip" => Overflow::Clip,
                    other => return Err(format!("overflow: unknown value {other:?}")),
                };
                s.overflow = Point { x: o, y: o };
            }
            "columns" => s.grid_template_columns = tracks(v, key)?,
            "rows" => s.grid_template_rows = tracks(v, key)?,
            "gridColumn" => s.grid_column = placement(v, key)?,
            "gridRow" => s.grid_row = placement(v, key)?,
            // Paint-only or already handled above.
            "zIndex" | "direction" => {}
            k if order.contains(&k) => {}
            other => {
                return Err(format!(
                    "unknown style property {other:?} (FRAMEWORK-SPEC §6.1)"
                ));
            }
        }
    }
    Ok((s, dir))
}
