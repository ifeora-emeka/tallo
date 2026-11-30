//! Paints the POC G controls into a CPU pixel buffer (softbuffer). Deliberately crude:
//! rectangles, a bitmap font and a focus ring, just enough for a sighted tester to follow.

use crate::font::glyph;
use crate::model::{
    self, BUTTON, CHECKBOX, COUNT, FRUITS, Focus, HEADING, LIST, Model, TEXTFIELD, option_id,
};

const BG: u32 = 0x00f6_f6f4;
const BOX: u32 = 0x00ff_ffff;
const BORDER: u32 = 0x0099_9999;
const INK: u32 = 0x0022_2222;
const MUTED: u32 = 0x0088_8888;
const ACCENT: u32 = 0x002f_5bdb;
const SELECTED: u32 = 0x00dc_e4fb;

pub struct Canvas<'a> {
    pub px: &'a mut [u32],
    pub w: usize,
    pub h: usize,
    pub scale: f64,
}

impl Canvas<'_> {
    fn fill(&mut self, x: f64, y: f64, w: f64, h: f64, color: u32) {
        let s = self.scale;
        let (x0, y0) = ((x * s) as usize, (y * s) as usize);
        let (x1, y1) = (((x + w) * s) as usize, ((y + h) * s) as usize);
        for yy in y0.min(self.h)..y1.min(self.h) {
            let row = &mut self.px[yy * self.w..(yy + 1) * self.w];
            for p in &mut row[x0.min(self.w)..x1.min(self.w)] {
                *p = color;
            }
        }
    }

    fn frame(&mut self, (x, y, w, h): model::Bounds, t: f64, color: u32) {
        self.fill(x, y, w, t, color);
        self.fill(x, y + h - t, w, t, color);
        self.fill(x, y, t, h, color);
        self.fill(x + w - t, y, t, h, color);
    }

    /// Draws text with the 5x7 font at `size` logical pixels per font pixel.
    fn text(&mut self, x: f64, y: f64, s: &str, size: f64, color: u32) {
        for (i, c) in s.chars().enumerate() {
            let rows = glyph(c);
            let gx = x + i as f64 * 6.0 * size;
            for (ry, bits) in rows.iter().enumerate() {
                for rx in 0..5 {
                    if bits & (0b10000 >> rx) != 0 {
                        self.fill(
                            gx + rx as f64 * size,
                            y + ry as f64 * size,
                            size,
                            size,
                            color,
                        );
                    }
                }
            }
        }
    }

    fn boxed(&mut self, b: model::Bounds, focused: bool, fill: u32) {
        self.fill(b.0, b.1, b.2, b.3, fill);
        self.frame(b, 1.0, BORDER);
        if focused {
            // Focus ring: 3 lp outside the control, always visible (FRAMEWORK-SPEC §9).
            self.frame((b.0 - 3.0, b.1 - 3.0, b.2 + 6.0, b.3 + 6.0), 2.0, ACCENT);
        }
    }
}

pub fn paint(c: &mut Canvas, m: &Model) {
    c.px.fill(BG);
    let b = model::bounds(HEADING);
    c.text(b.0, b.1 + 4.0, "ACCESSIBILITY TEST", 3.0, INK);

    let b = model::bounds(BUTTON);
    c.boxed(b, m.focus == Focus::Button, BOX);
    c.text(b.0 + 14.0, b.1 + 13.0, "INCREMENT", 2.0, INK);
    let b = model::bounds(COUNT);
    c.text(b.0 + 8.0, b.1 + 13.0, &m.count_text(), 2.0, INK);

    let b = model::bounds(CHECKBOX);
    c.boxed(
        (b.0, b.1 + 8.0, 24.0, 24.0),
        m.focus == Focus::Checkbox,
        BOX,
    );
    if m.notifications {
        c.fill(b.0 + 6.0, b.1 + 14.0, 12.0, 12.0, ACCENT);
    }
    c.text(b.0 + 36.0, b.1 + 13.0, "ENABLE NOTIFICATIONS", 2.0, INK);

    let b = model::bounds(TEXTFIELD);
    c.text(b.0, b.1 - 22.0, "YOUR NAME", 2.0, MUTED);
    c.boxed(b, m.focus == Focus::TextField, BOX);
    // Non-ASCII letters render as boxes in this crude font; the screen reader gets real text.
    let shown = if m.name.is_empty() {
        "TYPE YOUR NAME"
    } else {
        m.name.as_str()
    };
    let color = if m.name.is_empty() { MUTED } else { INK };
    c.text(b.0 + 10.0, b.1 + 13.0, shown, 2.0, color);
    if m.focus == Focus::TextField {
        let caret_x = b.0 + 10.0 + m.name.chars().count() as f64 * 12.0;
        c.fill(caret_x, b.1 + 9.0, 2.0, 22.0, INK);
    }

    let b = model::bounds(LIST);
    c.text(b.0, b.1 - 22.0, "FRUITS", 2.0, MUTED);
    c.boxed(b, false, BOX);
    for (i, fruit) in FRUITS.iter().enumerate() {
        let o = model::bounds(option_id(i));
        if i == m.selected {
            c.fill(o.0, o.1, o.2, o.3, SELECTED);
        }
        if m.focus == Focus::List && i == m.selected {
            c.frame(o, 2.0, ACCENT);
        }
        c.text(o.0 + 12.0, o.1 + 13.0, fruit, 2.0, INK);
    }
}
