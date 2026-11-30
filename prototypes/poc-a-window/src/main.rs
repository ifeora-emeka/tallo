//! POC A (docs/ROADMAP.md §3.2): does winit + wgpu + Vello give a stable GPU surface with
//! resize and scale-factor changes on all three OSes (incl. Wayland and X11)? Pass
//! condition: rounded rects, image and text; resize without flicker; scale change handled.
//!
//! `cargo run --release -p poc-a-window` opens the window. `-- --snapshot out.ppm` renders
//! one frame off-screen to a file (no window), for checking output without a display.
//! Throwaway prototype code, not product code.

mod scene;
mod text;

use std::sync::Arc;
use std::time::Instant;

use vello::util::{RenderContext, RenderSurface};
use vello::wgpu;
use vello::{AaConfig, AaSupport, RenderParams, Renderer, RendererOptions, Scene};
use winit::application::ApplicationHandler;
use winit::dpi::LogicalSize;
use winit::event::WindowEvent;
use winit::event_loop::{ActiveEventLoop, EventLoop};
use winit::window::{Window, WindowId};

const AA: AaConfig = AaConfig::Area;

fn renderer(device: &wgpu::Device) -> Result<Renderer, String> {
    Renderer::new(
        device,
        RendererOptions {
            antialiasing_support: AaSupport::area_only(),
            ..Default::default()
        },
    )
    .map_err(|e| format!("could not create Vello renderer: {e}"))
}

struct Gfx {
    window: Arc<Window>,
    surface: RenderSurface<'static>,
    renderer: Renderer,
}

struct App {
    cx: RenderContext,
    gfx: Option<Gfx>,
    text: text::Text,
    image: vello::peniko::ImageBrush,
    frame: u64,
    last_frame_ms: f64,
    adapter: String,
    resize_test: Option<ResizeTest>,
    exit_requested: bool,
}

/// `--resize-test`: the app resizes its own window every frame for a few seconds and
/// reports frame times and any frames the surface couldn't deliver.
struct ResizeTest {
    started: Instant,
    frame_ms: Vec<f64>,
    skipped: u32,
    reconfigured: u32,
    sizes_seen: std::collections::BTreeSet<(u32, u32)>,
}

const RESIZE_TEST_SECS: f64 = 5.0;

impl App {
    fn render(&mut self) {
        let Some(g) = &mut self.gfx else { return };
        let started = Instant::now();
        let size = g.window.inner_size();
        if size.width == 0 || size.height == 0 {
            return;
        }
        if g.surface.config.width != size.width || g.surface.config.height != size.height {
            self.cx
                .resize_surface(&mut g.surface, size.width, size.height);
        }
        let scale = g.window.scale_factor();
        let mut logical = Scene::new();
        self.frame += 1;
        let info = scene::Info {
            size: (size.width as f64 / scale, size.height as f64 / scale),
            scale,
            frame: self.frame,
            last_frame_ms: self.last_frame_ms,
            adapter: self.adapter.clone(),
        };
        scene::build(&mut logical, &mut self.text, &self.image, &info);
        let mut physical = Scene::new();
        physical.append(&logical, Some(vello::kurbo::Affine::scale(scale)));

        let dev = &self.cx.devices[g.surface.dev_id];
        let frame = match g.surface.surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(t)
            | wgpu::CurrentSurfaceTexture::Suboptimal(t) => t,
            wgpu::CurrentSurfaceTexture::Outdated | wgpu::CurrentSurfaceTexture::Lost => {
                self.cx.configure_surface(&g.surface);
                if let Some(t) = &mut self.resize_test {
                    t.reconfigured += 1;
                }
                g.window.request_redraw();
                return;
            }
            other => {
                eprintln!("skipping frame: surface not ready ({other:?})");
                if let Some(t) = &mut self.resize_test {
                    t.skipped += 1;
                }
                return;
            }
        };
        let params = RenderParams {
            base_color: vello::peniko::Color::WHITE,
            width: size.width,
            height: size.height,
            antialiasing_method: AA,
        };
        if let Err(e) = g.renderer.render_to_texture(
            &dev.device,
            &dev.queue,
            &physical,
            &g.surface.target_view,
            &params,
        ) {
            eprintln!("render failed: {e}");
            return;
        }
        let mut encoder = dev
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("blit"),
            });
        let view = frame
            .texture
            .create_view(&wgpu::TextureViewDescriptor::default());
        g.surface
            .blitter
            .copy(&dev.device, &mut encoder, &g.surface.target_view, &view);
        dev.queue.submit([encoder.finish()]);
        g.window.pre_present_notify();
        dev.queue.present(frame);
        self.last_frame_ms = started.elapsed().as_secs_f64() * 1e3;
        if let Some(t) = &mut self.resize_test {
            t.frame_ms.push(self.last_frame_ms);
            t.sizes_seen.insert((size.width, size.height));
            let elapsed = t.started.elapsed().as_secs_f64();
            if elapsed < RESIZE_TEST_SECS {
                // Sweep width and height on different periods so both shrink and grow.
                let w = 700.0 + 300.0 * (elapsed * 2.1).sin();
                let h = 560.0 + 160.0 * (elapsed * 1.3).cos();
                let _ = g.window.request_inner_size(LogicalSize::new(w, h));
                g.window.request_redraw();
            } else {
                // The first frame includes Vello's shader compilation; report it separately.
                let first = t.frame_ms.first().copied().unwrap_or(0.0);
                let mut ms = t.frame_ms[1.min(t.frame_ms.len())..].to_vec();
                if ms.is_empty() {
                    ms.push(first);
                }
                ms.sort_by(f64::total_cmp);
                let pct = |p: f64| ms[((ms.len() as f64 - 1.0) * p) as usize];
                println!(
                    "resize test: {} frames over {:.1} s, {} distinct sizes; first frame {:.0} ms; then median {:.1} ms, p95 {:.1} ms, max {:.1} ms; skipped {}, reconfigured {}",
                    t.frame_ms.len(),
                    elapsed,
                    t.sizes_seen.len(),
                    first,
                    pct(0.5),
                    pct(0.95),
                    pct(1.0),
                    t.skipped,
                    t.reconfigured
                );
                self.exit_requested = true;
                self.resize_test = None;
            }
        }
    }
}

impl ApplicationHandler for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.gfx.is_some() {
            return;
        }
        let attrs = Window::default_attributes()
            .with_title("Tallo POC A: GPU window")
            .with_inner_size(LogicalSize::new(980.0, 720.0))
            .with_min_inner_size(LogicalSize::new(360.0, 320.0));
        let window = match event_loop.create_window(attrs) {
            Ok(w) => Arc::new(w),
            Err(e) => {
                eprintln!("could not create window: {e}");
                event_loop.exit();
                return;
            }
        };
        let size = window.inner_size();
        let surface = pollster::block_on(self.cx.create_surface(
            window.clone(),
            size.width.max(1),
            size.height.max(1),
            wgpu::PresentMode::AutoVsync,
        ));
        let surface = match surface {
            Ok(s) => s,
            Err(e) => {
                eprintln!("could not create GPU surface: {e}");
                event_loop.exit();
                return;
            }
        };
        let dev = &self.cx.devices[surface.dev_id];
        let info = self.cx.devices[surface.dev_id].adapter().get_info();
        self.adapter = format!("{} ({:?})", info.name, info.backend);
        let renderer = match renderer(&dev.device) {
            Ok(r) => r,
            Err(e) => {
                eprintln!("{e}");
                event_loop.exit();
                return;
            }
        };
        self.gfx = Some(Gfx {
            window,
            surface,
            renderer,
        });
        if let Some(g) = &self.gfx {
            g.window.request_redraw();
        }
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        match event {
            WindowEvent::CloseRequested => event_loop.exit(),
            // Render straight away on resize so the new size never shows stale content.
            WindowEvent::Resized(_) | WindowEvent::ScaleFactorChanged { .. } => self.render(),
            WindowEvent::RedrawRequested => self.render(),
            _ => {}
        }
        if self.exit_requested {
            event_loop.exit();
        }
    }
}

/// Renders one frame off-screen and writes it as a binary PPM.
fn snapshot(path: &str, width: u32, height: u32, scale: f64) -> Result<(), String> {
    let mut cx = RenderContext::new();
    let dev_id = pollster::block_on(cx.device(None)).ok_or("no GPU adapter found")?;
    let dev = &cx.devices[dev_id];
    let info = dev.adapter().get_info();
    let mut renderer = renderer(&dev.device)?;
    let mut text = text::Text::new();
    let image = scene::sample_image();
    let mut logical = Scene::new();
    let t = Instant::now();
    scene::build(
        &mut logical,
        &mut text,
        &image,
        &scene::Info {
            size: (width as f64 / scale, height as f64 / scale),
            scale,
            frame: 1,
            last_frame_ms: 0.0,
            adapter: format!("{} ({:?}) snapshot", info.name, info.backend),
        },
    );
    let mut physical = Scene::new();
    physical.append(&logical, Some(vello::kurbo::Affine::scale(scale)));
    let texture = dev.device.create_texture(&wgpu::TextureDescriptor {
        label: Some("snapshot"),
        size: wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8Unorm,
        usage: wgpu::TextureUsages::STORAGE_BINDING | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
    let params = RenderParams {
        base_color: vello::peniko::Color::WHITE,
        width,
        height,
        antialiasing_method: AA,
    };
    renderer
        .render_to_texture(&dev.device, &dev.queue, &physical, &view, &params)
        .map_err(|e| format!("render failed: {e}"))?;
    let padded = (width * 4).div_ceil(256) * 256;
    let buffer = dev.device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("readback"),
        size: (padded * height) as u64,
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut encoder = dev
        .device
        .create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("copy"),
        });
    encoder.copy_texture_to_buffer(
        texture.as_image_copy(),
        wgpu::TexelCopyBufferInfo {
            buffer: &buffer,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(padded),
                rows_per_image: None,
            },
        },
        wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
    );
    dev.queue.submit([encoder.finish()]);
    let slice = buffer.slice(..);
    let (tx, rx) = std::sync::mpsc::channel();
    slice.map_async(wgpu::MapMode::Read, move |r| {
        let _ = tx.send(r);
    });
    vello::util::block_on_wgpu(&dev.device, async {});
    let _ = dev.device.poll(wgpu::PollType::wait_indefinitely());
    rx.recv()
        .map_err(|e| e.to_string())?
        .map_err(|e| format!("map failed: {e}"))?;
    let data = slice
        .get_mapped_range()
        .map_err(|e| format!("map failed: {e}"))?;
    let mut out = format!("P6\n{width} {height}\n255\n").into_bytes();
    for row in 0..height {
        let start = (row * padded) as usize;
        for px in data[start..start + (width * 4) as usize].chunks_exact(4) {
            out.extend_from_slice(&px[..3]);
        }
    }
    std::fs::write(path, out).map_err(|e| format!("writing {path}: {e}"))?;
    println!(
        "wrote {path} ({width}x{height} at scale {scale}) in {:.1} ms on {} ({:?})",
        t.elapsed().as_secs_f64() * 1e3,
        info.name,
        info.backend
    );
    Ok(())
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if let Some(i) = args.iter().position(|a| a == "--snapshot") {
        let path = args.get(i + 1).map_or("poc-a.ppm", String::as_str);
        let scale: f64 = args
            .iter()
            .position(|a| a == "--scale")
            .and_then(|j| args.get(j + 1)?.parse().ok())
            .unwrap_or(1.0);
        let w: u32 = args
            .iter()
            .position(|a| a == "--width")
            .and_then(|j| args.get(j + 1)?.parse().ok())
            .unwrap_or(980);
        let (w, h) = ((w as f64 * scale) as u32, (720.0 * scale) as u32);
        if let Err(e) = snapshot(path, w, h, scale) {
            eprintln!("snapshot failed: {e}");
            std::process::exit(1);
        }
        return;
    }
    let event_loop = match EventLoop::new() {
        Ok(l) => l,
        Err(e) => {
            eprintln!("could not start the event loop: {e}");
            std::process::exit(1);
        }
    };
    let mut app = App {
        cx: RenderContext::new(),
        gfx: None,
        text: text::Text::new(),
        image: scene::sample_image(),
        frame: 0,
        last_frame_ms: 0.0,
        adapter: String::new(),
        resize_test: args
            .iter()
            .any(|a| a == "--resize-test")
            .then(|| ResizeTest {
                started: Instant::now(),
                frame_ms: Vec::new(),
                skipped: 0,
                reconfigured: 0,
                sizes_seen: Default::default(),
            }),
        exit_requested: false,
    };
    if let Err(e) = event_loop.run_app(&mut app) {
        eprintln!("event loop error: {e}");
        std::process::exit(1);
    }
}
