//! Repository guardrail: the project stays a pure-Rust codebase with no C,
//! Python, shell or JavaScript sources/scripts, no native build crates and no
//! game data checked in.

use std::fs;
use std::path::{Path, PathBuf};

const TEXT_AND_DATA_EXTENSIONS: &[&str] = &[
    "rs", "md", "toml", "lock", "json", "tsv", "csv", "txt", "svg", "png",
];

const FORBIDDEN_EXTENSIONS: &[&str] = &[
    "c", "h", "cc", "cpp", "cxx", "hpp", "hh", "m", "mm", "py", "pyc", "sh", "bash", "zsh",
    "fish", "js", "mjs", "cjs", "ts", "tsx", "jsx", "rb", "pl", "lua", "go", "java", "kt",
    "kts", "swift", "zig", "s", "asm", "o", "a", "so", "dll", "dylib", "exe", "wasm", "rom",
    "sfc", "smc", "nds", "gba", "gb", "gbc", "nes", "iso", "chd", "dat", "sav", "bin",
];

const ALLOWED_EXTENSIONLESS_NAMES: &[&str] = &["LICENSE", "NOTICE", ".gitignore", "Cargo.lock"];

/// Native/system FFI crates that would pull C game/audio/GUI libraries.
/// The pure-Rust Wayland client (`wayland-client`/`smithay-client-toolkit`)
/// uses `wayland-backend`'s `rs` backend with `client_system`, `dlopen` and
/// `log` disabled, so no `libwayland` C client is built or loaded. The crate
/// still lists the Rust `cc`/`pkg-config` build helpers transitively, but the
/// build scripts do not invoke them; those generic helpers are allowed while
/// C library bindings and winit/xkbcommon dynamic loaders stay forbidden.
const FORBIDDEN_TRANSITIVE_CRATES: &[&str] = &[
    "winit",
    "xkbcommon",
    "xkbcommon-dl",
    "xkbcommon-sys",
    "openssl-sys",
    "libpulse-sys",
    "alsa-sys",
    "libudev-sys",
    "sdl2-sys",
    "x11-dl",
    "libz-sys",
    "libpng-sys",
    "freetype-sys",
    "libwayland-sys",
    "cmake",
    "bindgen",
    "cxx",
    "cxx-build",
];

fn collect_files(root: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let Ok(entries) = fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            let name = entry.file_name();
            let name = name.to_string_lossy();
            if path.is_dir() {
                if name == ".git" || name == "target" {
                    continue;
                }
                stack.push(path);
            } else if path.is_file() {
                out.push(path);
            }
        }
    }
    out
}

fn has_binary_magic(bytes: &[u8]) -> bool {
    bytes.starts_with(b"\x7fELF")
        || bytes.starts_with(b"MZ")
        || bytes.starts_with(&[0xfe, 0xed, 0xfa, 0xce])
        || bytes.starts_with(&[0xfe, 0xed, 0xfa, 0xcf])
        || bytes.starts_with(&[0xcf, 0xfa, 0xed, 0xfe])
        || bytes.starts_with(&[0xce, 0xfa, 0xed, 0xfe])
        || bytes.starts_with(b"PK\x03\x04")
        || bytes.starts_with(b"\x1f\x8b")
        || bytes.starts_with(b"CTDATA")
        || bytes.starts_with(b"NES\x1a")
    }

#[test]
fn repository_contains_only_rust_sources_and_data_free_assets() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let files = collect_files(root);
    assert!(!files.is_empty(), "repository root should have files");

    for path in &files {
        let relative = path
            .strip_prefix(root)
            .unwrap_or_else(|_| Path::new("<outside>"));
        let display = relative.display();
        let name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or_default();
        let ext = path
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or_default()
            .to_ascii_lowercase();

        if !ext.is_empty() {
            assert!(
                !FORBIDDEN_EXTENSIONS.contains(&ext.as_str()),
                "forbidden non-Rust/C/game asset file in repo: {display}"
            );
            assert!(
                TEXT_AND_DATA_EXTENSIONS.contains(&ext.as_str()),
                "unexpected file type in repo: {display}"
            );
        } else {
            assert!(
                ALLOWED_EXTENSIONLESS_NAMES.contains(&name),
                "extensionless file needs review for pure-Rust repo rule: {display}"
            );
        }

        let bytes = fs::read(path).unwrap_or_else(|_| Vec::new());
        assert!(
            !has_binary_magic(&bytes),
            "binary/game data file must not be committed: {display}"
        );

        if relative.starts_with("src") || relative == Path::new("build.rs") {
            assert_eq!(ext, "rs", "non-Rust source file: {display}");
        }
        if relative.starts_with("tools") {
            assert!(
                matches!(ext.as_str(), "rs" | "tsv" | "csv"),
                "tools/ must contain only Rust sources or TSV/CSV ledger data: {display}"
            );
        }
    }

    let cargo_toml = fs::read_to_string(root.join("Cargo.toml")).unwrap_or_default();
    for forbidden in ["cc =", "cmake =", "bindgen =", "pkg-config =", "cxx =", "cxx-build ="] {
        assert!(
            !cargo_toml.lines().any(|line| line.trim_start().starts_with(forbidden)),
            "native build dependency is not allowed: {forbidden}"
        );
    }

    let cargo_lock = fs::read_to_string(root.join("Cargo.lock")).unwrap_or_default();
    for line in cargo_lock.lines() {
        let Some(name) = line.strip_prefix("name = \"").and_then(|rest| rest.strip_suffix('"')) else {
            continue;
        };
        assert!(
            !FORBIDDEN_TRANSITIVE_CRATES.contains(&name),
            "forbidden C/native dependency found in Cargo.lock: {name}"
        );
    }

    let extern_c = ["extern", "\"C\""].join(" ");
    let link_attr = ["#[link", "("].join("");
    for path in &files {
        if path.extension().and_then(|e| e.to_str()) != Some("rs") {
            continue;
        }
        if path.ends_with("tools/repo_guard.rs") {
            continue;
        }
        let text = fs::read_to_string(path).unwrap_or_default();
        assert!(
            !text.contains(&extern_c) && !text.contains(&link_attr),
            "Rust sources must not add C FFI/links: {}",
            path.display()
        );
    }
}

#[test]
fn no_game_data_or_rom_files_in_repo() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    for path in collect_files(root) {
        let name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or_default()
            .to_ascii_lowercase();
        assert!(
            !name.ends_with(".sfc")
                && !name.ends_with(".smc")
                && !name.ends_with(".nds")
                && name != "game.dat"
                && name != "quick.sav"
                && !name.starts_with("game1.sav"),
            "copyrighted game data must never be committed: {}",
            path.display()
        );
    }
}
