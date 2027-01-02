//! Wayland window and framebuffer presenter.
//!
//! Uses the pure-Rust `wayland-backend` `rs` backend through
//! `wayland-client`/`smithay-client-toolkit`; no `libwayland` C client is
//! loaded or linked. The game renders into an RGBA [`Framebuffer`]; the
//! window presents it through a shared-memory (`wl_shm`) buffer while
//! preserving the chosen fullscreen state. The startup probe checks the
//! system's Vulkan loader and ICD manifests. No X11, no SDL, no OpenGL, no C.

use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

use crate::platform::input::Input;

static PENDING_FULL_SCREEN: Mutex<Option<bool>> = Mutex::new(None);
static TOUCH_INPUT_ENABLED: AtomicBool = AtomicBool::new(true);
static PRESERVE_4_3: AtomicBool = AtomicBool::new(false);

/// Enables or disables raw Wayland touch input globally. The SNES-original
/// launch disables touch so only keyboard/gamepad drive it.
pub fn set_touch_input_enabled(on: bool) {
    TOUCH_INPUT_ENABLED.store(on, Ordering::Relaxed);
    if !on {
        crate::platform::input::clear_touches();
    }
}

#[must_use]
pub fn touch_input_enabled() -> bool {
    TOUCH_INPUT_ENABLED.load(Ordering::Relaxed)
}

const INITIAL_WIDTH: u32 = 1366;
const INITIAL_HEIGHT: u32 = 768;
const FRAME_INTERVAL: std::time::Duration = std::time::Duration::from_millis(16);

/// Window geometry and opening fullscreen mode.
///
/// The default desktop launch uses the 4:3 logical desktop size from the
/// original release; the primary `--original` launch asks for the fixed
/// 1024x768 4:3 window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WindowConfig {
    pub width: u32,
    pub height: u32,
    pub full_screen: bool,
    pub touch: bool,
    /// Fit the picture into a 4:3 rectangle with black bars when the window
    /// has another aspect ratio (the SNES-original presentation).
    pub aspect_4_3: bool,
    /// Allow direct keyboard typing in name entry (enhanced mode); the
    /// SNES-original mode uses the keyboard only as the pad.
    pub keyboard_typing: bool,
}

impl Default for WindowConfig {
    fn default() -> Self {
        Self {
            width: INITIAL_WIDTH,
            height: INITIAL_HEIGHT,
            full_screen: true,
            touch: true,
            aspect_4_3: false,
            keyboard_typing: true,
        }
    }
}

/// The original SNES presentation: 4:3, opens fullscreen, and leaves
/// fullscreen as a 1024x768 window. No widescreen margins and no touch input.
pub const ORIGINAL_WINDOW: WindowConfig = WindowConfig {
    width: 1024,
    height: 768,
    full_screen: true,
    touch: false,
    aspect_4_3: true,
    keyboard_typing: false,
};

/// Updates the shared display state before the runtime starts settings or
/// view sizing. The Wayland loop uses the same geometry for its first buffer.
/// Any earlier fullscreen request (for example from startup settings) is
/// discarded so the selected launch presentation opens first.
pub fn configure_display(config: WindowConfig) {
    crate::platform::set_display_size(config.width as i32, config.height as i32);
    crate::platform::set_full_screen_state(config.full_screen);
    let _ = take_full_screen_request();
    set_touch_input_enabled(config.touch);
    PRESERVE_4_3.store(config.aspect_4_3, Ordering::Relaxed);
}

#[must_use]
pub fn preserve_4_3() -> bool {
    PRESERVE_4_3.load(Ordering::Relaxed)
}

/// Human-readable graphics backend selected at compile time.
pub const VIDEO_BACKEND_NAME: &str = "Vulkan";

fn vulkan_loader_present() -> bool {
    let mut dirs: Vec<std::path::PathBuf> = vec![
        "/usr/lib".into(),
        "/usr/lib64".into(),
        "/lib".into(),
        "/lib64".into(),
        "/usr/local/lib".into(),
        "/usr/local/lib64".into(),
    ];
    if let Ok(arch) = std::env::var("CARGO_CFG_TARGET_ARCH") {
        dirs.push(format!("/usr/lib/{arch}-linux-gnu").into());
        dirs.push(format!("/usr/lib64/{arch}-linux-gnu").into());
    }
    if let Ok(ld_path) = std::env::var("LD_LIBRARY_PATH") {
        dirs.extend(std::env::split_paths(&ld_path));
    }
    dirs.iter()
        .any(|dir| dir.join("libvulkan.so.1").exists() || dir.join("libvulkan.so").exists())
}

fn vulkan_icd_files() -> Vec<std::path::PathBuf> {
    let mut files = Vec::new();
    for key in ["VK_ICD_FILENAMES", "VK_DRIVER_FILES"] {
        if let Ok(value) = std::env::var(key) {
            for entry in value.split(':').filter(|entry| !entry.is_empty()) {
                let path = std::path::PathBuf::from(entry);
                if path.is_file() {
                    files.push(path);
                }
            }
        }
    }
    if files.is_empty() {
        let mut dirs: Vec<std::path::PathBuf> = vec![
            "/usr/share/vulkan/icd.d".into(),
            "/usr/local/share/vulkan/icd.d".into(),
            "/etc/vulkan/icd.d".into(),
        ];
        if let Ok(xdg_data) = std::env::var("XDG_DATA_DIRS") {
            dirs.extend(
                xdg_data
                    .split(':')
                    .filter(|entry| !entry.is_empty())
                    .map(|entry| std::path::Path::new(entry).join("vulkan/icd.d")),
            );
        }
        for dir in dirs {
            if let Ok(entries) = std::fs::read_dir(&dir) {
                let mut found: Vec<_> = entries
                    .flatten()
                    .map(|entry| entry.path())
                    .filter(|path| {
                        path.extension().is_some_and(|extension| extension == "json")
                    })
                    .collect();
                found.sort();
                files.extend(found);
            }
        }
    }
    files
}

fn json_string_field(text: &str, key: &str) -> Option<String> {
    let marker = format!("\"{key}\"");
    let at = text.find(&marker)? + marker.len();
    let rest = text.get(at..)?.trim_start().strip_prefix(':')?.trim_start();
    let rest = rest.strip_prefix('"')?;
    let end = rest.find('"')?;
    Some(rest.get(..end)?.to_owned())
}

/// Probes for the Vulkan runtime without creating a window: checks the loader
/// and reports the first ICD manifest's driver on success.
pub fn probe_video() -> Result<String, String> {
    #[cfg(feature = "platform")]
    {
        if !vulkan_loader_present() {
            return Err(String::from(
                "Vulkan loader (libvulkan.so.1) was not found",
            ));
        }
        let Some(manifest) = vulkan_icd_files().into_iter().next() else {
            return Err(String::from("no Vulkan ICD JSON manifest was found"));
        };
        let text = std::fs::read_to_string(&manifest)
            .map_err(|error| format!("{}: {error}", manifest.display()))?;
        let library = json_string_field(&text, "library_path")
            .unwrap_or_else(|| String::from("unknown driver"));
        Ok(format!("{library} ({})", manifest.display()))
    }
    #[cfg(not(feature = "platform"))]
    {
        Err(String::from(
            "built without the platform feature (use the default Vulkan build)",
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

/// Bar-pillarboxing is only for the fullscreen 4:3 presentation. A windowed
/// launch already has an exact 4:3 client rectangle (1024x768 for --original),
/// so it must fill the whole window without black bars.
#[must_use]
fn present_keeps_4_3(aspect_4_3: bool, full_screen: bool) -> bool {
    aspect_4_3 && full_screen
}

/// The centred rectangle of the given aspect ratio inside a window.
fn fit_aspect(width: u32, height: u32, ratio_w: u32, ratio_h: u32) -> (u32, u32, u32, u32) {
    if width == 0 || height == 0 || ratio_w == 0 || ratio_h == 0 {
        return (0, 0, 0, 0);
    }
    let window_wide = u64::from(width) * u64::from(ratio_h);
    let window_tall = u64::from(height) * u64::from(ratio_w);
    if window_wide > window_tall {
        let draw_width = (u64::from(height) * u64::from(ratio_w) / u64::from(ratio_h))
            .min(u64::from(width))
            .max(1) as u32;
        let x = (width - draw_width) / 2;
        (x, 0, draw_width, height)
    } else if window_wide < window_tall {
        let draw_height = (u64::from(width) * u64::from(ratio_h) / u64::from(ratio_w))
            .min(u64::from(height))
            .max(1) as u32;
        let y = (height - draw_height) / 2;
        (0, y, width, draw_height)
    } else {
        (0, 0, width, height)
    }
}

/// Scales a logical RGBA framebuffer into a little-endian `wl_shm`
/// `Argb8888` canvas (`B, G, R, A` bytes) using nearest-neighbour sampling.
fn scale_rgba_to_argb_aspect(
    src: &Framebuffer,
    dst: &mut [u8],
    width: u32,
    height: u32,
    keep_4_3: bool,
) {
    let pixels = width as usize * height as usize;
    if pixels == 0 || dst.len() < pixels * 4 {
        return;
    }
    for pixel in dst[..pixels * 4].as_chunks_mut::<4>().0 {
        pixel.fill(0);
        pixel[3] = 0xFF;
    }
    if src.width == 0 || src.height == 0 || src.pixels.len() < src.width as usize * src.height as usize * 4 {
        return;
    }
    let (left, top, draw_width, draw_height) = if keep_4_3 {
        fit_aspect(width, height, 4, 3)
    } else {
        (0, 0, width, height)
    };
    if draw_width == 0 || draw_height == 0 {
        return;
    }
    // Nearest-neighbour step accumulators: one division per row instead of
    // one per destination pixel keeps the 256x224 -> 1024x768 present cheap.
    let src_height = u64::from(src.height);
    let src_width = u64::from(src.width);
    let draw_height = u64::from(draw_height);
    let draw_width = u64::from(draw_width);
    // Destination loops start at (left, top), so the source accumulators
    // start at zero: pillarboxing must not shift or crop the picture.
    let mut y_acc = 0u64;
    let mut sy = 0u32;
    for y in top..top.saturating_add(draw_height as u32) {
        let row_src = sy as usize * src.width as usize;
        let row_dst = y as usize * width as usize;
        let mut x_acc = 0u64;
        let mut sx = 0usize;
        for x in left..left.saturating_add(draw_width as u32) {
            let si = (row_src + sx) * 4;
            let di = (row_dst + x as usize) * 4;
            if let (Some(s), Some(d)) = (
                src.pixels.get(si..si + 4),
                dst.get_mut(di..di + 4),
            ) {
                d[0] = s[2];
                d[1] = s[1];
                d[2] = s[0];
                d[3] = 0xFF;
            }
            x_acc += src_width;
            while x_acc >= draw_width {
                x_acc -= draw_width;
                sx += 1;
            }
        }
        y_acc += src_height;
        while y_acc >= draw_height {
            y_acc -= draw_height;
            sy += 1;
        }
    }
}

#[cfg(feature = "platform")]
fn vk_from_physical(key: wkb::PhysicalKey) -> Option<u8> {
    use wkb::PhysicalKey as K;
    Some(match key {
        K::Backspace => 0x08,
        K::Tab => 0x09,
        K::Enter => 0x0D,
        K::ShiftLeft | K::ShiftRight => 0x10,
        K::ControlLeft => 0x11,
        K::ControlRight => 0xA3,
        K::AltLeft => 0x12,
        K::AltRight => 0xA5,
        K::CapsLock => 0x14,
        K::Escape => 0x1B,
        K::Space => 0x20,
        K::ArrowLeft => 0x25,
        K::ArrowUp => 0x26,
        K::ArrowRight => 0x27,
        K::ArrowDown => 0x28,
        K::Digit0 => b'0',
        K::Digit1 => b'1',
        K::Digit2 => b'2',
        K::Digit3 => b'3',
        K::Digit4 => b'4',
        K::Digit5 => b'5',
        K::Digit6 => b'6',
        K::Digit7 => b'7',
        K::Digit8 => b'8',
        K::Digit9 => b'9',
        K::KeyA => b'A',
        K::KeyB => b'B',
        K::KeyC => b'C',
        K::KeyD => b'D',
        K::KeyE => b'E',
        K::KeyF => b'F',
        K::KeyG => b'G',
        K::KeyH => b'H',
        K::KeyI => b'I',
        K::KeyJ => b'J',
        K::KeyK => b'K',
        K::KeyL => b'L',
        K::KeyM => b'M',
        K::KeyN => b'N',
        K::KeyO => b'O',
        K::KeyP => b'P',
        K::KeyQ => b'Q',
        K::KeyR => b'R',
        K::KeyS => b'S',
        K::KeyT => b'T',
        K::KeyU => b'U',
        K::KeyV => b'V',
        K::KeyW => b'W',
        K::KeyX => b'X',
        K::KeyY => b'Y',
        K::KeyZ => b'Z',
        K::Semicolon => 0xBA,
        K::Equal => 0xBB,
        K::Comma => 0xBC,
        K::Minus => 0xBD,
        K::Period => 0xBE,
        K::Slash => 0xBF,
        K::Backquote => 0xC0,
        K::BracketLeft => 0xDB,
        K::Backslash => 0xDC,
        K::BracketRight => 0xDD,
        K::Quote => 0xDE,
        K::F1 => 0x70,
        K::F2 => 0x71,
        K::F3 => 0x72,
        K::F4 => 0x73,
        K::F5 => 0x74,
        K::F6 => 0x75,
        K::F7 => 0x76,
        K::F8 => 0x77,
        K::F9 => 0x78,
        K::F10 => 0x79,
        K::F11 => 0x7A,
        K::F12 => 0x7B,
        K::Delete => 0x2E,
        K::Insert => 0x2D,
        K::Home => 0x24,
        K::End => 0x23,
        K::PageUp => 0x21,
        K::PageDown => 0x22,
        _ => return None,
    })
}

/// Fallback physical evdev -> Windows virtual-key map used only if the
/// compositor's XKB keymap has not been parsed yet or failed to parse.
#[cfg(feature = "platform")]
fn vk_from_evdev(code: u32) -> Option<u8> {
    Some(match code {
        1 => 0x1B,
        2 => b'1',
        3 => b'2',
        4 => b'3',
        5 => b'4',
        6 => b'5',
        7 => b'6',
        8 => b'7',
        9 => b'8',
        10 => b'9',
        11 => b'0',
        12 => 0xBD,
        13 => 0xBB,
        14 => 0x08,
        15 => 0x09,
        16 => b'Q',
        17 => b'W',
        18 => b'E',
        19 => b'R',
        20 => b'T',
        21 => b'Y',
        22 => b'U',
        23 => b'I',
        24 => b'O',
        25 => b'P',
        26 => 0xDB,
        27 => 0xDD,
        28 => 0x0D,
        29 => 0x11,
        30 => b'A',
        31 => b'S',
        32 => b'D',
        33 => b'F',
        34 => b'G',
        35 => b'H',
        36 => b'J',
        37 => b'K',
        38 => b'L',
        39 => 0xBA,
        40 => 0xDE,
        41 => 0xC0,
        42 => 0x10,
        43 => 0xDC,
        44 => b'Z',
        45 => b'X',
        46 => b'C',
        47 => b'V',
        48 => b'B',
        49 => b'N',
        50 => b'M',
        51 => 0xBC,
        52 => 0xBE,
        53 => 0xBF,
        54 => 0x10,
        56 => 0x12,
        57 => 0x20,
        58 => 0x14,
        59 => 0x70,
        60 => 0x71,
        61 => 0x72,
        62 => 0x73,
        63 => 0x74,
        64 => 0x75,
        65 => 0x76,
        66 => 0x77,
        67 => 0x78,
        68 => 0x79,
        87 => 0x7A,
        88 => 0x7B,
        97 => 0xA3,
        100 => 0xA5,
        102 => 0x24,
        103 => 0x26,
        104 => 0x21,
        105 => 0x25,
        106 => 0x27,
        107 => 0x23,
        108 => 0x28,
        109 => 0x22,
        110 => 0x2D,
        111 => 0x2E,
        _ => return None,
    })
}

#[cfg(feature = "platform")]
mod backend {
    use std::fs::File;
    use std::io::Read as _;
    use std::num::NonZeroU32;
    use std::sync::Arc;
    use std::time::{Duration, Instant};

    use smithay_client_toolkit::reexports::calloop::EventLoop;
    use smithay_client_toolkit::reexports::calloop_wayland_source::WaylandSource;
    use smithay_client_toolkit::reexports::client::protocol::{
        wl_keyboard, wl_output, wl_pointer, wl_seat, wl_shm, wl_surface, wl_touch,
    };
    use smithay_client_toolkit::reexports::client::{
        globals::registry_queue_init, Connection, Dispatch, Proxy, QueueHandle, WEnum,
    };
    use smithay_client_toolkit::reexports::csd_frame::{
        DecorationsFrame, FrameAction, FrameClick, ResizeEdge, WindowState,
    };
    use smithay_client_toolkit::reexports::protocols::xdg::shell::client::xdg_toplevel::ResizeEdge as XdgResizeEdge;
    use smithay_client_toolkit::{
        compositor::{CompositorHandler, CompositorState},
        delegate_compositor, delegate_output, delegate_pointer, delegate_registry, delegate_seat,
        delegate_shm, delegate_subcompositor, delegate_touch, delegate_xdg_shell,
        delegate_xdg_window,
        output::{OutputHandler, OutputState},
        registry::{ProvidesRegistryState, RegistryState},
        registry_handlers,
        seat::{
            pointer::{
                CursorIcon, PointerData, PointerEvent, PointerEventKind, PointerHandler, ThemeSpec,
                ThemedPointer,
            },
            touch::TouchHandler,
            Capability, SeatHandler, SeatState,
        },
        shell::{
            xdg::{
                fallback_frame::FallbackFrame,
                window::{DecorationMode, Window, WindowConfigure, WindowDecorations, WindowHandler},
                XdgShell, XdgSurface,
            },
            WaylandSurface,
        },
        shm::{
            slot::{Buffer, SlotPool},
            Shm, ShmHandler,
        },
        subcompositor::SubcompositorState,
    };
    use wkb::WKB;

    use super::{
        FRAME_INTERVAL, App, Framebuffer, WindowConfig, vk_from_evdev, vk_from_physical,
    };
    use crate::platform::input::{
        focus_lost, push_key, push_pointer, push_touch, sample_input,
    };
    use crate::platform::{self, display_info, set_display_size, set_full_screen_state};
    use crate::GAME_TITLE;

    struct Handler {
        conn: Connection,
        qh: QueueHandle<Self>,
        app: Box<dyn App>,
        framebuffer: Framebuffer,
        next_frame: Instant,
        alt_down: bool,
        exit: bool,
        headless: bool,
        headless_frames: Option<u32>,
        registry_state: RegistryState,
        compositor_state: CompositorState,
        subcompositor_state: Arc<SubcompositorState>,
        shm_state: Shm,
        _xdg_shell_state: XdgShell,
        output_state: OutputState,
        seat_state: SeatState,
        window: Window,
        window_frame: Option<FallbackFrame<Self>>,
        width: NonZeroU32,
        height: NonZeroU32,
        windowed_width: NonZeroU32,
        windowed_height: NonZeroU32,
        pool: SlotPool,
        buffer: Option<Buffer>,
        configured: bool,
        keyboard: Option<wl_keyboard::WlKeyboard>,
        keyboard_focus: bool,
        xkb: Option<WKB>,
        themed_pointer: Option<ThemedPointer<PointerData>>,
        decorations_cursor: Option<CursorIcon>,
        touch: Option<wl_touch::WlTouch>,
        active_touches: Vec<i32>,
    }

    impl Handler {
        fn handle_keyboard_event(&mut self, event: wl_keyboard::Event) {
            match event {
                wl_keyboard::Event::Keymap { format, fd, size } => {
                    let is_xkb = matches!(
                        format,
                        WEnum::Value(wl_keyboard::KeymapFormat::XkbV1)
                    );
                    if is_xkb && size > 0 && size <= 16 * 1024 * 1024 {
                        let mut file = File::from(fd);
                        let mut bytes = Vec::with_capacity(size as usize);
                        let read = file
                            .by_ref()
                            .take(u64::from(size))
                            .read_to_end(&mut bytes);
                        if read.is_ok() {
                            while bytes.last() == Some(&0) {
                                bytes.pop();
                            }
                            self.xkb = String::from_utf8(bytes)
                                .ok()
                                .and_then(|text| WKB::new_from_string(&text).ok());
                        } else {
                            self.xkb = None;
                        }
                    } else {
                        self.xkb = None;
                    }
                }
                wl_keyboard::Event::Enter { surface, .. } => {
                    self.keyboard_focus = surface == *self.window.wl_surface();
                }
                wl_keyboard::Event::Leave { surface, .. } => {
                    if surface == *self.window.wl_surface() {
                        self.keyboard_focus = false;
                        self.alt_down = false;
                        focus_lost();
                        if let Some(xkb) = self.xkb.as_mut() {
                            xkb.leave();
                        }
                    }
                }
                wl_keyboard::Event::Key { key, state, .. } => {
                    let pressed = match state {
                        WEnum::Value(wl_keyboard::KeyState::Pressed) => true,
                        WEnum::Value(wl_keyboard::KeyState::Released) => false,
                        _ => return,
                    };
                    let physical = self
                        .xkb
                        .as_ref()
                        .map(|xkb| xkb.physical_key(key));
                    let alt = matches!(
                        physical,
                        Some(wkb::PhysicalKey::AltLeft | wkb::PhysicalKey::AltRight)
                    ) || matches!(key, 56 | 100);
                    if alt {
                        self.alt_down = pressed;
                    }
                    let enter = matches!(physical, Some(wkb::PhysicalKey::Enter)) || key == 28;
                    let f11 = matches!(physical, Some(wkb::PhysicalKey::F11)) || key == 87;
                    if pressed && (f11 || (enter && self.alt_down)) {
                        let next = !display_info().full_screen;
                        platform::full_screen(next);
                    }
                    let vk = physical
                        .and_then(vk_from_physical)
                        .or_else(|| vk_from_evdev(key));
                    if let Some(vk) = vk {
                        push_key(vk, pressed);
                    }
                }
                wl_keyboard::Event::Modifiers {
                    mods_depressed,
                    mods_latched,
                    mods_locked,
                    group,
                    ..
                } => {
                    if let Some(xkb) = self.xkb.as_mut() {
                        xkb.update_modifiers(
                            mods_depressed,
                            mods_latched,
                            mods_locked,
                            group,
                        );
                    }
                }
                wl_keyboard::Event::RepeatInfo { .. } => {}
                _ => {}
            }
        }

        fn apply_configure(
            &mut self,
            qh: &QueueHandle<Self>,
            configure: WindowConfigure,
        ) {
            let full_screen = display_info().full_screen;
            let windowed = (self.windowed_width, self.windowed_height);
            let (width, height) = if configure.decoration_mode == DecorationMode::Client {
                if self.window_frame.is_none() {
                    match FallbackFrame::new(
                        &self.window,
                        &self.shm_state,
                        Arc::clone(&self.subcompositor_state),
                        qh.clone(),
                    ) {
                        Ok(frame) => self.window_frame = Some(frame),
                        Err(_) => self.window_frame = None,
                    }
                }
                if let Some(frame) = self.window_frame.as_mut() {
                    frame.set_hidden(false);
                    let mut state = configure.state;
                    if !full_screen {
                        // A stale fullscreen bit from the configure that is
                        // leaving fullscreen would hide the window's borders
                        // and make us subtract them from a client-sized hint.
                        state.remove(WindowState::FULLSCREEN);
                    }
                    frame.update_state(state);
                    frame.update_wm_capabilities(configure.capabilities);
                    let (width, height) = if full_screen {
                        match configure.new_size {
                            (Some(width), Some(height)) => {
                                frame.subtract_borders(width, height)
                            }
                            _ => (Some(windowed.0), Some(windowed.1)),
                        }
                    } else {
                        // Windowed launches keep a fixed client size (1024x768
                        // for --original, 1366x768 for enhanced). The compositor
                        // hint may be outer geometry or a stale fullscreen size;
                        // always render the exact client rectangle instead.
                        (Some(windowed.0), Some(windowed.1))
                    };
                    let width = width.unwrap_or(NonZeroU32::MIN);
                    let height = height.unwrap_or(NonZeroU32::MIN);
                    frame.resize(width, height);
                    let (x, y) = frame.location();
                    let outer = frame.add_borders(width.get(), height.get());
                    self.window.xdg_surface().set_window_geometry(
                        x,
                        y,
                        outer.0 as i32,
                        outer.1 as i32,
                    );
                    (width, height)
                } else if full_screen {
                    let width = configure.new_size.0.unwrap_or(windowed.0);
                    let height = configure.new_size.1.unwrap_or(windowed.1);
                    self.window.xdg_surface().set_window_geometry(
                        0,
                        0,
                        width.get() as i32,
                        height.get() as i32,
                    );
                    (width, height)
                } else {
                    self.window.xdg_surface().set_window_geometry(
                        0,
                        0,
                        windowed.0.get() as i32,
                        windowed.1.get() as i32,
                    );
                    windowed
                }
            } else {
                if let Some(frame) = self.window_frame.as_mut() {
                    frame.set_hidden(true);
                }
                let (width, height) = if full_screen {
                    (
                        configure.new_size.0.unwrap_or(windowed.0),
                        configure.new_size.1.unwrap_or(windowed.1),
                    )
                } else {
                    windowed
                };
                self.window.xdg_surface().set_window_geometry(
                    0,
                    0,
                    width.get() as i32,
                    height.get() as i32,
                );
                (width, height)
            };
            self.width = width;
            self.height = height;
            set_display_size(width.get() as i32, height.get() as i32);
            self.framebuffer.resize(width.get(), height.get());
            self.buffer = None;
            self.configured = true;
            self.next_frame = Instant::now();
        }

        fn present(&mut self) {
            let width = self.width.get();
            let height = self.height.get();
            if width == 0 || height == 0 {
                return;
            }
            let stride = match i32::try_from(width.saturating_mul(4)) {
                Ok(stride) => stride,
                Err(_) => return,
            };
            let Ok(width_i32) = i32::try_from(width) else {
                return;
            };
            let Ok(height_i32) = i32::try_from(height) else {
                return;
            };
            if self.buffer.is_none() {
                match self.pool.create_buffer(
                    width_i32,
                    height_i32,
                    stride,
                    wl_shm::Format::Argb8888,
                ) {
                    Ok((buffer, _canvas)) => self.buffer = Some(buffer),
                    Err(_) => return,
                }
            }
            let buffer = match self.buffer.as_mut() {
                Some(buffer) => buffer,
                None => return,
            };
            let canvas = match self.pool.canvas(buffer) {
                Some(canvas) => canvas,
                None => {
                    match self.pool.create_buffer(
                        width_i32,
                        height_i32,
                        stride,
                        wl_shm::Format::Argb8888,
                    ) {
                        Ok((second, canvas)) => {
                            *buffer = second;
                            canvas
                        }
                        Err(_) => return,
                    }
                }
            };
            let keep_4_3 = super::present_keeps_4_3(
                super::preserve_4_3(),
                display_info().full_screen,
            );
            super::scale_rgba_to_argb_aspect(&self.framebuffer, canvas, width, height, keep_4_3);
            if let Some(frame) = self.window_frame.as_mut()
                && frame.is_dirty()
                && !frame.is_hidden()
            {
                frame.draw();
            }
            let surface = self.window.wl_surface();
            surface.damage_buffer(0, 0, width_i32, height_i32);
            surface.frame(&self.qh, surface.clone());
            if let Some(buffer) = self.buffer.as_ref()
                && buffer.attach_to(surface).is_ok()
            {
                surface.commit();
            }
        }

        fn apply_full_screen_request(&mut self, on: bool) {
            if !self.headless {
                if on {
                    self.window.set_min_size(None);
                    self.window.set_max_size(None);
                    self.window.set_fullscreen(None);
                } else {
                    let (width, height) = (self.windowed_width.get(), self.windowed_height.get());
                    let (outer_width, outer_height) = match self.window_frame.as_mut() {
                        Some(frame) => {
                            // The frame still remembers fullscreen from the last
                            // configure; measure the windowed borders now.
                            frame.update_state(WindowState::empty());
                            frame.add_borders(width, height)
                        }
                        None => (width, height),
                    };
                    let outer_width = outer_width.max(1);
                    let outer_height = outer_height.max(1);
                    self.window.set_min_size(Some((outer_width, outer_height)));
                    self.window.set_max_size(Some((outer_width, outer_height)));
                    self.window.unset_fullscreen();
                }
            }
            if !on {
                self.width = self.windowed_width;
                self.height = self.windowed_height;
                set_display_size(
                    self.windowed_width.get() as i32,
                    self.windowed_height.get() as i32,
                );
                self.framebuffer
                    .resize(self.windowed_width.get(), self.windowed_height.get());
                self.buffer = None;
            }
            set_full_screen_state(on);
        }

        fn tick(&mut self) {
            if let Some(request) = platform::take_full_screen_request() {
                self.apply_full_screen_request(request);
            }
            let input = sample_input();
            self.app.update(input);
            self.app.draw(&mut self.framebuffer);
            if !self.headless && self.configured {
                self.present();
            }
            if let Some(remaining) = self.headless_frames.as_mut() {
                if *remaining == 0 {
                    self.exit = true;
                    return;
                }
                *remaining -= 1;
            }
            self.next_frame = Instant::now() + FRAME_INTERVAL;
        }

        fn frame_action(
            &mut self,
            pointer: &wl_pointer::WlPointer,
            serial: u32,
            action: FrameAction,
        ) {
            let seat = pointer
                .data::<PointerData>()
                .map(|data| data.seat().clone());
            match action {
                FrameAction::Close => self.exit = true,
                FrameAction::Minimize => self.window.set_minimized(),
                FrameAction::Maximize => self.window.set_maximized(),
                FrameAction::UnMaximize => self.window.unset_maximized(),
                FrameAction::ShowMenu(x, y) => {
                    if let Some(seat) = seat.as_ref() {
                        self.window.show_window_menu(seat, serial, (x, y));
                    }
                }
                FrameAction::Resize(edge) => {
                    let edge = match edge {
                        ResizeEdge::None => XdgResizeEdge::None,
                        ResizeEdge::Top => XdgResizeEdge::Top,
                        ResizeEdge::Bottom => XdgResizeEdge::Bottom,
                        ResizeEdge::Left => XdgResizeEdge::Left,
                        ResizeEdge::TopLeft => XdgResizeEdge::TopLeft,
                        ResizeEdge::BottomLeft => XdgResizeEdge::BottomLeft,
                        ResizeEdge::Right => XdgResizeEdge::Right,
                        ResizeEdge::TopRight => XdgResizeEdge::TopRight,
                        ResizeEdge::BottomRight => XdgResizeEdge::BottomRight,
                        _ => return,
                    };
                    if let Some(seat) = seat.as_ref() {
                        self.window.resize(seat, serial, edge);
                    }
                }
                FrameAction::Move => {
                    if let Some(seat) = seat.as_ref() {
                        self.window.move_(seat, serial);
                    }
                }
                _ => {}
            }
        }
    }

    impl CompositorHandler for Handler {
        fn scale_factor_changed(
            &mut self,
            _conn: &Connection,
            _qh: &QueueHandle<Self>,
            _surface: &wl_surface::WlSurface,
            _new_factor: i32,
        ) {
        }

        fn transform_changed(
            &mut self,
            _conn: &Connection,
            _qh: &QueueHandle<Self>,
            _surface: &wl_surface::WlSurface,
            _new_transform: wl_output::Transform,
        ) {
        }

        fn frame(
            &mut self,
            _conn: &Connection,
            _qh: &QueueHandle<Self>,
            _surface: &wl_surface::WlSurface,
            _time: u32,
        ) {
        }

        fn surface_enter(
            &mut self,
            _conn: &Connection,
            _qh: &QueueHandle<Self>,
            _surface: &wl_surface::WlSurface,
            _output: &wl_output::WlOutput,
        ) {
        }

        fn surface_leave(
            &mut self,
            _conn: &Connection,
            _qh: &QueueHandle<Self>,
            _surface: &wl_surface::WlSurface,
            _output: &wl_output::WlOutput,
        ) {
        }
    }

    impl OutputHandler for Handler {
        fn output_state(&mut self) -> &mut OutputState {
            &mut self.output_state
        }

        fn new_output(
            &mut self,
            _conn: &Connection,
            _qh: &QueueHandle<Self>,
            _output: wl_output::WlOutput,
        ) {
        }

        fn update_output(
            &mut self,
            _conn: &Connection,
            _qh: &QueueHandle<Self>,
            _output: wl_output::WlOutput,
        ) {
        }

        fn output_destroyed(
            &mut self,
            _conn: &Connection,
            _qh: &QueueHandle<Self>,
            _output: wl_output::WlOutput,
        ) {
        }
    }

    impl WindowHandler for Handler {
        fn request_close(
            &mut self,
            _conn: &Connection,
            _qh: &QueueHandle<Self>,
            _window: &Window,
        ) {
            self.exit = true;
        }

        fn configure(
            &mut self,
            _conn: &Connection,
            qh: &QueueHandle<Self>,
            _window: &Window,
            configure: WindowConfigure,
            _serial: u32,
        ) {
            self.apply_configure(qh, configure);
        }
    }

    impl SeatHandler for Handler {
        fn seat_state(&mut self) -> &mut SeatState {
            &mut self.seat_state
        }

        fn new_seat(
            &mut self,
            _conn: &Connection,
            _qh: &QueueHandle<Self>,
            _seat: wl_seat::WlSeat,
        ) {
        }

        fn new_capability(
            &mut self,
            _conn: &Connection,
            qh: &QueueHandle<Self>,
            seat: wl_seat::WlSeat,
            capability: Capability,
        ) {
            match capability {
                Capability::Keyboard if self.keyboard.is_none() => {
                    self.keyboard = Some(seat.get_keyboard(qh, ()));
                }
                Capability::Pointer if self.themed_pointer.is_none() => {
                    let wl_shm = self.shm_state.wl_shm().clone();
                    let surface = self.compositor_state.create_surface(qh);
                    if let Ok(pointer) = self.seat_state.get_pointer_with_theme(
                        qh,
                        &seat,
                        &wl_shm,
                        surface,
                        ThemeSpec::default(),
                    ) {
                        self.themed_pointer = Some(pointer);
                    }
                }
                Capability::Touch if self.touch.is_none() => {
                    if let Ok(touch) = self.seat_state.get_touch(qh, &seat) {
                        self.touch = Some(touch);
                    }
                }
                _ => {}
            }
        }

        fn remove_capability(
            &mut self,
            _conn: &Connection,
            _qh: &QueueHandle<Self>,
            _seat: wl_seat::WlSeat,
            capability: Capability,
        ) {
            match capability {
                Capability::Keyboard => {
                    if let Some(keyboard) = self.keyboard.take() {
                        keyboard.release();
                    }
                    self.keyboard_focus = false;
                    self.alt_down = false;
                    focus_lost();
                }
                Capability::Pointer => {
                    self.themed_pointer = None;
                }
                Capability::Touch => {
                    if let Some(touch) = self.touch.take() {
                        touch.release();
                    }
                    for id in self.active_touches.drain(..) {
                        push_touch(id, 0.0, 0.0, true);
                    }
                }
                _ => {}
            }
        }

        fn remove_seat(
            &mut self,
            _conn: &Connection,
            _qh: &QueueHandle<Self>,
            _seat: wl_seat::WlSeat,
        ) {
        }
    }

    impl Dispatch<wl_keyboard::WlKeyboard, ()> for Handler {
        fn event(
            state: &mut Self,
            _keyboard: &wl_keyboard::WlKeyboard,
            event: wl_keyboard::Event,
            _data: &(),
            _conn: &Connection,
            _qh: &QueueHandle<Self>,
        ) {
            state.handle_keyboard_event(event);
        }
    }

    impl PointerHandler for Handler {
        fn pointer_frame(
            &mut self,
            conn: &Connection,
            _qh: &QueueHandle<Self>,
            pointer: &wl_pointer::WlPointer,
            events: &[PointerEvent],
        ) {
            for event in events {
                let (x, y) = event.position;
                let on_main = event.surface == *self.window.wl_surface();
                match &event.kind {
                    PointerEventKind::Enter { .. } => {
                        if on_main {
                            push_pointer(x as f32, y as f32, true);
                        }
                        self.decorations_cursor = self.window_frame.as_mut().and_then(|frame| {
                            frame.click_point_moved(
                                Duration::ZERO,
                                &event.surface.id(),
                                x,
                                y,
                            )
                        });
                    }
                    PointerEventKind::Leave { .. } => {
                        if on_main {
                            push_pointer(0.0, 0.0, false);
                        } else if let Some(frame) = self.window_frame.as_mut() {
                            frame.click_point_left();
                        }
                    }
                    PointerEventKind::Motion { time } => {
                        if on_main {
                            push_pointer(x as f32, y as f32, true);
                        }
                        if let Some(new_cursor) =
                            self.window_frame.as_mut().and_then(|frame| {
                                frame.click_point_moved(
                                    Duration::from_millis(u64::from(*time)),
                                    &event.surface.id(),
                                    x,
                                    y,
                                )
                            })
                        {
                            self.decorations_cursor = Some(new_cursor);
                        }
                    }
                    PointerEventKind::Press {
                        button,
                        serial,
                        time,
                    }
                    | PointerEventKind::Release {
                        button,
                        serial,
                        time,
                    } => {
                        if on_main {
                            continue;
                        }
                        let pressed = matches!(event.kind, PointerEventKind::Press { .. });
                        let click = match *button {
                            0x110 => FrameClick::Normal,
                            0x111 => FrameClick::Alternate,
                            _ => continue,
                        };
                        let action = self.window_frame.as_mut().and_then(|frame| {
                            frame.on_click(
                                Duration::from_millis(u64::from(*time)),
                                click,
                                pressed,
                            )
                        });
                        if let Some(action) = action {
                            self.frame_action(pointer, *serial, action);
                        }
                    }
                    _ => {}
                }
            }
            if let Some(pointer) = self.themed_pointer.as_ref() {
                let icon = self.decorations_cursor.unwrap_or(CursorIcon::Default);
                let _ = pointer.set_cursor(conn, icon);
            }
        }
    }

    impl TouchHandler for Handler {
        fn down(
            &mut self,
            _conn: &Connection,
            _qh: &QueueHandle<Self>,
            _touch: &wl_touch::WlTouch,
            _serial: u32,
            _time: u32,
            surface: wl_surface::WlSurface,
            id: i32,
            position: (f64, f64),
        ) {
            if surface != *self.window.wl_surface() {
                return;
            }
            if !self.active_touches.contains(&id) {
                self.active_touches.push(id);
            }
            push_touch(id, position.0 as f32, position.1 as f32, false);
        }

        fn up(
            &mut self,
            _conn: &Connection,
            _qh: &QueueHandle<Self>,
            _touch: &wl_touch::WlTouch,
            _serial: u32,
            _time: u32,
            id: i32,
        ) {
            self.active_touches.retain(|active| *active != id);
            push_touch(id, 0.0, 0.0, true);
        }

        fn motion(
            &mut self,
            _conn: &Connection,
            _qh: &QueueHandle<Self>,
            _touch: &wl_touch::WlTouch,
            _time: u32,
            id: i32,
            position: (f64, f64),
        ) {
            push_touch(id, position.0 as f32, position.1 as f32, false);
        }

        fn shape(
            &mut self,
            _conn: &Connection,
            _qh: &QueueHandle<Self>,
            _touch: &wl_touch::WlTouch,
            _id: i32,
            _major: f64,
            _minor: f64,
        ) {
        }

        fn orientation(
            &mut self,
            _conn: &Connection,
            _qh: &QueueHandle<Self>,
            _touch: &wl_touch::WlTouch,
            _id: i32,
            _orientation: f64,
        ) {
        }

        fn cancel(
            &mut self,
            _conn: &Connection,
            _qh: &QueueHandle<Self>,
            _touch: &wl_touch::WlTouch,
        ) {
            for id in self.active_touches.drain(..) {
                push_touch(id, 0.0, 0.0, true);
            }
        }
    }

    impl ShmHandler for Handler {
        fn shm_state(&mut self) -> &mut Shm {
            &mut self.shm_state
        }
    }

    impl ProvidesRegistryState for Handler {
        fn registry(&mut self) -> &mut RegistryState {
            &mut self.registry_state
        }

        registry_handlers![OutputState, SeatState];
    }

    delegate_compositor!(Handler);
    delegate_subcompositor!(Handler);
    delegate_output!(Handler);
    delegate_shm!(Handler);
    delegate_seat!(Handler);
    delegate_pointer!(Handler);
    delegate_touch!(Handler);
    delegate_xdg_shell!(Handler);
    delegate_xdg_window!(Handler);
    delegate_registry!(Handler);

    pub fn run(app: impl App + 'static, config: WindowConfig) -> Result<(), String> {
        super::configure_display(config);
        crate::platform::gamepad::start();
        let conn = Connection::connect_to_env().map_err(|e| format!("Wayland connect: {e}"))?;
        let (globals, event_queue) =
            registry_queue_init(&conn).map_err(|e| format!("Wayland registry: {e}"))?;
        let qh = event_queue.handle();
        let mut event_loop: EventLoop<Handler> =
            EventLoop::try_new().map_err(|e| format!("event loop: {e}"))?;
        let loop_handle = event_loop.handle();
        WaylandSource::new(conn.clone(), event_queue)
            .insert(loop_handle)
            .map_err(|e| format!("Wayland source: {e}"))?;

        let registry_state = RegistryState::new(&globals);
        let seat_state = SeatState::new(&globals, &qh);
        let output_state = OutputState::new(&globals, &qh);
        let compositor_state =
            CompositorState::bind(&globals, &qh).map_err(|e| format!("wl_compositor: {e}"))?;
        let subcompositor_state = SubcompositorState::bind(
            compositor_state.wl_compositor().clone(),
            &globals,
            &qh,
        )
        .map_err(|e| format!("wl_subcompositor: {e}"))?;
        let shm_state = Shm::bind(&globals, &qh).map_err(|e| format!("wl_shm: {e}"))?;
        let xdg_shell_state =
            XdgShell::bind(&globals, &qh).map_err(|e| format!("xdg_shell: {e}"))?;

        let surface = compositor_state.create_surface(&qh);
        let window = xdg_shell_state.create_window(surface, WindowDecorations::ServerDefault, &qh);
        window.set_title(GAME_TITLE);
        window.set_app_id("chrono-trigger");
        let headless = std::env::var_os("CT_HEADLESS").is_some();
        let windowed_width = NonZeroU32::new(config.width).unwrap_or(NonZeroU32::MIN);
        let windowed_height = NonZeroU32::new(config.height).unwrap_or(NonZeroU32::MIN);
        if !headless && display_info().full_screen {
            window.set_fullscreen(None);
        }
        if !headless && !display_info().full_screen {
            window.set_min_size(Some((windowed_width.get(), windowed_height.get())));
            window.set_max_size(Some((windowed_width.get(), windowed_height.get())));
        }
        if !headless {
            window.commit();
        }

        let width = windowed_width;
        let height = windowed_height;
        let pool = SlotPool::new(
            config.width as usize * config.height as usize * 4,
            &shm_state,
        )
        .map_err(|e| format!("Wayland shm pool: {e}"))?;
        let headless_frames = std::env::var("CT_HEADLESS_FRAMES")
            .ok()
            .and_then(|value| value.parse::<u32>().ok());
        let mut handler = Handler {
            conn: conn.clone(),
            qh,
            app: Box::new(app),
            framebuffer: Framebuffer::new(config.width, config.height),
            next_frame: Instant::now(),
            alt_down: false,
            exit: false,
            headless,
            headless_frames,
            registry_state,
            compositor_state,
            subcompositor_state: Arc::new(subcompositor_state),
            shm_state,
            _xdg_shell_state: xdg_shell_state,
            output_state,
            seat_state,
            window,
            window_frame: None,
            width,
            height,
            windowed_width,
            windowed_height,
            pool,
            buffer: None,
            configured: false,
            keyboard: None,
            keyboard_focus: false,
            xkb: None,
            themed_pointer: None,
            decorations_cursor: None,
            touch: None,
            active_touches: Vec::new(),
        };

        loop {
            let now = Instant::now();
            let timeout = if handler.headless || !handler.configured {
                Duration::from_millis(16)
            } else {
                handler
                    .next_frame
                    .saturating_duration_since(now)
                    .min(Duration::from_millis(16))
            };
            event_loop
                .dispatch(timeout, &mut handler)
                .map_err(|e| format!("Wayland dispatch: {e}"))?;
            if handler.exit {
                break;
            }
            if (handler.headless || handler.configured) && Instant::now() >= handler.next_frame {
                handler.tick();
            }
        }
        let _ = handler.conn.flush();
        Ok(())
    }
}

/// Runs the Wayland event loop with the primary default window shape.
pub fn run(app: impl App + 'static) -> Result<(), String> {
    run_with_config(app, WindowConfig::default())
}

/// Runs the Wayland event loop with an explicit initial window config.
pub fn run_with_config(app: impl App + 'static, config: WindowConfig) -> Result<(), String> {
    #[cfg(feature = "platform")]
    {
        backend::run(app, config)
    }
    #[cfg(not(feature = "platform"))]
    {
        let _ = (app, config);
        Err(String::from(
            "built without the platform feature (use the default Vulkan build)",
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn original_window_opens_fullscreen_with_a_1024x768_windowed_fallback() {
        let config = ORIGINAL_WINDOW;
        assert_eq!(
            config,
            WindowConfig {
                width: 1024,
                height: 768,
                full_screen: true,
                touch: false,
                aspect_4_3: true,
                keyboard_typing: false,
            }
        );
        assert_eq!(config.width * 3, config.height * 4);
        assert!(config.aspect_4_3);
        assert!(!config.keyboard_typing);
        assert!(!WindowConfig::default().aspect_4_3);
        assert!(WindowConfig::default().keyboard_typing);
        assert_eq!(
            (WindowConfig::default().width, WindowConfig::default().height),
            (1366, 768)
        );
        assert!(WindowConfig::default().full_screen);
        assert!(WindowConfig::default().touch);
        assert_eq!(
            (ORIGINAL_WINDOW.width, ORIGINAL_WINDOW.height),
            (1024, 768)
        );
        assert_ne!(WindowConfig::default(), ORIGINAL_WINDOW);
    }

    #[test]
    fn framebuffer_scaling_converts_rgba_to_argb() {
        let mut source = Framebuffer::new(2, 1);
        source.pixels.copy_from_slice(&[10, 20, 30, 255, 40, 50, 60, 255]);
        let mut destination = vec![0u8; 4 * 4];
        scale_rgba_to_argb_aspect(&source, &mut destination, 2, 2, false);
        assert_eq!(&destination[0..4], &[30, 20, 10, 255]);
        assert_eq!(&destination[4..8], &[60, 50, 40, 255]);
        assert_eq!(&destination[8..12], &[30, 20, 10, 255]);
        assert_eq!(&destination[12..16], &[60, 50, 40, 255]);
    }

    #[test]
    fn bars_stay_in_fullscreen_only() {
        assert!(present_keeps_4_3(true, true));
        assert!(!present_keeps_4_3(true, false));
        assert!(!present_keeps_4_3(false, true));
        assert!(!present_keeps_4_3(false, false));
    }

    #[test]
    fn original_scaling_keeps_4_3_with_side_bars() {
        assert_eq!(fit_aspect(1920, 1080, 4, 3), (240, 0, 1440, 1080));
        assert_eq!(fit_aspect(1024, 768, 4, 3), (0, 0, 1024, 768));
        assert_eq!(fit_aspect(800, 800, 4, 3), (0, 100, 800, 600));
        let mut source = Framebuffer::new(4, 3);
        source.pixels.fill(255);
        let mut destination = vec![0u8; 16 * 9 * 4];
        scale_rgba_to_argb_aspect(&source, &mut destination, 16, 9, true);
        assert_eq!(&destination[..4], &[0, 0, 0, 255]);
        let center = (4 * 16 + 8) * 4;
        assert_eq!(&destination[center..center + 4], &[255, 255, 255, 255]);
        let right_bar = (4 * 16 + 15) * 4;
        assert_eq!(&destination[right_bar..right_bar + 4], &[0, 0, 0, 255]);
        // Distinct source pixels: pillarboxing must map the whole source,
        // not start partway into it (which looked like a cropped picture).
        let mut source = Framebuffer::new(4, 3);
        for y in 0..3u32 {
            for x in 0..4u32 {
                let at = (y * 4 + x) as usize * 4;
                let value = (y * 4 + x) as u8;
                source.pixels[at..at + 4].copy_from_slice(&[value, value, value, 255]);
            }
        }
        let mut destination = vec![0u8; 16 * 9 * 4];
        scale_rgba_to_argb_aspect(&source, &mut destination, 16, 9, true);
        // Content starts at x=2 in a 16x9 window and maps all 4x3 source dots.
        let first = 2 * 4;
        assert_eq!(destination[first + 2], 0);
        let last = (8 * 16 + 13) * 4;
        assert_eq!(destination[last + 2], 11);
        for x in [0, 1, 14, 15] {
            let bar = 4 * 16 + x;
            assert_eq!(&destination[bar * 4..bar * 4 + 4], &[0, 0, 0, 255]);
        }
    }

    #[cfg(feature = "platform")]
    #[test]
    fn physical_and_evdev_keys_map_to_windows_virtual_keys() {
        assert_eq!(vk_from_physical(wkb::PhysicalKey::KeyA), Some(b'A'));
        assert_eq!(vk_from_physical(wkb::PhysicalKey::F11), Some(0x7A));
        assert_eq!(vk_from_physical(wkb::PhysicalKey::ArrowUp), Some(0x26));
        assert_eq!(vk_from_evdev(30), Some(b'A'));
        assert_eq!(vk_from_evdev(28), Some(0x0D));
        assert_eq!(vk_from_evdev(999), None);
    }
}
