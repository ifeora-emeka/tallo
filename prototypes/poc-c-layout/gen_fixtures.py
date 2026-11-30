"""Writes POC C layout fixtures. Expected rects are absolute [x, y, width, height] in lp,
worked out by hand from FRAMEWORK-SPEC §6.1 semantics (Tallo defaults, not CSS defaults)."""
import json, os, sys

out = sys.argv[1]
os.makedirs(out, exist_ok=True)
VW, VH = 400, 300
fx = []

def node(id, style=None, children=None, text=None):
    n = {"id": id}
    if style: n["style"] = style
    if text is not None: n["text"] = text
    if children: n["children"] = children
    return n

def add(name, description, root_style, children, expected, vw=VW, vh=VH):
    fx.append((name, {
        "name": name, "description": description,
        "viewport": {"width": vw, "height": vh},
        "tree": node("root", root_style, children),
        "expected": {"root": [0, 0, vw, vh], **expected},
    }))

R = {"flexDirection": "row"}
third = 400 / 3

# --- defaults ---
add("default_column_stretch", "Default flexDirection is column; children stretch across.", None,
    [node("a", {"height": 50}), node("b", {"height": 50})],
    {"a": [0, 0, 400, 50], "b": [0, 50, 400, 50]})
add("row_stretch_cross_axis", "Row children stretch to the container height by default.", R,
    [node("a", {"width": 100}), node("b", {"width": 100})],
    {"a": [0, 0, 100, 300], "b": [100, 0, 100, 300]})
add("explicit_size_beats_stretch", "Stretch only applies when the cross size is auto.", R,
    [node("a", {"width": 100, "height": 50})], {"a": [0, 0, 100, 50]})
# --- gap & spacing ---
add("gap_number", "gap between column children.", {"gap": 10},
    [node("a", {"height": 50}), node("b", {"height": 50})], {"a": [0, 0, 400, 50], "b": [0, 60, 400, 50]})
add("gap_token", "gap accepts theme tokens: md = 12.", {"gap": "md"},
    [node("a", {"height": 50}), node("b", {"height": 50})], {"b": [0, 62, 400, 50]})
add("padding_all", "padding insets children.", {"padding": 20}, [node("a", {"height": 50})], {"a": [20, 20, 360, 50]})
add("padding_token", "padding token lg = 16.", {"padding": "lg"}, [node("a", {"height": 50})], {"a": [16, 16, 368, 50]})
add("padding_horizontal_vertical", "paddingHorizontal / paddingVertical shorthands.",
    {"paddingHorizontal": 10, "paddingVertical": 30}, [node("a", {"height": 50})], {"a": [10, 30, 380, 50]})
add("padding_physical_overrides_shorthand", "paddingLeft is more specific than padding.",
    {"padding": 20, "paddingLeft": 0}, [node("a", {"height": 50})], {"a": [0, 20, 380, 50]})
add("margin_all", "margin on a child.", None, [node("a", {"height": 50, "margin": 10})], {"a": [10, 10, 380, 50]})
add("percent_padding", "Percentage padding resolves against the container width (as in CSS).",
    {"padding": "10%"}, [node("a", {"height": 50})], {"a": [40, 40, 320, 50]})
# --- flex ---
add("flex_fills_column", "flex: 1 takes the remaining space.", None,
    [node("a", {"flex": 1}), node("b", {"height": 100})], {"a": [0, 0, 400, 200], "b": [0, 200, 400, 100]})
add("flex_ratio_row", "flex 1 : 3 splits the row.", R,
    [node("a", {"flex": 1}), node("b", {"flex": 3})], {"a": [0, 0, 100, 300], "b": [100, 0, 300, 300]})
add("flex_shrink_default", "flexShrink defaults to 1: two 300-wide children share 400.", R,
    [node("a", {"width": 300}), node("b", {"width": 300})], {"a": [0, 0, 200, 300], "b": [200, 0, 200, 300]})
add("flex_shrink_zero", "flexShrink 0 keeps its size; the other shrinks.", R,
    [node("a", {"width": 300, "flexShrink": 0}), node("b", {"width": 300})], {"a": [0, 0, 300, 300], "b": [300, 0, 100, 300]})
add("flex_basis", "flexBasis then grow: 100 + half of the remaining 200.", R,
    [node("a", {"flexBasis": 100, "flexGrow": 1}), node("b", {"flexBasis": 100, "flexGrow": 1})],
    {"a": [0, 0, 200, 300], "b": [200, 0, 200, 300]})
add("box_shrinks_below_content", "Containers have no automatic minimum: a 500-tall child shrinks to fit (Tallo differs from CSS).", None,
    [node("a", {"height": 500})], {"a": [0, 0, 400, 300]})
# --- justify ---
add("justify_center_row", "justifyContent center.", {**R, "justifyContent": "center"},
    [node("a", {"width": 100})], {"a": [150, 0, 100, 300]})
add("justify_end_column", "justifyContent end in a column.", {"justifyContent": "end"},
    [node("a", {"height": 50})], {"a": [0, 250, 400, 50]})
add("justify_between", "justifyContent between.", {**R, "justifyContent": "between"},
    [node("a", {"width": 50}), node("b", {"width": 50}), node("c", {"width": 50})],
    {"a": [0, 0, 50, 300], "b": [175, 0, 50, 300], "c": [350, 0, 50, 300]})
add("justify_around", "justifyContent around.", {**R, "justifyContent": "around"},
    [node("a", {"width": 100}), node("b", {"width": 100})], {"a": [50, 0, 100, 300], "b": [250, 0, 100, 300]})
add("justify_evenly", "justifyContent evenly.", {**R, "justifyContent": "evenly"},
    [node("a", {"width": 100}), node("b", {"width": 100})],
    {"a": [200 / 3, 0, 100, 300], "b": [100 + 400 / 3, 0, 100, 300]})
# --- align ---
add("align_items_center", "alignItems center in a row.", {**R, "alignItems": "center"},
    [node("a", {"width": 100, "height": 50})], {"a": [0, 125, 100, 50]})
add("align_items_end", "alignItems end in a row.", {**R, "alignItems": "end"},
    [node("a", {"width": 100, "height": 50})], {"a": [0, 250, 100, 50]})
add("align_self_override", "alignSelf overrides the container's alignItems.", {**R, "alignItems": "start"},
    [node("a", {"width": 50, "height": 50}), node("b", {"width": 50, "height": 50, "alignSelf": "end"})],
    {"a": [0, 0, 50, 50], "b": [50, 250, 50, 50]})
# --- sizes ---
add("percent_width", "width as a percentage of the parent.", None, [node("a", {"width": "50%", "height": 20})], {"a": [0, 0, 200, 20]})
add("max_width_clamps_flex", "maxWidth caps a growing child; the rest goes to its sibling.", R,
    [node("a", {"flex": 1, "maxWidth": 100}), node("b", {"flex": 1})], {"a": [0, 0, 100, 300], "b": [100, 0, 300, 300]})
add("min_width_wins", "minWidth beats a smaller width.", R, [node("a", {"width": 50, "minWidth": 120})], {"a": [0, 0, 120, 300]})
add("aspect_ratio", "aspectRatio derives height from width.", {"alignItems": "start"},
    [node("a", {"width": 100, "aspectRatio": 2})], {"a": [0, 0, 100, 50]})
add("max_height_none", "maxHeight none means unlimited.", None, [node("a", {"height": 80, "maxHeight": "none"})], {"a": [0, 0, 400, 80]})
# --- position ---
add("absolute_top_left", "Absolute child positioned from the top-left.", None,
    [node("a", {"position": "absolute", "top": 10, "left": 20, "width": 50, "height": 50})], {"a": [20, 10, 50, 50]})
add("absolute_bottom_right", "Absolute child positioned from the bottom-right.", None,
    [node("a", {"position": "absolute", "bottom": 10, "right": 10, "width": 50, "height": 50})], {"a": [340, 240, 50, 50]})
add("absolute_inset_fill", "inset 0 stretches an absolute child over its parent.", {"padding": 20},
    [node("a", {"position": "absolute", "inset": 0})], {"a": [0, 0, 400, 300]})
add("absolute_out_of_flow", "An absolute sibling doesn't take space in the flow.", None,
    [node("a", {"position": "absolute", "width": 50, "height": 50}), node("b", {"height": 50})],
    {"a": [0, 0, 50, 50], "b": [0, 0, 400, 50]})
# --- direction / RTL ---
add("rtl_row_order", "In RTL, a row starts at the right.", {**R, "direction": "rtl"},
    [node("a", {"width": 100}), node("b", {"width": 100})], {"a": [300, 0, 100, 300], "b": [200, 0, 100, 300]})
add("rtl_inherited", "direction inherits: a nested row in an RTL root starts at the right.", {"direction": "rtl"},
    [node("row", {"flexDirection": "row", "height": 20}, [node("a", {"width": 100}), node("b", {"width": 100})])],
    {"row": [0, 0, 400, 20], "a": [300, 0, 100, 20], "b": [200, 0, 100, 20]})
add("ltr_padding_start", "paddingStart is the left edge in LTR.", {"paddingStart": 30}, [node("a", {"height": 50})], {"a": [30, 0, 370, 50]})
add("rtl_padding_start", "paddingStart is the right edge in RTL.", {"paddingStart": 30, "direction": "rtl"}, [node("a", {"height": 50})], {"a": [0, 0, 370, 50]})
add("rtl_margin_start", "marginStart is the right edge in RTL.", {"direction": "rtl"}, [node("a", {"height": 50, "marginStart": 20})], {"a": [0, 0, 380, 50]})
add("rtl_absolute_start", "Absolute start offset is measured from the right in RTL.", {"direction": "rtl"},
    [node("a", {"position": "absolute", "start": 10, "top": 0, "width": 50, "height": 50})], {"a": [340, 0, 50, 50]})
add("rtl_justify_start", "justifyContent start follows direction: RTL packs right.", {**R, "direction": "rtl", "justifyContent": "start"},
    [node("a", {"width": 100})], {"a": [300, 0, 100, 300]})
add("ltr_override_inside_rtl", "A child can switch back to LTR.", {"direction": "rtl"},
    [node("row", {"flexDirection": "row", "height": 20, "direction": "ltr"}, [node("a", {"width": 100})])], {"a": [0, 0, 100, 20]})
# --- wrap ---
add("wrap_row", "flexWrap with Tallo's alignContent start: lines pack at the top.", {**R, "flexWrap": "wrap"},
    [node(c, {"width": 150, "height": 40}) for c in "abcde"],
    {"a": [0, 0, 150, 40], "b": [150, 0, 150, 40], "c": [0, 40, 150, 40], "d": [150, 40, 150, 40], "e": [0, 80, 150, 40]})
add("wrap_with_gap", "Wrapping respects row and column gaps.", {**R, "flexWrap": "wrap", "gap": 10},
    [node(c, {"width": 150, "height": 40}) for c in "abc"],
    {"a": [0, 0, 150, 40], "b": [160, 0, 150, 40], "c": [0, 50, 150, 40]})
# --- display none, nesting ---
add("display_none", "display none removes a node from layout.", None,
    [node("a", {"height": 50}), node("b", {"height": 50, "display": "none"}), node("c", {"height": 50})],
    {"a": [0, 0, 400, 50], "b": [0, 0, 0, 0], "c": [0, 50, 400, 50]})
add("nested_row_in_padded_column", "Nesting: padded column → row with gap → two flex children.", {"padding": 10},
    [node("row", {"flexDirection": "row", "gap": 10, "height": 100}, [node("a", {"flex": 1}), node("b", {"flex": 1})])],
    {"row": [10, 10, 380, 100], "a": [10, 10, 185, 100], "b": [205, 10, 185, 100]})
# --- text (stand-in measure: 8 lp/char, 16 lp/line) ---
add("text_intrinsic_size", "Text sizes to its content when not stretched.", {"alignItems": "start"},
    [node("t", None, None, "hello world foo")], {"t": [0, 0, 120, 16]})
add("text_wraps_in_narrow_column", "Text wraps at spaces when the container is narrow.", {"alignItems": "start"},
    [node("box", {"width": 100, "alignItems": "start"}, [node("t", None, None, "hello world foo")])],
    {"box": [0, 0, 100, 32], "t": [0, 0, 88, 32]})
add("text_stretched_width", "Stretched text takes the full width; height from wrapping at that width.", {"width": 100},
    [node("t", None, None, "hello world foo")], {"t": [0, 0, 400, 16]})
add("text_min_content_auto", "Only text has an automatic minimum: in an overfull 100-wide row the long word keeps its 104 lp and the box shrinks to 0.",
    {"alignItems": "start"},
    [node("row", {"flexDirection": "row", "width": 100, "height": 40}, [node("t", None, None, "superlongword"), node("box", {"width": 100})])],
    {"row": [0, 0, 100, 40], "t": [0, 0, 104, 40], "box": [104, 0, 0, 40]})
add("text_explicit_width_caps_minimum", "An explicit width caps text's automatic minimum (CSS rule), so it can be narrower than a word.", R,
    [node("t", {"width": 50}, None, "superlongword")], {"t": [0, 0, 50, 300]})
# --- grid (experimental in v1) ---
add("grid_equal_columns", "Grid with 3 equal columns and gaps; rows pack at the top (alignContent start).",
    {"display": "grid", "columns": 3, "gap": 10},
    [node(c, {"height": 40}) for c in "abcd"],
    {"a": [0, 0, 380 / 3, 40], "b": [380 / 3 + 10, 0, 380 / 3, 40], "c": [2 * (380 / 3 + 10), 0, 380 / 3, 40], "d": [0, 50, 380 / 3, 40]})
add("grid_track_list", "Explicit tracks: 100 lp, 1fr, 2fr.", {"display": "grid", "columns": [100, "1fr", "2fr"]},
    [node(c, {"height": 40}) for c in "abc"], {"a": [0, 0, 100, 40], "b": [100, 0, 100, 40], "c": [200, 0, 200, 40]})
add("grid_column_span", "gridColumn \"1 / 3\" spans two columns.", {"display": "grid", "columns": 3},
    [node("a", {"height": 40, "gridColumn": "1 / 3"}), node("b", {"height": 40})],
    {"a": [0, 0, 2 * third, 40], "b": [2 * third, 0, third, 40]})
add("grid_rtl", "Grid columns run right-to-left in RTL.", {"display": "grid", "columns": [100, 100], "direction": "rtl"},
    [node("a", {"height": 40}), node("b", {"height": 40})], {"a": [300, 0, 100, 40], "b": [200, 0, 100, 40]})

for name, data in fx:
    with open(os.path.join(out, f"{name}.json"), "w") as f:
        json.dump(data, f, indent=2, ensure_ascii=False)
        f.write("\n")
print(len(fx), "fixtures written")
