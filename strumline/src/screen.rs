//! Puts pictures into a window.
use crate::video::Size;
use anyhow::{Context, Result};
use std::sync::Arc;
use wgpu::{BindingResource, CurrentSurfaceTexture, SurfaceColorSpace, TextureFormat, TextureUsages};
use winit::window::Window;

const NONE: &str = "This Mac has no graphics chip that strumline can use for a window";

pub struct Screen {
    surface: wgpu::Surface<'static>,
    settings: wgpu::SurfaceConfiguration,
    device: wgpu::Device,
    queue: wgpu::Queue,
    pipeline: wgpu::RenderPipeline,
    smoothly: wgpu::Sampler,
    picture: Option<(wgpu::Texture, wgpu::BindGroup)>,
}

impl Screen {
    /// A `bright` one shows light brighter than white, where the screen can.
    pub fn new(window: Arc<Window>, bright: bool) -> Result<Screen> {
        let size = window.inner_size();
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
        let surface = instance.create_surface(window).context(NONE)?;
        let options = wgpu::RequestAdapterOptions { compatible_surface: Some(&surface), ..Default::default() };
        let adapter = pollster::block_on(instance.request_adapter(&options)).context(NONE)?;
        let (device, queue) = pollster::block_on(adapter.request_device(&Default::default())).context(NONE)?;
        let mut settings = surface.get_default_config(&adapter, size.width.max(1), size.height.max(1)).context(NONE)?;
        (settings.format, settings.color_space) = match bright {
            true => (TextureFormat::Rgba16Float, SurfaceColorSpace::ExtendedSrgbLinear),
            false => (TextureFormat::Bgra8Unorm, SurfaceColorSpace::Auto),
        };
        settings.present_mode = wgpu::PresentMode::AutoVsync;
        surface.configure(&device, &settings);
        let module = device.create_shader_module(wgpu::include_wgsl!("preview.wgsl"));
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: None,
            layout: None,
            vertex: wgpu::VertexState { module: &module, entry_point: None, compilation_options: Default::default(), buffers: &[] },
            fragment: Some(wgpu::FragmentState {
                module: &module,
                entry_point: None,
                compilation_options: Default::default(),
                targets: &[Some(settings.format.into())],
            }),
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            multiview_mask: None,
            cache: None,
        });
        let smoothly = device.create_sampler(&wgpu::SamplerDescriptor {
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        Ok(Screen { surface, settings, device, queue, pipeline, smoothly, picture: None })
    }

    pub fn resize(&mut self, width: u32, height: u32) {
        (self.settings.width, self.settings.height) = (width.max(1), height.max(1));
        self.surface.configure(&self.device, &self.settings);
        self.draw();
    }

    /// Shows a new picture, in the format of the window.
    pub fn show(&mut self, pixels: &[u8], size: Size) {
        let (width, height) = (size.width as u32, size.height as u32);
        let fits = |(texture, _): &(wgpu::Texture, wgpu::BindGroup)| (texture.width(), texture.height()) == (width, height);
        if !self.picture.as_ref().is_some_and(fits) {
            let texture = self.device.create_texture(&wgpu::TextureDescriptor {
                label: None,
                size: wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: self.settings.format,
                usage: TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST,
                view_formats: &[],
                texture_binding_view_dimension: None,
            });
            let view = texture.create_view(&Default::default());
            let entries = [BindingResource::TextureView(&view), BindingResource::Sampler(&self.smoothly)];
            let group = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: None,
                layout: &self.pipeline.get_bind_group_layout(0),
                entries: &[0, 1].map(|i| wgpu::BindGroupEntry { binding: i, resource: entries[i as usize].clone() }),
            });
            self.picture = Some((texture, group));
        }
        let (texture, _) = self.picture.as_ref().expect("it was just made");
        let row =
            wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some((pixels.len() / height as usize) as u32), rows_per_image: None };
        self.queue.write_texture(texture.as_image_copy(), pixels, row, texture.size());
        self.draw();
    }

    /// Draws the last picture again. A window that is covered takes none, and is drawn when it is seen again.
    pub fn draw(&mut self) {
        let frame = match self.surface.get_current_texture() {
            CurrentSurfaceTexture::Success(frame) | CurrentSurfaceTexture::Suboptimal(frame) => frame,
            CurrentSurfaceTexture::Outdated | CurrentSurfaceTexture::Lost => return self.surface.configure(&self.device, &self.settings),
            _ => return,
        };
        let view = frame.texture.create_view(&Default::default());
        let mut encoder = self.device.create_command_encoder(&Default::default());
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store },
                })],
                ..Default::default()
            });
            if let Some((texture, group)) = &self.picture {
                // Black bars, not a stretched picture.
                let (wide, high) = (frame.texture.width() as f32, frame.texture.height() as f32);
                let scale = (wide / texture.width() as f32).min(high / texture.height() as f32);
                let (width, height) = ((texture.width() as f32 * scale).min(wide), (texture.height() as f32 * scale).min(high));
                pass.set_viewport(
                    ((wide - width) / 2.0).round(),
                    ((high - height) / 2.0).round().min(high - height),
                    width,
                    height,
                    0.0,
                    1.0,
                );
                pass.set_pipeline(&self.pipeline);
                pass.set_bind_group(0, group, &[]);
                pass.draw(0..3, 0..1);
            }
        }
        self.queue.submit([encoder.finish()]);
        self.queue.present(frame);
    }
}
