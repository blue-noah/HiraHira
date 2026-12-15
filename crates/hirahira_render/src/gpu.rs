//! La parte che parla con la GPU: superficie, texture, pipeline, disegno dei gruppi.

use core::fmt;
use core::time::Duration;

use hirahira_game::{MenuView, Scene};
use hirahira_garden::Season;

use crate::backdrop::Backdrops;
use crate::brush;
use crate::frame::{Draw, Frame, Instance, Petal, Print, Texture};
use crate::ink::Stroke;
use crate::layout::Layout;
use crate::mount::Ornament;
use crate::painting::{Image, Painting};
#[cfg(not(target_arch = "wasm32"))]
use crate::qoi;
use crate::rig::{Form, Rigs};
use crate::tessellate::{Library, Vertex};
use crate::text::{GlyphVertex, Letters};

/// Le istanze che il buffer contiene all'inizio; cresce se serve.
const INITIAL_INSTANCES: usize = 1024;
/// I petali che il buffer contiene all'inizio; cresce se serve.
const INITIAL_PETALS: usize = 4096;
/// Gli ornamenti che il buffer contiene all'inizio; cresce se serve.
const INITIAL_ORNAMENTS: usize = 16;
/// Le lettere che il buffer contiene all'inizio; cresce se serve.
const INITIAL_PRINTS: usize = 128;

/// Non si riesce a preparare il disegno.
#[derive(Debug)]
pub enum Error {
    /// La finestra non accetta una superficie.
    Surface(wgpu::CreateSurfaceError),
    /// Nessuna GPU adatta.
    Adapter(wgpu::RequestAdapterError),
    /// La GPU rifiuta il dispositivo.
    Device(wgpu::RequestDeviceError),
    /// Un asset incluso è rovinato.
    #[cfg(not(target_arch = "wasm32"))]
    Asset(qoi::Error),
    /// Il catalogo nomina un dipinto che il programma non ha.
    #[cfg(not(target_arch = "wasm32"))]
    Missing(&'static str),
    /// La superficie non è compatibile con la GPU.
    Unsupported,
    /// L'immagine disegnata non si rilegge.
    Readback,
}

impl fmt::Display for Error {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Surface(error) => write!(formatter, "superficie: {error}"),
            Self::Adapter(error) => write!(formatter, "GPU: {error}"),
            Self::Device(error) => write!(formatter, "dispositivo: {error}"),
            #[cfg(not(target_arch = "wasm32"))]
            Self::Asset(error) => write!(formatter, "asset: {error}"),
            #[cfg(not(target_arch = "wasm32"))]
            Self::Missing(file) => write!(formatter, "manca il dipinto {file}"),
            Self::Unsupported => formatter.write_str("superficie non compatibile con la GPU"),
            Self::Readback => formatter.write_str("immagine disegnata non leggibile"),
        }
    }
}

impl std::error::Error for Error {}

/// Disegna le scene in una finestra.
#[derive(Debug)]
pub struct Renderer {
    surface: wgpu::Surface<'static>,
    config: wgpu::SurfaceConfiguration,
    painter: Painter,
}

/// Dispositivo, texture e pipeline: disegna una scena in una qualunque texture.
#[derive(Debug)]
struct Painter {
    device: wgpu::Device,
    queue: wgpu::Queue,
    pipeline: wgpu::RenderPipeline,
    /// Il layout dei gruppi con un'immagine e il suo campionatore, per appendere i dipinti.
    images: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    /// Un pixel bianco, per il colore degli sfondi che non sono ancora arrivati.
    tone: wgpu::BindGroup,
    /// Il dipinto di ogni stagione del catalogo, nell'ordine di [`Season::all`], se è arrivato.
    backgrounds: Vec<Option<wgpu::BindGroup>>,
    backdrops: Backdrops,
    instances: wgpu::Buffer,
    bytes: Vec<u8>,
    petals: Petals,
    ornaments: Ornaments,
    prints: Prints,
    /// I rig dei fiori: quelli del catalogo, tranne che negli strumenti.
    rigs: Rigs,
}

/// Le lettere del testo (ADR 0021): le forme tassellate di tutto il font, la pipeline e il buffer
/// delle lettere. Usa la texture delle pennellate per la trama della carta.
#[derive(Debug)]
struct Prints {
    pipeline: wgpu::RenderPipeline,
    vertices: wgpu::Buffer,
    indices: wgpu::Buffer,
    /// Gli indici di ogni glifo, nell'ordine del font.
    ranges: Vec<core::ops::Range<u32>>,
    instances: wgpu::Buffer,
    bytes: Vec<u8>,
}

/// La pipeline del rotolo e della tavoletta, con il suo buffer: usa la texture delle pennellate.
#[derive(Debug)]
struct Ornaments {
    pipeline: wgpu::RenderPipeline,
    instances: wgpu::Buffer,
    bytes: Vec<u8>,
}

/// Tutto ciò che serve per disegnare le immagini vettoriali: le forme tassellate, le pennellate, la
/// pipeline e il buffer dei petali.
#[derive(Debug)]
struct Petals {
    pipeline: wgpu::RenderPipeline,
    brush: wgpu::BindGroup,
    vertices: wgpu::Buffer,
    indices: wgpu::Buffer,
    /// Gli indici di ogni forma, nell'ordine di [`Form::all`] e poi di [`Stroke::ALL`].
    shapes: Vec<core::ops::Range<u32>>,
    /// Dove cominciano i tratti a mano in `shapes`.
    strokes: usize,
    instances: wgpu::Buffer,
    bytes: Vec<u8>,
}

impl Renderer {
    /// Prepara il disegno nella finestra `target`, grande `width` × `height` pixel. È asincrono
    /// perché nel browser la GPU risponde più tardi; altrove basta [`block_on`](crate::block_on).
    /// Gli sfondi non ci sono ancora: si appendono con [`Renderer::hang`] (ADR 0017).
    ///
    /// # Errors
    ///
    /// Vedi [`Error`].
    pub async fn new(
        target: impl Into<wgpu::SurfaceTarget<'static>>,
        width: u32,
        height: u32,
    ) -> Result<Self, Error> {
        // Nel browser c'è solo WebGPU (ADR 0023): senza, la superficie o l'adattatore non arrivano.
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
        // Colori e fusione restano nello spazio sRGB, come le tavole su cui è premoltiplicato l'alfa:
        // si sceglie un formato non sRGB, se la superficie ne offre uno.
        let formats = surface.get_capabilities(&adapter).formats;
        if let Some(plain) = formats.iter().find(|format| format.remove_srgb_suffix() == **format) {
            config.format = *plain;
        }
        config.view_formats = vec![config.format];
        config.present_mode = wgpu::PresentMode::AutoVsync;
        config.desired_maximum_frame_latency = 2;
        surface.configure(&device, &config);
        let painter = Painter::new(device, queue, config.format, crate::rig::catalogue);
        Ok(Self { surface, config, painter })
    }

    /// Appende il dipinto dello sfondo di `season`. Se il suo colore si è già visto, il dipinto
    /// sfuma sopra il colore; altrimenti compare subito.
    pub fn hang(&mut self, season: Season, painting: Painting) {
        self.painter.hang(season, painting);
    }

    /// La finestra ha cambiato dimensione.
    pub fn resize(&mut self, width: u32, height: u32) {
        if width > 0 && height > 0 {
            self.config.width = width;
            self.config.height = height;
            self.surface.configure(&self.painter.device, &self.config);
        }
    }

    /// Disegna la scena e la presenta. `elapsed` è il tempo dal frame precedente, per le
    /// sfumature degli sfondi che arrivano.
    pub fn render(&mut self, scene: &Scene, elapsed: Duration) {
        self.render_with(scene, None, elapsed);
    }

    /// Disegna la scena con il menu appeso davanti, se c'è, e la presenta.
    pub fn render_with(&mut self, scene: &Scene, menu: Option<&MenuView>, elapsed: Duration) {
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
        self.painter.paint(scene, menu, &view, self.config.width, self.config.height);
        self.painter.queue.present(texture);
    }
}

/// Disegna la scena in un'immagine RGBA di `width` × `height` pixel, senza finestra, con gli
/// sfondi inclusi nel programma: per controllare il disegno da uno strumento o da un test.
///
/// # Errors
///
/// Vedi [`Error`].
#[cfg(not(target_arch = "wasm32"))]
pub fn snapshot(scene: &Scene, width: u32, height: u32) -> Result<Vec<u8>, Error> {
    snapshot_with(scene, None, width, height)
}

/// Come [`snapshot`], con il menu appeso davanti alla scena, se c'è.
///
/// # Errors
///
/// Vedi [`Error`].
#[cfg(not(target_arch = "wasm32"))]
pub fn snapshot_with(
    scene: &Scene,
    menu: Option<&MenuView>,
    width: u32,
    height: u32,
) -> Result<Vec<u8>, Error> {
    snapshot_in((&crate::bundled::Bundled, crate::rig::catalogue), scene, menu, width, height)
}

/// Come [`snapshot_with`], con i dipinti di `gallery` invece di quelli inclusi nel programma e i
/// fiori disegnati con i rig di `rigs` invece di quelli del catalogo: per esempio su un colore
/// pieno, per staccare i fiori dallo sfondo, e semplificati per le celle piccole dell'Amiga
/// (l'esempio `amiga`).
///
/// # Errors
///
/// Vedi [`Error`].
#[cfg(not(target_arch = "wasm32"))]
pub fn snapshot_in<G: crate::painting::Gallery<Error = Error>>(
    (gallery, rigs): (&G, Rigs),
    scene: &Scene,
    menu: Option<&MenuView>,
    width: u32,
    height: u32,
) -> Result<Vec<u8>, Error> {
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
    let size = wgpu::Extent3d { width, height, depth_or_array_layers: 1 };
    let target = painter.device.create_texture(&wgpu::TextureDescriptor {
        label: Some("istantanea"),
        size,
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
    painter.paint(scene, menu, &target.create_view(&wgpu::TextureViewDescriptor::default()), width, height);
    let row = (4 * width).next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
    let readback = painter.device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("lettura"),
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

impl Painter {
    fn new(device: wgpu::Device, queue: wgpu::Queue, format: wgpu::TextureFormat, rigs: Rigs) -> Self {
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("immagine"),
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
            label: Some("lineare"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let white = upload(&device, &queue, &Image { width: 1, height: 1, pixels: vec![255; 4] }, "colore");
        let tone = image_group(&device, &layout, &sampler, &white, "colore");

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
            rigs,
        }
    }

    fn hang(&mut self, season: Season, painting: Painting) {
        let view = match painting {
            Painting::Pixels(image) => upload(&self.device, &self.queue, &image, "sfondo"),
            #[cfg(target_arch = "wasm32")]
            Painting::Bitmap(bitmap) => upload_bitmap(&self.device, &self.queue, bitmap, "sfondo"),
        };
        let group = image_group(&self.device, &self.images, &self.sampler, &view, "sfondo");
        self.backgrounds[season.slot()] = Some(group);
        self.backdrops.hang(season);
    }

    fn paint(
        &mut self,
        scene: &Scene,
        menu: Option<&MenuView>,
        view: &wgpu::TextureView,
        width: u32,
        height: u32,
    ) {
        let layout = Layout::new(width, height);
        let frame = Frame::with_rigs(scene, &layout, &self.backdrops, menu, self.rigs);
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
            for batch in &frame.batches {
                match batch.clip {
                    Some(clip) => {
                        let (x, y) = (clamp(clip.x, width), clamp(clip.y, height));
                        let right = clamp(clip.x + clip.width, width);
                        let bottom = clamp(clip.y + clip.height, height);
                        pass.set_scissor_rect(
                            x,
                            y,
                            right.saturating_sub(x).max(1),
                            bottom.saturating_sub(y).max(1),
                        );
                    }
                    None => pass.set_scissor_rect(0, 0, width, height),
                }
                match batch.draw {
                    Draw::Sprites(texture) => {
                        let group = match texture {
                            Texture::Tone => &self.tone,
                            // Il frame chiede un dipinto solo se è arrivato.
                            Texture::Background(season) => match &self.backgrounds[season.slot()] {
                                Some(group) => group,
                                None => continue,
                            },
                        };
                        pass.set_pipeline(&self.pipeline);
                        pass.set_vertex_buffer(0, self.instances.slice(..));
                        pass.set_bind_group(0, group, &[]);
                        pass.draw(0..4, batch.instances.clone());
                    }
                    Draw::Petals(form) => self.petals.draw(&mut pass, form.index(), batch.instances.clone()),
                    Draw::Ink(stroke) => {
                        let shape = self.petals.strokes + stroke.index();
                        self.petals.draw(&mut pass, shape, batch.instances.clone());
                    }
                    Draw::Ornaments => {
                        pass.set_pipeline(&self.ornaments.pipeline);
                        pass.set_vertex_buffer(0, self.ornaments.instances.slice(..));
                        pass.set_bind_group(0, &self.petals.brush, &[]);
                        pass.draw(0..4, batch.instances.clone());
                    }
                    Draw::Letter(glyph) => {
                        let prints = &self.prints;
                        pass.set_pipeline(&prints.pipeline);
                        pass.set_vertex_buffer(0, prints.vertices.slice(..));
                        pass.set_vertex_buffer(1, prints.instances.slice(..));
                        pass.set_index_buffer(prints.indices.slice(..), wgpu::IndexFormat::Uint32);
                        pass.set_bind_group(0, &self.petals.brush, &[]);
                        pass.draw_indexed(prints.ranges[glyph].clone(), 0, batch.instances.clone());
                    }
                }
            }
        }
        self.queue.submit([encoder.finish()]);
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
        let vertices = filled_buffer(device, queue, "lettere", &bytes, wgpu::BufferUsages::VERTEX);
        let indices: Vec<u8> = letters.indices.iter().flat_map(|index| index.to_le_bytes()).collect();
        let indices =
            filled_buffer(device, queue, "indici delle lettere", &indices, wgpu::BufferUsages::INDEX);

        let shader = device.create_shader_module(wgpu::include_wgsl!("glyph.wgsl"));
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("lettere"),
            bind_group_layouts: &[Some(layout)],
            immediate_size: 0,
        });
        let vertex_attributes = wgpu::vertex_attr_array![0 => Float32x2, 1 => Float32x2, 2 => Float32];
        let print_attributes = wgpu::vertex_attr_array![
            3 => Float32x2, 4 => Float32x2, 5 => Float32x2, 6 => Float32x4, 7 => Float32x3
        ];
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("lettere"),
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
            label: Some("ornamenti"),
            bind_group_layouts: &[Some(layout)],
            immediate_size: 0,
        });
        let attributes = wgpu::vertex_attr_array![
            0 => Float32x2, 1 => Float32x2, 2 => Float32x2, 3 => Float32x2,
            4 => Float32x4, 5 => Float32x4, 6 => Float32x4, 7 => Float32x4, 8 => Float32x2
        ];
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("ornamenti"),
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

impl Petals {
    /// Disegna le istanze `instances` con la forma numero `shape` del buffer.
    fn draw(&self, pass: &mut wgpu::RenderPass<'_>, shape: usize, instances: core::ops::Range<u32>) {
        pass.set_pipeline(&self.pipeline);
        pass.set_vertex_buffer(0, self.vertices.slice(..));
        pass.set_vertex_buffer(1, self.instances.slice(..));
        pass.set_index_buffer(self.indices.slice(..), wgpu::IndexFormat::Uint16);
        pass.set_bind_group(0, &self.brush, &[]);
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
        let vertices = filled_buffer(device, queue, "forme", &bytes, wgpu::BufferUsages::VERTEX);
        let mut indices: Vec<u8> = library.indices.iter().flat_map(|index| index.to_le_bytes()).collect();
        // Le copie nei buffer vanno a multipli di 4 byte.
        indices.resize(indices.len().next_multiple_of(4), 0);
        let indices = filled_buffer(device, queue, "indici delle forme", &indices, wgpu::BufferUsages::INDEX);

        let brush = brush_group(device, queue, layout);

        let shader = device.create_shader_module(wgpu::include_wgsl!("petal.wgsl"));
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("petali"),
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
            label: Some("petali"),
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

/// La texture a pennellate, con tutte le sue versioni rimpicciolite, ripetuta all'infinito.
fn brush_group(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    layout: &wgpu::BindGroupLayout,
) -> wgpu::BindGroup {
    let levels = brush::texture();
    let side = u32::try_from(brush::SIZE).unwrap_or(1);
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("pennellate"),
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
        label: Some("pennellate"),
        address_mode_u: wgpu::AddressMode::Repeat,
        address_mode_v: wgpu::AddressMode::Repeat,
        mag_filter: wgpu::FilterMode::Linear,
        min_filter: wgpu::FilterMode::Linear,
        mipmap_filter: wgpu::MipmapFilterMode::Linear,
        ..Default::default()
    });
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("pennellate"),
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

/// Il gioco chiede poco: bastano i limiti che ogni GPU WebGPU garantisce, alzati alla risoluzione
/// che la GPU permette.
fn device_descriptor(adapter: &wgpu::Adapter) -> wgpu::DeviceDescriptor<'static> {
    wgpu::DeviceDescriptor {
        required_limits: wgpu::Limits::default().using_resolution(adapter.limits()),
        ..Default::default()
    }
}

fn instance_buffer(device: &wgpu::Device, count: usize, size: usize) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("istanze"),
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

/// Un'immagine decodificata dal browser va sulla GPU senza passare dal wasm: la copia la fa il
/// browser, tutta, dritta e con l'alfa com'è. La texture deve poter essere anche destinazione di
/// disegno, come vuole WebGPU per queste copie.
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

#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "limitato alla finestra")]
fn clamp(value: f32, limit: u32) -> u32 {
    (value.max(0.0) as u32).min(limit)
}
