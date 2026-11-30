//! A window-backed Vello surface: create, resize, and present a logical-pixel scene.
//! Shared by POC A and POC F.

use std::sync::Arc;

use vello::kurbo::Affine;
use vello::util::{RenderContext, RenderSurface};
use vello::wgpu;
use vello::{AaConfig, AaSupport, RenderParams, Renderer, RendererOptions, Scene};
use winit::window::Window;

pub const AA: AaConfig = AaConfig::Area;

pub fn renderer(device: &wgpu::Device) -> Result<Renderer, String> {
    Renderer::new(
        device,
        RendererOptions {
            antialiasing_support: AaSupport::area_only(),
            ..Default::default()
        },
    )
    .map_err(|e| format!("could not create Vello renderer: {e}"))
}

/// Outcome of presenting one frame.
#[derive(Debug, PartialEq, Eq)]
pub enum Presented {
    Yes,
    /// The surface was outdated or lost and has been reconfigured; draw again.
    Reconfigured,
    /// The surface wasn't ready (timeout, occluded); skip this frame.
    Skipped,
}

pub struct GpuWindow {
    pub window: Arc<Window>,
    pub surface: RenderSurface<'static>,
    pub renderer: Renderer,
    pub adapter: String,
}

impl GpuWindow {
    pub fn new(cx: &mut RenderContext, window: Arc<Window>) -> Result<Self, String> {
        let size = window.inner_size();
        let surface = pollster::block_on(cx.create_surface(
            window.clone(),
            size.width.max(1),
            size.height.max(1),
            wgpu::PresentMode::AutoVsync,
        ))
        .map_err(|e| format!("could not create GPU surface: {e}"))?;
        let dev = &cx.devices[surface.dev_id];
        let info = dev.adapter().get_info();
        let renderer = renderer(&dev.device)?;
        Ok(Self {
            window,
            surface,
            renderer,
            adapter: format!("{} ({:?})", info.name, info.backend),
        })
    }

    /// Logical size of the window's content area.
    pub fn logical_size(&self) -> (f64, f64) {
        let s = self.window.inner_size();
        let scale = self.window.scale_factor();
        (s.width as f64 / scale, s.height as f64 / scale)
    }

    /// Renders a scene built in logical pixels, scaled to the window's scale factor.
    pub fn present(&mut self, cx: &RenderContext, logical: &Scene) -> Result<Presented, String> {
        let size = self.window.inner_size();
        if size.width == 0 || size.height == 0 {
            return Ok(Presented::Skipped);
        }
        if self.surface.config.width != size.width || self.surface.config.height != size.height {
            cx.resize_surface(&mut self.surface, size.width, size.height);
        }
        let mut physical = Scene::new();
        physical.append(logical, Some(Affine::scale(self.window.scale_factor())));
        let dev = &cx.devices[self.surface.dev_id];
        let frame = match self.surface.surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(t)
            | wgpu::CurrentSurfaceTexture::Suboptimal(t) => t,
            wgpu::CurrentSurfaceTexture::Outdated | wgpu::CurrentSurfaceTexture::Lost => {
                cx.configure_surface(&self.surface);
                return Ok(Presented::Reconfigured);
            }
            _ => return Ok(Presented::Skipped),
        };
        let params = RenderParams {
            base_color: vello::peniko::Color::WHITE,
            width: size.width,
            height: size.height,
            antialiasing_method: AA,
        };
        self.renderer
            .render_to_texture(
                &dev.device,
                &dev.queue,
                &physical,
                &self.surface.target_view,
                &params,
            )
            .map_err(|e| format!("render failed: {e}"))?;
        let mut encoder = dev
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("blit"),
            });
        let view = frame
            .texture
            .create_view(&wgpu::TextureViewDescriptor::default());
        self.surface
            .blitter
            .copy(&dev.device, &mut encoder, &self.surface.target_view, &view);
        dev.queue.submit([encoder.finish()]);
        self.window.pre_present_notify();
        dev.queue.present(frame);
        Ok(Presented::Yes)
    }
}
