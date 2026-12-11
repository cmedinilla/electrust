//! GPU presentation: shared wgpu devices and Vello renderers, one surface per window.

use std::collections::HashMap;
use std::collections::hash_map::Entry;
use std::num::NonZeroUsize;
use std::sync::Arc;

use anyhow::{Context, anyhow};
use vello::peniko::Color;
use vello::util::{RenderContext, RenderSurface};
use vello::wgpu::{self, CurrentSurfaceTexture};
use vello::{AaConfig, AaSupport, RenderParams, Renderer, RendererOptions, Scene};
use winit::window::Window;

use crate::gpu_budget::{self, CapacityWatch, Work};

/// GPU state shared by every window: the wgpu instance/devices and one Vello renderer
/// per device (compatible surfaces reuse the same device).
pub struct Gpu {
    context: RenderContext,
    renderers: HashMap<usize, Renderer>,
    /// What Vello's bump buffers hold; every renderer of the process shares the size.
    capacity: Work,
}

/// Outcome of [`Gpu::render`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Frame {
    Presented,
    /// The window is not visible: draw again when it is.
    Occluded,
    /// Nothing reached the screen, for the given reason: draw again right away.
    Retry(&'static str),
}

/// One window's swapchain plus Vello's intermediate target.
pub struct WindowSurface {
    surface: RenderSurface<'static>,
    watch: CapacityWatch,
}

impl Gpu {
    pub fn new() -> Self {
        gpu_budget::configure();
        Self {
            context: RenderContext::new(),
            renderers: HashMap::new(),
            capacity: Work::capacity(),
        }
    }

    pub fn create_surface(&mut self, window: Arc<Window>) -> anyhow::Result<WindowSurface> {
        let size = window.inner_size();
        let surface = pollster::block_on(self.context.create_surface(
            window,
            size.width.max(1),
            size.height.max(1),
            wgpu::PresentMode::AutoVsync,
        ))
        .context("failed to create the GPU surface")?;
        if let Entry::Vacant(slot) = self.renderers.entry(surface.dev_id) {
            let handle = &self.context.devices[surface.dev_id];
            let renderer = Renderer::new(
                &handle.device,
                RendererOptions {
                    use_cpu: false,
                    antialiasing_support: AaSupport::area_only(),
                    num_init_threads: NonZeroUsize::new(1),
                    pipeline_cache: None,
                },
            )
            .map_err(|e| anyhow!("failed to create the Vello renderer: {e}"))?;
            let adapter = handle.adapter().get_info();
            tracing::info!("GPU: {} ({:?})", adapter.name, adapter.backend);
            slot.insert(renderer);
        }
        Ok(WindowSurface {
            surface,
            watch: CapacityWatch::default(),
        })
    }

    pub fn resize(&self, target: &mut WindowSurface, width: u32, height: u32) {
        if width > 0 && height > 0 {
            self.context
                .resize_surface(&mut target.surface, width, height);
        }
    }

    /// Rasterizes `scene`, painted at `scale`, into the intermediate target and blits it
    /// to the swapchain.
    ///
    /// Returns [`Frame::Occluded`] or [`Frame::Retry`] when no frame could be acquired
    /// (a window that is not on screen yet, or a surface that had to be reconfigured):
    /// the caller must draw again later instead of treating the scene as painted.
    pub fn render(
        &mut self,
        target: &mut WindowSurface,
        scene: &Scene,
        scale: f64,
        base_color: Color,
    ) -> anyhow::Result<Frame> {
        // Rendered anyway: an overflow only drops the content that did not fit.
        if let Some(warning) = target
            .watch
            .observe(Work::estimate(scene, scale), self.capacity)
        {
            tracing::warn!("{warning}");
        }
        let surface = &target.surface;
        let handle = &self.context.devices[surface.dev_id];
        let (width, height) = (surface.config.width, surface.config.height);
        let renderer = self
            .renderers
            .get_mut(&surface.dev_id)
            .context("no renderer for the surface's device")?;

        renderer
            .render_to_texture(
                &handle.device,
                &handle.queue,
                scene,
                &surface.target_view,
                &RenderParams {
                    base_color,
                    width,
                    height,
                    antialiasing_method: AaConfig::Area,
                },
            )
            .map_err(|e| anyhow!("vello render failed: {e}"))?;

        let frame = match surface.surface.get_current_texture() {
            CurrentSurfaceTexture::Success(frame) | CurrentSurfaceTexture::Suboptimal(frame) => {
                frame
            }
            CurrentSurfaceTexture::Timeout => return Ok(Frame::Retry("timeout")),
            CurrentSurfaceTexture::Occluded => return Ok(Frame::Occluded),
            CurrentSurfaceTexture::Outdated | CurrentSurfaceTexture::Lost => {
                self.context.configure_surface(surface);
                return Ok(Frame::Retry("surface reconfigured"));
            }
            CurrentSurfaceTexture::Validation => {
                return Err(anyhow!("surface validation error while acquiring a frame"));
            }
        };

        let mut encoder = handle
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("electrust blit"),
            });
        let view = frame
            .texture
            .create_view(&wgpu::TextureViewDescriptor::default());
        surface
            .blitter
            .copy(&handle.device, &mut encoder, &surface.target_view, &view);
        handle.queue.submit([encoder.finish()]);
        handle.queue.present(frame);
        Ok(Frame::Presented)
    }
}
