//! Validates a `game.dat` container and the sound tables against it.
//! Run with `cargo run --example check_data -- /path/to/game.dat`.
//! Never committed with game data.

use std::path::PathBuf;
use std::process::ExitCode;

use chrono_trigger::data::{Data, DataError, SoundTables};

fn run() -> Result<(), DataError> {
    let Some(path) = std::env::args_os().nth(1) else {
        eprintln!("usage: check_data <game.dat>");
        return Ok(());
    };
    let bytes = std::fs::read(PathBuf::from(path)).map_err(|_| DataError::Missing)?;
    let data = Data::from_bytes(bytes)?;
    println!(
        "sections: {}  bytes: {}  restored: {}  print: {:08x}",
        data.header().sections,
        data.header().bytes,
        data.restored_there(),
        data.print()
    );
    let tables = SoundTables::load(&data)?;
    println!(
        "sound: {} events, {} songs, {} effects, {} instruments, {} samples, {} requests",
        tables.events.len(),
        tables.songs.len(),
        tables.effects.len(),
        tables.instruments.len(),
        tables.sample_values.len(),
        tables.short_song_requests.len()
    );
    Ok(())
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("check_data: {error}");
            ExitCode::FAILURE
        }
    }
}
