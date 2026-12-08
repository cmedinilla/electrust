//! Offscreen rendering to PNG (`--headless --render-png <dir>`).
//!
//! Uses the same Vello renderer and background as the window, but renders into a
//! texture and reads it back instead of presenting to a surface. It exists so text
//! rendering can be checked visually without opening a window.

use std::fs::File;
use std::io::BufWriter;
use std::num::NonZeroUsize;
use std::path::{Path, PathBuf};

use anyhow::{Context, anyhow};
use ui_engine::{SceneTree, Viewport};
use vello::util::{DeviceHandle, RenderContext};
use vello::wgpu;
use vello::{AaConfig, AaSupport, RenderParams, Renderer, RendererOptions, Scene};

use crate::app::BACKGROUND;

/// wgpu requires buffer rows in texture copies to be aligned to this many bytes.
const ROW_ALIGN: u32 = wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;

pub struct Offscreen {
    context: RenderContext,
    device_id: usize,
    renderer: Renderer,
    dir: PathBuf,
    width: u32,
    height: u32,
    scale: f64,
}

impl Offscreen {
    pub fn new(dir: &Path, viewport: Viewport, scale: f64) -> anyhow::Result<Self> {
        std::fs::create_dir_all(dir).with_context(|| format!("cannot create {}", dir.display()))?;
        let mut context = RenderContext::new();
        let device_id = pollster::block_on(context.device(None))
            .context("no compatible GPU adapter for offscreen rendering")?;
        let renderer = Renderer::new(
            &context.devices[device_id].device,
            RendererOptions {
                use_cpu: false,
                antialiasing_support: AaSupport::area_only(),
                num_init_threads: NonZeroUsize::new(1),
                pipeline_cache: None,
            },
        )
        .map_err(|e| anyhow!("failed to create the Vello renderer: {e}"))?;
        Ok(Self {
            context,
            device_id,
            renderer,
            dir: dir.to_owned(),
            width: (viewport.width as f64 * scale).round() as u32,
            height: (viewport.height as f64 * scale).round() as u32,
            scale,
        })
    }

    /// Paints `tree` (which updates its paint cache) and writes it to `<dir>/<name>.png`.
    pub fn write(&mut self, tree: &mut SceneTree, name: &str) -> anyhow::Result<PathBuf> {
        let mut scene = Scene::new();
        tree.paint(&mut scene, self.scale);
        let pixels = self.render(&scene)?;
        let path = self.dir.join(format!("{name}.png"));
        let file =
            File::create(&path).with_context(|| format!("cannot write {}", path.display()))?;
        let mut encoder = png::Encoder::new(BufWriter::new(file), self.width, self.height);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        encoder.write_header()?.write_image_data(&pixels)?;
        println!("wrote {}", path.display());
        Ok(path)
    }

    /// Renders `scene` and returns tightly packed RGBA8 rows.
    fn render(&mut self, scene: &Scene) -> anyhow::Result<Vec<u8>> {
        let DeviceHandle { device, queue, .. } = &self.context.devices[self.device_id];
        let (width, height) = (self.width, self.height);
        let size = wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        };
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("electrust offscreen target"),
            size,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::STORAGE_BINDING | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let view = texture.create_view(&Default::default());
        self.renderer
            .render_to_texture(
                device,
                queue,
                scene,
                &view,
                &RenderParams {
                    base_color: BACKGROUND,
                    width,
                    height,
                    antialiasing_method: AaConfig::Area,
                },
            )
            .map_err(|e| anyhow!("offscreen render failed: {e}"))?;

        let padded_row = (width * 4).div_ceil(ROW_ALIGN) * ROW_ALIGN;
        let buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("electrust offscreen readback"),
            size: u64::from(padded_row) * u64::from(height),
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut encoder = device.create_command_encoder(&Default::default());
        encoder.copy_texture_to_buffer(
            texture.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &buffer,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(padded_row),
                    rows_per_image: None,
                },
            },
            size,
        );
        queue.submit([encoder.finish()]);

        let slice = buffer.slice(..);
        let (tx, rx) = std::sync::mpsc::channel();
        slice.map_async(wgpu::MapMode::Read, move |result| {
            let _ = tx.send(result);
        });
        device
            .poll(wgpu::PollType::wait_indefinitely())
            .map_err(|e| anyhow!("waiting for the GPU failed: {e}"))?;
        rx.recv()
            .context("readback callback was dropped")?
            .map_err(|e| anyhow!("mapping the readback buffer failed: {e}"))?;

        let data = slice
            .get_mapped_range()
            .map_err(|e| anyhow!("reading the readback buffer failed: {e:?}"))?;
        let row = (width * 4) as usize;
        let mut pixels = Vec::with_capacity(row * height as usize);
        for chunk in data.chunks(padded_row as usize).take(height as usize) {
            pixels.extend_from_slice(&chunk[..row]);
        }
        Ok(pixels)
    }
}
