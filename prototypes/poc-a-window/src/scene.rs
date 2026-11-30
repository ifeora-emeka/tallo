//! The POC A scene, built in logical pixels: rounded rects, borders, shadows, gradients,
//! clipping, an image and multilingual text that rewraps with the window width.

use std::sync::Arc;

use parley::Alignment;
use vello::Scene;
use vello::kurbo::{Affine, Circle, Point, Rect, RoundedRect, Stroke};
use vello::peniko::{
    Blob, Color, Fill, Gradient, ImageAlphaType, ImageBrush, ImageData, ImageFormat, Mix,
};

use crate::text::{self, Text};

const BG: Color = Color::from_rgb8(0xf4, 0xf3, 0xef);
const CARD: Color = Color::from_rgb8(0xff, 0xff, 0xff);
const INK: Color = Color::from_rgb8(0x1d, 0x1d, 0x1f);
const MUTED: Color = Color::from_rgb8(0x6e, 0x6e, 0x73);
const ACCENT: Color = Color::from_rgb8(0x2f, 0x5b, 0xdb);
const BORDER: Color = Color::from_rgb8(0xdd, 0xdc, 0xd6);

/// A generated 128x128 RGBA image (no decoder needed for the POC).
pub fn sample_image() -> ImageBrush {
    let (w, h) = (128u32, 128u32);
    let mut px = Vec::with_capacity((w * h * 4) as usize);
    for y in 0..h {
        for x in 0..w {
            let check = ((x / 16) + (y / 16)) % 2 == 0;
            let r = (x * 2) as u8;
            let g = (y * 2) as u8;
            let b = if check { 220 } else { 120 };
            px.extend_from_slice(&[r, g, b, 255]);
        }
    }
    ImageBrush::new(ImageData {
        data: Blob::new(Arc::new(px)),
        format: ImageFormat::Rgba8,
        alpha_type: ImageAlphaType::Alpha,
        width: w,
        height: h,
    })
}

pub struct Info {
    pub size: (f64, f64),
    pub scale: f64,
    pub frame: u64,
    pub last_frame_ms: f64,
    pub adapter: String,
}

const SAMPLES: &[(&str, &str)] = &[
    ("English", "The quick brown fox jumps over the lazy dog."),
    (
        "Arabic (right-to-left)",
        "مرحبا بالعالم، هذا نص تجريبي من اليمين إلى اليسار.",
    ),
    ("Hindi (Devanagari)", "नमस्ते दुनिया, यह एक परीक्षण वाक्य है।"),
    (
        "Chinese · Japanese · Korean",
        "你好，世界 · こんにちは世界 · 안녕하세요 세계",
    ),
    ("Emoji", "Hello 👋🏽 Tallo 🚀✨ family: 👨‍👩‍👧‍👦"),
];

pub fn build(scene: &mut Scene, text: &mut Text, image: &ImageBrush, info: &Info) {
    let (w, h) = info.size;
    scene.fill(
        Fill::NonZero,
        Affine::IDENTITY,
        BG,
        None,
        &Rect::new(0.0, 0.0, w, h),
    );

    let margin = 32.0;
    let col = (w - margin * 2.0).max(200.0);

    // Header with a gradient pill.
    let title = text.layout(
        "Tallo · POC A",
        30.0,
        700.0,
        INK,
        col as f32,
        Alignment::Start,
    );
    text::draw(scene, &title, margin, margin);
    let sub = text.layout(
        "GPU-drawn with wgpu + Vello. Resize the window: everything re-lays out. Nothing here is an OS widget.",
        15.0, 400.0, MUTED, col as f32, Alignment::Start,
    );
    text::draw(scene, &sub, margin, margin + 46.0);
    let mut y = margin + 54.0 + sub.height() as f64 + 16.0;

    // Grid of shape cards that reflows into more rows as the window narrows:
    // shadow + rounded rect + border, each showing one primitive.
    let labels = [
        "Rounded + border",
        "Gradient",
        "Image + clip",
        "Strokes + blend",
    ];
    let gap = 16.0;
    let per_row = (((col + gap) / (180.0 + gap)).floor() as usize).clamp(1, labels.len());
    let card_w = (col - gap * (per_row as f64 - 1.0)) / per_row as f64;
    let card_h = 150.0;
    for (i, label) in labels.iter().enumerate() {
        let x = margin + (i % per_row) as f64 * (card_w + gap);
        let cy = y + (i / per_row) as f64 * (card_h + gap);
        let r = RoundedRect::new(x, cy, x + card_w, cy + card_h, 14.0);
        scene.draw_blurred_rounded_rect(
            Affine::translate((0.0, 4.0)),
            Rect::new(x, cy, x + card_w, cy + card_h),
            Color::from_rgba8(0, 0, 0, 40),
            14.0,
            10.0,
        );
        scene.fill(Fill::NonZero, Affine::IDENTITY, CARD, None, &r);
        scene.stroke(&Stroke::new(1.0), Affine::IDENTITY, BORDER, None, &r);
        let inner = Rect::new(x + 14.0, cy + 14.0, x + card_w - 14.0, cy + card_h - 42.0);
        match i {
            0 => {
                let pill = RoundedRect::from_rect(inner, 24.0);
                scene.fill(
                    Fill::NonZero,
                    Affine::IDENTITY,
                    Color::from_rgb8(0xe8, 0xee, 0xff),
                    None,
                    &pill,
                );
                scene.stroke(&Stroke::new(2.0), Affine::IDENTITY, ACCENT, None, &pill);
            }
            1 => {
                let g = Gradient::new_linear(
                    Point::new(inner.x0, inner.y0),
                    Point::new(inner.x1, inner.y1),
                )
                .with_stops([
                    Color::from_rgb8(0xff, 0x7a, 0x59),
                    Color::from_rgb8(0x7b, 0x5c, 0xff),
                ]);
                scene.fill(
                    Fill::NonZero,
                    Affine::IDENTITY,
                    &g,
                    None,
                    &RoundedRect::from_rect(inner, 10.0),
                );
            }
            2 => {
                let clip = RoundedRect::from_rect(inner, 10.0);
                scene.push_clip_layer(Fill::NonZero, Affine::IDENTITY, &clip);
                let s = (inner.width() / 128.0).max(inner.height() / 128.0);
                scene.draw_image(
                    image,
                    Affine::translate((inner.x0, inner.y0)) * Affine::scale(s),
                );
                scene.pop_layer();
            }
            _ => {
                let c = inner.center();
                let rad = inner.height().min(inner.width()) * 0.32;
                let a = Circle::new((c.x - rad * 0.5, c.y), rad);
                let b = Circle::new((c.x + rad * 0.5, c.y), rad);
                scene.fill(
                    Fill::NonZero,
                    Affine::IDENTITY,
                    Color::from_rgb8(0x55, 0xc2, 0xff),
                    None,
                    &a,
                );
                // The second circle multiplies onto the first: the overlap turns green.
                scene.push_layer(Fill::NonZero, Mix::Multiply, 1.0, Affine::IDENTITY, &b);
                scene.fill(
                    Fill::NonZero,
                    Affine::IDENTITY,
                    Color::from_rgb8(0xff, 0xd2, 0x4d),
                    None,
                    &b,
                );
                scene.pop_layer();
                scene.stroke(
                    &Stroke::new(3.0).with_dashes(0.0, [8.0, 6.0]),
                    Affine::IDENTITY,
                    INK,
                    None,
                    &Circle::new(c, rad * 1.45),
                );
            }
        }
        let l = text.layout(
            label,
            13.0,
            600.0,
            INK,
            (card_w - 28.0) as f32,
            Alignment::Start,
        );
        text::draw(scene, &l, x + 14.0, cy + card_h - 32.0);
    }
    let rows = labels.len().div_ceil(per_row) as f64;
    y += rows * card_h + (rows - 1.0) * gap + 28.0;

    // Multilingual text card: shaping, bidi, fallback fonts, wrapping.
    let lines: Vec<_> = SAMPLES
        .iter()
        .map(|(label, s)| {
            let align = if label.starts_with("Arabic") {
                Alignment::End
            } else {
                Alignment::Start
            };
            (
                text.layout(
                    label,
                    12.0,
                    600.0,
                    MUTED,
                    (col - 40.0) as f32,
                    Alignment::Start,
                ),
                text.layout(s, 20.0, 400.0, INK, (col - 40.0) as f32, align),
            )
        })
        .collect();
    let body_h: f64 = lines
        .iter()
        .map(|(a, b)| a.height() as f64 + b.height() as f64 + 14.0)
        .sum();
    let card = RoundedRect::new(margin, y, margin + col, y + body_h + 32.0, 14.0);
    scene.fill(Fill::NonZero, Affine::IDENTITY, CARD, None, &card);
    scene.stroke(&Stroke::new(1.0), Affine::IDENTITY, BORDER, None, &card);
    let mut ty = y + 18.0;
    for (label, sample) in &lines {
        text::draw(scene, label, margin + 20.0, ty);
        ty += label.height() as f64;
        text::draw(scene, sample, margin + 20.0, ty);
        ty += sample.height() as f64 + 14.0;
    }

    // Footer: live render stats (proves on-demand rendering: the frame count only moves on change).
    let stats = format!(
        "{:.0}×{:.0} lp · scale {:.2} · frame {} · last frame {:.1} ms · {}",
        w, h, info.scale, info.frame, info.last_frame_ms, info.adapter
    );
    let foot = text.layout(&stats, 12.0, 400.0, MUTED, col as f32, Alignment::Start);
    text::draw(
        scene,
        &foot,
        margin,
        (h - margin - foot.height() as f64).max(ty + 16.0),
    );
}
