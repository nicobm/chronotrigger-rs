//! The game that is played (`native/ct/src/system/game.h`): the saved game
//! and the few things the parts of the game hand to each other beside it.

use super::types::Language;

pub const CHARACTERS: usize = 7;
pub const NAMES: usize = 8;
pub const NAME_LETTERS: usize = 6;
pub const PARTY: usize = 3;
pub const MARCHERS: usize = 9;
pub const BAG_PLACES: usize = 256;
pub const NOBODY: u8 = 0x80;
pub const TECH_GROUPS: usize = 37;
pub const STORY_BYTES: usize = 512;
pub const MOST_MONEY: u32 = 9_999_999;
pub const SAVED_PLACES: usize = 3;
pub const NO_SAVED_PLACE: u8 = 0xFF;
pub const FIRST_WORLD: u16 = 0x1F0;
pub const WORLDS_END: u16 = 0x1FF;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum CharacterNumber {
    #[default]
    Crono = 0,
    Marle = 1,
    Lucca = 2,
    Robo = 3,
    Frog = 4,
    Ayla = 5,
    Magus = 6,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Abilities {
    pub power: u8,
    pub stamina: u8,
    pub speed: u8,
    pub magic: u8,
    pub accuracy: u8,
    pub evasion: u8,
    pub magic_defence: u8,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Character {
    pub number: u8,
    pub marks: u8,
    pub hp: u16,
    pub hp_most: u16,
    pub mp: u16,
    pub mp_most: u16,
    pub abilities: Abilities,
    pub level: u8,
    pub experience: u32,
    pub technique_points: u32,
    pub kind_bits: u8,
    pub enemy_kind: u8,
    pub own_attack: u8,
    pub states: [u8; 5],
    pub guards: [u8; 3],
    pub gear_states: [u8; 2],
    pub helmet: u8,
    pub armour: u8,
    pub weapon: u8,
    pub accessory: u8,
    pub experience_wanted: u16,
    pub points_wanted: u16,
    pub raised: Abilities,
    pub with_gear: Abilities,
    pub attack: u8,
    pub defence: u8,
    pub hp_most_with_gear: u16,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Settings {
    pub battle_speed: u8,
    pub mono: bool,
    pub own_buttons: bool,
    pub menu_cursor_kept: bool,
    pub active_mode: bool,
    pub help_window: bool,
    pub window_design: u8,
    pub message_speed: u8,
    pub command_cursor_kept: bool,
    pub list_cursors_kept: bool,
    pub gauge_form: u8,
    pub buttons: [u8; 8],
    pub own_layout: [u8; 8],
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PlayTime {
    pub frames: u8,
    pub seconds: u8,
    pub minute_ones: u8,
    pub minute_tens: u8,
    pub hour_ones: u8,
    pub hour_tens: u8,
    pub past_hundred_hours: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Arrival {
    pub place: u16,
    pub x: u8,
    pub y: u8,
    pub facing: u8,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Spot {
    pub x: u16,
    pub y: u16,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct WorldTravel {
    pub by: u8,
    pub by_before: u8,
    pub guidance: u8,
    pub guidance_before: u8,
    pub place_signs: u8,
    pub walkers: [Spot; PARTY],
    pub craft: u8,
    pub epoch: Spot,
    pub epoch_status: u8,
    pub other_craft: Spot,
    pub other_craft_status: u8,
    pub dactyl: Spot,
    pub dactyl_status: u8,
    pub world_of_epoch: u16,
    pub air_place: Spot,
    pub wings: [Spot; PARTY - 1],
    pub song: u8,
    pub chosen_time: u16,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct KeptCursors {
    pub of_character: [[u8; 4]; CHARACTERS],
    pub item_top: u8,
    pub item_row: u8,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Game {
    pub bag_items: [u8; BAG_PLACES],
    pub bag_counts: [u8; BAG_PLACES],
    pub characters: [Character; CHARACTERS],
    pub techniques_counted: [u8; CHARACTERS],
    pub techniques: [u8; TECH_GROUPS],
    pub accessories_worn: [u8; 5],
    pub march: [u8; MARCHERS],
    pub settings: Settings,
    pub times_saved: u16,
    pub rounds_finished: u8,
    pub begun: bool,
    pub number_begun: u8,
    pub song: u8,
    pub joined: u8,
    pub names: [[u8; NAME_LETTERS]; NAMES],
    pub money: u32,
    pub kept_cursors: KeptCursors,
    pub time: PlayTime,
    pub arrival: Arrival,
    pub left: Arrival,
    pub entered: Arrival,
    pub travel: WorldTravel,
    pub story: [u8; STORY_BYTES],
    pub names_japanese: bool,
    pub other_names: [[u8; NAME_LETTERS]; NAMES],
}

impl Default for Game {
    fn default() -> Self {
        Self {
            bag_items: [0; BAG_PLACES],
            bag_counts: [0; BAG_PLACES],
            characters: std::array::from_fn(|_| Character::default()),
            techniques_counted: [0; CHARACTERS],
            techniques: [0; TECH_GROUPS],
            accessories_worn: [0; 5],
            march: [0; MARCHERS],
            settings: Settings::default(),
            times_saved: 0,
            rounds_finished: 0,
            begun: false,
            number_begun: 0,
            song: 0,
            joined: 0,
            names: [[0; NAME_LETTERS]; NAMES],
            money: 0,
            kept_cursors: KeptCursors::default(),
            time: PlayTime::default(),
            arrival: Arrival::default(),
            left: Arrival::default(),
            entered: Arrival::default(),
            travel: WorldTravel::default(),
            story: [0; STORY_BYTES],
            names_japanese: false,
            other_names: [[0; NAME_LETTERS]; NAMES],
        }
    }
}

impl Game {
    #[must_use]
    pub fn story_word(&self, at: usize) -> u16 {
        match (self.story.get(at), self.story.get(at + 1)) {
            (Some(low), Some(high)) => u16::from(*low) | (u16::from(*high) << 8),
            _ => 0,
        }
    }

    pub fn set_story_word(&mut self, at: usize, value: u16) {
        if let Some(low) = self.story.get_mut(at) {
            *low = value as u8;
        }
        if let Some(high) = self.story.get_mut(at + 1) {
            *high = (value >> 8) as u8;
        }
    }

    #[must_use]
    pub fn names_japanese_language(&self) -> Language {
        if self.names_japanese {
            Language::Japanese
        } else {
            Language::English
        }
    }
}

/// Where the party or an enemy stands for a battle (`BattlePlace`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct BattlePlace {
    pub column: u8,
    pub row: u8,
    pub dot_x: u8,
    pub dot_y: u8,
    pub pose: u8,
}

pub const BATTLE_ENEMIES: usize = 8;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct BattleEnemyPlace {
    pub place: BattlePlace,
    pub there: bool,
    pub kind: u8,
    pub flags: u8,
    pub size: u8,
    pub stays: bool,
    pub kept_back: bool,
    pub palette: u8,
    pub picture_set: u8,
    pub colours: u16,
    pub seen: bool,
    pub remains: bool,
}

pub const BATTLE_PARTY_STAYS_APART: u8 = 0x80;
pub const BATTLE_MUSIC_PLAYS_ON: u8 = 0x40;
pub const BATTLE_MAY_BE_LOST: u8 = 0x20;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum BattleResult {
    #[default]
    Won = 0,
    Lost = 1,
    BrokenOff = 2,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BattleRequest {
    pub setup: u8,
    pub options: u8,
    pub scene_marks: u8,
    pub fixed_orders: u8,
    pub no_spoils: bool,
    pub party: [BattlePlace; PARTY],
    pub enemies: [BattleEnemyPlace; BATTLE_ENEMIES],
    pub walls: [[[u8; 16]; 16]; 2],
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SceneRequest {
    pub number: u16,
    pub without_sound: bool,
    pub music: u8,
}

/// `member_of`: the character at a marching place.
#[must_use]
pub fn member_of(game: &Game, place: usize) -> Option<&Character> {
    let index = usize::from(*game.march.get(place)? & 7);
    game.characters.get(index)
}

/// `member_there`: whether someone stands at that marching place (bit 7 set means nobody).
#[must_use]
pub fn member_there(game: &Game, place: usize) -> bool {
    game.march
        .get(place)
        .is_some_and(|slot| (slot & NOBODY) == 0)
}

/// `play_time_goes_on` (`menu/frame_interrupt.c`): one frame of the
/// playing clock, digit by digit, unless stopped.
pub fn play_time_goes_on(game: &mut Game, stopped: bool) {
    const LIMITS: [u8; 6] = [60, 60, 10, 6, 10, 10];
    if stopped {
        return;
    }
    let counters: [&mut u8; 6] = [
        &mut game.time.frames,
        &mut game.time.seconds,
        &mut game.time.minute_ones,
        &mut game.time.minute_tens,
        &mut game.time.hour_ones,
        &mut game.time.hour_tens,
    ];
    for (counter, limit) in counters.into_iter().zip(LIMITS) {
        *counter = counter.saturating_add(1);
        if *counter < limit {
            return;
        }
        *counter = 0;
    }
    game.time.past_hundred_hours = true;
}

/// Story byte offsets known to parts other than the event scripts.
pub mod story_byte {
    pub const PROGRESS: usize = 0x000;
    pub const CHESTS: usize = 0x001;
    pub const TITLE_LEFT: usize = 0x060;
    pub const GAME: usize = 0x061;
    pub const FIGHTER_MARKS: usize = 0x0B4;
    pub const FIGHTER_FLAGS: usize = 0x0BA;
    pub const EPOCH_ARRIVAL: usize = 0x0CC;
    pub const EPOCH_SCENE: usize = 0x0CD;
    pub const SHOP_PRICES: usize = 0x1CD;
    pub const PLACE_MARKS: usize = 0x1CE;
    pub const SONG_FLAGS: usize = 0x1CF;
    pub const MEMBERS_WHO_STAY: usize = 0x1DF;
    pub const MAGIC_TAUGHT: usize = 0x1E0;
    pub const BATTLE_RESULT: usize = 0x1EC;
    pub const BATTLE_SONG_OFF: usize = 0x1ED;
    pub const ENEMIES_FALLEN: usize = 0x1EE;
    pub const WORLD_CLOSED: usize = 0x1F4;
    pub const WORLD_SONG: usize = 0x1F5;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn story_words_are_little_endian() {
        let mut game = Game::default();
        game.set_story_word(0x061, 0x1234);
        assert_eq!(game.story[0x061], 0x34);
        assert_eq!(game.story[0x062], 0x12);
        assert_eq!(game.story_word(0x061), 0x1234);
    }

    #[test]
    fn default_game_is_empty() {
        let game = Game::default();
        assert_eq!(game.money, 0);
        assert_eq!(game.names.len(), NAMES);
        assert_eq!(game.characters.len(), CHARACTERS);
        assert_eq!(game.story.len(), STORY_BYTES);
    }

    #[test]
    fn playing_clock_counts_frames_seconds_minutes_and_hours() {
        let mut game = Game::default();
        game.time.frames = 59;
        game.time.seconds = 59;
        play_time_goes_on(&mut game, false);
        assert_eq!(game.time.frames, 0);
        assert_eq!(game.time.seconds, 0);
        assert_eq!(game.time.minute_ones, 1);
        play_time_goes_on(&mut game, true);
        assert_eq!(game.time.frames, 0);
        game.time.hour_tens = 9;
        game.time.hour_ones = 9;
        game.time.minute_tens = 5;
        game.time.minute_ones = 9;
        game.time.seconds = 59;
        game.time.frames = 59;
        play_time_goes_on(&mut game, false);
        assert!(game.time.past_hundred_hours);
    }

    #[test]
    fn member_helpers_follow_march_slots() {
        let mut game = Game::default();
        game.march[0] = 2;
        game.march[1] = 5 | NOBODY;
        assert!(member_there(&game, 0));
        assert!(!member_there(&game, 1));
        assert_eq!(member_of(&game, 0), Some(&game.characters[2]));
        assert_eq!(member_of(&game, 1), Some(&game.characters[5]));
    }
}
