//! Pure safe Rust translation of the Chrono Trigger native decompilation
//! (Super Famicom / Super NES, 1995), targeting 64-bit Linux with Wayland and
//! Vulkan (pure OpenGL/EGL fallback), using pure-Rust crates only.

#![forbid(unsafe_code)]
#![deny(clippy::unwrap_used, clippy::panic)]

pub const GAME_TITLE: &str = "Chrono Trigger";

/// Commit of the upstream `jeff-strutb/chronotrigger` reference this port targets.
pub const REFERENCE_COMMIT: &str = "367d40a22a172fa630348397a44741df9675ad70";

pub mod battle;
pub mod btlgfx;
pub mod convert;
pub mod enhanced;
pub mod data;
pub mod field;
pub mod input;
pub mod menu;
pub mod movie;
pub mod pause;
pub mod platform;
pub mod runtime;
pub mod scene;
pub mod sound;
pub mod startup;
pub mod state;
pub mod system;
pub mod video;
pub mod world;
