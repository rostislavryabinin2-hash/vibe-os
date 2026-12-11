use bytemuck::{Pod, Zeroable};
use glyphon::cosmic_text::Align as CosmicAlign;
use glyphon::{
    Attrs, Buffer, Cache, Color as GlyphonColor, Family, FontSystem, Metrics, Resolution, Shaping,
    SwashCache, TextArea, TextAtlas, TextBounds, TextRenderer, Viewport, Weight,
};
use std::sync::Arc;
use wgpu::util::DeviceExt;
use wgpu::{
    BindGroup, BindGroupDescriptor, BindGroupEntry, BindGroupLayoutDescriptor,
    BindGroupLayoutEntry, BindingType, BlendState, Buffer as GpuBuffer, BufferBindingType,
    BufferDescriptor, BufferUsages, ColorTargetState, ColorWrites, CommandEncoderDescriptor,
    CompositeAlphaMode, Device, DeviceDescriptor, FragmentState, Instance, InstanceDescriptor,
    LoadOp, MultisampleState, Operations, PipelineCompilationOptions, PipelineLayoutDescriptor,
    PowerPreference, PresentMode, PrimitiveState, Queue, RenderPassColorAttachment,
    RenderPassDescriptor, RenderPipeline, RenderPipelineDescriptor, RequestAdapterOptions,
    ShaderModuleDescriptor, ShaderSource, ShaderStages, Surface, SurfaceColorSpace,
    SurfaceConfiguration, TextureFormat, TextureUsages, TextureViewDescriptor, VertexAttribute,
    VertexBufferLayout, VertexFormat, VertexState, VertexStepMode,
};
use winit::event_loop::ActiveEventLoop;
use winit::window::Window;

#[repr(C)]
#[derive(Debug, Clone, Copy, Pod, Zeroable)]
pub struct QuadInstance {
    pub rect: [f32; 4],
    pub color: [f32; 4],
    pub border_color: [f32; 4],
    pub style: [f32; 4], // radius_px, border_px, glow_px, kind (0=box, 1=ring)
    pub extra: [f32; 4], // arc_fraction, ring_thickness_px, glass_sheen, 0
}

impl QuadInstance {
    pub fn rounded_box(
        rect: [f32; 4],
        color: [f32; 4],
        border_color: [f32; 4],
        radius_px: f32,
        border_px: f32,
        glow_px: f32,
    ) -> Self {
        Self {
            rect,
            color,
            border_color,
            style: [radius_px, border_px, glow_px, 0.0],
            extra: [0.0; 4],
        }
    }

    pub fn with_glass(mut self, sheen: f32) -> Self {
        self.extra[2] = sheen;
        self
    }

    pub fn ring_arc(
        rect: [f32; 4],
        fill_color: [f32; 4],
        track_color: [f32; 4],
        fraction: f32,
        thickness_px: f32,
    ) -> Self {
        Self {
            rect,
            color: fill_color,
            border_color: track_color,
            style: [0.0, 0.0, 0.0, 1.0],
            extra: [fraction.clamp(0.0, 1.0), thickness_px, 0.0, 0.0],
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TextAlign {
    #[default]
    Left,
    Center,
    Right,
}

#[derive(Debug, Clone)]
pub struct TextItem {
    pub text: String,
    pub x: f32,
    pub y: f32,
    pub max_width: f32,
    pub max_height: f32,
    pub size_px: f32,
    pub color: [u8; 4],
    pub bold: bool,
    pub mono: bool,
    pub align: TextAlign,
    pub v_center: bool,
}

impl TextItem {
    pub fn new(text: impl Into<String>, x: f32, y: f32, size_px: f32, color: [u8; 4]) -> Self {
        Self {
            text: text.into(),
            x,
            y,
            max_width: 900.0,
            max_height: size_px * 2.0,
            size_px,
            color,
            bold: false,
            mono: false,
            align: TextAlign::Left,
            v_center: false,
        }
    }

    /// Places text optically centered (both X and Y) inside a rectangle `[x, y, w, h]`.
    pub fn centered_in(
        text: impl Into<String>,
        rect: [f32; 4],
        size_px: f32,
        color: [u8; 4],
    ) -> Self {
        Self {
            text: text.into(),
            x: rect[0],
            y: rect[1],
            max_width: rect[2],
            max_height: rect[3],
            size_px,
            color,
            bold: false,
            mono: false,
            align: TextAlign::Center,
            v_center: true,
        }
    }

    /// Places text left-aligned with `pad_x` and optically centered vertically inside `[x, y, w, h]`.
    pub fn left_in(
        text: impl Into<String>,
        rect: [f32; 4],
        pad_x: f32,
        size_px: f32,
        color: [u8; 4],
    ) -> Self {
        Self {
            text: text.into(),
            x: rect[0] + pad_x,
            y: rect[1],
            max_width: (rect[2] - pad_x * 2.0).max(8.0),
            max_height: rect[3],
            size_px,
            color,
            bold: false,
            mono: false,
            align: TextAlign::Left,
            v_center: true,
        }
    }

    pub fn bold(mut self) -> Self {
        self.bold = true;
        self
    }

    pub fn mono(mut self) -> Self {
        self.mono = true;
        self
    }

    pub fn align(mut self, align: TextAlign) -> Self {
        self.align = align;
        self
    }

    pub fn v_center(mut self) -> Self {
        self.v_center = true;
        self
    }

    pub fn bounds(mut self, max_width: f32, max_height: f32) -> Self {
        self.max_width = max_width;
        self.max_height = max_height;
        self
    }
}

/// Two-layer Z-ordered scene: base desktop renders completely (quads then texts),
/// followed by modal overlays (overlay_quads then overlay_texts) so background text
/// can NEVER bleed through Settings, Palette, or Tutorial modals.
#[derive(Debug, Clone)]
pub struct SceneFrame {
    pub surface_style_id: u32,
    pub base_color_rgb: [f32; 3],
    pub accent_rgb: [f32; 3],
    pub pointer_norm: [f32; 2],
    pub quads: Vec<QuadInstance>,
    pub texts: Vec<TextItem>,
    pub overlay_quads: Vec<QuadInstance>,
    pub overlay_texts: Vec<TextItem>,
}

#[repr(C)]
#[derive(Debug, Clone, Copy, Pod, Zeroable)]
struct BackdropUniforms {
    resolution: [f32; 2],
    pointer: [f32; 2],
    base_color: [f32; 4],
    accent: [f32; 4],
    params: [f32; 4],
}

#[repr(C)]
#[derive(Debug, Clone, Copy, Pod, Zeroable)]
struct ScreenUniforms {
    resolution: [f32; 2],
    _pad: [f32; 2],
}

pub struct VibeRenderer {
    instance: Instance,
    device: Device,
    queue: Queue,
    surface: Surface<'static>,
    surface_config: SurfaceConfiguration,

    backdrop_pipeline: RenderPipeline,
    backdrop_uniform_buf: GpuBuffer,
    backdrop_bind_group: BindGroup,

    quad_pipeline: RenderPipeline,
    screen_uniform_buf: GpuBuffer,
    quad_bind_group: BindGroup,
    quad_instance_buf: GpuBuffer,
    quad_capacity: usize,
    overlay_quad_buf: GpuBuffer,
    overlay_quad_capacity: usize,

    font_system: FontSystem,
    swash_cache: SwashCache,
    viewport: Viewport,
    atlas: TextAtlas,
    base_text_renderer: TextRenderer,
    overlay_text_renderer: TextRenderer,
    base_text_buffers: Vec<Buffer>,
    overlay_text_buffers: Vec<Buffer>,

    // Window must be dropped AFTER wgpu surface
    window: Arc<Window>,
}

impl VibeRenderer {
    pub fn new(window: Arc<Window>, event_loop: &ActiveEventLoop) -> Self {
        pollster::block_on(Self::new_async(window, event_loop))
    }

    async fn new_async(window: Arc<Window>, event_loop: &ActiveEventLoop) -> Self {
        let size = window.inner_size();
        let width = size.width.max(1);
        let height = size.height.max(1);

        let mut desc = InstanceDescriptor::new_with_display_handle(Box::new(
            event_loop.owned_display_handle(),
        ));
        #[cfg(windows)]
        {
            desc.backends = wgpu::Backends::DX12;
        }
        #[cfg(not(windows))]
        {
            desc.backends = wgpu::Backends::VULKAN | wgpu::Backends::GL;
        }
        let instance = Instance::new(desc);

        let surface = instance
            .create_surface(window.clone())
            .expect("create wgpu surface");

        let adapter = match instance
            .request_adapter(&RequestAdapterOptions {
                power_preference: PowerPreference::LowPower,
                compatible_surface: Some(&surface),
                force_fallback_adapter: false,
                ..Default::default()
            })
            .await
        {
            Ok(a) => a,
            Err(_) => instance
                .request_adapter(&RequestAdapterOptions {
                    power_preference: PowerPreference::LowPower,
                    compatible_surface: Some(&surface),
                    force_fallback_adapter: true,
                    ..Default::default()
                })
                .await
                .expect("request DX12 or software fallback adapter"),
        };

        let (device, queue) = adapter
            .request_device(&DeviceDescriptor {
                memory_hints: wgpu::MemoryHints::MemoryUsage,
                ..Default::default()
            })
            .await
            .expect("request wgpu device");

        let caps = surface.get_capabilities(&adapter);
        let swapchain_format = if caps.formats.contains(&TextureFormat::Bgra8UnormSrgb) {
            TextureFormat::Bgra8UnormSrgb
        } else {
            caps.formats
                .iter()
                .copied()
                .find(|f| f.is_srgb())
                .unwrap_or(TextureFormat::Bgra8UnormSrgb)
        };
        let present_mode = if caps.present_modes.contains(&PresentMode::Fifo) {
            PresentMode::Fifo
        } else {
            caps.present_modes
                .first()
                .copied()
                .unwrap_or(PresentMode::Fifo)
        };
        let alpha_mode = if caps.alpha_modes.contains(&CompositeAlphaMode::Opaque) {
            CompositeAlphaMode::Opaque
        } else {
            caps.alpha_modes
                .first()
                .copied()
                .unwrap_or(CompositeAlphaMode::Opaque)
        };
        let surface_config = SurfaceConfiguration {
            usage: TextureUsages::RENDER_ATTACHMENT,
            format: swapchain_format,
            width,
            height,
            present_mode,
            alpha_mode,
            view_formats: vec![],
            desired_maximum_frame_latency: 2,
            color_space: SurfaceColorSpace::Auto,
        };
        surface.configure(&device, &surface_config);

        // --- Backdrop pipeline ---
        let backdrop_uniform_buf = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("backdrop_uniforms"),
            contents: bytemuck::bytes_of(&BackdropUniforms {
                resolution: [width as f32, height as f32],
                pointer: [0.5, 0.5],
                base_color: [0.04, 0.05, 0.06, 1.0],
                accent: [0.48, 0.90, 0.76, 1.0],
                params: [0.0; 4],
            }),
            usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST,
        });

        let backdrop_bgl = device.create_bind_group_layout(&BindGroupLayoutDescriptor {
            label: Some("backdrop_bgl"),
            entries: &[BindGroupLayoutEntry {
                binding: 0,
                visibility: ShaderStages::FRAGMENT,
                ty: BindingType::Buffer {
                    ty: BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            }],
        });

        let backdrop_bind_group = device.create_bind_group(&BindGroupDescriptor {
            label: Some("backdrop_bg"),
            layout: &backdrop_bgl,
            entries: &[BindGroupEntry {
                binding: 0,
                resource: backdrop_uniform_buf.as_entire_binding(),
            }],
        });

        let backdrop_shader = device.create_shader_module(ShaderModuleDescriptor {
            label: Some("backdrop.wgsl"),
            source: ShaderSource::Wgsl(include_str!("shaders/backdrop.wgsl").into()),
        });

        let backdrop_pl = device.create_pipeline_layout(&PipelineLayoutDescriptor {
            label: Some("backdrop_pl"),
            bind_group_layouts: &[Some(&backdrop_bgl)],
            immediate_size: 0,
        });

        let backdrop_pipeline = device.create_render_pipeline(&RenderPipelineDescriptor {
            label: Some("backdrop_pipeline"),
            layout: Some(&backdrop_pl),
            vertex: VertexState {
                module: &backdrop_shader,
                entry_point: Some("vs_main"),
                buffers: &[],
                compilation_options: PipelineCompilationOptions::default(),
            },
            fragment: Some(FragmentState {
                module: &backdrop_shader,
                entry_point: Some("fs_main"),
                targets: &[Some(ColorTargetState {
                    format: swapchain_format,
                    blend: None,
                    write_mask: ColorWrites::ALL,
                })],
                compilation_options: PipelineCompilationOptions::default(),
            }),
            primitive: PrimitiveState::default(),
            depth_stencil: None,
            multisample: MultisampleState::default(),
            multiview_mask: None,
            cache: None,
        });

        // --- Quad SDF pipeline ---
        let screen_uniform_buf = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("screen_uniforms"),
            contents: bytemuck::bytes_of(&ScreenUniforms {
                resolution: [width as f32, height as f32],
                _pad: [0.0; 2],
            }),
            usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST,
        });

        let quad_bgl = device.create_bind_group_layout(&BindGroupLayoutDescriptor {
            label: Some("quad_bgl"),
            entries: &[BindGroupLayoutEntry {
                binding: 0,
                visibility: ShaderStages::VERTEX,
                ty: BindingType::Buffer {
                    ty: BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            }],
        });

        let quad_bind_group = device.create_bind_group(&BindGroupDescriptor {
            label: Some("quad_bg"),
            layout: &quad_bgl,
            entries: &[BindGroupEntry {
                binding: 0,
                resource: screen_uniform_buf.as_entire_binding(),
            }],
        });

        let quad_shader = device.create_shader_module(ShaderModuleDescriptor {
            label: Some("ui_quad.wgsl"),
            source: ShaderSource::Wgsl(include_str!("shaders/ui_quad.wgsl").into()),
        });

        let quad_pl = device.create_pipeline_layout(&PipelineLayoutDescriptor {
            label: Some("quad_pl"),
            bind_group_layouts: &[Some(&quad_bgl)],
            immediate_size: 0,
        });

        let quad_attrs = [
            VertexAttribute {
                format: VertexFormat::Float32x4,
                offset: 0,
                shader_location: 0,
            },
            VertexAttribute {
                format: VertexFormat::Float32x4,
                offset: 16,
                shader_location: 1,
            },
            VertexAttribute {
                format: VertexFormat::Float32x4,
                offset: 32,
                shader_location: 2,
            },
            VertexAttribute {
                format: VertexFormat::Float32x4,
                offset: 48,
                shader_location: 3,
            },
            VertexAttribute {
                format: VertexFormat::Float32x4,
                offset: 64,
                shader_location: 4,
            },
        ];

        let quad_pipeline = device.create_render_pipeline(&RenderPipelineDescriptor {
            label: Some("quad_pipeline"),
            layout: Some(&quad_pl),
            vertex: VertexState {
                module: &quad_shader,
                entry_point: Some("vs_main"),
                buffers: &[Some(VertexBufferLayout {
                    array_stride: std::mem::size_of::<QuadInstance>() as u64,
                    step_mode: VertexStepMode::Instance,
                    attributes: &quad_attrs,
                })],
                compilation_options: PipelineCompilationOptions::default(),
            },
            fragment: Some(FragmentState {
                module: &quad_shader,
                entry_point: Some("fs_main"),
                targets: &[Some(ColorTargetState {
                    format: swapchain_format,
                    blend: Some(BlendState::ALPHA_BLENDING),
                    write_mask: ColorWrites::ALL,
                })],
                compilation_options: PipelineCompilationOptions::default(),
            }),
            primitive: PrimitiveState::default(),
            depth_stencil: None,
            multisample: MultisampleState::default(),
            multiview_mask: None,
            cache: None,
        });

        let quad_capacity = 512;
        let quad_instance_buf = device.create_buffer(&BufferDescriptor {
            label: Some("quad_instances"),
            size: (quad_capacity * std::mem::size_of::<QuadInstance>()) as u64,
            usage: BufferUsages::VERTEX | BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        let overlay_quad_capacity = 256;
        let overlay_quad_buf = device.create_buffer(&BufferDescriptor {
            label: Some("overlay_quad_instances"),
            size: (overlay_quad_capacity * std::mem::size_of::<QuadInstance>()) as u64,
            usage: BufferUsages::VERTEX | BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        // --- Typography: Bahnschrift + Consolas on Windows; Inter + JetBrains Mono on Linux ---
        let font_system = {
            let mut db = glyphon::fontdb::Database::new();
            #[cfg(windows)]
            {
                let has_bahn = db.load_font_file(r"C:\Windows\Fonts\bahnschrift.ttf").is_ok();
                if !has_bahn {
                    let _ = db.load_font_file(r"C:\Windows\Fonts\segoeui.ttf");
                    let _ = db.load_font_file(r"C:\Windows\Fonts\segoeuib.ttf");
                }
                let _ = db.load_font_file(r"C:\Windows\Fonts\consola.ttf");
                let _ = db.load_font_file(r"C:\Windows\Fonts\consolab.ttf");

                if db.is_empty() {
                    FontSystem::new()
                } else {
                    if has_bahn {
                        db.set_sans_serif_family("Bahnschrift");
                    } else {
                        db.set_sans_serif_family("Segoe UI");
                    }
                    db.set_monospace_family("Consolas");
                    FontSystem::new_with_locale_and_db("ru-RU".to_string(), db)
                }
            }
            #[cfg(not(windows))]
            {
                let mut sans_family: Option<&str> = None;
                for (paths, family) in [
                    (
                        &[
                            "/usr/share/fonts/inter/InterVariable.ttf",
                            "/usr/share/fonts/TTF/Inter-Regular.ttf",
                            "/usr/share/fonts/TTF/Inter-SemiBold.ttf",
                            "/usr/share/fonts/OTF/Inter-Regular.otf",
                            "/usr/share/fonts/OTF/Inter-SemiBold.otf",
                        ][..],
                        "Inter",
                    ),
                    (
                        &[
                            "/usr/share/fonts/TTF/DejaVuSans.ttf",
                            "/usr/share/fonts/TTF/DejaVuSans-Bold.ttf",
                            "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
                            "/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf",
                        ][..],
                        "DejaVu Sans",
                    ),
                ] {
                    let mut loaded = false;
                    for p in paths {
                        if db.load_font_file(p).is_ok() {
                            loaded = true;
                        }
                    }
                    if loaded && sans_family.is_none() {
                        sans_family = Some(family);
                    }
                }

                let mut mono_family: Option<&str> = None;
                for (paths, family) in [
                    (
                        &[
                            "/usr/share/fonts/TTF/JetBrainsMono-Regular.ttf",
                            "/usr/share/fonts/TTF/JetBrainsMono-SemiBold.ttf",
                            "/usr/share/fonts/TTF/JetBrainsMono-Bold.ttf",
                        ][..],
                        "JetBrains Mono",
                    ),
                    (
                        &[
                            "/usr/share/fonts/TTF/DejaVuSansMono.ttf",
                            "/usr/share/fonts/TTF/DejaVuSansMono-Bold.ttf",
                            "/usr/share/fonts/truetype/dejavu/DejaVuSansMono.ttf",
                            "/usr/share/fonts/truetype/dejavu/DejaVuSansMono-Bold.ttf",
                        ][..],
                        "DejaVu Sans Mono",
                    ),
                ] {
                    let mut loaded = false;
                    for p in paths {
                        if db.load_font_file(p).is_ok() {
                            loaded = true;
                        }
                    }
                    if loaded && mono_family.is_none() {
                        mono_family = Some(family);
                    }
                }

                if db.is_empty() {
                    FontSystem::new()
                } else {
                    if let Some(f) = sans_family {
                        db.set_sans_serif_family(f);
                    }
                    if let Some(f) = mono_family {
                        db.set_monospace_family(f);
                    }
                    FontSystem::new_with_locale_and_db("ru-RU".to_string(), db)
                }
            }
        };

        let swash_cache = SwashCache::new();
        let cache = Cache::new(&device);
        let viewport = Viewport::new(&device, &cache);
        let mut atlas = TextAtlas::new(&device, &queue, &cache, swapchain_format);
        let base_text_renderer =
            TextRenderer::new(&mut atlas, &device, MultisampleState::default(), None);
        let overlay_text_renderer =
            TextRenderer::new(&mut atlas, &device, MultisampleState::default(), None);

        Self {
            instance,
            device,
            queue,
            surface,
            surface_config,
            backdrop_pipeline,
            backdrop_uniform_buf,
            backdrop_bind_group,
            quad_pipeline,
            screen_uniform_buf,
            quad_bind_group,
            quad_instance_buf,
            quad_capacity,
            overlay_quad_buf,
            overlay_quad_capacity,
            font_system,
            swash_cache,
            viewport,
            atlas,
            base_text_renderer,
            overlay_text_renderer,
            base_text_buffers: Vec::new(),
            overlay_text_buffers: Vec::new(),
            window,
        }
    }

    pub fn window(&self) -> &Arc<Window> {
        &self.window
    }

    pub fn viewport_size(&self) -> [f32; 2] {
        [
            self.surface_config.width as f32,
            self.surface_config.height as f32,
        ]
    }

    pub fn resize(&mut self, width: u32, height: u32) {
        if width == 0 || height == 0 {
            return;
        }
        self.surface_config.width = width;
        self.surface_config.height = height;
        self.surface.configure(&self.device, &self.surface_config);
    }

    fn prepare_text_layer(
        font_system: &mut FontSystem,
        buffers: &mut Vec<Buffer>,
        items: &[TextItem],
    ) {
        while buffers.len() < items.len() {
            buffers.push(Buffer::new(font_system, Metrics::new(16.0, 22.0)));
        }
        for (i, item) in items.iter().enumerate() {
            let buf = &mut buffers[i];
            buf.set_metrics(Metrics::new(item.size_px, item.size_px * 1.32));
            buf.set_size(Some(item.max_width), Some(item.max_height));
            let mut attrs = Attrs::new().family(if item.mono {
                Family::Monospace
            } else {
                Family::SansSerif
            });
            if item.bold {
                attrs = attrs.weight(Weight::SEMIBOLD);
            }
            let cosmic_align = match item.align {
                TextAlign::Left => CosmicAlign::Left,
                TextAlign::Center => CosmicAlign::Center,
                TextAlign::Right => CosmicAlign::Right,
            };
            buf.set_text(&item.text, &attrs, Shaping::Advanced, Some(cosmic_align));
            buf.shape_until_scroll(font_system, false);
        }
    }

    fn make_text_areas<'a>(buffers: &'a [Buffer], items: &'a [TextItem]) -> Vec<TextArea<'a>> {
        items
            .iter()
            .enumerate()
            .map(|(i, item)| {
                let buf = &buffers[i];
                let top = if item.v_center {
                    let mut run_count = 0usize;
                    let mut single_line_y = 0.0_f32;
                    let mut min_y = f32::INFINITY;
                    let mut max_y = f32::NEG_INFINITY;
                    for run in buf.layout_runs() {
                        run_count += 1;
                        single_line_y = run.line_y;
                        min_y = min_y.min(run.line_top);
                        max_y = max_y.max(run.line_top + run.line_height);
                    }
                    if run_count == 1 {
                        // Align optical cap-height center (line_y - 0.35 * font_size) to box midpoint
                        let cap_center = single_line_y - item.size_px * 0.35;
                        (item.y + item.max_height * 0.5 - cap_center).round()
                    } else if run_count > 1 && min_y.is_finite() && max_y.is_finite() {
                        let text_h = max_y - min_y;
                        (item.y + (item.max_height - text_h) * 0.5 - min_y).round()
                    } else {
                        (item.y + (item.max_height - item.size_px * 1.32) * 0.5).round()
                    }
                } else {
                    item.y
                };

                TextArea {
                    buffer: buf,
                    left: item.x,
                    top,
                    scale: 1.0,
                    bounds: TextBounds {
                        left: item.x.floor() as i32,
                        top: item.y.min(top).floor() as i32,
                        right: (item.x + item.max_width).ceil() as i32,
                        bottom: (item.y + item.max_height).ceil() as i32,
                    },
                    default_color: GlyphonColor::rgba(
                        item.color[0],
                        item.color[1],
                        item.color[2],
                        item.color[3],
                    ),
                    custom_glyphs: &[],
                }
            })
            .collect()
    }

    pub fn render(&mut self, scene: &SceneFrame) {
        let w = self.surface_config.width as f32;
        let h = self.surface_config.height as f32;

        self.queue.write_buffer(
            &self.backdrop_uniform_buf,
            0,
            bytemuck::bytes_of(&BackdropUniforms {
                resolution: [w, h],
                pointer: scene.pointer_norm,
                base_color: [
                    scene.base_color_rgb[0],
                    scene.base_color_rgb[1],
                    scene.base_color_rgb[2],
                    1.0,
                ],
                accent: [
                    scene.accent_rgb[0],
                    scene.accent_rgb[1],
                    scene.accent_rgb[2],
                    1.0,
                ],
                params: [scene.surface_style_id as f32, 0.0, 0.0, 0.0],
            }),
        );

        self.queue.write_buffer(
            &self.screen_uniform_buf,
            0,
            bytemuck::bytes_of(&ScreenUniforms {
                resolution: [w, h],
                _pad: [0.0; 2],
            }),
        );

        if scene.quads.len() > self.quad_capacity {
            self.quad_capacity = scene.quads.len().next_power_of_two();
            self.quad_instance_buf = self.device.create_buffer(&BufferDescriptor {
                label: Some("quad_instances"),
                size: (self.quad_capacity * std::mem::size_of::<QuadInstance>()) as u64,
                usage: BufferUsages::VERTEX | BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
        }
        if !scene.quads.is_empty() {
            self.queue
                .write_buffer(&self.quad_instance_buf, 0, bytemuck::cast_slice(&scene.quads));
        }

        if scene.overlay_quads.len() > self.overlay_quad_capacity {
            self.overlay_quad_capacity = scene.overlay_quads.len().next_power_of_two();
            self.overlay_quad_buf = self.device.create_buffer(&BufferDescriptor {
                label: Some("overlay_quad_instances"),
                size: (self.overlay_quad_capacity * std::mem::size_of::<QuadInstance>()) as u64,
                usage: BufferUsages::VERTEX | BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
        }
        if !scene.overlay_quads.is_empty() {
            self.queue.write_buffer(
                &self.overlay_quad_buf,
                0,
                bytemuck::cast_slice(&scene.overlay_quads),
            );
        }

        self.viewport.update(
            &self.queue,
            Resolution {
                width: self.surface_config.width,
                height: self.surface_config.height,
            },
        );

        Self::prepare_text_layer(&mut self.font_system, &mut self.base_text_buffers, &scene.texts);
        let base_areas = Self::make_text_areas(&self.base_text_buffers, &scene.texts);
        if self
            .base_text_renderer
            .prepare(
                &self.device,
                &self.queue,
                &mut self.font_system,
                &mut self.atlas,
                &self.viewport,
                base_areas,
                &mut self.swash_cache,
            )
            .is_err()
        {
            self.atlas.trim();
            let retry_areas = Self::make_text_areas(&self.base_text_buffers, &scene.texts);
            let _ = self.base_text_renderer.prepare(
                &self.device,
                &self.queue,
                &mut self.font_system,
                &mut self.atlas,
                &self.viewport,
                retry_areas,
                &mut self.swash_cache,
            );
        }

        let has_overlay = !scene.overlay_quads.is_empty() || !scene.overlay_texts.is_empty();
        if has_overlay {
            Self::prepare_text_layer(
                &mut self.font_system,
                &mut self.overlay_text_buffers,
                &scene.overlay_texts,
            );
            let overlay_areas =
                Self::make_text_areas(&self.overlay_text_buffers, &scene.overlay_texts);
            if self
                .overlay_text_renderer
                .prepare(
                    &self.device,
                    &self.queue,
                    &mut self.font_system,
                    &mut self.atlas,
                    &self.viewport,
                    overlay_areas,
                    &mut self.swash_cache,
                )
                .is_err()
            {
                self.atlas.trim();
                let retry_areas =
                    Self::make_text_areas(&self.overlay_text_buffers, &scene.overlay_texts);
                let _ = self.overlay_text_renderer.prepare(
                    &self.device,
                    &self.queue,
                    &mut self.font_system,
                    &mut self.atlas,
                    &self.viewport,
                    retry_areas,
                    &mut self.swash_cache,
                );
            }
        }

        let frame = match self.surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(frame) => frame,
            wgpu::CurrentSurfaceTexture::Timeout | wgpu::CurrentSurfaceTexture::Occluded => return,
            wgpu::CurrentSurfaceTexture::Outdated
            | wgpu::CurrentSurfaceTexture::Suboptimal(_) => {
                self.surface.configure(&self.device, &self.surface_config);
                self.window.request_redraw();
                return;
            }
            wgpu::CurrentSurfaceTexture::Lost => {
                if let Ok(new_surface) = self.instance.create_surface(self.window.clone()) {
                    self.surface = new_surface;
                    self.surface.configure(&self.device, &self.surface_config);
                    self.window.request_redraw();
                }
                return;
            }
            wgpu::CurrentSurfaceTexture::Validation => return,
        };

        let view = frame.texture.create_view(&TextureViewDescriptor::default());
        let mut encoder = self
            .device
            .create_command_encoder(&CommandEncoderDescriptor {
                label: Some("vibe_frame"),
            });

        {
            let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
                label: Some("vibe_pass"),
                color_attachments: &[Some(RenderPassColorAttachment {
                    view: &view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: Operations {
                        load: LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });

            // Layer 0: Atmospheric procedural backdrop
            pass.set_pipeline(&self.backdrop_pipeline);
            pass.set_bind_group(0, &self.backdrop_bind_group, &[]);
            pass.draw(0..3, 0..1);

            // Layer 1: Desktop quads + Desktop texts
            if !scene.quads.is_empty() {
                pass.set_pipeline(&self.quad_pipeline);
                pass.set_bind_group(0, &self.quad_bind_group, &[]);
                pass.set_vertex_buffer(0, self.quad_instance_buf.slice(..));
                pass.draw(0..6, 0..scene.quads.len() as u32);
            }
            let _ = self
                .base_text_renderer
                .render(&self.atlas, &self.viewport, &mut pass);

            // Layer 2: Modal overlay quads + Modal overlay texts (completely covers Layer 1!)
            if has_overlay {
                if !scene.overlay_quads.is_empty() {
                    pass.set_pipeline(&self.quad_pipeline);
                    pass.set_bind_group(0, &self.quad_bind_group, &[]);
                    pass.set_vertex_buffer(0, self.overlay_quad_buf.slice(..));
                    pass.draw(0..6, 0..scene.overlay_quads.len() as u32);
                }
                if !scene.overlay_texts.is_empty() {
                    let _ =
                        self.overlay_text_renderer
                            .render(&self.atlas, &self.viewport, &mut pass);
                }
            }
        }

        self.queue.submit(Some(encoder.finish()));
        self.queue.present(frame);
        self.atlas.trim();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_centered_text_glyphs_are_symmetrically_centered_in_buttons() {
        let mut db = glyphon::fontdb::Database::new();
        let has_bahn = db.load_font_file(r"C:\Windows\Fonts\bahnschrift.ttf").is_ok();
        if !has_bahn {
            return; // skip on non-Windows CI without Bahnschrift
        }
        db.set_sans_serif_family("Bahnschrift");
        let mut font_system = FontSystem::new_with_locale_and_db("ru-RU".to_string(), db);

        let cases = [
            ("Закрыть", [0.0, 0.0, 84.0, 30.0], 12.5, false),
            ("Назад", [0.0, 0.0, 120.0, 40.0], 14.0, false),
            ("Далее", [0.0, 0.0, 140.0, 40.0], 14.5, true),
            ("В Windows", [0.0, 0.0, 112.0, 28.0], 12.0, false),
            ("Открыть", [0.0, 0.0, 156.0, 48.0], 15.0, true),
            ("Приложения", [0.0, 0.0, 176.0, 38.0], 14.0, true),
            ("Инструменты", [0.0, 0.0, 196.0, 38.0], 14.0, true),
            ("Внешний вид", [0.0, 0.0, 186.0, 38.0], 14.0, true),
            ("Установлено", [0.0, 0.0, 122.0, 34.0], 12.5, true),
            ("Скачать", [0.0, 0.0, 122.0, 34.0], 12.5, true),
        ];

        let items: Vec<TextItem> = cases
            .iter()
            .map(|(txt, rect, sz, bold)| {
                let it = TextItem::centered_in(*txt, *rect, *sz, [255, 255, 255, 255]);
                if *bold { it.bold() } else { it }
            })
            .collect();

        let mut buffers = Vec::new();
        VibeRenderer::prepare_text_layer(&mut font_system, &mut buffers, &items);
        let areas = VibeRenderer::make_text_areas(&buffers, &items);

        for (idx, (txt, rect, _sz, _bold)) in cases.iter().enumerate() {
            let runs: Vec<_> = buffers[idx].layout_runs().collect();
            assert_eq!(
                runs.len(),
                1,
                "button '{txt}' wrapped to {} lines inside width {}",
                runs.len(),
                rect[2]
            );
            let run = &runs[0];
            let first = run.glyphs.first().expect("at least 1 glyph");
            let last = run.glyphs.last().expect("at least 1 glyph");
            let left_pad = first.x;
            let right_pad = rect[2] - (last.x + last.w);
            assert!(
                (left_pad - right_pad).abs() <= 2.0,
                "button '{txt}' is not horizontally centered: left_pad={left_pad:.2}, right_pad={right_pad:.2}, width={}",
                rect[2]
            );
            assert!(
                areas[idx].top >= rect[1] && areas[idx].top < rect[1] + rect[3],
                "button '{txt}' vertical top {} out of box {:?}",
                areas[idx].top,
                rect
            );
        }
    }
}
