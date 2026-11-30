# POC A: Window + GPU surface

**Question (ROADMAP §3.2):** does winit + wgpu + Vello give a stable surface with resize and scale changes on all three OSes, including Wayland and X11?
**Pass condition:** rounded rects, image and text; resize without flicker; scale change handled.

## What it does

One window, drawn entirely on the GPU with Vello:
- rounded rectangles with borders and soft shadows,
- a linear gradient,
- a generated image clipped to rounded corners,
- dashed strokes and a multiply blend,
- multilingual text laid out by Parley: English, Arabic (right-to-left), Hindi, Chinese/Japanese/Korean and colour emoji, with system font fallback.

The scene is built in logical pixels and scaled by the window's scale factor. It renders **on demand**: a frame is drawn only on resize, scale change or redraw, and the frame counter in the footer proves it stays put when idle. The cards and text reflow as the window narrows.

Modes:

```bash
cd prototypes
cargo run --release -p poc-a-window                          # the window
cargo run --release -p poc-a-window -- --resize-test         # resizes itself for 5 s, prints frame stats
cargo run --release -p poc-a-window -- --snapshot out.ppm --scale 2 --width 520   # off-screen render, no window
WAYLAND_DISPLAY= cargo run --release -p poc-a-window -- --resize-test             # force X11 on Linux
```

## Results: Linux laptop (Intel Iris Plus / Vulkan, GNOME 50)

| Check | Wayland | X11 (XWayland) |
|---|---|---|
| Scene renders correctly at 1× and 2× (snapshots inspected) | ✅ | ✅ (same renderer) |
| Resize test: frames / distinct sizes in 5 s | 159 / 159 | 156 / 154 |
| Frame time while resizing: median / p95 / max | 10.8 / 13.8 / 55 ms | 21.5 / 42.7 / 59 ms |
| Frames skipped or surface reconfigured | 0 / 0 | 0 / 0 |
| **First frame** (includes shader compilation) | ~1.2 s | ~1.2 s |

## Findings

1. **The pass condition is met on Linux.** Shapes, image, clipping, blending and text all render correctly. Resizing continuously delivered a frame at every size with no skipped frames, on both Wayland and X11. Scale is handled by rendering at physical size from a logical scene.
2. **The first frame takes about 1.2 s**, because Vello compiles its GPU shaders at start-up. That's a cold-start problem (the window would appear late). Fixes to try in Stage 1: wgpu's pipeline cache (`RendererOptions::pipeline_cache`), and compiling in the background while showing the window.
3. **X11 is about 2× slower than Wayland here**, but this is X11 running through XWayland. Native X11 still needs testing on a real X11 desktop.
4. **Linux font discovery doesn't need fontconfig dev headers.** fontique's `fontconfig-dlopen` feature loads it at runtime, so building needs no extra system packages and prebuilt runtimes ship no extra dependency.
5. **The emoji "family" ZWJ sequence draws as one glyph but without full colour.** That's a text detail for POC B.

## Not yet covered

- [ ] Windows and macOS: builds in CI, but no window was opened there (no machine).
- [ ] A real scale-factor change, such as moving the window to a monitor with a different scale. Only 1× and 2× renders were checked.
- [ ] CPU fallback for machines without a usable GPU: `vello_cpu`, ARCHITECTURE §9.10.
- [ ] Idle CPU measurement; it renders on demand by design, but that hasn't been measured.
