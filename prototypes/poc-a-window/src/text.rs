//! Parley text layout drawn as Vello glyph runs. Parley shapes, applies bidi and breaks
//! lines, with system font fallback through fontique; Vello rasterises the glyphs on the GPU.

use parley::{
    Alignment, AlignmentOptions, FontContext, Layout, LayoutContext, LineHeight,
    PositionedLayoutItem, StyleProperty,
};
use vello::Scene;
use vello::kurbo::Affine;
use vello::peniko::{Color, Fill};

/// Parley needs a brush type; ours is just a colour.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Brush(pub Color);

impl Default for Brush {
    fn default() -> Self {
        Brush(Color::BLACK)
    }
}

pub struct Text {
    fonts: FontContext,
    layouts: LayoutContext<Brush>,
}

impl Default for Text {
    fn default() -> Self {
        Self::new()
    }
}

impl Text {
    pub fn new() -> Self {
        Self {
            fonts: FontContext::new(),
            layouts: LayoutContext::new(),
        }
    }

    /// Lays out `text` in logical pixels, wrapped at `width`.
    pub fn layout(
        &mut self,
        text: &str,
        size: f32,
        weight: f32,
        color: Color,
        width: f32,
        align: Alignment,
    ) -> Layout<Brush> {
        let mut b = self
            .layouts
            .ranged_builder(&mut self.fonts, text, 1.0, true);
        b.push_default(StyleProperty::FontSize(size));
        b.push_default(StyleProperty::FontWeight(parley::FontWeight::new(weight)));
        b.push_default(StyleProperty::LineHeight(LineHeight::FontSizeRelative(
            1.35,
        )));
        b.push_default(StyleProperty::Brush(Brush(color)));
        let mut layout = b.build(text);
        layout.break_all_lines(Some(width));
        // Alignment is applied against the container width, after line breaking.
        layout.set_alignment(align, AlignmentOptions::default());
        layout
    }
}

pub fn draw(scene: &mut Scene, layout: &Layout<Brush>, x: f64, y: f64) {
    for line in layout.lines() {
        for item in line.items() {
            let PositionedLayoutItem::GlyphRun(run) = item else {
                continue;
            };
            let style = run.style();
            let font = run.run().font();
            let coords: Vec<i16> = run
                .run()
                .normalized_coords()
                .iter()
                .map(|c| c.to_bits())
                .collect();
            scene
                .draw_glyphs(font)
                .font_size(run.run().font_size())
                .normalized_coords(&coords)
                .brush(style.brush.0)
                .hint(false)
                .transform(Affine::translate((x, y)))
                .draw(
                    Fill::NonZero,
                    run.positioned_glyphs().map(|g| vello::Glyph {
                        id: g.id,
                        x: g.x,
                        y: g.y,
                    }),
                );
        }
    }
}
