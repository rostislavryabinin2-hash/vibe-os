use bytemuck::{Pod, Zeroable};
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
    pub extra: [f32; 4], // arc_fraction, ring_thickness_px, 0, 0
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
            style: [0.0, 0.0, 2.0, 1.0],
            extra: [fraction.clamp(0.0, 1.0), thickness_px, 0.0, 0.0],
        }
    }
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

    pub fn bounds(mut self, max_width: f32, max_height: f32) -> Self {
        self.max_width = max_width;
        self.max_height = max_height;
        self
    }
}

#[derive(Debug, Clone)]
pub struct SceneFrame {
    pub backdrop_style: u32,
    pub accent_rgb: [f32; 3],
    pub pointer_norm: [f32; 2],
    pub pulse_phase: f32,
    pub quads: Vec<QuadInstance>,
    pub texts: Vec<TextItem>,
}

#[repr(C)]
#[derive(Debug, Clone, Copy, Pod, Zeroable)]
struct BackdropUniforms {
    resolution: [f32; 2],
    pointer: [f32; 2],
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

    font_system: FontSystem,
    swash_cache: SwashCache,
    viewport: Viewport,
    atlas: TextAtlas,
    text_renderer: TextRenderer,
    text_buffers: Vec<Buffer>,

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
        desc.backends = wgpu::Backends::DX12;
        let instance = Instance::new(desc);

        let surface = instance
            .create_surface(window.clone())
            .expect("create wgpu surface");

        let adapter = instance
            .request_adapter(&RequestAdapterOptions {
                power_preference: PowerPreference::LowPower,
                compatible_surface: Some(&surface),
                force_fallback_adapter: false,
                ..Default::default()
            })
            .await
            .expect("request DX12 adapter");

        let (device, queue) = adapter
            .request_device(&DeviceDescriptor {
                memory_hints: wgpu::MemoryHints::MemoryUsage,
                ..Default::default()
            })
            .await
            .expect("request wgpu device");

        let swapchain_format = TextureFormat::Bgra8UnormSrgb;
        let surface_config = SurfaceConfiguration {
            usage: TextureUsages::RENDER_ATTACHMENT,
            format: swapchain_format,
            width,
            height,
            present_mode: PresentMode::Fifo,
            alpha_mode: CompositeAlphaMode::Opaque,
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
                accent: [0.3, 0.7, 1.0, 1.0],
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

        // --- Glyphon text renderer (load ONLY Segoe UI + Consolas = ~2.6 MB instead of 300 MB of system fonts!) ---
        let font_system = {
            let mut db = glyphon::fontdb::Database::new();
            for font_path in [
                r"C:\Windows\Fonts\segoeui.ttf",
                r"C:\Windows\Fonts\segoeuib.ttf",
                r"C:\Windows\Fonts\consola.ttf",
                r"C:\Windows\Fonts\consolab.ttf",
            ] {
                let _ = db.load_font_file(font_path);
            }
            if db.is_empty() {
                FontSystem::new()
            } else {
                db.set_sans_serif_family("Segoe UI");
                db.set_monospace_family("Consolas");
                FontSystem::new_with_locale_and_db("ru-RU".to_string(), db)
            }
        };
        let swash_cache = SwashCache::new();
        let cache = Cache::new(&device);
        let viewport = Viewport::new(&device, &cache);
        let mut atlas = TextAtlas::new(&device, &queue, &cache, swapchain_format);
        let text_renderer =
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
            font_system,
            swash_cache,
            viewport,
            atlas,
            text_renderer,
            text_buffers: Vec::new(),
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

    pub fn render(&mut self, scene: &SceneFrame) {
        let w = self.surface_config.width as f32;
        let h = self.surface_config.height as f32;

        // Update uniforms
        self.queue.write_buffer(
            &self.backdrop_uniform_buf,
            0,
            bytemuck::bytes_of(&BackdropUniforms {
                resolution: [w, h],
                pointer: scene.pointer_norm,
                accent: [
                    scene.accent_rgb[0],
                    scene.accent_rgb[1],
                    scene.accent_rgb[2],
                    1.0,
                ],
                params: [scene.backdrop_style as f32, 0.0, scene.pulse_phase, 0.0],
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

        // Grow instance buffer if needed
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
            self.queue.write_buffer(
                &self.quad_instance_buf,
                0,
                bytemuck::cast_slice(&scene.quads),
            );
        }

        // Prepare text buffers (reuse allocation across frames)
        while self.text_buffers.len() < scene.texts.len() {
            self.text_buffers
                .push(Buffer::new(&mut self.font_system, Metrics::new(16.0, 22.0)));
        }
        for (i, item) in scene.texts.iter().enumerate() {
            let buf = &mut self.text_buffers[i];
            buf.set_metrics(Metrics::new(item.size_px, item.size_px * 1.32));
            buf.set_size(Some(item.max_width), Some(item.max_height));
            let mut attrs = Attrs::new().family(if item.mono {
                Family::Monospace
            } else {
                Family::SansSerif
            });
            if item.bold {
                attrs = attrs.weight(Weight::BOLD);
            }
            buf.set_text(&item.text, &attrs, Shaping::Advanced, None);
            buf.shape_until_scroll(&mut self.font_system, false);
        }

        self.viewport.update(
            &self.queue,
            Resolution {
                width: self.surface_config.width,
                height: self.surface_config.height,
            },
        );

        let areas: Vec<TextArea<'_>> = scene
            .texts
            .iter()
            .enumerate()
            .map(|(i, item)| TextArea {
                buffer: &self.text_buffers[i],
                left: item.x,
                top: item.y,
                scale: 1.0,
                bounds: TextBounds {
                    left: item.x as i32,
                    top: item.y as i32,
                    right: (item.x + item.max_width) as i32,
                    bottom: (item.y + item.max_height) as i32,
                },
                default_color: GlyphonColor::rgba(
                    item.color[0],
                    item.color[1],
                    item.color[2],
                    item.color[3],
                ),
                custom_glyphs: &[],
            })
            .collect();

        let _ = self.text_renderer.prepare(
            &self.device,
            &self.queue,
            &mut self.font_system,
            &mut self.atlas,
            &self.viewport,
            areas,
            &mut self.swash_cache,
        );

        let frame = match self.surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(frame) => frame,
            wgpu::CurrentSurfaceTexture::Timeout | wgpu::CurrentSurfaceTexture::Occluded => {
                return;
            }
            wgpu::CurrentSurfaceTexture::Outdated
            | wgpu::CurrentSurfaceTexture::Suboptimal(_) => {
                self.surface.configure(&self.device, &self.surface_config);
                self.window.request_redraw();
                return;
            }
            wgpu::CurrentSurfaceTexture::Lost => {
                self.surface = self
                    .instance
                    .create_surface(self.window.clone())
                    .expect("recreate surface");
                self.surface.configure(&self.device, &self.surface_config);
                self.window.request_redraw();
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

            // 1. Procedural backdrop (1 full-screen triangle)
            pass.set_pipeline(&self.backdrop_pipeline);
            pass.set_bind_group(0, &self.backdrop_bind_group, &[]);
            pass.draw(0..3, 0..1);

            // 2. All UI SDF quads & rings in 1 instanced draw call
            if !scene.quads.is_empty() {
                pass.set_pipeline(&self.quad_pipeline);
                pass.set_bind_group(0, &self.quad_bind_group, &[]);
                pass.set_vertex_buffer(0, self.quad_instance_buf.slice(..));
                pass.draw(0..6, 0..scene.quads.len() as u32);
            }

            // 3. Crisp GPU text via glyphon
            let _ = self
                .text_renderer
                .render(&self.atlas, &self.viewport, &mut pass);
        }

        self.queue.submit(Some(encoder.finish()));
        self.queue.present(frame);
        self.atlas.trim();
    }
}
