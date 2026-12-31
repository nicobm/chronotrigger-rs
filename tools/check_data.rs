//! Validates a `game.dat` container and the sound tables against it.
//! Run with `cargo run --example check_data -- /path/to/game.dat`.
//! Never committed with game data.

use std::path::PathBuf;
use std::process::ExitCode;

use chrono_trigger::data::{Data, DataError, GameTables, SoundTables};
use chrono_trigger::system::types::Language;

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
    let languages = if data.has(Language::Japanese) {
        vec![Language::English, Language::Japanese]
    } else {
        vec![Language::English]
    };
    for language in languages {
        match GameTables::load(&data, language) {
            Ok(game_tables) => println!(
                "tables[{language:?}]: scene_scripts={} scene_sines={} characters={} enemy_records={} items={}",
                game_tables.scene_core.scene_scripts.len(),
                game_tables.scene_core.scene_sines.len(),
                game_tables.start_characters.len(),
                game_tables.enemy_records.len(),
                game_tables.item_facts.len()
            ),
            Err(error) => println!("tables[{language:?}]: {error}"),
        }
    }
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
