//! The part that talks to the GPU: surface, textures, pipelines, drawing of the batches.

use core::fmt;
use core::time::Duration;

use hirahira_game::{PondView, Scene};
use hirahira_garden::Season;

use crate::backdrop::Backdrops;
use crate::brush;
use crate::frame::{Draw, Frame, Instance, Petal, Print, Scrolls, Texture};
use crate::ink::Stroke;
use crate::layout::Layout;
use crate::mount::Ornament;
use crate::painting::{Image, Painting};
use crate::pond::Figure;
#[cfg(not(target_arch = "wasm32"))]
use crate::qoi;
use crate::rig::{Form, Rigs};
use crate::tessellate::{Library, Vertex};
use crate::text::{GlyphVertex, Letters};

/// The instances the buffer holds at the start; it grows if needed.
const INITIAL_INSTANCES: usize = 1024;
/// The petals the buffer holds at the start; it grows if needed.
const INITIAL_PETALS: usize = 4096;
/// The ornaments the buffer holds at the start; it grows if needed.
const INITIAL_ORNAMENTS: usize = 16;
/// The letters the buffer holds at the start; it grows if needed.
const INITIAL_PRINTS: usize = 128;
/// The figures of the pond the buffer holds at the start; it grows if needed.
const INITIAL_FIGURES: usize = 64;

/// The drawing cannot be prepared.
#[derive(Debug)]
pub enum Error {
    /// The window does not accept a surface.
    Surface(wgpu::CreateSurfaceError),
    /// No suitable GPU.
    Adapter(wgpu::RequestAdapterError),
    /// The GPU refuses the device.
    Device(wgpu::RequestDeviceError),
    /// A bundled asset is damaged.
    #[cfg(not(target_arch = "wasm32"))]
    Asset(qoi::Error),
    /// The catalogue names a painting the program does not have.
    #[cfg(not(target_arch = "wasm32"))]
    Missing(&'static str),
    /// The surface is not compatible with the GPU.
    Unsupported,
    /// The drawn image cannot be read back.
    Readback,
}

impl fmt::Display for Error {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Surface(error) => write!(formatter, "surface: {error}"),
            Self::Adapter(error) => write!(formatter, "GPU: {error}"),
            Self::Device(error) => write!(formatter, "device: {error}"),
            #[cfg(not(target_arch = "wasm32"))]
            Self::Asset(error) => write!(formatter, "asset: {error}"),
            #[cfg(not(target_arch = "wasm32"))]
            Self::Missing(file) => write!(formatter, "missing painting {file}"),
            Self::Unsupported => formatter.write_str("surface not compatible with the GPU"),
            Self::Readback => formatter.write_str("drawn image not readable"),
        }
    }
}

impl std::error::Error for Error {}

/// Draws the scenes in a window.
#[derive(Debug)]
pub struct Renderer {
    surface: wgpu::Surface<'static>,
    config: wgpu::SurfaceConfiguration,
    painter: Painter,
    /// What the driver says of the GPU: the desktop app keeps only its vendor and generation for
    /// the anonymous statistics (ADR 0034).
    adapter: wgpu::AdapterInfo,
}

/// Device, textures and pipelines: draws a scene into any texture.
#[derive(Debug)]
struct Painter {
    device: wgpu::Device,
    queue: wgpu::Queue,
    pipeline: wgpu::RenderPipeline,
    /// The layout of the bind groups with an image and its sampler, to hang the paintings.
    images: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    /// A white pixel, for the colour of the backdrops that have not arrived yet.
    tone: wgpu::BindGroup,
    /// The painting of each season of the catalogue, in the order of [`Season::all`], if it has
    /// arrived.
    backgrounds: Vec<Option<wgpu::BindGroup>>,
    backdrops: Backdrops,
    instances: wgpu::Buffer,
    bytes: Vec<u8>,
    petals: Petals,
    ornaments: Ornaments,
    prints: Prints,
    figures: Figures,
    /// The flowers' rigs: the catalogue's, except in the tools.
    rigs: Rigs,
    /// The last frame drawn: refilled frame after frame, it keeps the room of its lists.
    frame: Frame,
}

/// The text's letters (ADR 0021): the tessellated shapes of the whole font, the pipeline and the
/// letters' buffer. Uses the brush stroke texture for the paper grain.
#[derive(Debug)]
struct Prints {
    pipeline: wgpu::RenderPipeline,
    vertices: wgpu::Buffer,
    indices: wgpu::Buffer,
    /// The indices of each glyph, in the font's order.
    ranges: Vec<core::ops::Range<u32>>,
    instances: wgpu::Buffer,
    bytes: Vec<u8>,
}

/// The pipeline of the pond of the title screen (ADR 0028), with its buffer: uses the brush stroke
/// texture for the grain.
#[derive(Debug)]
struct Figures {
    pipeline: wgpu::RenderPipeline,
    instances: wgpu::Buffer,
    bytes: Vec<u8>,
}

/// The pipeline of the scroll and the tablet, with its buffer: uses the brush stroke texture.
#[derive(Debug)]
struct Ornaments {
    pipeline: wgpu::RenderPipeline,
    instances: wgpu::Buffer,
    bytes: Vec<u8>,
}

/// Everything needed to draw the vector images: the tessellated shapes, the brush strokes, the
/// pipeline and the petals' buffer.
#[derive(Debug)]
struct Petals {
    pipeline: wgpu::RenderPipeline,
    brush: wgpu::BindGroup,
    vertices: wgpu::Buffer,
    indices: wgpu::Buffer,
    /// The indices of each shape, in the order of [`Form::all`] and then of [`Stroke::ALL`].
    shapes: Vec<core::ops::Range<u32>>,
    /// Where the hand-drawn strokes start in `shapes`.
    strokes: usize,
    instances: wgpu::Buffer,
    bytes: Vec<u8>,
}

impl Renderer {
    /// Prepares the drawing in the window `target`, `width` × `height` pixels in size. It is
    /// asynchronous because in the browser the GPU answers later; elsewhere
    /// [`block_on`](crate::block_on) is enough. The backdrops are not there yet: they are hung
    /// with [`Renderer::hang`] (ADR 0017).
    ///
    /// # Errors
    ///
    /// See [`Error`].
    pub async fn new(
        target: impl Into<wgpu::SurfaceTarget<'static>>,
        width: u32,
        height: u32,
    ) -> Result<Self, Error> {
        // In the browser there is only WebGPU (ADR 0023): without it, the surface or the adapter
        // does not arrive.
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
        let surface = instance.create_surface(target).map_err(Error::Surface)?;
        let adapter = instance
            .request_adapter(&wgpu::RequestAdapterOptions {
                power_preference: wgpu::PowerPreference::LowPower,
                compatible_surface: Some(&surface),
                ..Default::default()
            })
            .await
            .map_err(Error::Adapter)?;
        let (device, queue) =
            adapter.request_device(&device_descriptor(&adapter)).await.map_err(Error::Device)?;
        let mut config =
            surface.get_default_config(&adapter, width.max(1), height.max(1)).ok_or(Error::Unsupported)?;
        // Colours and blending stay in the sRGB space, like the sheets whose alpha is premultiplied:
        // a non-sRGB format is chosen, if the surface offers one.
        let formats = surface.get_capabilities(&adapter).formats;
        if let Some(plain) = formats.iter().find(|format| format.remove_srgb_suffix() == **format) {
            config.format = *plain;
        }
        config.view_formats = vec![config.format];
        config.present_mode = wgpu::PresentMode::AutoVsync;
        config.desired_maximum_frame_latency = 2;
        surface.configure(&device, &config);
        let painter = Painter::new(device, queue, config.format, crate::rig::catalogue);
        Ok(Self { surface, config, painter, adapter: adapter.get_info() })
    }

    /// The GPU's name and PCI vendor, as the driver gives them; the vendor is 0 when the driver
    /// has none, as with Metal. In the browser the name is empty or a description: the page reads
    /// the vendor and the architecture from WebGPU itself (ADR 0034).
    #[must_use]
    pub fn adapter(&self) -> (&str, u32) {
        (&self.adapter.name, self.adapter.vendor)
    }

    /// Hangs the backdrop painting of `season`. If its colour has already been seen, the painting
    /// fades in over the colour; otherwise it appears at once.
    pub fn hang(&mut self, season: Season, painting: Painting) {
        self.painter.hang(season, painting);
    }

    /// The window has changed size.
    pub fn resize(&mut self, width: u32, height: u32) {
        if width > 0 && height > 0 {
            self.config.width = width;
            self.config.height = height;
            self.surface.configure(&self.painter.device, &self.config);
        }
    }

    /// Draws the scene and presents it. `elapsed` is the time since the previous frame, for the
    /// fades of the backdrops that arrive.
    pub fn render(&mut self, scene: &Scene, elapsed: Duration) {
        self.render_with(scene, (None, None, None), elapsed);
    }

    /// Draws the scene with the menu, the scores and the question before quitting hung in front, if
    /// there are, and presents it.
    pub fn render_with(&mut self, scene: &Scene, scrolls: Scrolls<'_>, elapsed: Duration) {
        self.render_pond(scene, None, scrolls, elapsed);
    }

    /// Draws the scene with the title screen's pond in front of it, if it is shown, and the
    /// scrolls in front of everything, and presents it (ADR 0028).
    pub fn render_pond(
        &mut self,
        scene: &Scene,
        pond: Option<&PondView>,
        scrolls: Scrolls<'_>,
        elapsed: Duration,
    ) {
        self.painter.backdrops.advance(elapsed);
        self.painter.backdrops.look(&scene.background);
        let texture = match self.surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(texture) => texture,
            wgpu::CurrentSurfaceTexture::Suboptimal(texture) => {
                drop(texture);
                self.surface.configure(&self.painter.device, &self.config);
                return;
            }
            wgpu::CurrentSurfaceTexture::Outdated | wgpu::CurrentSurfaceTexture::Lost => {
                self.surface.configure(&self.painter.device, &self.config);
                return;
            }
            _ => return,
        };
        let view = texture.texture.create_view(&wgpu::TextureViewDescriptor::default());
        self.painter.paint(scene, pond, scrolls, &view, self.config.width, self.config.height);
        self.painter.queue.present(texture);
    }
}

/// Draws the scene into an RGBA image of `width` × `height` pixels, without a window, with the
/// backdrops bundled with the program: to check the drawing from a tool or a test.
///
/// # Errors
///
/// See [`Error`].
#[cfg(not(target_arch = "wasm32"))]
pub fn snapshot(scene: &Scene, width: u32, height: u32) -> Result<Vec<u8>, Error> {
    snapshot_with(scene, (None, None, None), width, height)
}

/// Like [`snapshot`], with the menu, the scores and the question hung in front of the scene, if
/// there are.
///
/// # Errors
///
/// See [`Error`].
#[cfg(not(target_arch = "wasm32"))]
pub fn snapshot_with(scene: &Scene, scrolls: Scrolls<'_>, width: u32, height: u32) -> Result<Vec<u8>, Error> {
    snapshot_in((&crate::bundled::Bundled, crate::rig::catalogue), scene, scrolls, width, height)
}

/// Like [`snapshot_with`], with the title screen's pond in front of the scene, if it is shown
/// (ADR 0028).
///
/// # Errors
///
/// See [`Error`].
#[cfg(not(target_arch = "wasm32"))]
pub fn snapshot_pond(
    scene: &Scene,
    pond: Option<&PondView>,
    scrolls: Scrolls<'_>,
    width: u32,
    height: u32,
) -> Result<Vec<u8>, Error> {
    let (painter, target) = offscreen((&crate::bundled::Bundled, crate::rig::catalogue), width, height)?;
    let mut painter = painter;
    painter.paint(
        scene,
        pond,
        scrolls,
        &target.create_view(&wgpu::TextureViewDescriptor::default()),
        width,
        height,
    );
    read_back(&painter, &target, width, height)
}

/// How long the GPU takes to draw each of the `ponds` in turn in front of the scene, at `width` ×
/// `height` pixels, waiting for every frame to be finished: to measure the cost of the title
/// screen. Returns the time of every frame, the first one, which prepares the pipelines, included.
///
/// # Errors
///
/// See [`Error`].
#[cfg(not(target_arch = "wasm32"))]
pub fn time_ponds(
    scene: &Scene,
    ponds: &[PondView],
    width: u32,
    height: u32,
) -> Result<Vec<Duration>, Error> {
    let (mut painter, target) = offscreen((&crate::bundled::Bundled, crate::rig::catalogue), width, height)?;
    let view = target.create_view(&wgpu::TextureViewDescriptor::default());
    let mut times = Vec::with_capacity(ponds.len());
    for pond in ponds {
        let start = std::time::Instant::now();
        painter.paint(scene, Some(pond), (None, None, None), &view, width, height);
        let _ = painter.device.poll(wgpu::PollType::Wait { submission_index: None, timeout: None });
        times.push(start.elapsed());
    }
    Ok(times)
}

/// How long the GPU takes to draw each of the `scenes` in turn, at `width` × `height` pixels,
/// waiting for every frame to be finished: to measure the cost of the game's animations, such as
/// the petals of a chain. Returns the time of every frame, the first one, which prepares the
/// pipelines, included.
///
/// # Errors
///
/// See [`Error`].
#[cfg(not(target_arch = "wasm32"))]
pub fn time_scenes(scenes: &[Scene], width: u32, height: u32) -> Result<Vec<Duration>, Error> {
    let (mut painter, target) = offscreen((&crate::bundled::Bundled, crate::rig::catalogue), width, height)?;
    let view = target.create_view(&wgpu::TextureViewDescriptor::default());
    let mut times = Vec::with_capacity(scenes.len());
    for scene in scenes {
        let start = std::time::Instant::now();
        painter.paint(scene, None, (None, None, None), &view, width, height);
        let _ = painter.device.poll(wgpu::PollType::Wait { submission_index: None, timeout: None });
        times.push(start.elapsed());
    }
    Ok(times)
}

/// A painter with every painting of `gallery` hung, and a texture of `width` × `height` pixels to
/// paint in and read back.
#[cfg(not(target_arch = "wasm32"))]
fn offscreen<G: crate::painting::Gallery<Error = Error>>(
    (gallery, rigs): (&G, Rigs),
    width: u32,
    height: u32,
) -> Result<(Painter, wgpu::Texture), Error> {
    use crate::block_on::block_on;
    use crate::painting::hang_everything;

    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
    let adapter = block_on(instance.request_adapter(&wgpu::RequestAdapterOptions::default()))
        .map_err(Error::Adapter)?;
    let (device, queue) =
        block_on(adapter.request_device(&device_descriptor(&adapter))).map_err(Error::Device)?;
    let format = wgpu::TextureFormat::Rgba8Unorm;
    let mut painter = Painter::new(device, queue, format, rigs);
    let mut broken = None;
    let first = Season::new(0, 0).ok_or(Error::Unsupported)?;
    block_on(hang_everything(gallery, first, |season, painting| match painting {
        Ok(painting) => painter.hang(season, painting),
        Err(error) => broken = Some(error),
    }));
    if let Some(error) = broken {
        return Err(error);
    }
    let target = painter.device.create_texture(&wgpu::TextureDescriptor {
        label: Some("snapshot"),
        size: wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
    Ok((painter, target))
}

/// The pixels painted in `target`, row after row, in RGBA.
#[cfg(not(target_arch = "wasm32"))]
fn read_back(painter: &Painter, target: &wgpu::Texture, width: u32, height: u32) -> Result<Vec<u8>, Error> {
    let size = wgpu::Extent3d { width, height, depth_or_array_layers: 1 };
    let row = (4 * width).next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
    let readback = painter.device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("readback"),
        size: u64::from(row * height),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut encoder = painter.device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
    encoder.copy_texture_to_buffer(
        target.as_image_copy(),
        wgpu::TexelCopyBufferInfo {
            buffer: &readback,
            layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(row), rows_per_image: None },
        },
        size,
    );
    painter.queue.submit([encoder.finish()]);
    readback.map_async(wgpu::MapMode::Read, .., |_| {});
    let _ = painter.device.poll(wgpu::PollType::Wait { submission_index: None, timeout: None });
    let mapped = readback.get_mapped_range(..).map_err(|_| Error::Readback)?;
    let mut pixels = Vec::with_capacity((4 * width * height) as usize);
    for line in mapped.chunks(row as usize) {
        pixels.extend_from_slice(&line[..(4 * width) as usize]);
    }
    Ok(pixels)
}

/// Like [`snapshot_with`], with the paintings of `gallery` instead of those bundled with the
/// program and the flowers drawn with the rigs of `rigs` instead of the catalogue's: for example
/// on a solid colour, to lift the flowers off the backdrop, and simplified for the Amiga's small
/// cells (the `amiga` example).
///
/// # Errors
///
/// See [`Error`].
#[cfg(not(target_arch = "wasm32"))]
pub fn snapshot_in<G: crate::painting::Gallery<Error = Error>>(
    drawn: (&G, Rigs),
    scene: &Scene,
    scrolls: Scrolls<'_>,
    width: u32,
    height: u32,
) -> Result<Vec<u8>, Error> {
    let (mut painter, target) = offscreen(drawn, width, height)?;
    painter.paint(
        scene,
        None,
        scrolls,
        &target.create_view(&wgpu::TextureViewDescriptor::default()),
        width,
        height,
    );
    read_back(&painter, &target, width, height)
}

impl Painter {
    fn new(device: wgpu::Device, queue: wgpu::Queue, format: wgpu::TextureFormat, rigs: Rigs) -> Self {
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("image"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("linear"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let white = upload(&device, &queue, &Image { width: 1, height: 1, pixels: vec![255; 4] }, "colour");
        let tone = image_group(&device, &layout, &sampler, &white, "colour");

        let shader = device.create_shader_module(wgpu::include_wgsl!("shader.wgsl"));
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("sprite"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let attributes = wgpu::vertex_attr_array![
            0 => Float32x2, 1 => Float32x2, 2 => Float32x2, 3 => Float32x2, 4 => Float32x2, 5 => Float32x4,
            6 => Float32
        ];
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("sprite"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vertex_main"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                buffers: &[Some(wgpu::VertexBufferLayout {
                    array_stride: Instance::SIZE as u64,
                    step_mode: wgpu::VertexStepMode::Instance,
                    attributes: &attributes,
                })],
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fragment_main"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleStrip,
                ..Default::default()
            },
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            multiview_mask: None,
            cache: None,
        });
        let instances = instance_buffer(&device, INITIAL_INSTANCES, Instance::SIZE);
        let petals = Petals::new(&device, &queue, &layout, (format, rigs));
        let ornaments = Ornaments::new(&device, &layout, format);
        let prints = Prints::new(&device, &queue, &layout, format);
        let figures = Figures::new(&device, &layout, format);
        Self {
            device,
            queue,
            pipeline,
            images: layout,
            sampler,
            tone,
            backgrounds: vec![None; Season::COUNT],
            backdrops: Backdrops::default(),
            instances,
            bytes: Vec::new(),
            petals,
            ornaments,
            prints,
            figures,
            rigs,
            frame: Frame::default(),
        }
    }

    fn hang(&mut self, season: Season, painting: Painting) {
        let view = match painting {
            Painting::Pixels(image) => upload(&self.device, &self.queue, &image, "backdrop"),
            #[cfg(target_arch = "wasm32")]
            Painting::Bitmap(bitmap) => upload_bitmap(&self.device, &self.queue, bitmap, "backdrop"),
        };
        let group = image_group(&self.device, &self.images, &self.sampler, &view, "backdrop");
        self.backgrounds[season.slot()] = Some(group);
        self.backdrops.hang(season);
    }

    fn paint(
        &mut self,
        scene: &Scene,
        pond: Option<&PondView>,
        scrolls: Scrolls<'_>,
        view: &wgpu::TextureView,
        width: u32,
        height: u32,
    ) {
        let layout = Layout::new(width, height);
        let mut frame = core::mem::take(&mut self.frame);
        frame.refill(scene, &layout, &self.backdrops, pond, scrolls, self.rigs);
        self.upload_instances(&frame);
        let mut encoder = self.device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("frame"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            // A batch drawn like the one before sets again neither the pipeline, nor the
            // buffers, nor the image, nor the clip: in the browser every call crosses into
            // JavaScript.
            let mut bound = Bound::default();
            for batch in &frame.batches {
                let scissor = match batch.clip {
                    Some(clip) => {
                        let (x, y) = (clamp(clip.x, width), clamp(clip.y, height));
                        let right = clamp(clip.x + clip.width, width);
                        let bottom = clamp(clip.y + clip.height, height);
                        [x, y, right.saturating_sub(x).max(1), bottom.saturating_sub(y).max(1)]
                    }
                    None => [0, 0, width, height],
                };
                if bound.scissor != Some(scissor) {
                    let [x, y, w, h] = scissor;
                    pass.set_scissor_rect(x, y, w, h);
                    bound.scissor = Some(scissor);
                }
                let instances = batch.instances.clone();
                match batch.draw {
                    Draw::Sprites(texture) => {
                        let group = match texture {
                            Texture::Tone => &self.tone,
                            // The frame asks for a painting only if it has arrived.
                            Texture::Background(season) => match &self.backgrounds[season.slot()] {
                                Some(group) => group,
                                None => continue,
                            },
                        };
                        if bound.switch(Pipe::Sprites) {
                            pass.set_pipeline(&self.pipeline);
                            pass.set_vertex_buffer(0, self.instances.slice(..));
                        }
                        bound.image(&mut pass, group);
                        pass.draw(0..4, instances);
                    }
                    Draw::Petals(form) => self.petals.draw(&mut pass, &mut bound, form.index(), instances),
                    Draw::Ink(stroke) => {
                        let shape = self.petals.strokes + stroke.index();
                        self.petals.draw(&mut pass, &mut bound, shape, instances);
                    }
                    Draw::Ornaments => {
                        if bound.switch(Pipe::Ornaments) {
                            pass.set_pipeline(&self.ornaments.pipeline);
                            pass.set_vertex_buffer(0, self.ornaments.instances.slice(..));
                        }
                        bound.image(&mut pass, &self.petals.brush);
                        pass.draw(0..4, instances);
                    }
                    Draw::Letter(glyph) => {
                        let prints = &self.prints;
                        if bound.switch(Pipe::Letters) {
                            pass.set_pipeline(&prints.pipeline);
                            pass.set_vertex_buffer(0, prints.vertices.slice(..));
                            pass.set_vertex_buffer(1, prints.instances.slice(..));
                            pass.set_index_buffer(prints.indices.slice(..), wgpu::IndexFormat::Uint32);
                        }
                        bound.image(&mut pass, &self.petals.brush);
                        pass.draw_indexed(prints.ranges[glyph].clone(), 0, instances);
                    }
                    Draw::Figures => {
                        if bound.switch(Pipe::Figures) {
                            pass.set_pipeline(&self.figures.pipeline);
                            pass.set_vertex_buffer(0, self.figures.instances.slice(..));
                        }
                        bound.image(&mut pass, &self.petals.brush);
                        pass.draw(0..4, instances);
                    }
                }
            }
        }
        self.queue.submit([encoder.finish()]);
        self.frame = frame;
    }

    fn upload_instances(&mut self, frame: &Frame) {
        self.bytes.clear();
        for instance in &frame.instances {
            instance.write(&mut self.bytes);
        }
        let needed = frame.instances.len();
        if (needed * Instance::SIZE) as u64 > self.instances.size() {
            self.instances = instance_buffer(&self.device, needed.next_power_of_two(), Instance::SIZE);
        }
        self.queue.write_buffer(&self.instances, 0, &self.bytes);

        let petals = &mut self.petals;
        petals.bytes.clear();
        for petal in &frame.petals {
            petal.write(&mut petals.bytes);
        }
        let needed = frame.petals.len();
        if (needed * Petal::SIZE) as u64 > petals.instances.size() {
            petals.instances = instance_buffer(&self.device, needed.next_power_of_two(), Petal::SIZE);
        }
        self.queue.write_buffer(&petals.instances, 0, &petals.bytes);

        let ornaments = &mut self.ornaments;
        ornaments.bytes.clear();
        for ornament in &frame.ornaments {
            ornament.write(&mut ornaments.bytes);
        }
        let needed = frame.ornaments.len();
        if (needed * Ornament::SIZE) as u64 > ornaments.instances.size() {
            ornaments.instances = instance_buffer(&self.device, needed.next_power_of_two(), Ornament::SIZE);
        }
        self.queue.write_buffer(&ornaments.instances, 0, &ornaments.bytes);

        let prints = &mut self.prints;
        prints.bytes.clear();
        for print in &frame.prints {
            print.write(&mut prints.bytes);
        }
        let needed = frame.prints.len();
        if (needed * Print::SIZE) as u64 > prints.instances.size() {
            prints.instances = instance_buffer(&self.device, needed.next_power_of_two(), Print::SIZE);
        }
        self.queue.write_buffer(&prints.instances, 0, &prints.bytes);

        let figures = &mut self.figures;
        figures.bytes.clear();
        for figure in &frame.figures {
            figure.write(&mut figures.bytes);
        }
        let needed = frame.figures.len();
        if (needed * Figure::SIZE) as u64 > figures.instances.size() {
            figures.instances = instance_buffer(&self.device, needed.next_power_of_two(), Figure::SIZE);
        }
        self.queue.write_buffer(&figures.instances, 0, &figures.bytes);
    }
}

impl Figures {
    fn new(device: &wgpu::Device, layout: &wgpu::BindGroupLayout, format: wgpu::TextureFormat) -> Self {
        let shader = device.create_shader_module(wgpu::include_wgsl!("pond.wgsl"));
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("pond"),
            bind_group_layouts: &[Some(layout)],
            immediate_size: 0,
        });
        let attributes = wgpu::vertex_attr_array![
            0 => Float32x2, 1 => Float32x2, 2 => Float32x2, 3 => Float32x2, 4 => Float32x2,
            5 => Float32x4, 6 => Float32x4, 7 => Float32x4, 8 => Uint32
        ];
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("pond"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vertex_main"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                buffers: &[Some(wgpu::VertexBufferLayout {
                    array_stride: Figure::SIZE as u64,
                    step_mode: wgpu::VertexStepMode::Instance,
                    attributes: &attributes,
                })],
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fragment_main"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleStrip,
                ..Default::default()
            },
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            multiview_mask: None,
            cache: None,
        });
        Self {
            pipeline,
            instances: instance_buffer(device, INITIAL_FIGURES, Figure::SIZE),
            bytes: Vec::new(),
        }
    }
}

impl Prints {
    fn new(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        layout: &wgpu::BindGroupLayout,
        format: wgpu::TextureFormat,
    ) -> Self {
        let letters = Letters::new();
        let mut bytes = Vec::with_capacity(letters.vertices.len() * GlyphVertex::SIZE);
        for vertex in &letters.vertices {
            vertex.write(&mut bytes);
        }
        let vertices = filled_buffer(device, queue, "letters", &bytes, wgpu::BufferUsages::VERTEX);
        let indices: Vec<u8> = letters.indices.iter().flat_map(|index| index.to_le_bytes()).collect();
        let indices = filled_buffer(device, queue, "letter indices", &indices, wgpu::BufferUsages::INDEX);

        let shader = device.create_shader_module(wgpu::include_wgsl!("glyph.wgsl"));
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("letters"),
            bind_group_layouts: &[Some(layout)],
            immediate_size: 0,
        });
        let vertex_attributes = wgpu::vertex_attr_array![0 => Float32x2, 1 => Float32x2, 2 => Float32];
        let print_attributes = wgpu::vertex_attr_array![
            3 => Float32x2, 4 => Float32x2, 5 => Float32x2, 6 => Float32x4, 7 => Float32x3
        ];
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("letters"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vertex_main"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                buffers: &[
                    Some(wgpu::VertexBufferLayout {
                        array_stride: GlyphVertex::SIZE as u64,
                        step_mode: wgpu::VertexStepMode::Vertex,
                        attributes: &vertex_attributes,
                    }),
                    Some(wgpu::VertexBufferLayout {
                        array_stride: Print::SIZE as u64,
                        step_mode: wgpu::VertexStepMode::Instance,
                        attributes: &print_attributes,
                    }),
                ],
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fragment_main"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            multiview_mask: None,
            cache: None,
        });
        Self {
            pipeline,
            vertices,
            indices,
            ranges: letters.ranges,
            instances: instance_buffer(device, INITIAL_PRINTS, Print::SIZE),
            bytes: Vec::new(),
        }
    }
}

impl Ornaments {
    fn new(device: &wgpu::Device, layout: &wgpu::BindGroupLayout, format: wgpu::TextureFormat) -> Self {
        let shader = device.create_shader_module(wgpu::include_wgsl!("mount.wgsl"));
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("ornaments"),
            bind_group_layouts: &[Some(layout)],
            immediate_size: 0,
        });
        let attributes = wgpu::vertex_attr_array![
            0 => Float32x2, 1 => Float32x2, 2 => Float32x2, 3 => Float32x2,
            4 => Float32x4, 5 => Float32x4, 6 => Float32x4, 7 => Float32x4, 8 => Float32x2
        ];
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("ornaments"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vertex_main"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                buffers: &[Some(wgpu::VertexBufferLayout {
                    array_stride: Ornament::SIZE as u64,
                    step_mode: wgpu::VertexStepMode::Instance,
                    attributes: &attributes,
                })],
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fragment_main"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleStrip,
                ..Default::default()
            },
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            multiview_mask: None,
            cache: None,
        });
        Self {
            pipeline,
            instances: instance_buffer(device, INITIAL_ORNAMENTS, Ornament::SIZE),
            bytes: Vec::new(),
        }
    }
}

/// A pipeline with its vertex and index buffers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Pipe {
    Sprites,
    Petals,
    Ornaments,
    Letters,
    Figures,
}

/// What a render pass has bound: the pipeline with its buffers, the image of group 0 and the clip.
/// Every pipeline reads group 0 with the same layout, so the image stays bound when the pipeline
/// changes.
#[derive(Debug, Default)]
struct Bound<'a> {
    pipe: Option<Pipe>,
    image: Option<&'a wgpu::BindGroup>,
    scissor: Option<[u32; 4]>,
}

impl<'a> Bound<'a> {
    /// Whether `pipe` must be set: true if another one is bound.
    fn switch(&mut self, pipe: Pipe) -> bool {
        let changed = self.pipe != Some(pipe);
        self.pipe = Some(pipe);
        changed
    }

    /// Binds `image` as group 0, if it is not bound already.
    fn image(&mut self, pass: &mut wgpu::RenderPass<'_>, image: &'a wgpu::BindGroup) {
        if !self.image.is_some_and(|bound| core::ptr::eq(bound, image)) {
            pass.set_bind_group(0, image, &[]);
            self.image = Some(image);
        }
    }
}

impl Petals {
    /// Draws the instances `instances` with shape number `shape` of the buffer, setting only what
    /// the pass does not have bound yet.
    fn draw<'a>(
        &'a self,
        pass: &mut wgpu::RenderPass<'_>,
        bound: &mut Bound<'a>,
        shape: usize,
        instances: core::ops::Range<u32>,
    ) {
        if bound.switch(Pipe::Petals) {
            pass.set_pipeline(&self.pipeline);
            pass.set_vertex_buffer(0, self.vertices.slice(..));
            pass.set_vertex_buffer(1, self.instances.slice(..));
            pass.set_index_buffer(self.indices.slice(..), wgpu::IndexFormat::Uint16);
        }
        bound.image(pass, &self.brush);
        pass.draw_indexed(self.shapes[shape].clone(), 0, instances);
    }

    fn new(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        layout: &wgpu::BindGroupLayout,
        (format, rigs): (wgpu::TextureFormat, Rigs),
    ) -> Self {
        let strokes = Form::all().count();
        let polygons = Form::all().map(|form| form.polygon(rigs)).chain(Stroke::ALL.map(Stroke::polygon));
        let library = Library::new(polygons.map(|polygon| polygon.tessellate()));
        let mut bytes = Vec::with_capacity(library.vertices.len() * Vertex::SIZE);
        for vertex in &library.vertices {
            vertex.write(&mut bytes);
        }
        let vertices = filled_buffer(device, queue, "shapes", &bytes, wgpu::BufferUsages::VERTEX);
        let mut indices: Vec<u8> = library.indices.iter().flat_map(|index| index.to_le_bytes()).collect();
        // Copies into the buffers go in multiples of 4 bytes.
        indices.resize(indices.len().next_multiple_of(4), 0);
        let indices = filled_buffer(device, queue, "shape indices", &indices, wgpu::BufferUsages::INDEX);

        let brush = brush_group(device, queue, layout);

        let shader = device.create_shader_module(wgpu::include_wgsl!("petal.wgsl"));
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("petals"),
            bind_group_layouts: &[Some(layout)],
            immediate_size: 0,
        });
        let vertex_attributes = wgpu::vertex_attr_array![0 => Float32x2, 1 => Float32x2];
        let petal_attributes = wgpu::vertex_attr_array![
            2 => Float32x2, 3 => Float32x2, 4 => Float32x2, 5 => Float32x2, 6 => Float32x2,
            7 => Float32x4, 8 => Float32x4, 9 => Float32x4, 10 => Float32x3, 11 => Float32x2,
            12 => Float32
        ];
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("petals"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vertex_main"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                buffers: &[
                    Some(wgpu::VertexBufferLayout {
                        array_stride: Vertex::SIZE as u64,
                        step_mode: wgpu::VertexStepMode::Vertex,
                        attributes: &vertex_attributes,
                    }),
                    Some(wgpu::VertexBufferLayout {
                        array_stride: Petal::SIZE as u64,
                        step_mode: wgpu::VertexStepMode::Instance,
                        attributes: &petal_attributes,
                    }),
                ],
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fragment_main"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            multiview_mask: None,
            cache: None,
        });
        Self {
            pipeline,
            brush,
            vertices,
            indices,
            shapes: library.ranges,
            strokes,
            instances: instance_buffer(device, INITIAL_PETALS, Petal::SIZE),
            bytes: Vec::new(),
        }
    }
}

/// The brush stroke texture, with all its smaller versions, repeated endlessly.
fn brush_group(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    layout: &wgpu::BindGroupLayout,
) -> wgpu::BindGroup {
    let levels = brush::texture();
    let side = u32::try_from(brush::SIZE).unwrap_or(1);
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("brush strokes"),
        size: wgpu::Extent3d { width: side, height: side, depth_or_array_layers: 1 },
        mip_level_count: u32::try_from(levels.len()).unwrap_or(1),
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::R8Unorm,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
    for (level, pixels) in (0_u32..).zip(&levels) {
        let side = (side >> level).max(1);
        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &texture,
                mip_level: level,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            pixels,
            wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(side), rows_per_image: None },
            wgpu::Extent3d { width: side, height: side, depth_or_array_layers: 1 },
        );
    }
    let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
    let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
        label: Some("brush strokes"),
        address_mode_u: wgpu::AddressMode::Repeat,
        address_mode_v: wgpu::AddressMode::Repeat,
        mag_filter: wgpu::FilterMode::Linear,
        min_filter: wgpu::FilterMode::Linear,
        mipmap_filter: wgpu::MipmapFilterMode::Linear,
        ..Default::default()
    });
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("brush strokes"),
        layout,
        entries: &[
            wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&view) },
            wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(&sampler) },
        ],
    })
}

fn filled_buffer(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    label: &str,
    bytes: &[u8],
    usage: wgpu::BufferUsages,
) -> wgpu::Buffer {
    let buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some(label),
        size: bytes.len() as u64,
        usage: usage | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    queue.write_buffer(&buffer, 0, bytes);
    buffer
}

/// The game asks for little: the limits every WebGPU GPU guarantees are enough, raised to the
/// resolution the GPU allows.
fn device_descriptor(adapter: &wgpu::Adapter) -> wgpu::DeviceDescriptor<'static> {
    wgpu::DeviceDescriptor {
        required_limits: wgpu::Limits::default().using_resolution(adapter.limits()),
        ..Default::default()
    }
}

fn instance_buffer(device: &wgpu::Device, count: usize, size: usize) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("instances"),
        size: (count * size) as u64,
        usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}

fn image_group(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    sampler: &wgpu::Sampler,
    view: &wgpu::TextureView,
    label: &str,
) -> wgpu::BindGroup {
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some(label),
        layout,
        entries: &[
            wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(view) },
            wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(sampler) },
        ],
    })
}

fn upload(device: &wgpu::Device, queue: &wgpu::Queue, image: &Image, label: &str) -> wgpu::TextureView {
    let size = wgpu::Extent3d { width: image.width, height: image.height, depth_or_array_layers: 1 };
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size,
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8Unorm,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
    queue.write_texture(
        texture.as_image_copy(),
        &image.pixels,
        wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(4 * image.width), rows_per_image: None },
        size,
    );
    texture.create_view(&wgpu::TextureViewDescriptor::default())
}

/// An image decoded by the browser goes to the GPU without passing through the wasm: the browser
/// makes the copy, whole, upright and with the alpha as it is. The texture must also be usable as
/// a render target, as WebGPU requires for these copies.
#[cfg(target_arch = "wasm32")]
fn upload_bitmap(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    bitmap: web_sys::ImageBitmap,
    label: &str,
) -> wgpu::TextureView {
    let size = wgpu::Extent3d { width: bitmap.width(), height: bitmap.height(), depth_or_array_layers: 1 };
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size,
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8Unorm,
        usage: wgpu::TextureUsages::TEXTURE_BINDING
            | wgpu::TextureUsages::COPY_DST
            | wgpu::TextureUsages::RENDER_ATTACHMENT,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
    queue.copy_external_image_to_texture(
        &wgpu::CopyExternalImageSourceInfo {
            source: wgpu::ExternalImageSource::ImageBitmap(bitmap),
            origin: wgpu::Origin2d::ZERO,
            flip_y: false,
        },
        wgpu::CopyExternalImageDestInfo {
            texture: &texture,
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
            color_space: wgpu::PredefinedColorSpace::Srgb,
            premultiplied_alpha: false,
        },
        size,
    );
    texture.create_view(&wgpu::TextureViewDescriptor::default())
}

#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "limited to the window")]
fn clamp(value: f32, limit: u32) -> u32 {
    (value.max(0.0) as u32).min(limit)
}
