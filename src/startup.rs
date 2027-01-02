//! Startup subsystem diagnostics and bounded failure log.
//!
//! Prints a seven-line startup report (version, video, audio, input, assets,
//! config, completion) before the game loop. When any check reports `[FAIL]`,
//! writes one 8 KiB-capped `startup-failure.log` and prints its absolute path
//! below the summary. A successful startup creates no failure log.

use std::fmt::Write as _;
use std::io::Write as _;
use std::path::{Path, PathBuf};

use crate::convert;
use crate::data::{self, DataError, GameTables, SoundTables};
use crate::input::controls::Bindings;
use crate::platform;
use crate::system::settings::{settings_path, SettingsState};
use crate::system::types::Language;
use crate::GAME_TITLE;

/// File written once when the startup report contains a `[FAIL]` line.
pub const STARTUP_FAILURE_LOG_FILE: &str = "startup-failure.log";
/// Embedded scalable launcher icon installed to the user's XDG icon folder.
const APP_ICON_SVG: &str = include_str!("../assets/chronotrigger-rs.svg");
const STARTUP_FAILURE_LOG_MAX_BYTES: usize = 8 * 1024;
const STARTUP_AUDIO_LOG_LINES: usize = 32;

#[derive(Clone, Debug)]
struct StartupDiagnostics {
    report_lines: Vec<String>,
    failures: Vec<String>,
    video_backend: &'static str,
    video_adapter: Option<String>,
    video_error: Option<String>,
    audio_status: Result<String, String>,
    assets_path: Option<PathBuf>,
    data_ok: bool,
    data_error: Option<String>,
    data_sections: u32,
    data_bytes: u32,
    bgm_tracks: usize,
    sfx_clips: usize,
    gamepads: Option<usize>,
    input_error: Option<String>,
    config_from_file: bool,
    config_path: String,
    language: Language,
    effective_language: Language,
    full_screen: bool,
    cathode_ray: bool,
}

/// Public result of a startup check; `failures` names the `[FAIL]` lines.
#[derive(Clone, Debug, Default)]
pub struct StartupReport {
    pub failures: Vec<String>,
    pub failure_log: Option<PathBuf>,
}

impl StartupReport {
    #[must_use]
    pub fn passed(&self) -> bool {
        self.failures.is_empty()
    }
}

fn format_startup_env_pair(name: &str, value: Option<&str>) -> String {
    match value {
        Some("") => format!("{name}=<empty>"),
        Some(value) => format!("{name}={value}"),
        None => format!("{name}=<unset>"),
    }
}

fn startup_env_value(name: &str) -> String {
    let value = std::env::var(name).ok();
    format_startup_env_pair(name, value.as_deref())
}

fn truncate_startup_log(mut text: String, max_bytes: usize) -> String {
    if text.len() <= max_bytes {
        return text;
    }
    const SUFFIX: &str = "\n... (truncated)\n";
    let limit = max_bytes.saturating_sub(SUFFIX.len());
    let mut cut = limit.min(text.len());
    while cut > 0 && !text.is_char_boundary(cut) {
        cut -= 1;
    }
    text.truncate(cut);
    text.push_str(SUFFIX);
    text
}

fn unix_timestamp_secs() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |duration| duration.as_secs())
}

fn language_label(language: Language) -> &'static str {
    match language {
        Language::English => "English",
        Language::Japanese => "Japanese",
        Language::Restored => "Restored",
    }
}

fn version_label() -> String {
    format!("chronotrigger-rs v{} (commit {})", env!("CARGO_PKG_VERSION"), env!("CT_GIT_COMMIT"))
}

fn wayland_available() -> bool {
    if std::env::var_os("CT_HEADLESS").is_some() {
        return true;
    }
    let Ok(display) = std::env::var("WAYLAND_DISPLAY") else {
        return false;
    };
    if display.is_empty() {
        return false;
    }
    let path = Path::new(&display);
    if path.is_absolute() {
        return path.exists();
    }
    match std::env::var_os("XDG_RUNTIME_DIR") {
        Some(runtime) => Path::new(&runtime).join(&display).exists(),
        None => false,
    }
}

fn format_startup_failure_log(diag: &StartupDiagnostics) -> String {
    let mut out = String::new();
    let _ = writeln!(out, "chronotrigger-rs startup failure diagnostics");
    let _ = writeln!(out, "version: {}", version_label());
    let _ = writeln!(out, "title: {GAME_TITLE}");
    let _ = writeln!(
        out,
        "target: {} {}",
        std::env::consts::OS,
        std::env::consts::ARCH
    );
    let _ = writeln!(out, "timestamp_unix: {}", unix_timestamp_secs());
    let cwd = std::env::current_dir().map_or_else(
        |_| String::from("<unknown>"),
        |dir| dir.display().to_string(),
    );
    let _ = writeln!(out, "working_directory: {cwd}");
    let _ = writeln!(out);

    let _ = writeln!(out, "startup report:");
    for line in &diag.report_lines {
        let _ = writeln!(out, "  {line}");
    }
    let failed = if diag.failures.is_empty() {
        String::from("none")
    } else {
        diag.failures.join(", ")
    };
    let _ = writeln!(out, "failed_checks: {failed}");
    let _ = writeln!(out);

    let _ = writeln!(out, "video:");
    let _ = writeln!(out, "  backend: {}", diag.video_backend);
    let _ = writeln!(
        out,
        "  adapter: {}",
        diag.video_adapter.as_deref().unwrap_or("<none>")
    );
    let _ = writeln!(
        out,
        "  init_error: {}",
        diag.video_error.as_deref().unwrap_or("<none>")
    );
    let _ = writeln!(out, "audio:");
    match &diag.audio_status {
        Ok(description) => {
            let _ = writeln!(out, "  status: OK");
            let _ = writeln!(out, "  backend: {description}");
        }
        Err(error) => {
            let _ = writeln!(out, "  status: FAIL");
            let _ = writeln!(out, "  error: {error}");
        }
    }
    let _ = writeln!(out, "  songs_loaded: {}", diag.bgm_tracks);
    let _ = writeln!(out, "  effects_loaded: {}", diag.sfx_clips);
    let _ = writeln!(out, "assets:");
    let _ = writeln!(
        out,
        "  game.dat: {}",
        diag.assets_path
            .as_ref()
            .map_or_else(|| String::from("<not found>"), |path| path.display().to_string())
    );
    let _ = writeln!(
        out,
        "  status: {}",
        if diag.data_ok { "OK" } else { "MISSING/FAILED" }
    );
    if let Some(error) = &diag.data_error {
        let _ = writeln!(out, "  error: {error}");
    }
    let _ = writeln!(out, "  sections: {}", diag.data_sections);
    let _ = writeln!(out, "  bytes: {}", diag.data_bytes);
    let _ = writeln!(out, "input:");
    if let Some(error) = &diag.input_error {
        let _ = writeln!(out, "  status: FAIL");
        let _ = writeln!(out, "  error: {error}");
    } else {
        let _ = writeln!(out, "  backend: Wayland keyboard/mouse + gamepad");
        let _ = writeln!(
            out,
            "  gamepads_detected: {}",
            diag.gamepads.map_or_else(|| String::from("disabled"), |count| count.to_string())
        );
    }
    let _ = writeln!(out, "config:");
    let _ = writeln!(
        out,
        "  source: {}",
        if diag.config_from_file {
            "settings.sav"
        } else {
            "defaults"
        }
    );
    let _ = writeln!(out, "  resolved_path: {}", diag.config_path);
    let _ = writeln!(out, "  language: {}", language_label(diag.language));
    let _ = writeln!(
        out,
        "  effective_language: {}",
        language_label(diag.effective_language)
    );
    let _ = writeln!(
        out,
        "  fullscreen: {}",
        if diag.full_screen { "ON" } else { "OFF" }
    );
    let _ = writeln!(
        out,
        "  filter: {}",
        if diag.cathode_ray { "ON" } else { "OFF" }
    );
    let _ = writeln!(out, "environment:");
    for name in [
        "XDG_RUNTIME_DIR",
        "WAYLAND_DISPLAY",
        "PULSE_SERVER",
        "XDG_DATA_HOME",
        "CT_ASSETS_DIR",
        "CT_SAVE_DIR",
        "CT_HEADLESS",
        "CT_HEADLESS_FRAMES",
        "CT_NO_AUDIO",
        "CT_AUDIO_DEBUG",
        "CT_NO_GAMEPAD",
    ] {
        let _ = writeln!(out, "  {}", startup_env_value(name));
    }

    let mut audio_lines = platform::audio::recent_audio_debug();
    if audio_lines.len() > STARTUP_AUDIO_LOG_LINES {
        audio_lines = audio_lines.split_off(audio_lines.len() - STARTUP_AUDIO_LOG_LINES);
    }
    let _ = writeln!(out, "recent audio log:");
    if audio_lines.is_empty() {
        let _ = writeln!(out, "  <none>");
    } else {
        for line in audio_lines {
            let _ = writeln!(out, "  {line}");
        }
    }
    truncate_startup_log(out, STARTUP_FAILURE_LOG_MAX_BYTES)
}

fn write_startup_failure_log_to(path: &Path, contents: &str) -> Result<PathBuf, String> {
    std::fs::write(path, contents).map_err(|error| format!("{}: {error}", path.display()))?;
    Ok(path.to_path_buf())
}

fn write_startup_failure_log(contents: &str) -> Result<PathBuf, String> {
    let path = match std::env::current_dir() {
        Ok(dir) => dir.join(STARTUP_FAILURE_LOG_FILE),
        Err(_) => PathBuf::from(STARTUP_FAILURE_LOG_FILE),
    };
    write_startup_failure_log_to(&path, contents)
}

fn asset_path_of(assets_dir: Option<&Path>) -> Option<PathBuf> {
    if let Some(dir) = assets_dir {
        return Some(if dir.is_dir() {
            dir.join("game.dat")
        } else {
            dir.to_path_buf()
        });
    }
    data::default_data_path()
}

fn load_data_for(assets_dir: Option<&Path>) -> Result<&'static data::Data, DataError> {
    if let Some(dir) = assets_dir {
        data::load_data_from(dir)
    } else {
        data::load_data_default()
    }
}

/// Runs the startup checks, prints the seven-line report to `stdout`, writes
/// the bounded failure log when any check fails, and returns the outcome.
pub fn run_startup(assets_dir: Option<&Path>) -> StartupReport {
    let mut settings = SettingsState::default();
    let mut bindings = Bindings::default();
    settings.start(&mut bindings);

    let wanted_language = settings.language();
    let config_from_file = settings.loaded_from_file();
    let config_path = settings_path().display().to_string();
    let full_screen = settings.full_screen();
    let cathode_ray = settings.cathode_ray();

    let video_backend = platform::window::VIDEO_BACKEND_NAME;
    let (video_adapter, video_error) = match platform::window::probe_video() {
        Ok(adapter) => (Some(adapter), None),
        Err(error) => (None, Some(error)),
    };
    let audio_status = platform::audio::audio_status();

    let assets_path = asset_path_of(assets_dir);
    let mut data_ok = false;
    let mut data_error = None;
    let mut data_sections = 0;
    let mut data_bytes = 0;
    let mut bgm_tracks = 0;
    let mut sfx_clips = 0;
    let mut effective_language = wanted_language;

    match load_data_for(assets_dir) {
        Ok(loaded) => {
            effective_language = if loaded.has(wanted_language) {
                wanted_language
            } else {
                Language::English
            };
            if wanted_language != effective_language {
                eprintln!(
                    "game.dat has no {} data: the game is in {}",
                    language_label(wanted_language),
                    language_label(effective_language)
                );
            }
            data_sections = loaded.header().sections;
            data_bytes = loaded.header().bytes;
            match SoundTables::load(loaded) {
                Ok(sound) => {
                    bgm_tracks = sound.songs.len();
                    sfx_clips = sound.effects.len();
                    match GameTables::load(loaded, effective_language) {
                        Ok(_tables) => {
                            data_ok = bgm_tracks > 0 && sfx_clips > 0;
                            if !data_ok {
                                data_error = Some(String::from(
                                    "game.dat has no songs or sound effects",
                                ));
                            }
                        }
                        Err(error) => {
                            data_error = Some(format!("game tables: {error}"));
                        }
                    }
                }
                Err(error) => {
                    data_error = Some(format!("sound tables: {error}"));
                }
            }
        }
        Err(error) => {
            data_error = Some(error.to_string());
        }
    }

    let mut failures = Vec::new();
    let mut report_lines = Vec::with_capacity(7);
    report_lines.push(format!("{} — {GAME_TITLE}", version_label()));

    if let Some(adapter) = &video_adapter {
        report_lines.push(format!("[ OK ] Video: {video_backend} — {adapter}"));
    } else {
        let reason = video_error
            .as_deref()
            .unwrap_or("backend not initialized");
        report_lines.push(format!("[FAIL] Video: {video_backend} — {reason}"));
        failures.push(String::from("Video"));
    }

    match &audio_status {
        Ok(description) => report_lines.push(format!("[ OK ] Audio: {description}")),
        Err(error) if error.contains("CT_NO_AUDIO") => {
            report_lines.push(format!("[SKIP] Audio: {error}"));
        }
        Err(error) => {
            report_lines.push(format!("[FAIL] Audio: {error}"));
            failures.push(String::from("Audio"));
        }
    }

    let input_error = if wayland_available() {
        None
    } else {
        Some(String::from("WAYLAND_DISPLAY is not set or its socket is missing"))
    };
    let gamepads = if std::env::var_os("CT_NO_GAMEPAD").is_some() {
        None
    } else {
        if std::env::var_os("CT_HEADLESS").is_none() {
            platform::gamepad::start();
        }
        Some(platform::input::connected_controller_count())
    };
    if let Some(error) = &input_error {
        report_lines.push(format!("[FAIL] Input: Wayland — {error}"));
        failures.push(String::from("Input"));
    } else if let Some(count) = gamepads {
        report_lines.push(format!(
            "[ OK ] Input: Wayland keyboard/mouse + gamepad — {count} gamepad(s) detected"
        ));
    } else {
        report_lines.push(String::from(
            "[ OK ] Input: Wayland keyboard/mouse — gamepad disabled by CT_NO_GAMEPAD",
        ));
    }

    if data_ok {
        let path = assets_path
            .as_ref()
            .map_or_else(|| String::from("game.dat"), |path| path.display().to_string());
        report_lines.push(format!(
            "[ OK ] Assets: {path} — {data_sections} sections, {data_bytes} bytes, {bgm_tracks} songs, {sfx_clips} effects loaded"
        ));
    } else {
        let reason = data_error
            .as_deref()
            .unwrap_or("game.dat is missing or invalid");
        report_lines.push(format!("[FAIL] Assets: game.dat — {reason}"));
        failures.push(String::from("Assets"));
    }

    let config_source = if config_from_file {
        "settings.sav"
    } else {
        "defaults"
    };
    report_lines.push(format!(
        "[ OK ] Config: {config_source} — language={}, fullscreen={}, filter={}",
        language_label(wanted_language),
        if full_screen { "ON" } else { "OFF" },
        if cathode_ray { "ON" } else { "OFF" }
    ));
    report_lines.push(String::from(
        "[ OK ] Startup complete — opening title screen",
    ));

    for line in &report_lines {
        println!("{line}");
    }
    let _ = std::io::stdout().flush();

    let mut failure_log = None;
    if !failures.is_empty() {
        let diag = StartupDiagnostics {
            report_lines: report_lines.clone(),
            failures: failures.clone(),
            video_backend,
            video_adapter,
            video_error,
            audio_status,
            assets_path,
            data_ok,
            data_error,
            data_sections,
            data_bytes,
            bgm_tracks,
            sfx_clips,
            gamepads,
            input_error,
            config_from_file,
            config_path,
            language: wanted_language,
            effective_language,
            full_screen,
            cathode_ray,
        };
        let contents = format_startup_failure_log(&diag);
        match write_startup_failure_log(&contents) {
            Ok(path) => {
                println!("[INFO] Startup diagnostics saved to: {}", path.display());
                let _ = std::io::stdout().flush();
                failure_log = Some(path);
            }
            Err(error) => {
                println!("[WARN] Could not save startup diagnostics: {error}");
                let _ = std::io::stdout().flush();
            }
        }
    }
    StartupReport {
        failures,
        failure_log,
    }
}

/// `chronotrigger-rs` command-line help.
pub fn print_cli_help() {
    println!(
        "{GAME_TITLE} — pure-Rust Linux/Wayland/Vulkan port\n\n\
         Usage:\n  \
         chronotrigger-rs [--original] [--assets <DIR>]\n  \
         chronotrigger-rs install <usa.sfc> [--jp <jp.sfc>] [--out <game.dat>]\n  \
         chronotrigger-rs install <usa.sfc> --jp <jp.sfc> --ds <ds.nds> \\\n  \
           --localization <DIR> [--out <game.dat>]\n  \
         cargo run --release -- install <usa.sfc>\n  \
         chronotrigger-rs --version\n  \
         chronotrigger-rs --help\n\n\
         --original           play the SNES-original 4:3 game (fullscreen; F11/Alt+Enter -> 1024x768 window)\n\n\
         Environment:\n  \
         CT_ASSETS_DIR      directory containing game.dat\n  \
         CT_SAVE_DIR        save/settings directory\n  \
         CT_NO_AUDIO        skip audio output (CT_AUDIO_DEBUG=1 logs audio diagnostics)\n  \
         CT_HEADLESS        run without a visible window\n  \
         CT_AUDIO_DEBUG=1   log audio backend diagnostics to stderr"
    );
}

fn xdg_data_base(xdg: Option<&Path>, home: Option<&Path>) -> Option<PathBuf> {
    match xdg {
        Some(dir) if !dir.as_os_str().is_empty() => Some(dir.to_path_buf()),
        _ => match home {
            Some(dir) if !dir.as_os_str().is_empty() => Some(dir.join(".local/share")),
            _ => None,
        },
    }
}

/// Default location used by `install`: `$XDG_DATA_HOME/chrono-trigger/game.dat`,
/// else `$HOME/.local/share/chrono-trigger/game.dat`.
fn install_path_for(xdg: Option<&Path>, home: Option<&Path>) -> Option<PathBuf> {
    Some(
        xdg_data_base(xdg, home)?
            .join("chrono-trigger")
            .join("game.dat"),
    )
}

/// User-local binary and desktop-entry paths written by a default install.
fn launcher_paths_for(
    xdg: Option<&Path>,
    home: Option<&Path>,
) -> Option<(PathBuf, PathBuf, PathBuf)> {
    let home = home.filter(|dir| !dir.as_os_str().is_empty())?;
    let bin = home.join(".local/bin").join("chronotrigger-rs");
    let data_base = xdg_data_base(xdg, Some(home))?;
    let desktop = data_base
        .join("applications")
        .join("chronotrigger-rs.desktop");
    let icon = data_base
        .join("icons/hicolor/scalable/apps")
        .join("chronotrigger-rs.svg");
    Some((bin, desktop, icon))
}

fn dir_in_path(dir: &Path) -> bool {
    let Some(path_var) = std::env::var_os("PATH") else {
        return false;
    };
    let canonical_dir = std::fs::canonicalize(dir).unwrap_or_else(|_| dir.to_path_buf());
    std::env::split_paths(&path_var).any(|entry| {
        entry == dir || std::fs::canonicalize(&entry).is_ok_and(|canonical| canonical == canonical_dir)
    })
}

fn install_launcher(
    assets_dir: &Path,
) -> Result<Option<(PathBuf, PathBuf, PathBuf)>, String> {
    let home = std::env::var_os("HOME").map(PathBuf::from);
    let xdg = std::env::var_os("XDG_DATA_HOME").map(PathBuf::from);
    let Some((bin_path, desktop_path, icon_path)) =
        launcher_paths_for(xdg.as_deref(), home.as_deref())
    else {
        return Ok(None);
    };
    if let Some(parent) = bin_path.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|error| format!("{}: {error}", parent.display()))?;
    }
    let current = std::env::current_exe()
        .map_err(|error| format!("cannot find the running binary: {error}"))?;
    let same = std::fs::canonicalize(&current).ok()
        == std::fs::canonicalize(&bin_path).ok()
        && bin_path.exists();
    if !same {
        std::fs::copy(&current, &bin_path).map_err(|error| {
            format!(
                "cannot install {} to {}: {error}",
                current.display(),
                bin_path.display()
            )
        })?;
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&bin_path, std::fs::Permissions::from_mode(0o755));
    }
    if let Some(parent) = icon_path.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|error| format!("{}: {error}", parent.display()))?;
    }
    std::fs::write(&icon_path, APP_ICON_SVG)
        .map_err(|error| format!("{}: {error}", icon_path.display()))?;
    if let Some(parent) = desktop_path.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|error| format!("{}: {error}", parent.display()))?;
    }
    let desktop = format!(
        "[Desktop Entry]\n\
         Type=Application\n\
         Name={GAME_TITLE}\n\
         Comment=Rust port of {GAME_TITLE}\n\
         Exec=\"{}\"\n\
         Path={}\n\
         Icon=chronotrigger-rs\n\
         StartupWMClass=chrono-trigger\n\
         Terminal=false\n\
         Categories=Game;\n",
        bin_path.display(),
        assets_dir.display()
    );
    std::fs::write(&desktop_path, desktop)
        .map_err(|error| format!("{}: {error}", desktop_path.display()))?;
    Ok(Some((bin_path, desktop_path, icon_path)))
}

fn default_install_path() -> Result<PathBuf, String> {
    let xdg = std::env::var_os("XDG_DATA_HOME").map(PathBuf::from);
    let home = std::env::var_os("HOME").map(PathBuf::from);
    install_path_for(xdg.as_deref(), home.as_deref()).ok_or_else(|| {
        String::from(
            "cannot choose an install path: set --out, or XDG_DATA_HOME or HOME",
        )
    })
}

fn print_install_help() {
    println!(
        "Convert your own Chrono Trigger SNES cartridge into game.dat.\n\n\
         Usage:\n  \
         chronotrigger-rs install <usa.sfc> [--jp <jp.sfc>] [--out <game.dat>]\n  \
         chronotrigger-rs install --usa <usa.sfc> [--jp <jp.sfc>] [--out <game.dat>]\n  \
         chronotrigger-rs install <usa.sfc> --jp <jp.sfc> --ds <ds.nds> \\\n\
           --localization <DIR> [--out <game.dat>]\n\n\
         Without --jp the USA cartridge is used for both language slots.\n\
         With --jp, --ds and --localization, the DS Restored script is also built\n\
         into game.dat. Without --out the file is installed to\n\
         ${{XDG_DATA_HOME:-$HOME/.local/share}}/chrono-trigger/game.dat, and the\n\
         binary, desktop entry and icon are installed to ~/.local/bin/chronotrigger-rs,\n\
         ~/.local/share/applications/chronotrigger-rs.desktop and\n\
         ~/.local/share/icons/hicolor/scalable/apps/chronotrigger-rs.svg."
    );
}

fn run_install(args: &[String]) -> i32 {
    let mut usa: Option<PathBuf> = None;
    let mut jp: Option<PathBuf> = None;
    let mut out: Option<PathBuf> = None;
    let mut references: Option<PathBuf> = None;
    let mut ds: Option<PathBuf> = None;
    let mut localization: Option<PathBuf> = None;
    let mut index = 0usize;
    while let Some(arg) = args.get(index) {
        match arg.as_str() {
            "-h" | "--help" | "help" => {
                print_install_help();
                return 0;
            }
            "--usa" => {
                let Some(value) = args.get(index + 1) else {
                    eprintln!("Usage: chronotrigger-rs install --usa <usa.sfc>");
                    return 2;
                };
                usa = Some(PathBuf::from(value));
                index += 1;
            }
            "--jp" => {
                let Some(value) = args.get(index + 1) else {
                    eprintln!("Usage: chronotrigger-rs install --jp <jp.sfc>");
                    return 2;
                };
                jp = Some(PathBuf::from(value));
                index += 1;
            }
            "--out" => {
                let Some(value) = args.get(index + 1) else {
                    eprintln!("Usage: chronotrigger-rs install --out <game.dat>");
                    return 2;
                };
                out = Some(PathBuf::from(value));
                index += 1;
            }
            "--references" => {
                let Some(value) = args.get(index + 1) else {
                    eprintln!("Usage: chronotrigger-rs install --references <DIR>");
                    return 2;
                };
                references = Some(PathBuf::from(value));
                index += 1;
            }
            "--ds" => {
                let Some(value) = args.get(index + 1) else {
                    eprintln!("Usage: chronotrigger-rs install --ds <ds.nds>");
                    return 2;
                };
                ds = Some(PathBuf::from(value));
                index += 1;
            }
            "--localization" => {
                let Some(value) = args.get(index + 1) else {
                    eprintln!("Usage: chronotrigger-rs install --localization <DIR>");
                    return 2;
                };
                localization = Some(PathBuf::from(value));
                index += 1;
            }
            other if !other.starts_with('-') && usa.is_none() => {
                usa = Some(PathBuf::from(other));
            }
            other => {
                eprintln!("Unknown argument: {other}\n");
                print_install_help();
                return 2;
            }
        }
        index += 1;
    }
    let Some(usa) = usa else {
        eprintln!("Missing a USA cartridge path\n");
        print_install_help();
        return 2;
    };
    if ds.is_some() != localization.is_some() {
        eprintln!("install: --ds and --localization must be given together");
        return 2;
    }
    if ds.is_some() && jp.is_none() {
        eprintln!("install: the Restored script needs --jp <jp.sfc>");
        return 2;
    }
    let custom_out = out.is_some();
    let out = match out {
        Some(path) if path.is_dir() => path.join("game.dat"),
        Some(path) => path,
        None => match default_install_path() {
            Ok(path) => path,
            Err(error) => {
                eprintln!("install: {error}");
                return 1;
            }
        },
    };
    match convert::convert_cartridges(&usa, jp.as_deref(), &out) {
        Ok(sections) => {
            let bytes = std::fs::metadata(&out).map_or(0, |metadata| metadata.len());
            println!(
                "Installed {}: {} sections, {} bytes",
                out.display(),
                sections,
                bytes
            );
            if let (Some(ds), Some(localization)) = (ds.as_deref(), localization.as_deref()) {
                let Some(jp) = jp.as_deref() else {
                    eprintln!("install: the Restored script needs --jp <jp.sfc>");
                    return 1;
                };
                match convert::restored::install(&usa, jp, ds, localization, &out) {
                    Ok(count) => println!(
                        "Restored script written into {}: {} sections total",
                        out.display(),
                        count
                    ),
                    Err(error) => {
                        eprintln!("install: Restored script: {error}");
                        return 1;
                    }
                }
            }
            let assets_dir = out
                .parent()
                .filter(|parent| !parent.as_os_str().is_empty())
                .unwrap_or_else(|| Path::new("."));
            let references = references.unwrap_or_else(|| PathBuf::from("references"));
            match convert::movies::take(assets_dir, &references) {
                Ok(true) => println!("Movies installed beside {}", out.display()),
                Ok(false) => {}
                Err(error) => eprintln!("Movies were not installed: {error}"),
            }
            if !custom_out {
                match install_launcher(assets_dir) {
                    Ok(Some((bin_path, desktop_path, icon_path))) => {
                        println!("Binary installed: {}", bin_path.display());
                        println!("Desktop entry: {}", desktop_path.display());
                        println!("Icon installed: {}", icon_path.display());
                        if let Some(bin_dir) = bin_path.parent()
                            && !dir_in_path(bin_dir)
                        {
                            println!(
                                "Note: {} is not in PATH; run {} or add that directory to PATH.",
                                bin_dir.display(),
                                bin_path.display()
                            );
                        }
                    }
                    Ok(None) => {}
                    Err(error) => eprintln!("install: launcher: {error}"),
                }
            }
            0
        }
        Err(error) => {
            eprintln!("install: {error}");
            1
        }
    }
}

/// `chronotrigger-rs` version string.
pub fn version_line() -> String {
    version_label()
}

/// Command-line entry shared by the `chronotrigger-rs` and `chrono-trigger`
/// binaries. Returns the process exit code.
pub fn run_cli() -> i32 {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if matches!(args.first().map(String::as_str), Some("install") | Some("convert")) {
        return run_install(args.get(1..).unwrap_or(&[]));
    }
    let mut assets_dir: Option<PathBuf> = None;
    let mut original = false;
    let mut index = 0;
    while let Some(arg) = args.get(index) {
        match arg.as_str() {
            "-h" | "--help" | "help" => {
                print_cli_help();
                return 0;
            }
            "-V" | "--version" | "version" => {
                println!("{}", version_line());
                return 0;
            }
            "--original" => {
                original = true;
            }
            "--assets" => {
                let Some(dir) = args.get(index + 1) else {
                    eprintln!("Usage: chronotrigger-rs --assets <DIR>");
                    return 2;
                };
                assets_dir = Some(PathBuf::from(dir));
                index += 1;
            }
            other if other.starts_with("--assets=") => {
                assets_dir = Some(PathBuf::from(&other["--assets=".len()..]));
            }
            other => {
                eprintln!("Unknown argument: {other}\n");
                print_cli_help();
                return 2;
            }
        }
        index += 1;
    }
    let report = run_startup(assets_dir.as_deref());
    if !report.passed() {
        return 1;
    }
    let config = if original {
        crate::platform::window::ORIGINAL_WINDOW
    } else {
        crate::platform::window::WindowConfig::default()
    };
    let app = match crate::runtime::app::OriginalApp::load_with_config(assets_dir.as_deref(), config)
    {
        Ok(app) => app,
        Err(error) => {
            eprintln!("launch: {error}");
            return 1;
        }
    };
    if let Err(error) = crate::platform::window::run_with_config(app, config) {
        eprintln!("launch: {error}");
        return 1;
    }
    0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn startup_log_formatting_helpers() {
        assert_eq!(format_startup_env_pair("A", None), "A=<unset>");
        assert_eq!(format_startup_env_pair("A", Some("")), "A=<empty>");
        assert_eq!(format_startup_env_pair("A", Some("1")), "A=1");
        let short = truncate_startup_log(String::from("abc"), 16);
        assert_eq!(short, "abc");
        let long = truncate_startup_log("é".repeat(40), 32);
        assert!(long.len() <= 32);
        assert!(long.ends_with("... (truncated)\n"));
    }

    #[test]
    fn failure_log_contains_report_and_is_capped_at_8kib() {
        let diag = StartupDiagnostics {
            report_lines: vec![
                String::from("chronotrigger-rs v0.1.0 — Chrono Trigger"),
                String::from("[FAIL] Assets: game.dat — missing"),
            ],
            failures: vec![String::from("Assets"), String::from("Video")],
            video_backend: "Vulkan",
            video_adapter: None,
            video_error: Some(String::from("adapter: no device")),
            audio_status: Err(String::from("oxisound-pulse: no server")),
            assets_path: None,
            data_ok: false,
            data_error: Some(String::from("game.dat is missing")),
            data_sections: 0,
            data_bytes: 0,
            bgm_tracks: 0,
            sfx_clips: 0,
            gamepads: Some(0),
            input_error: None,
            config_from_file: false,
            config_path: String::from("/tmp/save/settings.sav"),
            language: Language::English,
            effective_language: Language::English,
            full_screen: true,
            cathode_ray: false,
        };
        let log = format_startup_failure_log(&diag);
        assert!(log.len() <= STARTUP_FAILURE_LOG_MAX_BYTES);
        assert!(log.contains("chronotrigger-rs startup failure diagnostics"));
        assert!(log.contains("failed_checks: Assets, Video"));
        assert!(log.contains("init_error: adapter: no device"));
        assert!(log.contains("status: FAIL"));
        assert!(log.contains("config:"));

        let dir = std::env::temp_dir().join(format!(
            "chronotrigger-rs-startup-test-{}",
            std::process::id()
        ));
        std::fs::create_dir_all(&dir).expect("temp dir");
        let path = dir.join(STARTUP_FAILURE_LOG_FILE);
        let written = write_startup_failure_log_to(&path, &log).expect("write failure log");
        let read = std::fs::read_to_string(&written).expect("read failure log");
        assert_eq!(read, log);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn version_and_language_labels_are_stable() {
        assert!(version_line().starts_with("chronotrigger-rs v"));
        assert_eq!(language_label(Language::English), "English");
        assert_eq!(language_label(Language::Japanese), "Japanese");
        assert_eq!(language_label(Language::Restored), "Restored");
    }

    #[test]
    fn install_path_prefers_xdg_then_home() {
        let xdg = Path::new("/data");
        let home = Path::new("/home/player");
        assert_eq!(
            install_path_for(Some(xdg), Some(home)),
            Some(PathBuf::from("/data/chrono-trigger/game.dat"))
        );
        assert_eq!(
            install_path_for(None, Some(home)),
            Some(PathBuf::from(
                "/home/player/.local/share/chrono-trigger/game.dat"
            ))
        );
        assert_eq!(install_path_for(Some(Path::new("")), Some(home)), Some(PathBuf::from(
            "/home/player/.local/share/chrono-trigger/game.dat"
        )));
        assert_eq!(install_path_for(None, None), None);
    }

    #[test]
    fn launcher_paths_follow_user_local_xdg_dirs() {
        let home = Path::new("/home/player");
        let xdg = Path::new("/data");
        assert_eq!(
            launcher_paths_for(None, Some(home)),
            Some((
                PathBuf::from("/home/player/.local/bin/chronotrigger-rs"),
                PathBuf::from(
                    "/home/player/.local/share/applications/chronotrigger-rs.desktop"
                ),
                PathBuf::from(
                    "/home/player/.local/share/icons/hicolor/scalable/apps/chronotrigger-rs.svg"
                ),
            ))
        );
        assert_eq!(
            launcher_paths_for(Some(xdg), Some(home)),
            Some((
                PathBuf::from("/home/player/.local/bin/chronotrigger-rs"),
                PathBuf::from("/data/applications/chronotrigger-rs.desktop"),
                PathBuf::from("/data/icons/hicolor/scalable/apps/chronotrigger-rs.svg"),
            ))
        );
        assert_eq!(launcher_paths_for(Some(xdg), None), None);
    }
}
