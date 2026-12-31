//! `chronotrigger-rs` entry point, matching the command name documented for
//! terminal launch on Linux.

#![forbid(unsafe_code)]
#![deny(clippy::unwrap_used, clippy::panic)]

fn main() {
    std::process::exit(chrono_trigger::startup::run_cli());
}
