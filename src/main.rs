//! Entry point for the pure-Rust Chrono Trigger port.

#![forbid(unsafe_code)]
#![deny(clippy::unwrap_used, clippy::panic)]

fn main() {
    std::process::exit(chrono_trigger::startup::run_cli());
}
