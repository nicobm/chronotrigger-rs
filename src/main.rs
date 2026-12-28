//! Entry point for the pure-Rust Chrono Trigger port.

#![forbid(unsafe_code)]
#![deny(clippy::unwrap_used, clippy::panic)]

fn main() {
    println!("chrono-trigger {} ({})", env!("CARGO_PKG_VERSION"), env!("CT_GIT_COMMIT"));
}
