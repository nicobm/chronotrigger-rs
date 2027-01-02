//! `save_files.c`: the three saved games: writing, reading, checking and
//! deleting them, and the new game that begins with an old one's things.

use crate::data::tables::items::{ItemFacts, ITEM_OF_THE_STORY, ITEMS};
use crate::menu::bag_items::{worn_item, ItemClass};
use crate::menu::field_jobs::{
    menu_equip_for_field, menu_fill_hit_points, menu_fill_magic_points, FieldJobsHost,
};
use crate::menu::text_codes::MenuTextState;
use crate::system::game::story_byte;
use crate::system::game::{
    Abilities, Arrival, Character, Game, KeptCursors, PlayTime, Settings, Spot, WorldTravel,
    CHARACTERS, MARCHERS, NAMES, NAME_LETTERS, NO_SAVED_PLACE, SAVED_PLACES, STORY_BYTES,
    TECH_GROUPS,
};
use crate::system::language::language_names_fit;
use crate::system::types::LanguageState;

pub const FILE_VERSION: u32 = 1;
pub const COMMON_VERSION: u32 = 1;
pub const GAME_BYTES: usize = 1812;
pub const SAVED_GAME_BYTES: usize = 12 + GAME_BYTES;
pub const SAVED_COMMON_BYTES: usize = 8;
const CHARACTER_BYTES: usize = 68;
const FIGHTER_MARK_SAVES: u16 = 0xFFFF;
const SONG_FLAGS_VALUE: u8 = 0x10;

const GAME_FILES: [&str; SAVED_PLACES] = ["game1.sav", "game2.sav", "game3.sav"];
const COMMON_FILE: &str = "common.sav";

/// `SavedState`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum SavedState {
    #[default]
    Good = 0,
    Never = 1,
    Spoiled = 2,
}

/// The bytes of the saves are kept in their own files.
pub trait SaveFileStore {
    fn read(&mut self, name: &str, buffer: &mut [u8]) -> i32;
    fn write(&mut self, name: &str, data: &[u8]) -> bool;
    fn delete(&mut self, name: &str);
}

/// The save-folder files through `platform::saves`.
#[derive(Clone, Copy, Debug, Default)]
pub struct PlatformSaveStore;

impl SaveFileStore for PlatformSaveStore {
    fn read(&mut self, name: &str, buffer: &mut [u8]) -> i32 {
        crate::platform::saves::save_read(name, buffer)
    }

    fn write(&mut self, name: &str, data: &[u8]) -> bool {
        if crate::platform::saves::save_write(name, data) != 0 {
            eprintln!("saves: {name} could not be written");
            return false;
        }
        true
    }

    fn delete(&mut self, name: &str) {
        crate::platform::saves::save_delete(name);
    }
}

/// The saved games, their states, and whether the files have been read.
#[derive(Clone, Debug)]
pub struct MenuSaveFilesState {
    pub saved: [Game; SAVED_PLACES],
    pub states: [SavedState; SAVED_PLACES],
    pub files_read: bool,
}

impl Default for MenuSaveFilesState {
    fn default() -> Self {
        Self {
            saved: std::array::from_fn(|_| Game::default()),
            states: [SavedState::Never; SAVED_PLACES],
            files_read: false,
        }
    }
}

fn put_u8(out: &mut [u8], at: usize, value: u8) {
    if let Some(slot) = out.get_mut(at) {
        *slot = value;
    }
}

fn put_u16(out: &mut [u8], at: usize, value: u16) {
    put_bytes(out, at, &value.to_le_bytes());
}

fn put_u32(out: &mut [u8], at: usize, value: u32) {
    put_bytes(out, at, &value.to_le_bytes());
}

fn put_bytes(out: &mut [u8], at: usize, bytes: &[u8]) {
    if let Some(target) = out.get_mut(at..at + bytes.len()) {
        target.copy_from_slice(bytes);
    }
}

fn get_u8(bytes: &[u8], at: usize) -> u8 {
    bytes.get(at).copied().unwrap_or(0)
}

fn get_u16(bytes: &[u8], at: usize) -> u16 {
    u16::from_le_bytes([get_u8(bytes, at), get_u8(bytes, at + 1)])
}

fn get_u32(bytes: &[u8], at: usize) -> u32 {
    u32::from_le_bytes([
        get_u8(bytes, at),
        get_u8(bytes, at + 1),
        get_u8(bytes, at + 2),
        get_u8(bytes, at + 3),
    ])
}

fn put_abilities(out: &mut [u8], at: usize, abilities: &Abilities) {
    put_u8(out, at, abilities.power);
    put_u8(out, at + 1, abilities.stamina);
    put_u8(out, at + 2, abilities.speed);
    put_u8(out, at + 3, abilities.magic);
    put_u8(out, at + 4, abilities.accuracy);
    put_u8(out, at + 5, abilities.evasion);
    put_u8(out, at + 6, abilities.magic_defence);
}

fn get_abilities(bytes: &[u8], at: usize) -> Abilities {
    Abilities {
        power: get_u8(bytes, at),
        stamina: get_u8(bytes, at + 1),
        speed: get_u8(bytes, at + 2),
        magic: get_u8(bytes, at + 3),
        accuracy: get_u8(bytes, at + 4),
        evasion: get_u8(bytes, at + 5),
        magic_defence: get_u8(bytes, at + 6),
    }
}

fn put_character(out: &mut [u8], base: usize, character: &Character) {
    put_u8(out, base, character.number);
    put_u8(out, base + 1, character.marks);
    put_u16(out, base + 2, character.hp);
    put_u16(out, base + 4, character.hp_most);
    put_u16(out, base + 6, character.mp);
    put_u16(out, base + 8, character.mp_most);
    put_abilities(out, base + 10, &character.abilities);
    put_u8(out, base + 17, character.level);
    put_u32(out, base + 20, character.experience);
    put_u32(out, base + 24, character.technique_points);
    put_u8(out, base + 28, character.kind_bits);
    put_u8(out, base + 29, character.enemy_kind);
    put_u8(out, base + 30, character.own_attack);
    put_bytes(out, base + 31, &character.states);
    put_bytes(out, base + 36, &character.guards);
    put_bytes(out, base + 39, &character.gear_states);
    put_u8(out, base + 41, character.helmet);
    put_u8(out, base + 42, character.armour);
    put_u8(out, base + 43, character.weapon);
    put_u8(out, base + 44, character.accessory);
    put_u16(out, base + 46, character.experience_wanted);
    put_u16(out, base + 48, character.points_wanted);
    put_abilities(out, base + 50, &character.raised);
    put_abilities(out, base + 57, &character.with_gear);
    put_u8(out, base + 64, character.attack);
    put_u8(out, base + 65, character.defence);
    put_u16(out, base + 66, character.hp_most_with_gear);
}

fn get_character(bytes: &[u8], base: usize) -> Character {
    let mut states = [0u8; 5];
    if let Some(slice) = bytes.get(base + 31..base + 36) {
        states.copy_from_slice(slice);
    }
    let mut guards = [0u8; 3];
    if let Some(slice) = bytes.get(base + 36..base + 39) {
        guards.copy_from_slice(slice);
    }
    let mut gear_states = [0u8; 2];
    if let Some(slice) = bytes.get(base + 39..base + 41) {
        gear_states.copy_from_slice(slice);
    }
    Character {
        number: get_u8(bytes, base),
        marks: get_u8(bytes, base + 1),
        hp: get_u16(bytes, base + 2),
        hp_most: get_u16(bytes, base + 4),
        mp: get_u16(bytes, base + 6),
        mp_most: get_u16(bytes, base + 8),
        abilities: get_abilities(bytes, base + 10),
        level: get_u8(bytes, base + 17),
        experience: get_u32(bytes, base + 20),
        technique_points: get_u32(bytes, base + 24),
        kind_bits: get_u8(bytes, base + 28),
        enemy_kind: get_u8(bytes, base + 29),
        own_attack: get_u8(bytes, base + 30),
        states,
        guards,
        gear_states,
        helmet: get_u8(bytes, base + 41),
        armour: get_u8(bytes, base + 42),
        weapon: get_u8(bytes, base + 43),
        accessory: get_u8(bytes, base + 44),
        experience_wanted: get_u16(bytes, base + 46),
        points_wanted: get_u16(bytes, base + 48),
        raised: get_abilities(bytes, base + 50),
        with_gear: get_abilities(bytes, base + 57),
        attack: get_u8(bytes, base + 64),
        defence: get_u8(bytes, base + 65),
        hp_most_with_gear: get_u16(bytes, base + 66),
    }
}

fn put_settings(out: &mut [u8], base: usize, settings: &Settings) {
    put_u8(out, base, settings.battle_speed);
    put_u8(out, base + 1, u8::from(settings.mono));
    put_u8(out, base + 2, u8::from(settings.own_buttons));
    put_u8(out, base + 3, u8::from(settings.menu_cursor_kept));
    put_u8(out, base + 4, u8::from(settings.active_mode));
    put_u8(out, base + 5, u8::from(settings.help_window));
    put_u8(out, base + 6, settings.window_design);
    put_u8(out, base + 7, settings.message_speed);
    put_u8(out, base + 8, u8::from(settings.command_cursor_kept));
    put_u8(out, base + 9, u8::from(settings.list_cursors_kept));
    put_u8(out, base + 10, settings.gauge_form);
    put_bytes(out, base + 11, &settings.buttons);
    put_bytes(out, base + 19, &settings.own_layout);
}

fn get_settings(bytes: &[u8], base: usize) -> Settings {
    let mut buttons = [0u8; 8];
    if let Some(slice) = bytes.get(base + 11..base + 19) {
        buttons.copy_from_slice(slice);
    }
    let mut own_layout = [0u8; 8];
    if let Some(slice) = bytes.get(base + 19..base + 27) {
        own_layout.copy_from_slice(slice);
    }
    Settings {
        battle_speed: get_u8(bytes, base),
        mono: get_u8(bytes, base + 1) != 0,
        own_buttons: get_u8(bytes, base + 2) != 0,
        menu_cursor_kept: get_u8(bytes, base + 3) != 0,
        active_mode: get_u8(bytes, base + 4) != 0,
        help_window: get_u8(bytes, base + 5) != 0,
        window_design: get_u8(bytes, base + 6),
        message_speed: get_u8(bytes, base + 7),
        command_cursor_kept: get_u8(bytes, base + 8) != 0,
        list_cursors_kept: get_u8(bytes, base + 9) != 0,
        gauge_form: get_u8(bytes, base + 10),
        buttons,
        own_layout,
    }
}

fn put_spot(out: &mut [u8], base: usize, spot: &Spot) {
    put_u16(out, base, spot.x);
    put_u16(out, base + 2, spot.y);
}

fn get_spot(bytes: &[u8], base: usize) -> Spot {
    Spot {
        x: get_u16(bytes, base),
        y: get_u16(bytes, base + 2),
    }
}

fn put_arrival(out: &mut [u8], base: usize, arrival: &Arrival) {
    put_u16(out, base, arrival.place);
    put_u8(out, base + 2, arrival.x);
    put_u8(out, base + 3, arrival.y);
    put_u8(out, base + 4, arrival.facing);
}

fn get_arrival(bytes: &[u8], base: usize) -> Arrival {
    Arrival {
        place: get_u16(bytes, base),
        x: get_u8(bytes, base + 2),
        y: get_u8(bytes, base + 3),
        facing: get_u8(bytes, base + 4),
    }
}

fn put_play_time(out: &mut [u8], base: usize, time: &PlayTime) {
    put_u8(out, base, time.frames);
    put_u8(out, base + 1, time.seconds);
    put_u8(out, base + 2, time.minute_ones);
    put_u8(out, base + 3, time.minute_tens);
    put_u8(out, base + 4, time.hour_ones);
    put_u8(out, base + 5, time.hour_tens);
    put_u8(out, base + 6, u8::from(time.past_hundred_hours));
}

fn get_play_time(bytes: &[u8], base: usize) -> PlayTime {
    PlayTime {
        frames: get_u8(bytes, base),
        seconds: get_u8(bytes, base + 1),
        minute_ones: get_u8(bytes, base + 2),
        minute_tens: get_u8(bytes, base + 3),
        hour_ones: get_u8(bytes, base + 4),
        hour_tens: get_u8(bytes, base + 5),
        past_hundred_hours: get_u8(bytes, base + 6) != 0,
    }
}

fn put_kept_cursors(out: &mut [u8], base: usize, kept: &KeptCursors) {
    for (character, rows) in kept.of_character.iter().enumerate() {
        put_bytes(out, base + character * 4, rows);
    }
    put_u8(out, base + 28, kept.item_top);
    put_u8(out, base + 29, kept.item_row);
}

fn get_kept_cursors(bytes: &[u8], base: usize) -> KeptCursors {
    let mut kept = KeptCursors::default();
    for (character, rows) in kept.of_character.iter_mut().enumerate() {
        if let Some(slice) = bytes.get(base + character * 4..base + character * 4 + 4) {
            rows.copy_from_slice(slice);
        }
    }
    kept.item_top = get_u8(bytes, base + 28);
    kept.item_row = get_u8(bytes, base + 29);
    kept
}

fn put_travel(out: &mut [u8], base: usize, travel: &WorldTravel) {
    put_u8(out, base, travel.by);
    put_u8(out, base + 1, travel.by_before);
    put_u8(out, base + 2, travel.guidance);
    put_u8(out, base + 3, travel.guidance_before);
    put_u8(out, base + 4, travel.place_signs);
    for (n, spot) in travel.walkers.iter().enumerate() {
        put_spot(out, base + 6 + n * 4, spot);
    }
    put_u8(out, base + 18, travel.craft);
    put_spot(out, base + 20, &travel.epoch);
    put_u8(out, base + 24, travel.epoch_status);
    put_spot(out, base + 26, &travel.other_craft);
    put_u8(out, base + 30, travel.other_craft_status);
    put_spot(out, base + 32, &travel.dactyl);
    put_u8(out, base + 36, travel.dactyl_status);
    put_u16(out, base + 38, travel.world_of_epoch);
    put_spot(out, base + 40, &travel.air_place);
    for (n, spot) in travel.wings.iter().enumerate() {
        put_spot(out, base + 44 + n * 4, spot);
    }
    put_u8(out, base + 52, travel.song);
    put_u16(out, base + 54, travel.chosen_time);
}

fn get_travel(bytes: &[u8], base: usize) -> WorldTravel {
    let mut walkers = [Spot::default(); 3];
    for (n, spot) in walkers.iter_mut().enumerate() {
        *spot = get_spot(bytes, base + 6 + n * 4);
    }
    let mut wings = [Spot::default(); 2];
    for (n, spot) in wings.iter_mut().enumerate() {
        *spot = get_spot(bytes, base + 44 + n * 4);
    }
    WorldTravel {
        by: get_u8(bytes, base),
        by_before: get_u8(bytes, base + 1),
        guidance: get_u8(bytes, base + 2),
        guidance_before: get_u8(bytes, base + 3),
        place_signs: get_u8(bytes, base + 4),
        walkers,
        craft: get_u8(bytes, base + 18),
        epoch: get_spot(bytes, base + 20),
        epoch_status: get_u8(bytes, base + 24),
        other_craft: get_spot(bytes, base + 26),
        other_craft_status: get_u8(bytes, base + 30),
        dactyl: get_spot(bytes, base + 32),
        dactyl_status: get_u8(bytes, base + 36),
        world_of_epoch: get_u16(bytes, base + 38),
        air_place: get_spot(bytes, base + 40),
        wings,
        song: get_u8(bytes, base + 52),
        chosen_time: get_u16(bytes, base + 54),
    }
}

/// A `Game` in the bytes of its `SavedGame` record (`SavedGame.game`).
#[must_use]
pub fn game_to_bytes(game: &Game) -> [u8; GAME_BYTES] {
    let mut out = [0u8; GAME_BYTES];
    put_bytes(&mut out, 0, &game.bag_items);
    put_bytes(&mut out, 256, &game.bag_counts);
    for (n, character) in game.characters.iter().enumerate() {
        put_character(&mut out, 512 + n * CHARACTER_BYTES, character);
    }
    put_bytes(&mut out, 988, &game.techniques_counted);
    put_bytes(&mut out, 995, &game.techniques);
    put_bytes(&mut out, 1032, &game.accessories_worn);
    put_bytes(&mut out, 1037, &game.march);
    put_settings(&mut out, 1046, &game.settings);
    put_u16(&mut out, 1074, game.times_saved);
    put_u8(&mut out, 1076, game.rounds_finished);
    put_u8(&mut out, 1077, u8::from(game.begun));
    put_u8(&mut out, 1078, game.number_begun);
    put_u8(&mut out, 1079, game.song);
    put_u8(&mut out, 1080, game.joined);
    for (n, name) in game.names.iter().enumerate() {
        put_bytes(&mut out, 1081 + n * NAME_LETTERS, name);
    }
    put_u32(&mut out, 1132, game.money);
    put_kept_cursors(&mut out, 1136, &game.kept_cursors);
    put_play_time(&mut out, 1166, &game.time);
    put_arrival(&mut out, 1174, &game.arrival);
    put_arrival(&mut out, 1180, &game.left);
    put_arrival(&mut out, 1186, &game.entered);
    put_travel(&mut out, 1192, &game.travel);
    put_bytes(&mut out, 1248, &game.story);
    put_u8(&mut out, 1760, u8::from(game.names_japanese));
    for (n, name) in game.other_names.iter().enumerate() {
        put_bytes(&mut out, 1761 + n * NAME_LETTERS, name);
    }
    out
}

/// Reads a `Game` from the bytes of its `SavedGame` record.
#[must_use]
pub fn bytes_to_game(bytes: &[u8]) -> Option<Game> {
    if bytes.len() != GAME_BYTES {
        return None;
    }
    let mut game = Game::default();
    if let Some(slice) = bytes.get(0..256) {
        game.bag_items.copy_from_slice(slice);
    }
    if let Some(slice) = bytes.get(256..512) {
        game.bag_counts.copy_from_slice(slice);
    }
    for (n, character) in game.characters.iter_mut().enumerate() {
        *character = get_character(bytes, 512 + n * CHARACTER_BYTES);
    }
    if let Some(slice) = bytes.get(988..995) {
        game.techniques_counted.copy_from_slice(slice);
    }
    if let Some(slice) = bytes.get(995..1032) {
        game.techniques.copy_from_slice(slice);
    }
    if let Some(slice) = bytes.get(1032..1037) {
        game.accessories_worn.copy_from_slice(slice);
    }
    if let Some(slice) = bytes.get(1037..1046) {
        game.march.copy_from_slice(slice);
    }
    game.settings = get_settings(bytes, 1046);
    game.times_saved = get_u16(bytes, 1074);
    game.rounds_finished = get_u8(bytes, 1076);
    game.begun = get_u8(bytes, 1077) != 0;
    game.number_begun = get_u8(bytes, 1078);
    game.song = get_u8(bytes, 1079);
    game.joined = get_u8(bytes, 1080);
    for (n, name) in game.names.iter_mut().enumerate() {
        if let Some(slice) = bytes.get(1081 + n * NAME_LETTERS..1081 + (n + 1) * NAME_LETTERS) {
            name.copy_from_slice(slice);
        }
    }
    game.money = get_u32(bytes, 1132);
    game.kept_cursors = get_kept_cursors(bytes, 1136);
    game.time = get_play_time(bytes, 1166);
    game.arrival = get_arrival(bytes, 1174);
    game.left = get_arrival(bytes, 1180);
    game.entered = get_arrival(bytes, 1186);
    game.travel = get_travel(bytes, 1192);
    if let Some(slice) = bytes.get(1248..1760) {
        game.story.copy_from_slice(slice);
    }
    game.names_japanese = get_u8(bytes, 1760) != 0;
    for (n, name) in game.other_names.iter_mut().enumerate() {
        if let Some(slice) = bytes.get(1761 + n * NAME_LETTERS..1761 + (n + 1) * NAME_LETTERS) {
            name.copy_from_slice(slice);
        }
    }
    Some(game)
}

/// `MenuSaveSum`: makes one number of a saved game's bytes, that tells a good
/// one from a bad one.
#[must_use]
pub fn menu_save_sum(of: &Game) -> u32 {
    let bytes = game_to_bytes(of);
    sum_bytes(&bytes)
}

fn sum_bytes(bytes: &[u8]) -> u32 {
    const PRIME: u32 = 16_777_619;
    let mut sum = 2_166_136_261u32;
    for &byte in bytes {
        sum = (sum ^ u32::from(byte)).wrapping_mul(PRIME);
    }
    sum
}

/// Makes the bytes of a `SavedGame` record.
#[must_use]
pub fn saved_game_to_bytes(game: &Game) -> [u8; SAVED_GAME_BYTES] {
    let game_bytes = game_to_bytes(game);
    let mut out = [0u8; SAVED_GAME_BYTES];
    put_u32(&mut out, 0, FILE_VERSION);
    put_u32(&mut out, 4, GAME_BYTES as u32);
    put_u32(&mut out, 8, sum_bytes(&game_bytes));
    put_bytes(&mut out, 12, &game_bytes);
    out
}

fn state_of_file(bytes: &[u8], bytes_read: i32) -> SavedState {
    if bytes_read <= 0 {
        return SavedState::Never;
    }
    let read = usize::try_from(bytes_read).unwrap_or(0);
    let Some(game_bytes) = bytes.get(12..SAVED_GAME_BYTES) else {
        return SavedState::Spoiled;
    };
    if read != SAVED_GAME_BYTES
        || bytes.len() != SAVED_GAME_BYTES
        || get_u32(bytes, 0) != FILE_VERSION
        || get_u32(bytes, 4) != GAME_BYTES as u32
        || get_u32(bytes, 8) != sum_bytes(game_bytes)
    {
        return SavedState::Spoiled;
    }
    SavedState::Good
}

fn common_check(new_game_plus: bool, rounds: u8, last_place: u8) -> u8 {
    !(u8::from(new_game_plus) ^ rounds ^ last_place)
}

/// Reads the three files and `common.sav` once, and keeps what they hold.
pub fn read_files(
    state: &mut MenuSaveFilesState,
    text: &mut MenuTextState,
    store: &mut dyn SaveFileStore,
) {
    if state.files_read {
        return;
    }
    state.files_read = true;
    state.saved = std::array::from_fn(|_| Game::default());
    for place in 0..SAVED_PLACES {
        let mut buffer = [0u8; SAVED_GAME_BYTES];
        let bytes_read = store.read(GAME_FILES[place], &mut buffer);
        state.states[place] = state_of_file(&buffer, bytes_read);
        if state.states[place] == SavedState::Good
            && let Some(game) = bytes_to_game(&buffer[12..SAVED_GAME_BYTES])
        {
            state.saved[place] = game;
        }
    }
    text.saved_new_game_plus = false;
    text.saved_rounds = 0;
    text.saved_last_place = NO_SAVED_PLACE;
    let mut common = [0u8; SAVED_COMMON_BYTES];
    let read = store.read(COMMON_FILE, &mut common);
    if read == SAVED_COMMON_BYTES as i32
        && get_u32(&common, 0) == COMMON_VERSION
        && get_u8(&common, 7)
            == common_check(
                get_u8(&common, 4) != 0,
                get_u8(&common, 5),
                get_u8(&common, 6),
            )
    {
        text.saved_new_game_plus = get_u8(&common, 4) != 0;
        text.saved_rounds = get_u8(&common, 5);
        let last_place = get_u8(&common, 6);
        text.saved_last_place = if usize::from(last_place) < SAVED_PLACES {
            last_place
        } else {
            NO_SAVED_PLACE
        };
    }
}

/// `saved_games_read_again`: after a quick save, the files have what is true
/// now.
pub fn saved_games_read_again(
    state: &mut MenuSaveFilesState,
    text: &mut MenuTextState,
    store: &mut dyn SaveFileStore,
) {
    state.files_read = false;
    read_files(state, text, store);
}

/// `saved_common_write`: writes the few bytes kept beside the saved games.
pub fn saved_common_write(
    state: &mut MenuSaveFilesState,
    text: &MenuTextState,
    store: &mut dyn SaveFileStore,
) {
    state.files_read = true;
    let mut common = [0u8; SAVED_COMMON_BYTES];
    put_u32(&mut common, 0, COMMON_VERSION);
    put_u8(&mut common, 4, u8::from(text.saved_new_game_plus));
    put_u8(&mut common, 5, text.saved_rounds);
    put_u8(&mut common, 6, text.saved_last_place);
    put_u8(
        &mut common,
        7,
        common_check(
            text.saved_new_game_plus,
            text.saved_rounds,
            text.saved_last_place,
        ),
    );
    let _ = store.write(COMMON_FILE, &common);
}

/// `MenuSaveCheck`: tells whether a place has a saved game, and whether that
/// is whole.
pub fn menu_save_check(
    state: &mut MenuSaveFilesState,
    text: &mut MenuTextState,
    store: &mut dyn SaveFileStore,
    place: u8,
) -> SavedState {
    read_files(state, text, store);
    state
        .states
        .get(usize::from(place))
        .copied()
        .unwrap_or(SavedState::Never)
}

/// `MenuSaveWrite`: saves the game in a place, and notes that place as the
/// last one used.
pub fn menu_save_write(
    state: &mut MenuSaveFilesState,
    text: &mut MenuTextState,
    game: &mut Game,
    store: &mut dyn SaveFileStore,
    place: u8,
) -> bool {
    let index = usize::from(place);
    if index >= SAVED_PLACES {
        return false;
    }
    read_files(state, text, store);
    let mut file_game = game.clone();
    if file_game.times_saved < FIGHTER_MARK_SAVES {
        file_game.times_saved = file_game.times_saved.saturating_add(1);
    }
    let bytes = saved_game_to_bytes(&file_game);
    if !store.write(GAME_FILES[index], &bytes) {
        return false;
    }
    game.times_saved = file_game.times_saved;
    state.saved[index] = file_game;
    state.states[index] = SavedState::Good;
    text.last_saved_place = place;
    text.saved_last_place = place;
    if text.saved_rounds == game.rounds_finished {
        text.saved_rounds = text.saved_rounds.wrapping_add(1);
    }
    saved_common_write(state, text, store);
    true
}

/// `MenuSaveRead`: loads the saved game of a place. Its names are in the
/// present language afterwards.
pub fn menu_save_read(
    state: &mut MenuSaveFilesState,
    text: &mut MenuTextState,
    game: &mut Game,
    language: &LanguageState,
    first_names: &[[u8; NAME_LETTERS]; NAMES],
    store: &mut dyn SaveFileStore,
    place: u8,
) {
    let index = usize::from(place);
    if index >= SAVED_PLACES {
        return;
    }
    read_files(state, text, store);
    let mut loaded = state.saved[index].clone();
    language_names_fit(language, &mut loaded, first_names);
    *game = loaded;
    text.last_saved_place = place;
}

/// `MenuSaveDelete`: takes a saved game away.
pub fn menu_save_delete(
    state: &mut MenuSaveFilesState,
    text: &mut MenuTextState,
    store: &mut dyn SaveFileStore,
    place: u8,
) {
    let index = usize::from(place);
    if index >= SAVED_PLACES {
        return;
    }
    read_files(state, text, store);
    store.delete(GAME_FILES[index]);
    state.saved[index] = Game::default();
    state.states[index] = SavedState::Never;
}

fn put_on_first_gear(
    game: &mut Game,
    text: &mut MenuTextState,
    screen_colours: &mut [u16; 256],
    start_characters: &[Character],
    host: &mut dyn FieldJobsHost,
) {
    const ORDER: [ItemClass; 4] = [
        ItemClass::Weapon,
        ItemClass::Accessory,
        ItemClass::Armour,
        ItemClass::Helmet,
    ];
    const AYLA: u8 = 5;
    for character in (0..CHARACTERS as u8).rev() {
        let Some(first) = start_characters.get(usize::from(character)) else {
            continue;
        };
        let from = usize::from(character == AYLA);
        for &class in ORDER.iter().skip(from) {
            let item = worn_item(first, class);
            if item != 0 {
                menu_equip_for_field(game, text, screen_colours, item, character, host);
            }
        }
    }
}

/// `MenuSaveReadNewGame`: takes a finished game's things for a new game that
/// begins with them.
#[allow(clippy::too_many_arguments)]
pub fn menu_save_read_new_game(
    state: &mut MenuSaveFilesState,
    text: &mut MenuTextState,
    screen_colours: &mut [u16; 256],
    game: &mut Game,
    language: &LanguageState,
    first_names: &[[u8; NAME_LETTERS]; NAMES],
    start_characters: &[Character],
    item_facts: &[ItemFacts],
    host: &mut dyn FieldJobsHost,
    store: &mut dyn SaveFileStore,
    place: u8,
) {
    let index = usize::from(place);
    if index >= SAVED_PLACES {
        return;
    }
    read_files(state, text, store);
    let from = state.saved[index].clone();
    game.bag_items = from.bag_items;
    game.bag_counts = from.bag_counts;
    game.characters = from.characters;
    game.techniques_counted = from.techniques_counted;
    game.techniques = from.techniques;
    game.accessories_worn = from.accessories_worn;
    game.names = from.names;
    game.other_names = from.other_names;
    game.names_japanese = from.names_japanese;
    language_names_fit(language, game, first_names);
    game.money = from.money;
    if let (Some(to), Some(taught)) = (
        game.story.get_mut(story_byte::MAGIC_TAUGHT),
        from.story.get(story_byte::MAGIC_TAUGHT),
    ) {
        *to = *taught;
    }
    put_on_first_gear(game, text, screen_colours, start_characters, host);
    menu_fill_hit_points(game, text, screen_colours, host);
    menu_fill_magic_points(game, text, screen_colours, host);
    for place_in_bag in 0..ITEMS {
        let item = game.bag_items[place_in_bag];
        if usize::from(item) < ITEMS
            && item_facts
                .get(usize::from(item))
                .is_some_and(|facts| facts.flags & ITEM_OF_THE_STORY != 0)
        {
            game.bag_items[place_in_bag] = 0;
            game.bag_counts[place_in_bag] = 0;
        }
    }
    if let Some(song) = game.story.get_mut(story_byte::SONG_FLAGS) {
        *song = SONG_FLAGS_VALUE;
    }
}

/// `MenuSavedGameThere`: whether a place has a good saved game.
pub fn menu_saved_game_there(
    state: &mut MenuSaveFilesState,
    text: &mut MenuTextState,
    store: &mut dyn SaveFileStore,
    place: u8,
) -> bool {
    usize::from(place) < SAVED_PLACES
        && menu_save_check(state, text, store, place) == SavedState::Good
}

/// `MenuSavedGame`: the saved game of a place, with its names in the present
/// language.
pub fn menu_saved_game<'a>(
    state: &'a mut MenuSaveFilesState,
    text: &mut MenuTextState,
    language: &LanguageState,
    first_names: &[[u8; NAME_LETTERS]; NAMES],
    store: &mut dyn SaveFileStore,
    place: u8,
) -> Option<&'a Game> {
    let index = usize::from(place);
    if index >= SAVED_PLACES {
        return None;
    }
    read_files(state, text, store);
    if state.states.get(index).copied() != Some(SavedState::Good) {
        return None;
    }
    let game = state.saved.get_mut(index)?;
    language_names_fit(language, game, first_names);
    Some(game)
}

const _: () = {
    let _ = (MARCHERS, STORY_BYTES, TECH_GROUPS);
};

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    #[derive(Default)]
    struct MemoryStore {
        files: HashMap<String, Vec<u8>>,
    }
    impl SaveFileStore for MemoryStore {
        fn read(&mut self, name: &str, buffer: &mut [u8]) -> i32 {
            let Some(file) = self.files.get(name) else {
                return -1;
            };
            let count = file.len().min(buffer.len());
            buffer[..count].copy_from_slice(&file[..count]);
            count as i32
        }
        fn write(&mut self, name: &str, data: &[u8]) -> bool {
            self.files.insert(name.to_string(), data.to_vec());
            true
        }
        fn delete(&mut self, name: &str) {
            self.files.remove(name);
        }
    }

    struct Host;
    impl FieldJobsHost for Host {
        fn menu_save_check(&mut self, _text: &mut MenuTextState, _place: u8) -> u8 {
            SavedState::Never as u8
        }
        fn saved_common_write(&mut self, _text: &MenuTextState) {}
        fn menu_update_party(
            &mut self,
            _game: &mut Game,
            _text: &mut MenuTextState,
            _screen: &mut [u16; 256],
        ) {}
    }

    fn filled_game() -> Game {
        let mut game = Game::default();
        game.bag_items[3] = 7;
        game.bag_counts[3] = 2;
        game.characters[1] = Character {
            number: 1,
            marks: 2,
            hp: 123,
            hp_most: 234,
            mp: 45,
            mp_most: 67,
            abilities: Abilities {
                power: 1,
                stamina: 2,
                speed: 3,
                magic: 4,
                accuracy: 5,
                evasion: 6,
                magic_defence: 7,
            },
            level: 8,
            experience: 90_000,
            technique_points: 4321,
            kind_bits: 11,
            enemy_kind: 12,
            own_attack: 13,
            states: [1, 2, 3, 4, 5],
            guards: [6, 7, 8],
            gear_states: [9, 10],
            helmet: 11,
            armour: 12,
            weapon: 13,
            accessory: 14,
            experience_wanted: 15,
            points_wanted: 16,
            raised: Abilities {
                power: 21,
                ..Abilities::default()
            },
            with_gear: Abilities {
                magic_defence: 22,
                ..Abilities::default()
            },
            attack: 23,
            defence: 24,
            hp_most_with_gear: 25,
        };
        game.techniques_counted[2] = 3;
        game.techniques[4] = 0x80;
        game.accessories_worn[1] = 0x80;
        game.march[0] = 0;
        game.march[1] = 0x80;
        game.settings = Settings {
            battle_speed: 5,
            mono: true,
            own_buttons: true,
            window_design: 2,
            buttons: [1, 2, 3, 4, 5, 6, 7, 8],
            own_layout: [8, 7, 6, 5, 4, 3, 2, 1],
            ..Settings::default()
        };
        game.times_saved = 42;
        game.rounds_finished = 3;
        game.begun = true;
        game.number_begun = 99;
        game.song = 4;
        game.joined = 0x81;
        game.names[0] = *b"Crono\0";
        game.other_names[0] = *b"Krono\0";
        game.money = 123_456;
        game.kept_cursors.of_character[2] = [1, 2, 3, 4];
        game.kept_cursors.item_top = 7;
        game.time = PlayTime {
            frames: 59,
            seconds: 58,
            minute_ones: 7,
            minute_tens: 6,
            hour_ones: 5,
            hour_tens: 4,
            past_hundred_hours: true,
        };
        game.arrival = Arrival {
            place: 0x123,
            x: 4,
            y: 5,
            facing: 6,
        };
        game.left.place = 7;
        game.entered.facing = 3;
        game.travel = WorldTravel {
            by: 1,
            by_before: 2,
            guidance: 3,
            guidance_before: 4,
            place_signs: 5,
            walkers: [Spot { x: 1, y: 2 }, Spot { x: 3, y: 4 }, Spot { x: 5, y: 6 }],
            craft: 7,
            epoch: Spot { x: 8, y: 9 },
            epoch_status: 10,
            other_craft: Spot { x: 11, y: 12 },
            other_craft_status: 13,
            dactyl: Spot { x: 14, y: 15 },
            dactyl_status: 16,
            world_of_epoch: 17,
            air_place: Spot { x: 18, y: 19 },
            wings: [Spot { x: 20, y: 21 }, Spot { x: 22, y: 23 }],
            song: 24,
            chosen_time: 25,
        };
        game.story[story_byte::PROGRESS] = 9;
        game.names_japanese = true;
        game
    }

    #[test]
    fn game_bytes_match_the_c_record_layout_and_round_trip() {
        let game = filled_game();
        let bytes = game_to_bytes(&game);
        assert_eq!(bytes.len(), 1812);
        assert_eq!(game_to_bytes(&Game::default()).len(), 1812);
        let back = bytes_to_game(&bytes);
        assert!(back.is_some());
        let Some(back) = back else {
            return;
        };
        assert_eq!(back, game);
        assert_eq!(bytes[1046], 5);
        assert_eq!(bytes[1074], 42);
        assert_eq!(bytes[1132], 123_456u32 as u8);
        assert_eq!(save_file_size(), 1824);
    }

    fn save_file_size() -> usize {
        saved_game_to_bytes(&Game::default()).len()
    }

    #[test]
    fn save_write_check_read_common_and_delete_work() {
        let mut state = MenuSaveFilesState::default();
        let mut text = MenuTextState::default();
        let mut store = MemoryStore::default();
        let mut game = filled_game();
        assert_eq!(
            menu_save_check(&mut state, &mut text, &mut store, 0),
            SavedState::Never
        );
        text.saved_rounds = 3;
        assert!(menu_save_write(
            &mut state,
            &mut text,
            &mut game,
            &mut store,
            1
        ));
        assert_eq!(game.times_saved, 43);
        assert_eq!(text.last_saved_place, 1);
        assert_eq!(text.saved_rounds, 4);
        assert_eq!(
            menu_save_check(&mut state, &mut text, &mut store, 1),
            SavedState::Good
        );
        assert_eq!(
            menu_save_check(&mut state, &mut text, &mut store, 0),
            SavedState::Never
        );
        let mut loaded = Game::default();
        let language = LanguageState::default();
        let first_names = [[0u8; NAME_LETTERS]; NAMES];
        menu_save_read(
            &mut state,
            &mut text,
            &mut loaded,
            &language,
            &first_names,
            &mut store,
            1,
        );
        assert_eq!(loaded.money, 123_456);
        assert_eq!(loaded.characters[1].hp, 123);

        let name = GAME_FILES[1];
        if let Some(file) = store.files.get_mut(name) {
            file[12 + 1132] ^= 0xFF;
        }
        let mut reread = MenuSaveFilesState::default();
        assert_eq!(
            menu_save_check(&mut reread, &mut text, &mut store, 1),
            SavedState::Spoiled
        );
        menu_save_delete(&mut state, &mut text, &mut store, 1);
        assert!(!store.files.contains_key(name));
    }


    #[test]
    fn read_new_game_brings_party_gear_items_and_flags() {
        let mut state = MenuSaveFilesState::default();
        let mut text = MenuTextState::default();
        let mut store = MemoryStore::default();
        let mut saved = Game {
            money: 500,
            ..Game::default()
        };
        saved.names[0] = *b"Hero\0\0";
        saved.story[story_byte::MAGIC_TAUGHT] = 0x55;
        saved.bag_items[0] = 0x06;
        saved.bag_counts[0] = 1;
        saved.bag_items[1] = 0x05;
        saved.bag_counts[1] = 1;
        saved.bag_items[0xF2] = 0x07;
        saved.bag_counts[0xF2] = 1;
        saved.characters[0].weapon = 0x01;
        assert!(menu_save_write(
            &mut state,
            &mut text,
            &mut saved,
            &mut store,
            0
        ));
        let mut start = vec![Character::default(); CHARACTERS];
        start[0].weapon = 0x02;
        start[0].armour = 0x5A;
        let mut facts = vec![ItemFacts::default(); ITEMS];
        facts[0x06].flags = ITEM_OF_THE_STORY;
        facts[0x07].flags = ITEM_OF_THE_STORY;
        let language = LanguageState::default();
        let first_names = [[0u8; NAME_LETTERS]; NAMES];
        let mut game = Game::default();
        let mut host = Host;
        let mut screen = [0u16; 256];
        menu_save_read_new_game(
            &mut state,
            &mut text,
            &mut screen,
            &mut game,
            &language,
            &first_names,
            &start,
            &facts,
            &mut host,
            &mut store,
            0,
        );
        assert_eq!(game.money, 500);
        assert_eq!(game.characters[0].weapon, 0x02);
        assert_eq!(game.cash_in_bag(0x01), 1);
        assert_eq!(game.cash_in_bag(0x06), 0);
        // The original only clears story items from the first 242 places.
        assert_eq!(game.cash_in_bag(0x07), 1);
        assert_eq!(game.story[story_byte::MAGIC_TAUGHT], 0x55);
        assert_eq!(game.story[story_byte::SONG_FLAGS], SONG_FLAGS_VALUE);
    }

    trait BagTest {
        fn cash_in_bag(&self, item: u8) -> u8;
    }
    impl BagTest for Game {
        fn cash_in_bag(&self, item: u8) -> u8 {
            let mut count = 0u8;
            for n in 0..crate::system::game::BAG_PLACES {
                if self.bag_items[n] == item {
                    count = self.bag_counts[n];
                }
            }
            count
        }
    }
}
