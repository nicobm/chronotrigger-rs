//! Wayland window and `wgpu` presenter (pure Vulkan by default, pure
//! OpenGL/EGL via `--no-default-features --features gl`).
//!
//! The game renders into an RGBA [`Framebuffer`] supplied by the application;
//! the window presents it through a simple textured-quad pipeline while
//! preserving the application-chosen aspect ratio. No X11, no SDL, no C.

use std::sync::Mutex;

use crate::platform::input::Input;

static PENDING_FULL_SCREEN: Mutex<Option<bool>> = Mutex::new(None);

/// Human-readable graphics backend selected at compile time.
#[cfg(all(feature = "vulkan", not(feature = "gl")))]
pub const VIDEO_BACKEND_NAME: &str = "Vulkan (wgpu)";

/// Human-readable graphics backend selected at compile time.
#[cfg(all(feature = "gl", not(feature = "vulkan")))]
pub const VIDEO_BACKEND_NAME: &str = "OpenGL/EGL (wgpu)";

/// Human-readable graphics backend selected at compile time.
#[cfg(not(any(feature = "vulkan", feature = "gl")))]
pub const VIDEO_BACKEND_NAME: &str = "none";

/// Probes the compiled graphics backend without creating a window: returns
/// the wgpu adapter description on success or the concrete error on failure.
pub fn probe_video() -> Result<String, String> {
    #[cfg(feature = "platform")]
    {
        let mut desc = wgpu::InstanceDescriptor::new_without_display_handle();
        #[cfg(all(feature = "vulkan", not(feature = "gl")))]
        {
            desc.backends = wgpu::Backends::VULKAN;
        }
        #[cfg(all(feature = "gl", not(feature = "vulkan")))]
        {
            desc.backends = wgpu::Backends::GL;
        }
        #[cfg(not(any(feature = "vulkan", feature = "gl")))]
        {
            desc.backends = wgpu::Backends::empty();
        }
        let instance = wgpu::Instance::new(desc);
        let adapter = pollster::block_on(instance.request_adapter(
            &wgpu::RequestAdapterOptions {
                power_preference: wgpu::PowerPreference::HighPerformance,
                compatible_surface: None,
                force_fallback_adapter: false,
                apply_limit_buckets: false,
            },
        ))
        .map_err(|error| format!("adapter: {error}"))?;
        let info = adapter.get_info();
        Ok(format!(
            "{} ({:?}, driver: {})",
            info.name, info.backend, info.driver
        ))
    }
    #[cfg(not(feature = "platform"))]
    {
        Err(String::from(
            "built without the platform feature (use default vulkan or --features gl)",
        ))
    }
}

pub fn request_full_screen(on: bool) {
    if let Ok(mut guard) = PENDING_FULL_SCREEN.lock() {
        *guard = Some(on);
    }
}

#[must_use]
pub fn take_full_screen_request() -> Option<bool> {
    match PENDING_FULL_SCREEN.lock() {
        Ok(mut guard) => guard.take(),
        Err(poisoned) => poisoned.into_inner().take(),
    }
}

/// An RGBA8 framebuffer produced by the game's renderer each update.
#[derive(Clone, Debug, Default)]
pub struct Framebuffer {
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<u8>,
}

impl Framebuffer {
    #[must_use]
    pub fn new(width: u32, height: u32) -> Self {
        Self {
            width,
            height,
            pixels: vec![0; width as usize * height as usize * 4],
        }
    }

    pub fn resize(&mut self, width: u32, height: u32) {
        if self.width != width || self.height != height {
            self.width = width;
            self.height = height;
            self.pixels = vec![0; width as usize * height as usize * 4];
        }
    }

    pub fn clear(&mut self, rgb: [u8; 3]) {
        for pixel in self.pixels.as_chunks_mut::<4>().0 {
            pixel[0] = rgb[0];
            pixel[1] = rgb[1];
            pixel[2] = rgb[2];
            pixel[3] = 255;
        }
    }

    /// Writes the framebuffer as a binary PPM (P6) for headless visual checks
    /// without adding an image-encoding dependency to the game binary.
    pub fn write_ppm(&self, path: &std::path::Path) -> std::io::Result<()> {
        use std::io::Write as _;
        let mut out = Vec::with_capacity(self.pixels.len() / 4 * 3 + 32);
        writeln!(out, "P6\n{} {}\n255", self.width, self.height)?;
        for pixel in self.pixels.as_chunks::<4>().0 {
            out.extend_from_slice(&pixel[..3]);
        }
        std::fs::write(path, out)
    }
}

/// The game application driven by the platform loop.
pub trait App {
    fn update(&mut self, input: Input);
    fn draw(&mut self, framebuffer: &mut Framebuffer);
}

/// Runs a fixed 60 Hz headless loop, useful for automated tests (no window
/// or GPU required). Calls update/draw the requested number of frames.
pub fn run_headless(app: &mut impl App, frames: u32, mut feed: impl FnMut(u32) -> Input) {
    let mut framebuffer = Framebuffer::new(256, 224);
    for frame in 0..frames {
        let input = feed(frame);
        app.update(input);
        app.draw(&mut framebuffer);
    }
}

#[cfg(feature = "platform")]
fn vk_from_key(key: winit::keyboard::KeyCode) -> Option<u8> {
    use winit::keyboard::KeyCode;
    Some(match key {
        KeyCode::Backspace => 0x08,
        KeyCode::Tab => 0x09,
        KeyCode::Enter => 0x0D,
        KeyCode::ShiftLeft | KeyCode::ShiftRight => 0x10,
        KeyCode::ControlLeft => 0x11,
        KeyCode::ControlRight => 0xA3,
        KeyCode::AltLeft => 0x12,
        KeyCode::AltRight => 0xA5,
        KeyCode::CapsLock => 0x14,
        KeyCode::Escape => 0x1B,
        KeyCode::Space => 0x20,
        KeyCode::ArrowLeft => 0x25,
        KeyCode::ArrowUp => 0x26,
        KeyCode::ArrowRight => 0x27,
        KeyCode::ArrowDown => 0x28,
        KeyCode::Digit0 => b'0',
        KeyCode::Digit1 => b'1',
        KeyCode::Digit2 => b'2',
        KeyCode::Digit3 => b'3',
        KeyCode::Digit4 => b'4',
        KeyCode::Digit5 => b'5',
        KeyCode::Digit6 => b'6',
        KeyCode::Digit7 => b'7',
        KeyCode::Digit8 => b'8',
        KeyCode::Digit9 => b'9',
        KeyCode::KeyA => b'A',
        KeyCode::KeyB => b'B',
        KeyCode::KeyC => b'C',
        KeyCode::KeyD => b'D',
        KeyCode::KeyE => b'E',
        KeyCode::KeyF => b'F',
        KeyCode::KeyG => b'G',
        KeyCode::KeyH => b'H',
        KeyCode::KeyI => b'I',
        KeyCode::KeyJ => b'J',
        KeyCode::KeyK => b'K',
        KeyCode::KeyL => b'L',
        KeyCode::KeyM => b'M',
        KeyCode::KeyN => b'N',
        KeyCode::KeyO => b'O',
        KeyCode::KeyP => b'P',
        KeyCode::KeyQ => b'Q',
        KeyCode::KeyR => b'R',
        KeyCode::KeyS => b'S',
        KeyCode::KeyT => b'T',
        KeyCode::KeyU => b'U',
        KeyCode::KeyV => b'V',
        KeyCode::KeyW => b'W',
        KeyCode::KeyX => b'X',
        KeyCode::KeyY => b'Y',
        KeyCode::KeyZ => b'Z',
        KeyCode::Semicolon => 0xBA,
        KeyCode::Equal => 0xBB,
        KeyCode::Comma => 0xBC,
        KeyCode::Minus => 0xBD,
        KeyCode::Period => 0xBE,
        KeyCode::Slash => 0xBF,
        KeyCode::Backquote => 0xC0,
        KeyCode::BracketLeft => 0xDB,
        KeyCode::Backslash => 0xDC,
        KeyCode::BracketRight => 0xDD,
        KeyCode::Quote => 0xDE,
        KeyCode::F1 => 0x70,
        KeyCode::F2 => 0x71,
        KeyCode::F3 => 0x72,
        KeyCode::F4 => 0x73,
        KeyCode::F5 => 0x74,
        KeyCode::F6 => 0x75,
        KeyCode::F7 => 0x76,
        KeyCode::F8 => 0x77,
        KeyCode::F9 => 0x78,
        KeyCode::F10 => 0x79,
        KeyCode::F11 => 0x7A,
        KeyCode::F12 => 0x7B,
        KeyCode::Delete => 0x2E,
        KeyCode::Insert => 0x2D,
        KeyCode::Home => 0x24,
        KeyCode::End => 0x23,
        KeyCode::PageUp => 0x21,
        KeyCode::PageDown => 0x22,
        _ => return None,
    })
}

#[cfg(feature = "platform")]
mod backend {
    use std::sync::Arc;
    use std::time::{Duration, Instant};

    use wgpu::util::DeviceExt;
    use winit::application::ApplicationHandler;
    use winit::event::{ElementState, KeyEvent, WindowEvent};
    use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
    use winit::keyboard::PhysicalKey;
    use winit::platform::wayland::EventLoopBuilderExtWayland;
    use winit::window::{Fullscreen, Window, WindowAttributes};

    use super::{App, Framebuffer};
    use crate::platform::input::{push_key, push_pointer, push_touch, sample_input};
    use crate::platform::{self, display_info, set_display_size, set_full_screen_state};
    use crate::GAME_TITLE;

    const SHADER: &str = r#"
struct VertexInput {
    @location(0) pos: vec2f,
    @location(1) uv: vec2f,
};
struct VertexOutput {
    @builtin(position) position: vec4f,
    @location(0) uv: vec2f,
};
@vertex
fn vs_main(input: VertexInput) -> VertexOutput {
    var out: VertexOutput;
    out.position = vec4f(input.pos, 0.0, 1.0);
    out.uv = input.uv;
    return out;
}
@group(0) @binding(0) var frame_tex: texture_2d<f32>;
@group(0) @binding(1) var frame_sampler: sampler;
@fragment
fn fs_main(input: VertexOutput) -> @location(0) vec4f {
    return textureSample(frame_tex, frame_sampler, input.uv);
}
"#;

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct Vertex {
        pos: [f32; 2],
        uv: [f32; 2],
    }

    struct Gpu {
        window: Arc<Window>,
        surface: wgpu::Surface<'static>,
        device: wgpu::Device,
        queue: wgpu::Queue,
        config: wgpu::SurfaceConfiguration,
        pipeline: wgpu::RenderPipeline,
        bind_layout: wgpu::BindGroupLayout,
        sampler: wgpu::Sampler,
        vertex_buffer: wgpu::Buffer,
        texture: wgpu::Texture,
        bind_group: wgpu::BindGroup,
    }

    impl Gpu {
        fn request_backend(
            event_loop: &ActiveEventLoop,
            window: &Arc<Window>,
            backend: wgpu::Backends,
        ) -> Result<(wgpu::Instance, wgpu::Surface<'static>, wgpu::Adapter), String> {
            let mut desc = wgpu::InstanceDescriptor::new_with_display_handle(Box::new(
                event_loop.owned_display_handle(),
            ));
            desc.backends = backend;
            let instance = wgpu::Instance::new(desc);
            let surface = instance
                .create_surface(window.clone())
                .map_err(|e| format!("{backend:?} surface: {e}"))?;
            let adapter = pollster::block_on(instance.request_adapter(
                &wgpu::RequestAdapterOptions {
                    power_preference: wgpu::PowerPreference::HighPerformance,
                    compatible_surface: Some(&surface),
                    force_fallback_adapter: false,
                    apply_limit_buckets: false,
                },
            ))
            .map_err(|e| format!("{backend:?} adapter: {e}"))?;
            Ok((instance, surface, adapter))
        }

        #[allow(clippy::too_many_arguments)]
        fn new(
            event_loop: &ActiveEventLoop,
            window: Arc<Window>,
            surface: wgpu::Surface<'static>,
            adapter: wgpu::Adapter,
            width: u32,
            height: u32,
        ) -> Result<Self, String> {
            let (device, queue) = pollster::block_on(adapter.request_device(
                &wgpu::DeviceDescriptor {
                    label: Some("chrono-trigger-gpu"),
                    required_features: wgpu::Features::empty(),
                    required_limits: wgpu::Limits::downlevel_webgl2_defaults()
                        .using_resolution(adapter.limits()),
                    default_queue: wgpu::QueueDescriptor::default(),
                    experimental_features: wgpu::ExperimentalFeatures::default(),
                    memory_hints: wgpu::MemoryHints::default(),
                    trace: wgpu::Trace::Off,
                },
            ))
            .map_err(|e| format!("GPU device: {e}"))?;
            let caps = surface.get_capabilities(&adapter);
            let format = caps
                .formats
                .iter()
                .copied()
                .find(|f| {
                    matches!(
                        f,
                        wgpu::TextureFormat::Bgra8Unorm | wgpu::TextureFormat::Rgba8Unorm
                    )
                })
                .or_else(|| caps.formats.first().copied())
                .ok_or_else(|| String::from("no surface texture format"))?;
            let mut config = surface
                .get_default_config(&adapter, width.max(1), height.max(1))
                .ok_or_else(|| String::from("no surface configuration"))?;
            config.format = format;
            config.present_mode = caps
                .present_modes
                .iter()
                .copied()
                .find(|m| *m == wgpu::PresentMode::AutoVsync)
                .or_else(|| caps.present_modes.first().copied())
                .unwrap_or(wgpu::PresentMode::Fifo);
            surface.configure(&device, &config);

            let bind_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("chrono-trigger-frame-bind-layout"),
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
            let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("chrono-trigger-pipeline-layout"),
                bind_group_layouts: &[Some(&bind_layout)],
                immediate_size: 0,
            });
            let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
                label: Some("chrono-trigger-present-shader"),
                source: wgpu::ShaderSource::Wgsl(SHADER.into()),
            });
            let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("chrono-trigger-present-pipeline"),
                layout: Some(&layout),
                vertex: wgpu::VertexState {
                    module: &shader,
                    entry_point: Some("vs_main"),
                    buffers: &[Some(wgpu::VertexBufferLayout {
                        array_stride: std::mem::size_of::<Vertex>() as u64,
                        step_mode: wgpu::VertexStepMode::Vertex,
                        attributes: &[
                            wgpu::VertexAttribute {
                                format: wgpu::VertexFormat::Float32x2,
                                offset: 0,
                                shader_location: 0,
                            },
                            wgpu::VertexAttribute {
                                format: wgpu::VertexFormat::Float32x2,
                                offset: 8,
                                shader_location: 1,
                            },
                        ],
                    })],
                    compilation_options: wgpu::PipelineCompilationOptions::default(),
                },
                fragment: Some(wgpu::FragmentState {
                    module: &shader,
                    entry_point: Some("fs_main"),
                    targets: &[Some(wgpu::ColorTargetState {
                        format,
                        blend: None,
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                    compilation_options: wgpu::PipelineCompilationOptions::default(),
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
            let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
                label: Some("chrono-trigger-frame-sampler"),
                address_mode_u: wgpu::AddressMode::ClampToEdge,
                address_mode_v: wgpu::AddressMode::ClampToEdge,
                mag_filter: wgpu::FilterMode::Linear,
                min_filter: wgpu::FilterMode::Linear,
                ..Default::default()
            });
            let vertices = [
                Vertex {
                    pos: [-1.0, 1.0],
                    uv: [0.0, 0.0],
                },
                Vertex {
                    pos: [1.0, 1.0],
                    uv: [1.0, 0.0],
                },
                Vertex {
                    pos: [-1.0, -1.0],
                    uv: [0.0, 1.0],
                },
                Vertex {
                    pos: [1.0, -1.0],
                    uv: [1.0, 1.0],
                },
            ];
            let mut vertex_bytes = Vec::with_capacity(vertices.len() * 16);
            for vertex in &vertices {
                for value in [vertex.pos[0], vertex.pos[1], vertex.uv[0], vertex.uv[1]] {
                    vertex_bytes.extend_from_slice(&value.to_le_bytes());
                }
            }
            let vertex_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("chrono-trigger-present-vertices"),
                contents: &vertex_bytes,
                usage: wgpu::BufferUsages::VERTEX,
            });
            let (texture, bind_group) = Self::make_texture(&device, &bind_layout, &sampler, 256, 224);
            let _ = event_loop;
            Ok(Self {
                window,
                surface,
                device,
                queue,
                config,
                pipeline,
                bind_layout,
                sampler,
                vertex_buffer,
                texture,
                bind_group,
            })
        }

        fn make_texture(
            device: &wgpu::Device,
            layout: &wgpu::BindGroupLayout,
            sampler: &wgpu::Sampler,
            width: u32,
            height: u32,
        ) -> (wgpu::Texture, wgpu::BindGroup) {
            let texture = device.create_texture(&wgpu::TextureDescriptor {
                label: Some("chrono-trigger-frame-texture"),
                size: wgpu::Extent3d {
                    width: width.max(1),
                    height: height.max(1),
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Rgba8UnormSrgb,
                usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                view_formats: &[],
                texture_binding_view_dimension: None,
            });
            let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
            let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("chrono-trigger-frame-bind"),
                layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: wgpu::BindingResource::TextureView(&view),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::Sampler(sampler),
                    },
                ],
            });
            (texture, bind_group)
        }

        fn present(&mut self, framebuffer: &Framebuffer) {
            if framebuffer.width == 0 || framebuffer.height == 0 {
                return;
            }
            let tex_size = self.texture.size();
            if tex_size.width != framebuffer.width || tex_size.height != framebuffer.height {
                let (texture, bind_group) = Self::make_texture(
                    &self.device,
                    &self.bind_layout,
                    &self.sampler,
                    framebuffer.width,
                    framebuffer.height,
                );
                self.texture = texture;
                self.bind_group = bind_group;
            }
            self.queue.write_texture(
                wgpu::TexelCopyTextureInfo {
                    texture: &self.texture,
                    mip_level: 0,
                    origin: wgpu::Origin3d::ZERO,
                    aspect: wgpu::TextureAspect::All,
                },
                &framebuffer.pixels,
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(framebuffer.width * 4),
                    rows_per_image: Some(framebuffer.height),
                },
                wgpu::Extent3d {
                    width: framebuffer.width,
                    height: framebuffer.height,
                    depth_or_array_layers: 1,
                },
            );
            let frame = match self.surface.get_current_texture() {
                wgpu::CurrentSurfaceTexture::Success(frame)
                | wgpu::CurrentSurfaceTexture::Suboptimal(frame) => frame,
                wgpu::CurrentSurfaceTexture::Outdated | wgpu::CurrentSurfaceTexture::Lost => {
                    self.surface.configure(&self.device, &self.config);
                    return;
                }
                _ => return,
            };
            let view = frame
                .texture
                .create_view(&wgpu::TextureViewDescriptor::default());
            let mut encoder = self
                .device
                .create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
            {
                let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("chrono-trigger-present-pass"),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: &view,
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
                pass.set_pipeline(&self.pipeline);
                pass.set_bind_group(0, &self.bind_group, &[]);
                pass.set_vertex_buffer(0, self.vertex_buffer.slice(..));
                pass.draw(0..4, 0..1);
            }
            self.queue.submit(std::iter::once(encoder.finish()));
            self.queue.present(frame);
        }

        fn resize(&mut self, width: u32, height: u32) {
            if width == 0 || height == 0 {
                return;
            }
            self.config.width = width;
            self.config.height = height;
            self.surface.configure(&self.device, &self.config);
            set_display_size(width as i32, height as i32);
        }
    }

    struct Handler<A: App> {
        app: A,
        gpu: Option<Gpu>,
        framebuffer: Framebuffer,
        next_frame: Instant,
        alt_down: bool,
        started: bool,
        headless_frames: Option<u32>,
    }

    impl<A: App> Handler<A> {
        fn tick(&mut self, event_loop: &ActiveEventLoop) {
            if let Some(request) = platform::take_full_screen_request()
                && let Some(gpu) = self.gpu.as_ref()
            {
                gpu.window.set_fullscreen(if request {
                    Some(Fullscreen::Borderless(None))
                } else {
                    None
                });
                set_full_screen_state(request);
            }
            let input = sample_input();
            self.app.update(input);
            if let Some(gpu) = self.gpu.as_ref() {
                let size = gpu.window.inner_size();
                if self.framebuffer.width == 0 || self.framebuffer.height == 0 {
                    self.framebuffer.resize(size.width.max(1), size.height.max(1));
                }
            }
            if self.framebuffer.width == 0 || self.framebuffer.height == 0 {
                self.framebuffer.resize(256, 224);
            }
            self.app.draw(&mut self.framebuffer);
            if let Some(gpu) = self.gpu.as_mut() {
                gpu.present(&self.framebuffer);
            }
            if let Some(remaining) = self.headless_frames.as_mut() {
                if *remaining == 0 {
                    event_loop.exit();
                    return;
                }
                *remaining -= 1;
            }
            let _ = event_loop;
            self.next_frame = Instant::now() + Duration::from_millis(16);
            event_loop.set_control_flow(ControlFlow::WaitUntil(self.next_frame));
        }
    }

    impl<A: App> ApplicationHandler<()> for Handler<A> {
        fn resumed(&mut self, event_loop: &ActiveEventLoop) {
            if self.started {
                return;
            }
            self.started = true;
            let headless = std::env::var_os("CT_HEADLESS").is_some();
            let mut attrs = WindowAttributes::default()
                .with_title(GAME_TITLE)
                .with_inner_size(winit::dpi::LogicalSize::new(960.0_f64, 720.0_f64))
                .with_visible(!headless);
            if display_info().full_screen && !headless {
                attrs = attrs.with_fullscreen(Some(Fullscreen::Borderless(None)));
            }
            let Ok(window) = event_loop.create_window(attrs) else {
                event_loop.exit();
                return;
            };
            let window = Arc::new(window);
            let size = window.inner_size();
            set_display_size(size.width.max(1) as i32, size.height.max(1) as i32);
            if headless {
                self.framebuffer.resize(size.width.max(1), size.height.max(1));
                return;
            }
            #[cfg(all(feature = "vulkan", not(feature = "gl")))]
            let backend = wgpu::Backends::VULKAN;
            #[cfg(all(feature = "gl", not(feature = "vulkan")))]
            let backend = wgpu::Backends::GL;
            #[cfg(not(any(feature = "vulkan", feature = "gl")))]
            let backend = wgpu::Backends::VULKAN;
            let built = (|| -> Result<Gpu, String> {
                let (instance, surface, adapter) =
                    Gpu::request_backend(event_loop, &window, backend)?;
                let _ = instance;
                let mut gpu = Gpu::new(
                    event_loop,
                    window.clone(),
                    surface,
                    adapter,
                    size.width.max(1),
                    size.height.max(1),
                )?;
                gpu.window = window;
                Ok(gpu)
            })();
            match built {
                Ok(gpu) => {
                    self.framebuffer
                        .resize(size.width.max(1), size.height.max(1));
                    self.gpu = Some(gpu);
                }
                Err(error) => {
                    eprintln!("chrono-trigger: {error}");
                    event_loop.exit();
                    return;
                }
            }
            self.next_frame = Instant::now();
            event_loop.set_control_flow(ControlFlow::WaitUntil(self.next_frame));
        }

        fn window_event(
            &mut self,
            event_loop: &ActiveEventLoop,
            _window_id: winit::window::WindowId,
            event: WindowEvent,
        ) {
            match event {
                WindowEvent::CloseRequested => event_loop.exit(),
                WindowEvent::Resized(size) => {
                    set_display_size(size.width as i32, size.height as i32);
                    if let Some(gpu) = self.gpu.as_mut() {
                        gpu.resize(size.width, size.height);
                    }
                    self.framebuffer.resize(size.width.max(1), size.height.max(1));
                }
                WindowEvent::KeyboardInput { event, .. } => {
                    let KeyEvent {
                        physical_key,
                        state,
                        repeat,
                        ..
                    } = event;
                    if let PhysicalKey::Code(code) = physical_key {
                        let native = super::vk_from_key(code);
                        if code == winit::keyboard::KeyCode::AltLeft
                            || code == winit::keyboard::KeyCode::AltRight
                        {
                            self.alt_down = state == ElementState::Pressed;
                        }
                        let toggle_full_screen = (code == winit::keyboard::KeyCode::F11
                            || (code == winit::keyboard::KeyCode::Enter && self.alt_down))
                            && state == ElementState::Pressed
                            && !repeat;
                        if toggle_full_screen {
                            let next = !display_info().full_screen;
                            platform::full_screen(next);
                        }
                        if let Some(vk) = native
                            && !repeat
                        {
                            push_key(vk, state == ElementState::Pressed);
                        }
                    }
                }
                WindowEvent::Focused(focused) => {
                    if !focused {
                        crate::platform::input::focus_lost();
                    }
                }
                WindowEvent::CursorMoved { position, .. } => {
                    push_pointer(position.x as f32, position.y as f32, true);
                }
                WindowEvent::CursorLeft { .. } => {
                    push_pointer(0.0, 0.0, false);
                }
                WindowEvent::Touch(touch) => {
                    let ended = touch.phase == winit::event::TouchPhase::Ended
                        || touch.phase == winit::event::TouchPhase::Cancelled;
                    push_touch(
                        touch.id as i32,
                        touch.location.x as f32,
                        touch.location.y as f32,
                        ended,
                    );
                }
                WindowEvent::RedrawRequested => {
                    if let Some(gpu) = self.gpu.as_ref() {
                        gpu.window.request_redraw();
                    }
                }
                _ => {}
            }
        }

        fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
            if self.gpu.is_none() {
                if std::env::var_os("CT_HEADLESS").is_some() {
                    let end = self.next_frame;
                    if Instant::now() < end {
                        event_loop.set_control_flow(ControlFlow::WaitUntil(end));
                        return;
                    }
                    self.tick(event_loop);
                }
                return;
            }
            let now = Instant::now();
            if now >= self.next_frame {
                self.tick(event_loop);
            } else {
                event_loop.set_control_flow(ControlFlow::WaitUntil(self.next_frame));
            }
            if let Some(gpu) = self.gpu.as_ref() {
                gpu.window.request_redraw();
            }
        }
    }

    pub fn run(app: impl App) -> Result<(), String> {
        let mut builder = EventLoop::builder();
        builder.with_wayland().with_any_thread(true);
        let event_loop = builder
            .build()
            .map_err(|e| format!("Wayland event loop: {e}"))?;
        let headless_frames = std::env::var("CT_HEADLESS_FRAMES")
            .ok()
            .and_then(|value| value.parse::<u32>().ok());
        let mut handler = Handler {
            app,
            gpu: None,
            framebuffer: Framebuffer::new(256, 224),
            next_frame: Instant::now(),
            alt_down: false,
            started: false,
            headless_frames,
        };
        event_loop
            .run_app(&mut handler)
            .map_err(|e| format!("Wayland run: {e}"))
    }
}

#[cfg(feature = "platform")]
pub fn run(app: impl App) -> Result<(), String> {
    backend::run(app)
}

#[cfg(not(feature = "platform"))]
pub fn run(_app: impl App) -> Result<(), String> {
    Err(String::from(
        "built without the platform feature (use default vulkan or --features gl)",
    ))
}


