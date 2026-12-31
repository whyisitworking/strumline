//! The graphics chip: runs shaders on pictures and reads the result back.
use crate::video::Size;
use anyhow::{Context, Result, bail, ensure};
use bytemuck::NoUninit;
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
use std::sync::{Arc, Mutex, Weak};
use wgpu::{BindGroupDescriptor, BindGroupEntry, BindingResource, BufferUsages, TextureFormat, TextureUsages};

const NONE: &str = "This Mac has no graphics chip that strumline can use for scenes. Figures on black still work.";

/// Bytes behind a result, for the stamp. As many as a pixel of a bright picture has.
const TAIL: u64 = 8;

pub struct Gpu {
    device: wgpu::Device,
    queue: wgpu::Queue,
    show: Shader,
    show_light: Shader,
    video: Shader,
    sums: Shader,
    stamp: Shader,
    /// Working textures that no picture is using now.
    spare: Mutex<Vec<Desk>>,
    /// How many times work was sent to the graphics chip.
    sent: AtomicU32,
}

/// A compute shader with a `main` that covers its output in squares of 8 x 8. Its bindings are, in this order: its numbers,
/// the textures it reads, the texture it writes.
pub struct Shader(wgpu::ComputePipeline);

/// Up to four numbers for each pixel.
#[derive(Clone)]
pub struct Texture {
    texture: wgpu::Texture,
    view: wgpu::TextureView,
}

/// What one picture works with, used again for a later one.
#[derive(Default)]
struct Desk {
    textures: Vec<Texture>,
    /// The finished bytes on the graphics chip, and where the processor can read them.
    result: Option<[wgpu::Buffer; 2]>,
}

/// What becomes of a finished picture.
#[derive(Clone, Copy, PartialEq)]
pub enum Out {
    /// Bytes for blue, green, red and an unused one.
    Bytes,
    /// Light brighter than white, in 16-bit floats.
    Light,
    /// What an HDR video needs, see `video.wgsl`. Behind it are the sums of `sums.wgsl`, for so many squares side by side.
    Video { across: u32 },
}

impl Out {
    fn length(self, size: Size) -> u64 {
        let (width, height) = (size.width as u64, size.height as u64);
        match self {
            Out::Bytes => width * height * 4,
            Out::Light => width * height * 8,
            Out::Video { across } => width * height * 6 + across as u64 * height * 12,
        }
    }
}

/// A shader with all that it reads and writes, and in how many squares it runs.
struct Step {
    shader: wgpu::ComputePipeline,
    bind: wgpu::BindGroup,
    squares: [u32; 2],
}

/// A picture that is being made.
pub struct Frame<'a> {
    gpu: &'a Gpu,
    steps: Vec<Step>,
    spare: Vec<Texture>,
    used: Vec<Texture>,
    /// Those that were filled by the processor. That happens before any shader runs, so they can be filled once in a picture.
    filled: Vec<Texture>,
    /// Whether textures were given back for later steps.
    reused: bool,
    shown: Option<Texture>,
}

impl Gpu {
    /// The one that is in use already, or a new one. Pictures of two scenes can only be mixed when both have the same.
    pub fn shared() -> Result<Arc<Gpu>> {
        static SHARED: Mutex<Weak<Gpu>> = Mutex::new(Weak::new());
        let mut shared = SHARED.lock().unwrap();
        if let Some(gpu) = shared.upgrade() {
            return Ok(gpu);
        }
        let gpu = Arc::new(Gpu::new()?);
        *shared = Arc::downgrade(&gpu);
        Ok(gpu)
    }

    pub fn new() -> Result<Gpu> {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
        let options = wgpu::RequestAdapterOptions { power_preference: wgpu::PowerPreference::HighPerformance, ..Default::default() };
        let adapter = pollster::block_on(instance.request_adapter(&options)).context(NONE)?;
        let wanted = wgpu::DeviceDescriptor { required_limits: adapter.limits(), ..Default::default() };
        let (device, queue) = pollster::block_on(adapter.request_device(&wanted)).context(NONE)?;
        let show = compile(&device, "show", include_str!("show.wgsl"));
        let show_light = compile(&device, "show_light", include_str!("show_light.wgsl"));
        let video = compile(&device, "video", include_str!("video.wgsl"));
        let sums = compile(&device, "sums", include_str!("sums.wgsl"));
        let stamp = compile(&device, "stamp", include_str!("stamp.wgsl"));
        Ok(Gpu { device, queue, show, show_light, video, sums, stamp, spare: Mutex::default(), sent: AtomicU32::new(0) })
    }

    pub fn shader(&self, name: &str, wgsl: &str) -> Shader {
        compile(&self.device, name, wgsl)
    }

    /// Does work that the graphics chip may refuse, because of its size or for want of memory, and says why if it does.
    /// Without this, refused work would end the program.
    pub fn careful<R>(&self, work: impl FnOnce() -> R) -> Result<R> {
        let memory = self.device.push_error_scope(wgpu::ErrorFilter::OutOfMemory);
        let limits = self.device.push_error_scope(wgpu::ErrorFilter::Validation);
        let done = work();
        let errors = [pollster::block_on(limits.pop()), pollster::block_on(memory.pop())];
        match errors.into_iter().flatten().next() {
            // A mistake in a shader would end here too.
            Some(why) => bail!("{why}"),
            None => Ok(done),
        }
    }

    /// A texture that stays. `layers` is 0 for a plain picture.
    pub fn keep(&self, width: u32, height: u32, layers: u32, format: TextureFormat) -> Texture {
        let usage = TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST;
        // Not every format can be written by a shader, and only these are.
        let written = format == TextureFormat::Rgba16Float;
        let texture = self.device.create_texture(&wgpu::TextureDescriptor {
            label: None,
            size: wgpu::Extent3d { width, height, depth_or_array_layers: layers.max(1) },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: if written { usage | TextureUsages::STORAGE_BINDING } else { usage },
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        let dimension = if layers == 0 { wgpu::TextureViewDimension::D2 } else { wgpu::TextureViewDimension::D2Array };
        let view = texture.create_view(&wgpu::TextureViewDescriptor { dimension: Some(dimension), ..Default::default() });
        Texture { texture, view }
    }

    /// Fills the first layer of a texture, row by row.
    pub fn fill(&self, texture: &Texture, pixels: &[u8]) {
        let size = wgpu::Extent3d { depth_or_array_layers: 1, ..texture.texture.size() };
        let row = wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some((pixels.len() / size.height as usize) as u32),
            rows_per_image: None,
        };
        self.queue.write_texture(texture.texture.as_image_copy(), pixels, row, size);
    }

    /// Runs shaders without making a picture, and waits for them.
    pub fn work(&self, body: impl FnOnce(&mut Frame)) -> Result<()> {
        let mut frame = self.start(vec![]);
        body(&mut frame);
        self.finish(&mut frame, &self.stamp, None, [1; 2], &self.results(0), 0).map(drop)
    }

    /// Makes one picture: `body` runs the shaders and says what to show. Many threads can do this at once.
    /// What the graphics chip refuses is an error, as in `careful`.
    pub fn frame(&self, size: Size, out: Out, body: impl FnOnce(&mut Frame)) -> Result<Vec<u8>> {
        self.careful(|| self.make(size, out, body)).flatten()
    }

    fn make(&self, size: Size, out: Out, body: impl FnOnce(&mut Frame)) -> Result<Vec<u8>> {
        let desk = self.spare.lock().unwrap().pop().unwrap_or_default();
        let length = out.length(size);
        let result = desk.result.filter(|r| r[0].size() == length + TAIL).unwrap_or_else(|| self.results(length));
        let mut frame = self.start(desk.textures);
        body(&mut frame);
        let shown = frame.shown.take().expect("every picture shows something");
        assert_eq!((shown.width(), shown.height()), (size.width as u32, size.height as u32));
        let (wide, high) = (shown.width(), shown.height());
        let (last, squares) = match out {
            Out::Bytes => (&self.show, [wide, high]),
            Out::Light => (&self.show_light, [wide, high]),
            Out::Video { across } => {
                let bind = [(0, BindingResource::TextureView(&shown.view)), (1, result[0].as_entire_binding())];
                frame.dispatch(&self.video, bind, wide / 2, high);
                (&self.sums, [across, high])
            }
        };
        let pixels = self.finish(&mut frame, last, Some(&shown), squares, &result, length)?;
        // Textures that this picture had no use for, such as those of another size, are let go.
        frame.used.append(&mut frame.filled);
        if frame.reused {
            frame.used.append(&mut frame.spare);
        }
        self.spare.lock().unwrap().push(Desk { textures: frame.used, result: Some(result) });
        Ok(pixels)
    }

    /// Room for so many bytes and a stamp: on the graphics chip, and where the processor can read it.
    fn results(&self, length: u64) -> [wgpu::Buffer; 2] {
        [BufferUsages::STORAGE | BufferUsages::COPY_SRC, BufferUsages::MAP_READ | BufferUsages::COPY_DST]
            .map(|usage| self.buffer(length + TAIL, usage))
    }

    fn buffer(&self, size: u64, usage: BufferUsages) -> wgpu::Buffer {
        self.device.create_buffer(&wgpu::BufferDescriptor { label: None, size, usage, mapped_at_creation: false })
    }

    /// Numbers for a shader.
    fn numbers(&self, contents: &[u8]) -> wgpu::Buffer {
        let buffer = self.buffer(contents.len() as u64, BufferUsages::UNIFORM | BufferUsages::COPY_DST);
        self.queue.write_buffer(&buffer, 0, contents);
        buffer
    }

    /// Does all the steps of a frame and `last`, which covers `squares` and after which `length` bytes are written, and gives those.
    ///
    /// wgpu does not say when the graphics chip gives up on work, for example for want of memory. Then an older picture would be
    /// read. So `last` also leaves a number behind the bytes that was never there before. All steps are one pass, because the chip
    /// does a pass as a whole or not at all. The number is brought in after the pictures that the steps read, almost always with
    /// the same upload.
    fn finish(
        &self,
        frame: &mut Frame,
        last: &Shader,
        shown: Option<&Texture>,
        [width, height]: [u32; 2],
        result: &[wgpu::Buffer; 2],
        length: u64,
    ) -> Result<Vec<u8>> {
        let stamp = self.sent.fetch_add(1, Relaxed).wrapping_add(1);
        let numbers = self.numbers(bytemuck::bytes_of(&[stamp, width, stamp, stamp]));
        let bind = shown.iter().map(|shown| (0, BindingResource::TextureView(&shown.view)));
        let bind = bind.chain([(1, result[0].as_entire_binding()), (2, numbers.as_entire_binding())]);
        frame.dispatch(last, bind, width, height);

        let mut encoder = self.device.create_command_encoder(&Default::default());
        let mut pass = encoder.begin_compute_pass(&Default::default());
        for Step { shader, bind, squares } in frame.steps.drain(..) {
            pass.set_pipeline(&shader);
            pass.set_bind_group(0, &bind, &[]);
            pass.dispatch_workgroups(squares[0], squares[1], 1);
        }
        drop(pass);
        encoder.copy_buffer_to_buffer(&result[0], 0, &result[1], 0, length + TAIL);
        let sent = self.queue.submit([encoder.finish()]);
        result[1].map_async(wgpu::MapMode::Read, .., |_| {});
        self.device.poll(wgpu::PollType::Wait { submission_index: sent, timeout: None }).context("The graphics chip stopped")?;
        let bytes = {
            let read = result[1].get_mapped_range(..)?;
            let (bytes, tail) = read.split_at(length as usize);
            ensure!(tail[..4] == stamp.to_ne_bytes(), "The graphics chip did not finish its work");
            bytes.to_vec()
        };
        result[1].unmap();
        Ok(bytes)
    }

    fn start(&self, spare: Vec<Texture>) -> Frame<'_> {
        Frame { gpu: self, steps: vec![], spare, used: vec![], filled: vec![], reused: false, shown: None }
    }
}

fn compile(device: &wgpu::Device, name: &str, wgsl: &str) -> Shader {
    let module =
        device.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some(name), source: wgpu::ShaderSource::Wgsl(wgsl.into()) });
    Shader(device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
        label: Some(name),
        layout: None,
        module: &module,
        entry_point: None,
        compilation_options: Default::default(),
        cache: None,
    }))
}

impl Texture {
    pub fn width(&self) -> u32 {
        self.texture.width()
    }

    pub fn height(&self) -> u32 {
        self.texture.height()
    }

    /// One layer as a plain picture.
    pub fn layer(&self, number: u32) -> Texture {
        let one = wgpu::TextureViewDescriptor {
            dimension: Some(wgpu::TextureViewDimension::D2),
            base_array_layer: number,
            array_layer_count: Some(1),
            ..Default::default()
        };
        Texture { texture: self.texture.clone(), view: self.texture.create_view(&one) }
    }
}

impl Frame<'_> {
    /// A texture to work with, for this picture only. It may still hold an older picture.
    pub fn texture(&mut self, width: u32, height: u32) -> Texture {
        let texture = self.borrow(width, height, TextureFormat::Rgba16Float);
        self.used.push(texture.clone());
        texture
    }

    /// Brings in a picture with rows of blue, green, red and an unused byte.
    pub fn upload(&mut self, width: u32, height: u32, pixels: &[u8]) -> Texture {
        let texture = self.borrow(width, height, TextureFormat::Bgra8Unorm);
        self.filled.push(texture.clone());
        self.gpu.fill(&texture, pixels);
        texture
    }

    /// Brings in a picture with 16-bit floats for red, green, blue and an unused one.
    pub fn upload_light(&mut self, width: u32, height: u32, light: &[u16]) -> Texture {
        let texture = self.borrow(width, height, TextureFormat::Rgba16Float);
        self.filled.push(texture.clone());
        self.gpu.fill(&texture, bytemuck::cast_slice(light));
        texture
    }

    fn borrow(&mut self, width: u32, height: u32, format: TextureFormat) -> Texture {
        let fits = |t: &Texture| (t.width(), t.height(), t.texture.format()) == (width, height, format);
        match self.spare.iter().position(fits) {
            Some(i) => self.spare.swap_remove(i),
            None => self.gpu.keep(width, height, 0, format),
        }
    }

    /// Runs a shader over the whole of `output`. A shader without numbers gets `()`, and has no binding 0.
    pub fn run(&mut self, shader: &Shader, numbers: &impl NoUninit, inputs: &[&Texture], output: &Texture) {
        let contents = bytemuck::bytes_of(numbers);
        let buffer = (!contents.is_empty()).then(|| self.gpu.numbers(contents));
        let numbers = buffer.iter().map(|b| (0, b.as_entire_binding()));
        let textures = inputs.iter().copied().chain([output]).map(|t| BindingResource::TextureView(&t.view));
        self.dispatch(shader, numbers.chain((1..).zip(textures)), output.width(), output.height());
    }

    fn dispatch<'b>(&mut self, shader: &Shader, bind: impl IntoIterator<Item = (u32, BindingResource<'b>)>, width: u32, height: u32) {
        let entries: Vec<_> = bind.into_iter().map(|(binding, resource)| BindGroupEntry { binding, resource }).collect();
        let layout = shader.0.get_bind_group_layout(0);
        let group = self.gpu.device.create_bind_group(&BindGroupDescriptor { label: None, layout: &layout, entries: &entries });
        self.steps.push(Step { shader: shader.0.clone(), bind: group, squares: [width.div_ceil(8), height.div_ceil(8)] });
    }

    /// Lets later steps work with the textures of the steps so far, except for `kept`. This saves a lot of memory.
    pub fn reuse(&mut self, kept: &[Texture]) {
        let (keep, free) = self.used.drain(..).partition(|t| kept.iter().any(|kept| kept.texture == t.texture));
        self.used = keep;
        self.reused = true;
        self.spare.extend::<Vec<Texture>>(free);
    }

    /// Makes this the finished picture. It must have the size of the picture.
    pub fn show(&mut self, texture: &Texture) {
        self.shown = Some(texture.clone());
    }
}
