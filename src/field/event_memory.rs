//! `event_memory.c`: the scripts' way to the game's own state: event commands
//! that read and write any of it, and the one that copies a block out of the
//! script itself.

use crate::data::tables::field::{EventMemory, MOVING_TILE_STEPS, MOVING_TILES};
use crate::field::event_values::FieldMemoryHost;
use crate::field::sprite_palettes::{field_colour_meant, field_colour_set};
use crate::field::tile_animation::MovingTileState;
use crate::field::{
    event_byte, event_go_on, event_variable, event_variable_mut, event_word, field_mixing_byte,
    field_mixing_of, EventNext, FieldMap, FieldState, WalkStep, FIELD_OBJECTS, LAYER_2, LAYER_3,
    MOVING_COLOURS,
};
use crate::sound::{SOUND_FULL, SoundEffectSet};
use crate::state::SceneResult;
use crate::system::game::{
    BattleRequest, CHARACTERS, Game, MARCHERS, NAME_LETTERS, NAMES, PARTY, STORY_BYTES, TECH_GROUPS,
};
use crate::system::types::LanguageState;
use crate::system::language::language_names_begin;
use crate::world::text::TEXT_INSERTS;

const GONE: u8 = 0x80;
const COLOURS_BYTES: u16 = 512;
const MOVE_BYTES: u16 = 12;

/// What reading and writing the game's memory asks of the sound program.
pub trait FieldMemorySoundHost {
    fn sound_song_mark(&self) -> u8;
    fn sound_want_effect_set(&mut self, set: SoundEffectSet);
}

/// The parts of the game that the memory descriptors reach.
pub struct EventMemoryContext<'a> {
    pub state: &'a mut FieldState,
    pub game: &'a mut Game,
    pub field_map: &'a mut FieldMap,
    pub scene_result: &'a mut SceneResult,
    pub battle_request: &'a mut BattleRequest,
    pub walk_step: &'a mut WalkStep,
    pub moving_tiles: &'a mut [MovingTileState; MOVING_TILES],
    pub screen_colours: &'a mut [u16; 256],
    pub shown_colours: &'a mut [u16; 256],
    pub song_volume: &'a mut u8,
    pub language: &'a LanguageState,
    pub first_names: &'a [[u8; NAME_LETTERS]; NAMES],
    pub sound: &'a mut dyn FieldMemorySoundHost,
}

/// Shared view of the game state for read-only event-memory commands.
/// Unlike [`EventMemoryContext`] it borrows everything immutably, so it can
/// sit beside a mutable field state in the command dispatcher.
pub struct EventMemoryView<'a> {
    pub state: &'a FieldState,
    pub game: &'a Game,
    pub field_map: &'a FieldMap,
    pub scene_result: &'a SceneResult,
    pub battle_request: &'a BattleRequest,
    pub walk_step: &'a WalkStep,
    pub moving_tiles: &'a [MovingTileState; MOVING_TILES],
    pub screen_colours: &'a [u16; 256],
    pub shown_colours: &'a [u16; 256],
    pub song_volume: &'a u8,
    pub sound: &'a dyn FieldMemorySoundHost,
}

fn byte_of(value: u32, byte: u16) -> u8 {
    (value >> (u32::from(byte) * 8)) as u8
}

fn with_byte(value: u32, byte: u16, now: u8) -> u32 {
    let shift = u32::from(byte) * 8;
    (value & !(0xFFu32 << shift)) | (u32::from(now) << shift)
}

fn word_byte(value: u16, byte: u16) -> u8 {
    byte_of(u32::from(value), byte)
}

fn set_word_byte(value: &mut u16, byte: u16, now: u8) {
    *value = with_byte(u32::from(*value), byte, now) as u16;
}

fn record_of(
    which: u16,
    first: u16,
    bytes: u16,
    count: u16,
    records: u16,
    apart: u16,
) -> Option<(usize, usize, usize)> {
    if which < first {
        return None;
    }
    let at = usize::from(which - first);
    let record = at / usize::from(apart);
    let within = at % usize::from(apart);
    if record >= usize::from(records) || within >= usize::from(bytes) * usize::from(count) {
        return None;
    }
    Some((
        record,
        within / usize::from(bytes),
        within % usize::from(bytes),
    ))
}

fn number_in(which: u16, first: u16, bytes: u16, count: u16) -> Option<(usize, usize)> {
    if which < first {
        return None;
    }
    let at = usize::from(which - first);
    if at >= usize::from(bytes) * usize::from(count) {
        return None;
    }
    Some((at / usize::from(bytes), at % usize::from(bytes)))
}

#[derive(Clone, Copy)]
enum CharField {
    Number,
    Marks,
    Hp,
    HpMost,
    Mp,
    MpMost,
    Ability(u8, u8),
    Level,
    Experience,
    TechniquePoints,
    KindBits,
    EnemyKind,
    OwnAttack,
    States,
    Guards,
    GearStates,
    Helmet,
    Armour,
    Weapon,
    Accessory,
    ExperienceWanted,
    PointsWanted,
    Attack,
    Defence,
    HpMostWithGear,
}

#[derive(Clone, Copy)]
struct CharDesc {
    first: u16,
    bytes: u16,
    count: u16,
    field: CharField,
}

const CHAR_DESCS: [CharDesc; 45] = [
    CharDesc { first: 0, bytes: 1, count: 1, field: CharField::Number },
    CharDesc { first: 2, bytes: 1, count: 1, field: CharField::Marks },
    CharDesc { first: 3, bytes: 2, count: 1, field: CharField::Hp },
    CharDesc { first: 5, bytes: 2, count: 1, field: CharField::HpMost },
    CharDesc { first: 7, bytes: 2, count: 1, field: CharField::Mp },
    CharDesc { first: 9, bytes: 2, count: 1, field: CharField::MpMost },
    CharDesc { first: 11, bytes: 1, count: 1, field: CharField::Ability(0, 0) },
    CharDesc { first: 12, bytes: 1, count: 1, field: CharField::Ability(0, 1) },
    CharDesc { first: 13, bytes: 1, count: 1, field: CharField::Ability(0, 2) },
    CharDesc { first: 14, bytes: 1, count: 1, field: CharField::Ability(0, 3) },
    CharDesc { first: 15, bytes: 1, count: 1, field: CharField::Ability(0, 4) },
    CharDesc { first: 16, bytes: 1, count: 1, field: CharField::Ability(0, 5) },
    CharDesc { first: 17, bytes: 1, count: 1, field: CharField::Ability(0, 6) },
    CharDesc { first: 18, bytes: 1, count: 1, field: CharField::Level },
    CharDesc { first: 19, bytes: 3, count: 1, field: CharField::Experience },
    CharDesc { first: 22, bytes: 3, count: 1, field: CharField::TechniquePoints },
    CharDesc { first: 25, bytes: 1, count: 1, field: CharField::KindBits },
    CharDesc { first: 26, bytes: 1, count: 1, field: CharField::EnemyKind },
    CharDesc { first: 27, bytes: 1, count: 1, field: CharField::OwnAttack },
    CharDesc { first: 29, bytes: 1, count: 5, field: CharField::States },
    CharDesc { first: 34, bytes: 1, count: 3, field: CharField::Guards },
    CharDesc { first: 37, bytes: 1, count: 2, field: CharField::GearStates },
    CharDesc { first: 39, bytes: 1, count: 1, field: CharField::Helmet },
    CharDesc { first: 40, bytes: 1, count: 1, field: CharField::Armour },
    CharDesc { first: 41, bytes: 1, count: 1, field: CharField::Weapon },
    CharDesc { first: 42, bytes: 1, count: 1, field: CharField::Accessory },
    CharDesc { first: 43, bytes: 2, count: 1, field: CharField::ExperienceWanted },
    CharDesc { first: 45, bytes: 2, count: 1, field: CharField::PointsWanted },
    CharDesc { first: 47, bytes: 1, count: 1, field: CharField::Ability(1, 0) },
    CharDesc { first: 48, bytes: 1, count: 1, field: CharField::Ability(1, 1) },
    CharDesc { first: 49, bytes: 1, count: 1, field: CharField::Ability(1, 2) },
    CharDesc { first: 50, bytes: 1, count: 1, field: CharField::Ability(1, 3) },
    CharDesc { first: 51, bytes: 1, count: 1, field: CharField::Ability(1, 4) },
    CharDesc { first: 52, bytes: 1, count: 1, field: CharField::Ability(1, 5) },
    CharDesc { first: 53, bytes: 1, count: 1, field: CharField::Ability(1, 6) },
    CharDesc { first: 54, bytes: 1, count: 1, field: CharField::Ability(2, 0) },
    CharDesc { first: 55, bytes: 1, count: 1, field: CharField::Ability(2, 1) },
    CharDesc { first: 56, bytes: 1, count: 1, field: CharField::Ability(2, 2) },
    CharDesc { first: 57, bytes: 1, count: 1, field: CharField::Ability(2, 3) },
    CharDesc { first: 58, bytes: 1, count: 1, field: CharField::Ability(2, 4) },
    CharDesc { first: 59, bytes: 1, count: 1, field: CharField::Ability(2, 5) },
    CharDesc { first: 60, bytes: 1, count: 1, field: CharField::Ability(2, 6) },
    CharDesc { first: 61, bytes: 1, count: 1, field: CharField::Attack },
    CharDesc { first: 62, bytes: 1, count: 1, field: CharField::Defence },
    CharDesc { first: 63, bytes: 2, count: 1, field: CharField::HpMostWithGear },
];

struct FoundChar {
    record: usize,
    index: usize,
    byte: usize,
    desc: CharDesc,
}

fn find_char(which: u16) -> Option<FoundChar> {
    for desc in CHAR_DESCS {
        if which < desc.first {
            continue;
        }
        let at = usize::from(which - desc.first);
        let record = at / 80;
        let within = at % 80;
        if record < CHARACTERS && within < usize::from(desc.bytes) * usize::from(desc.count) {
            return Some(FoundChar {
                record,
                index: within / usize::from(desc.bytes),
                byte: within % usize::from(desc.bytes),
                desc,
            });
        }
    }
    None
}

fn read_ability(which: u8, index: usize, bar: &crate::system::game::Abilities) -> u8 {
    match index {
        0 => bar.power,
        1 => bar.stamina,
        2 => bar.speed,
        3 => bar.magic,
        4 => bar.accuracy,
        5 => bar.evasion,
        6 => bar.magic_defence,
        _ => {
            let _ = which;
            0
        }
    }
}

fn write_ability(which: u8, index: usize, bar: &mut crate::system::game::Abilities, value: u8) {
    match index {
        0 => bar.power = value,
        1 => bar.stamina = value,
        2 => bar.speed = value,
        3 => bar.magic = value,
        4 => bar.accuracy = value,
        5 => bar.evasion = value,
        6 => bar.magic_defence = value,
        _ => {}
    }
    let _ = which;
}

fn read_char(
    character: &crate::system::game::Character,
    field: CharField,
    index: usize,
    byte: usize,
) -> u8 {
    match field {
        CharField::Number => character.number,
        CharField::Marks => character.marks,
        CharField::Hp => word_byte(character.hp, byte as u16),
        CharField::HpMost => word_byte(character.hp_most, byte as u16),
        CharField::Mp => word_byte(character.mp, byte as u16),
        CharField::MpMost => word_byte(character.mp_most, byte as u16),
        CharField::Ability(group, ability) => {
            let bar = match group {
                1 => &character.raised,
                2 => &character.with_gear,
                _ => &character.abilities,
            };
            read_ability(group, usize::from(ability), bar)
        }
        CharField::Level => character.level,
        CharField::Experience => byte_of(character.experience, byte as u16),
        CharField::TechniquePoints => byte_of(character.technique_points, byte as u16),
        CharField::KindBits => character.kind_bits,
        CharField::EnemyKind => character.enemy_kind,
        CharField::OwnAttack => character.own_attack,
        CharField::States => character.states.get(index).copied().unwrap_or(0),
        CharField::Guards => character.guards.get(index).copied().unwrap_or(0),
        CharField::GearStates => character.gear_states.get(index).copied().unwrap_or(0),
        CharField::Helmet => character.helmet,
        CharField::Armour => character.armour,
        CharField::Weapon => character.weapon,
        CharField::Accessory => character.accessory,
        CharField::ExperienceWanted => word_byte(character.experience_wanted, byte as u16),
        CharField::PointsWanted => word_byte(character.points_wanted, byte as u16),
        CharField::Attack => character.attack,
        CharField::Defence => character.defence,
        CharField::HpMostWithGear => word_byte(character.hp_most_with_gear, byte as u16),
    }
}

fn write_char(
    character: &mut crate::system::game::Character,
    field: CharField,
    index: usize,
    byte: usize,
    value: u8,
) {
    match field {
        CharField::Number => character.number = value,
        CharField::Marks => character.marks = value,
        CharField::Hp => set_word_byte(&mut character.hp, byte as u16, value),
        CharField::HpMost => set_word_byte(&mut character.hp_most, byte as u16, value),
        CharField::Mp => set_word_byte(&mut character.mp, byte as u16, value),
        CharField::MpMost => set_word_byte(&mut character.mp_most, byte as u16, value),
        CharField::Ability(group, ability) => {
            let bar = match group {
                1 => &mut character.raised,
                2 => &mut character.with_gear,
                _ => &mut character.abilities,
            };
            write_ability(group, usize::from(ability), bar, value);
        }
        CharField::Level => character.level = value,
        CharField::Experience => {
            character.experience = with_byte(character.experience, byte as u16, value);
        }
        CharField::TechniquePoints => {
            character.technique_points = with_byte(character.technique_points, byte as u16, value);
        }
        CharField::KindBits => character.kind_bits = value,
        CharField::EnemyKind => character.enemy_kind = value,
        CharField::OwnAttack => character.own_attack = value,
        CharField::States => {
            if let Some(slot) = character.states.get_mut(index) {
                *slot = value;
            }
        }
        CharField::Guards => {
            if let Some(slot) = character.guards.get_mut(index) {
                *slot = value;
            }
        }
        CharField::GearStates => {
            if let Some(slot) = character.gear_states.get_mut(index) {
                *slot = value;
            }
        }
        CharField::Helmet => character.helmet = value,
        CharField::Armour => character.armour = value,
        CharField::Weapon => character.weapon = value,
        CharField::Accessory => character.accessory = value,
        CharField::ExperienceWanted => {
            set_word_byte(&mut character.experience_wanted, byte as u16, value);
        }
        CharField::PointsWanted => {
            set_word_byte(&mut character.points_wanted, byte as u16, value);
        }
        CharField::Attack => character.attack = value,
        CharField::Defence => character.defence = value,
        CharField::HpMostWithGear => {
            set_word_byte(&mut character.hp_most_with_gear, byte as u16, value);
        }
    }
}

impl EventMemoryContext<'_> {
    /// Reads one byte of game memory (`EventMemoryContext::get`).
    pub fn get(&self, what: EventMemory, which: u16) -> u8 {
        self.view().get(what, which)
    }

    /// Borrows the read-only view of this context.
    pub fn view(&self) -> EventMemoryView<'_> {
        EventMemoryView {
            state: &*self.state,
            game: &*self.game,
            field_map: &*self.field_map,
            scene_result: &*self.scene_result,
            battle_request: &*self.battle_request,
            walk_step: &*self.walk_step,
            moving_tiles: &*self.moving_tiles,
            screen_colours: &*self.screen_colours,
            shown_colours: &*self.shown_colours,
            song_volume: &*self.song_volume,
            sound: &*self.sound,
        }
    }

    /// `FieldSongVolume` through the read-only view.
    pub fn field_song_volume(&self) -> u8 {
        self.view().field_song_volume()
    }


    pub fn set(&mut self, what: EventMemory, which: u16, value: u8) {
        match what {
            EventMemory::SoundSet => {
                self.sound.sound_want_effect_set(if value != 0 {
                    SoundEffectSet::SetOfBattles
                } else {
                    SoundEffectSet::SetOfPlaces
                });
            }
            EventMemory::Mixing => {
                self.state.field_screen.mixing = field_mixing_of(value);
            }
            EventMemory::Colours => {
                self.colour_set(which, value);
            }
            EventMemory::MovingColours => self.colour_move_set(which, value),
            EventMemory::ObjectType if which.is_multiple_of(2) && which / 2 < FIELD_OBJECTS as u16 => {
                let object = &mut self.state.field_objects[usize::from(which / 2)];
                object.object_type = value & !GONE;
                object.out_of_play = value & GONE != 0;
            }
            _ => self.find_set(what, which, value),
        }
    }


    fn colour_move_set(&mut self, which: u16, value: u8) {
        if which.is_multiple_of(MOVE_BYTES) && which / MOVE_BYTES < MOVING_COLOURS as u16 {
            let index = usize::from(which / MOVE_BYTES);
            if let Some(move_) = self.state.moving_colours.get_mut(index) {
                move_.kind = value >> 4;
                move_.steps = (value & 15) + 1;
            }
        }
    }

    fn colour_set(&mut self, which: u16, value: u8) {
        if which < 2 * COLOURS_BYTES {
            let number = (which / 2) as u8;
            let current = if which < COLOURS_BYTES {
                field_colour_meant(self.screen_colours, number)
            } else {
                self.shown_colours
                    .get(usize::from(number))
                    .copied()
                    .unwrap_or(0)
            };
            let colour = with_byte(u32::from(current), which % 2, value) as u16;
            field_colour_set(
                self.state,
                self.screen_colours,
                self.shown_colours,
                number,
                colour,
                which < COLOURS_BYTES,
            );
        }
    }

    fn travel_set(&mut self, which: u16, value: u8) {
        let travel = &mut self.game.travel;
        match which {
            0 => travel.by = value,
            1 => travel.by_before = value,
            2 => travel.guidance = value,
            3 => travel.guidance_before = value,
            4 => travel.place_signs = value,
            17 => travel.craft = value,
            22 => travel.epoch_status = value,
            27 => travel.other_craft_status = value,
            32 => travel.dactyl_status = value,
            48 => travel.song = value,
            _ => {}
        }
        if let Some((record, _, byte)) = record_of(which, 5, 2, 1, PARTY as u16, 4) {
            set_word_byte(&mut travel.walkers[record].x, byte as u16, value);
            return;
        }
        if let Some((record, _, byte)) = record_of(which, 7, 2, 1, PARTY as u16, 4) {
            set_word_byte(&mut travel.walkers[record].y, byte as u16, value);
            return;
        }
        if let Some((_, byte)) = number_in(which, 18, 2, 1) {
            set_word_byte(&mut travel.epoch.x, byte as u16, value);
            return;
        }
        if let Some((_, byte)) = number_in(which, 20, 2, 1) {
            set_word_byte(&mut travel.epoch.y, byte as u16, value);
            return;
        }
        if let Some((_, byte)) = number_in(which, 23, 2, 1) {
            set_word_byte(&mut travel.other_craft.x, byte as u16, value);
            return;
        }
        if let Some((_, byte)) = number_in(which, 25, 2, 1) {
            set_word_byte(&mut travel.other_craft.y, byte as u16, value);
            return;
        }
        if let Some((_, byte)) = number_in(which, 28, 2, 1) {
            set_word_byte(&mut travel.dactyl.x, byte as u16, value);
            return;
        }
        if let Some((_, byte)) = number_in(which, 30, 2, 1) {
            set_word_byte(&mut travel.dactyl.y, byte as u16, value);
            return;
        }
        if let Some((_, byte)) = number_in(which, 33, 2, 1) {
            set_word_byte(&mut travel.world_of_epoch, byte as u16, value);
            return;
        }
        if let Some((_, byte)) = number_in(which, 36, 2, 1) {
            set_word_byte(&mut travel.air_place.x, byte as u16, value);
            return;
        }
        if let Some((_, byte)) = number_in(which, 38, 2, 1) {
            set_word_byte(&mut travel.air_place.y, byte as u16, value);
            return;
        }
        if let Some((record, _, byte)) = record_of(which, 40, 2, 1, (PARTY - 1) as u16, 4) {
            set_word_byte(&mut travel.wings[record].x, byte as u16, value);
            return;
        }
        if let Some((record, _, byte)) = record_of(which, 42, 2, 1, (PARTY - 1) as u16, 4) {
            set_word_byte(&mut travel.wings[record].y, byte as u16, value);
            return;
        }
        if let Some((_, byte)) = number_in(which, 49, 2, 1) {
            set_word_byte(&mut travel.chosen_time, byte as u16, value);
        }
    }


    fn find_set(&mut self, what: EventMemory, which: u16, value: u8) {
        match what {
            EventMemory::Left => match which {
                0 => set_word_byte(&mut self.game.left.place, 0, value),
                1 => set_word_byte(&mut self.game.left.place, 1, value),
                2 => self.game.left.x = value,
                3 => self.game.left.y = value,
                4 => self.game.left.facing = value,
                _ => {}
            },
            EventMemory::Forbidden => match which {
                0 => self.state.menu_forbidden = value != 0,
                1 => self.state.pause_forbidden = value != 0,
                _ => {}
            },
            EventMemory::NoFadeIn => {
                if which == 0 {
                    self.state.no_fade_in = value != 0;
                }
            }
            EventMemory::BattleSong => {
                if which == 0 {
                    self.state.battle_song = value;
                }
            }
            EventMemory::Travel => self.travel_set(which, value),
            EventMemory::SceneResult => match which {
                0 => self.scene_result.race = value,
                1 => self.scene_result.marks = value,
                2 => set_word_byte(&mut self.scene_result.points, 0, value),
                3 => set_word_byte(&mut self.scene_result.points, 1, value),
                _ => {}
            },
            EventMemory::SongVolume => {
                if which == 0 {
                    *self.song_volume = value;
                }
            }
            EventMemory::Layers => match which {
                0 => self.field_map.main = value,
                1 => self.field_map.sub = value,
                _ => {}
            },
            EventMemory::MapSub => {
                if which == 0 {
                    self.state.field_screen.sub = value;
                }
            }
            EventMemory::Waves => {
                if which == 0 {
                    self.state.field_screen.waves[LAYER_3] = value != 0;
                }
            }
            EventMemory::ScrollLimits => match which {
                0 => self.field_map.limits.left = value,
                1 => self.field_map.limits.right = value,
                2 => self.field_map.limits.top = value,
                3 => self.field_map.limits.bottom = value,
                _ => {}
            },
            EventMemory::GroundPush => match which {
                0 => self.walk_step.push_x = value as i8,
                1 => self.walk_step.push_y = value as i8,
                _ => {}
            },
            EventMemory::Drift => match which {
                0 => self.field_map.layers[LAYER_2].drift_x = value as i8,
                1 => self.field_map.layers[LAYER_2].drift_y = value as i8,
                2 => self.field_map.layers[LAYER_3].drift_x = value as i8,
                3 => self.field_map.layers[LAYER_3].drift_y = value as i8,
                _ => {}
            },
            EventMemory::TileSpeed => {
                if let Some((record, step, byte)) =
                    record_of(which, 0, 2, MOVING_TILE_STEPS as u16, MOVING_TILES as u16, 32)
                    && let Some(tile) = self.moving_tiles.get_mut(record)
                    && let Some(speed) = tile.speeds.get_mut(step)
                {
                    set_word_byte(speed, byte as u16, value);
                }
            }
            EventMemory::ObjectType => {
                let record = usize::from(which / 2);
                if which % 2 == 1 && record < FIELD_OBJECTS {
                    self.state.field_objects[record].kind = value;
                }
            }
            EventMemory::ObjectFacing => {
                if which / 2 < FIELD_OBJECTS as u16 {
                    let object = &mut self.state.field_objects[usize::from(which / 2)];
                    if which.is_multiple_of(2) {
                        object.facing = value;
                    } else {
                        object.pose_ticks = value;
                    }
                }
            }
            EventMemory::ObjectAnimation => {
                if which / 2 < FIELD_OBJECTS as u16 {
                    let object = &mut self.state.field_objects[usize::from(which / 2)];
                    if which.is_multiple_of(2) {
                        object.animation = value;
                    } else {
                        object.animation_step = value;
                    }
                }
            }
            EventMemory::Characters => {
                if let Some(found) = find_char(which)
                    && let Some(character) = self.game.characters.get_mut(found.record)
                {
                    write_char(
                        character,
                        found.desc.field,
                        found.index,
                        found.byte,
                        value,
                    );
                }
            }
            EventMemory::TechniquesCounted => {
                if let Some((index, _)) = number_in(which, 0, 1, CHARACTERS as u16)
                    && let Some(slot) = self.game.techniques_counted.get_mut(index)
                {
                    *slot = value;
                }
            }
            EventMemory::Techniques => {
                if let Some((index, _)) = number_in(which, 0, 1, TECH_GROUPS as u16)
                    && let Some(slot) = self.game.techniques.get_mut(index)
                {
                    *slot = value;
                }
            }
            EventMemory::March => {
                if let Some((index, _)) = number_in(which, 0, 1, MARCHERS as u16)
                    && let Some(slot) = self.game.march.get_mut(index)
                {
                    *slot = value;
                }
            }
            EventMemory::FixedOrders => {
                if which == 0 {
                    self.battle_request.fixed_orders = value;
                }
            }
            EventMemory::SceneMarks => {
                if which == 0 {
                    self.battle_request.scene_marks = value;
                }
            }
            EventMemory::Song => {
                if which == 0 {
                    self.game.song = value;
                }
            }
            EventMemory::Names => {
                if let Some((index, _)) = number_in(which, 0, 1, (NAMES * NAME_LETTERS) as u16) {
                    let slot = index / NAME_LETTERS;
                    let letter = index % NAME_LETTERS;
                    if let Some(name) = self.game.names.get_mut(slot)
                        && let Some(byte) = name.get_mut(letter)
                    {
                        *byte = value;
                    }
                }
            }
            EventMemory::Money => {
                if let Some((_, byte)) = number_in(which, 0, 3, 1) {
                    self.game.money = with_byte(self.game.money, byte as u16, value);
                }
            }
            EventMemory::Story => {
                if let Some((index, _)) = number_in(which, 0, 1, STORY_BYTES as u16)
                    && let Some(slot) = self.game.story.get_mut(index)
                {
                    *slot = value;
                }
            }
            _ => {}
        }
    }
}


impl EventMemoryView<'_> {
    #[must_use]
    pub fn get(&self, what: EventMemory, which: u16) -> u8 {
        match what {
            EventMemory::SongMark => self.sound.sound_song_mark(),
            EventMemory::Mixing => field_mixing_byte(self.state.field_screen.mixing),
            EventMemory::Colours => {
                if which < 2 * COLOURS_BYTES {
                    let colour = if which < COLOURS_BYTES {
                        field_colour_meant(self.screen_colours, (which / 2) as u8)
                    } else {
                        self.shown_colours
                            .get(usize::from((which / 2) as u8))
                            .copied()
                            .unwrap_or(0)
                    };
                    return byte_of(u32::from(colour), which % 2);
                }
                0
            }
            EventMemory::MovingColours => self.colour_move_get(which),
            EventMemory::ObjectType if which.is_multiple_of(2) && which / 2 < FIELD_OBJECTS as u16 => {
                let object = &self.state.field_objects[usize::from(which / 2)];
                if object.out_of_play { GONE } else { object.object_type }
            }
            _ => self.find_get(what, which).unwrap_or(0),
        }
    }

    fn colour_move_get(&self, which: u16) -> u8 {
        let index = usize::from(which / MOVE_BYTES % MOVING_COLOURS as u16);
        let Some(move_) = self.state.moving_colours.get(index) else {
            return 0;
        };
        if !which.is_multiple_of(MOVE_BYTES) || move_.kind == 0 {
            return 0;
        }
        (move_.kind << 4) | (move_.steps.wrapping_sub(1) & 15)
    }

    #[must_use]
    pub fn field_song_volume(&self) -> u8 {
        if *self.song_volume == 0 {
            SOUND_FULL
        } else {
            *self.song_volume
        }
    }

    fn travel_get(&self, which: u16) -> Option<u8> {
        let travel = &self.game.travel;
        match which {
            0 => return Some(travel.by),
            1 => return Some(travel.by_before),
            2 => return Some(travel.guidance),
            3 => return Some(travel.guidance_before),
            4 => return Some(travel.place_signs),
            17 => return Some(travel.craft),
            22 => return Some(travel.epoch_status),
            27 => return Some(travel.other_craft_status),
            32 => return Some(travel.dactyl_status),
            48 => return Some(travel.song),
            _ => {}
        }
        if let Some((record, _, byte)) = record_of(which, 5, 2, 1, PARTY as u16, 4) {
            return Some(word_byte(travel.walkers[record].x, byte as u16));
        }
        if let Some((record, _, byte)) = record_of(which, 7, 2, 1, PARTY as u16, 4) {
            return Some(word_byte(travel.walkers[record].y, byte as u16));
        }
        if let Some((_, byte)) = number_in(which, 18, 2, 1) {
            return Some(word_byte(travel.epoch.x, byte as u16));
        }
        if let Some((_, byte)) = number_in(which, 20, 2, 1) {
            return Some(word_byte(travel.epoch.y, byte as u16));
        }
        if let Some((_, byte)) = number_in(which, 23, 2, 1) {
            return Some(word_byte(travel.other_craft.x, byte as u16));
        }
        if let Some((_, byte)) = number_in(which, 25, 2, 1) {
            return Some(word_byte(travel.other_craft.y, byte as u16));
        }
        if let Some((_, byte)) = number_in(which, 28, 2, 1) {
            return Some(word_byte(travel.dactyl.x, byte as u16));
        }
        if let Some((_, byte)) = number_in(which, 30, 2, 1) {
            return Some(word_byte(travel.dactyl.y, byte as u16));
        }
        if let Some((_, byte)) = number_in(which, 33, 2, 1) {
            return Some(word_byte(travel.world_of_epoch, byte as u16));
        }
        if let Some((_, byte)) = number_in(which, 36, 2, 1) {
            return Some(word_byte(travel.air_place.x, byte as u16));
        }
        if let Some((_, byte)) = number_in(which, 38, 2, 1) {
            return Some(word_byte(travel.air_place.y, byte as u16));
        }
        if let Some((record, _, byte)) = record_of(which, 40, 2, 1, (PARTY - 1) as u16, 4) {
            return Some(word_byte(travel.wings[record].x, byte as u16));
        }
        if let Some((record, _, byte)) = record_of(which, 42, 2, 1, (PARTY - 1) as u16, 4) {
            return Some(word_byte(travel.wings[record].y, byte as u16));
        }
        if let Some((_, byte)) = number_in(which, 49, 2, 1) {
            return Some(word_byte(travel.chosen_time, byte as u16));
        }
        None
    }

    fn find_get(&self, what: EventMemory, which: u16) -> Option<u8> {
        match what {
            EventMemory::Left => match which {
                0 => Some(word_byte(self.game.left.place, 0)),
                1 => Some(word_byte(self.game.left.place, 1)),
                2 => Some(self.game.left.x),
                3 => Some(self.game.left.y),
                4 => Some(self.game.left.facing),
                _ => None,
            },
            EventMemory::Forbidden => match which {
                0 => Some(u8::from(self.state.menu_forbidden)),
                1 => Some(u8::from(self.state.pause_forbidden)),
                _ => None,
            },
            EventMemory::NoFadeIn => (which == 0).then_some(u8::from(self.state.no_fade_in)),
            EventMemory::BattleSong => (which == 0).then_some(self.state.battle_song),
            EventMemory::Travel => self.travel_get(which),
            EventMemory::SceneResult => match which {
                0 => Some(self.scene_result.race),
                1 => Some(self.scene_result.marks),
                2 => Some(word_byte(self.scene_result.points, 0)),
                3 => Some(word_byte(self.scene_result.points, 1)),
                _ => None,
            },
            EventMemory::SongVolume => (which == 0).then_some(*self.song_volume),
            EventMemory::Layers => match which {
                0 => Some(self.field_map.main),
                1 => Some(self.field_map.sub),
                _ => None,
            },
            EventMemory::MapSub => (which == 0).then_some(self.state.field_screen.sub),
            EventMemory::Waves => (which == 0).then_some(u8::from(self.state.field_screen.waves[LAYER_3])),
            EventMemory::ScrollLimits => match which {
                0 => Some(self.field_map.limits.left),
                1 => Some(self.field_map.limits.right),
                2 => Some(self.field_map.limits.top),
                3 => Some(self.field_map.limits.bottom),
                _ => None,
            },
            EventMemory::GroundPush => match which {
                0 => Some(self.walk_step.push_x as u8),
                1 => Some(self.walk_step.push_y as u8),
                _ => None,
            },
            EventMemory::Drift => match which {
                0 => Some(self.field_map.layers[LAYER_2].drift_x as u8),
                1 => Some(self.field_map.layers[LAYER_2].drift_y as u8),
                2 => Some(self.field_map.layers[LAYER_3].drift_x as u8),
                3 => Some(self.field_map.layers[LAYER_3].drift_y as u8),
                _ => None,
            },
            EventMemory::TileSpeed => {
                let (record, step, byte) =
                    record_of(which, 0, 2, MOVING_TILE_STEPS as u16, MOVING_TILES as u16, 32)?;
                Some(word_byte(self.moving_tiles.get(record)?.speeds.get(step).copied().unwrap_or(0), byte as u16))
            }
            EventMemory::ObjectType => {
                let record = usize::from(which / 2);
                if which % 2 == 1 && record < FIELD_OBJECTS {
                    Some(self.state.field_objects[record].kind)
                } else {
                    None
                }
            }
            EventMemory::ObjectFacing => {
                if which / 2 >= FIELD_OBJECTS as u16 {
                    return None;
                }
                let object = &self.state.field_objects[usize::from(which / 2)];
                Some(if which.is_multiple_of(2) { object.facing } else { object.pose_ticks })
            }
            EventMemory::ObjectAnimation => {
                if which / 2 >= FIELD_OBJECTS as u16 {
                    return None;
                }
                let object = &self.state.field_objects[usize::from(which / 2)];
                Some(if which.is_multiple_of(2) {
                    object.animation
                } else {
                    object.animation_step
                })
            }
            EventMemory::Characters => {
                let found = find_char(which)?;
                let character = self.game.characters.get(found.record)?;
                Some(read_char(character, found.desc.field, found.index, found.byte))
            }
            EventMemory::TechniquesCounted => {
                let (index, _) = number_in(which, 0, 1, CHARACTERS as u16)?;
                Some(self.game.techniques_counted.get(index).copied().unwrap_or(0))
            }
            EventMemory::Techniques => {
                let (index, _) = number_in(which, 0, 1, TECH_GROUPS as u16)?;
                Some(self.game.techniques.get(index).copied().unwrap_or(0))
            }
            EventMemory::March => {
                let (index, _) = number_in(which, 0, 1, MARCHERS as u16)?;
                Some(self.game.march.get(index).copied().unwrap_or(0))
            }
            EventMemory::FixedOrders => (which == 0).then_some(self.battle_request.fixed_orders),
            EventMemory::SceneMarks => (which == 0).then_some(self.battle_request.scene_marks),
            EventMemory::Song => (which == 0).then_some(self.game.song),
            EventMemory::Names => {
                let (index, _) = number_in(which, 0, 1, (NAMES * NAME_LETTERS) as u16)?;
                let slot = index / NAME_LETTERS;
                let letter = index % NAME_LETTERS;
                Some(self.game.names.get(slot).and_then(|name| name.get(letter)).copied().unwrap_or(0))
            }
            EventMemory::Money => {
                let (_, byte) = number_in(which, 0, 3, 1)?;
                Some(byte_of(self.game.money, byte as u16))
            }
            EventMemory::Story => {
                let (index, _) = number_in(which, 0, 1, STORY_BYTES as u16)?;
                Some(self.game.story.get(index).copied().unwrap_or(0))
            }
            _ => None,
        }
    }
}

impl FieldMemoryHost for EventMemoryView<'_> {
    fn event_memory_get(&self, memory: EventMemory, which: u16) -> u8 {
        self.get(memory, which)
    }
}
impl FieldMemoryHost for EventMemoryContext<'_> {
    fn event_memory_get(&self, memory: EventMemory, which: u16) -> u8 {
        self.get(memory, which)
    }
}

#[derive(Clone, Copy)]
struct Meant {
    what: Option<EventMemory>,
    which: u16,
}

fn meant_at(state: &FieldState, at: u16) -> Meant {
    Meant {
        what: EventMemory::from_u8(event_byte(state, at.wrapping_add(1))),
        which: event_word(state, at.wrapping_add(2)),
    }
}

fn write_number(ctx: &mut EventMemoryContext<'_>, to: Meant, value: u16, bytes: u16) {
    if to.what == Some(EventMemory::TextNumbers) {
        let index = usize::from((to.which / bytes) % TEXT_INSERTS as u16);
        if let Some(slot) = ctx.state.dialogue.writer.inserts.get_mut(index) {
            *slot = u32::from(value);
        }
        return;
    }
    if let Some(what) = to.what {
        let mut n = 0u16;
        while n < bytes {
            let byte = byte_of(u32::from(value), n);
            ctx.set(what, to.which.wrapping_add(n), byte);
            n += 1;
        }
    }
}

/// `EventReadWord`: event command $49.
pub fn event_read_word(ctx: &mut EventMemoryContext<'_>, at: u16) -> EventNext {
    let from = meant_at(ctx.state, at);
    let low = from.what.map_or(0, |what| ctx.get(what, from.which));
    let high = from
        .what
        .map_or(0, |what| ctx.get(what, from.which.wrapping_add(1)));
    if let Some(variable) = event_variable_mut(ctx.state, at.wrapping_add(4)) {
        *variable = u16::from(low) | (u16::from(high) << 8);
    }
    event_go_on(at.wrapping_add(5))
}

/// `EventWriteByte`: event command $4A.
pub fn event_write_byte(ctx: &mut EventMemoryContext<'_>, at: u16) -> EventNext {
    let to = meant_at(ctx.state, at);
    let value = event_byte(ctx.state, at.wrapping_add(4));
    write_number(ctx, to, u16::from(value), 1);
    event_go_on(at.wrapping_add(5))
}

/// `EventWriteWord`: event command $4B.
pub fn event_write_word(ctx: &mut EventMemoryContext<'_>, at: u16) -> EventNext {
    let to = meant_at(ctx.state, at);
    let value = event_word(ctx.state, at.wrapping_add(4));
    write_number(ctx, to, value, 2);
    event_go_on(at.wrapping_add(6))
}

/// `EventWriteVariableByte`: event command $4C.
pub fn event_write_variable_byte(ctx: &mut EventMemoryContext<'_>, at: u16) -> EventNext {
    let to = meant_at(ctx.state, at);
    let value = event_variable(ctx.state, at.wrapping_add(4)) as u8;
    write_number(ctx, to, u16::from(value), 1);
    event_go_on(at.wrapping_add(5))
}

/// `EventWriteVariableWord`: event command $4D.
pub fn event_write_variable_word(ctx: &mut EventMemoryContext<'_>, at: u16) -> EventNext {
    let to = meant_at(ctx.state, at);
    let value = event_variable(ctx.state, at.wrapping_add(4));
    write_number(ctx, to, value, 2);
    event_go_on(at.wrapping_add(5))
}

/// `EventCopyBlock`: event command $4E.
pub fn event_copy_block(ctx: &mut EventMemoryContext<'_>, at: u16) -> EventNext {
    const HEAD: u16 = 4;
    let to = meant_at(ctx.state, at);
    let length = event_word(ctx.state, at.wrapping_add(HEAD));
    if to.what == Some(EventMemory::Names) {
        language_names_begin(ctx.language, ctx.game, ctx.first_names);
    } else if let Some(what) = to.what {
        let mut n = 2u16;
        while n < length {
            let byte = event_byte(
                ctx.state,
                at.wrapping_add(HEAD).wrapping_add(n),
            );
            ctx.set(what, to.which.wrapping_add(n - 2), byte);
            n += 1;
        }
    }
    event_go_on(at.wrapping_add(HEAD).wrapping_add(length))
}

/// `FieldSongVolume`: the volume of the song after the member exchange.
#[must_use]
pub fn field_song_volume(ctx: &EventMemoryContext<'_>) -> u8 {
    ctx.field_song_volume()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::tables::field::EventMemory;
    use crate::field::{FieldMap, FieldState, WalkStep};
    use crate::sound::SoundEffectSet;
    use crate::state::SceneResult;
    use crate::system::game::{BattleRequest, Game};
    use crate::system::types::{Language, LanguageState};
    
    struct Sound {
        mark: u8,
        sets: Vec<SoundEffectSet>,
    }
    impl FieldMemorySoundHost for Sound {
        fn sound_song_mark(&self) -> u8 {
            self.mark
        }
        fn sound_want_effect_set(&mut self, set: SoundEffectSet) {
            self.sets.push(set);
        }
    }

    #[test]
    fn memory_get_set_matches_fields_and_commands_copy() {
        let mut state = FieldState::default();
        let mut game = Game::default();
        let mut field_map = FieldMap::default();
        let mut scene_result = SceneResult::default();
        let mut battle_request = BattleRequest::default();
        let mut walk_step = WalkStep::default();
        let mut moving_tiles = [MovingTileState::default(); MOVING_TILES];
        let mut screen_colours = [0u16; 256];
        let mut shown_colours = [0u16; 256];
        let mut song_volume = 0u8;
        let language = LanguageState {
            now: Language::English,
            japanese: false,
        };
        let mut first_names = [[0u8; NAME_LETTERS]; NAMES];
        first_names[0] = *b"CRONO!";
        let mut sound = Sound {
            mark: 7,
            sets: Vec::new(),
        };
        game.left.place = 0x1234;
        game.left.x = 4;
        game.travel.walkers[1].x = 0x5678;
        game.travel.epoch_status = 9;
        game.travel.chosen_time = 0x00AB;
        game.techniques_counted[2] = 11;
        game.march[1] = 3;
        game.money = 0x0012_3456;
        game.story[3] = 0x77;
        game.characters[1].hp = 0x1234;
        game.characters[1].marks = 5;
        game.characters[1].states[2] = 8;
        game.characters[1].raised.speed = 12;
        game.characters[1].experience = 0x0011_2233;
        game.characters[1].technique_points = 0x0044_5566;
        state.field_objects[2].out_of_play = false;
        state.field_objects[2].object_type = 4;
        state.field_objects[2].kind = 6;
        state.field_objects[2].facing = 2;
        state.field_objects[2].pose_ticks = 3;
        state.field_objects[2].animation = 5;
        state.field_objects[2].animation_step = 6;
        state.moving_colours[1].kind = 2;
        state.moving_colours[1].steps = 4;
        state.field_screen.mixing = field_mixing_of(0x43);
        state.field_screen.waves[LAYER_3] = true;
        state.field_screen.sub = 0x12;
        state.battle_song = 3;
        state.no_fade_in = true;
        field_map.main = 3;
        field_map.sub = 2;
        field_map.limits.left = 1;
        field_map.limits.right = 9;
        field_map.layers[LAYER_3].drift_x = -2;
        walk_step.push_x = -3;
        walk_step.push_y = 4;
        scene_result.race = 1;
        scene_result.points = 0x0203;
        battle_request.fixed_orders = 7;
        battle_request.scene_marks = 8;
        moving_tiles[1].speeds[2] = 0x1234;
        let mut ctx = EventMemoryContext {
            state: &mut state,
            game: &mut game,
            field_map: &mut field_map,
            scene_result: &mut scene_result,
            battle_request: &mut battle_request,
            walk_step: &mut walk_step,
            moving_tiles: &mut moving_tiles,
            screen_colours: &mut screen_colours,
            shown_colours: &mut shown_colours,
            song_volume: &mut song_volume,
            language: &language,
            first_names: &first_names,
            sound: &mut sound,
        };
        assert_eq!(ctx.get(EventMemory::SongMark, 0), 7);
        assert_eq!(ctx.get(EventMemory::Left, 0), 0x34);
        assert_eq!(ctx.get(EventMemory::Left, 1), 0x12);
        assert_eq!(ctx.get(EventMemory::Left, 2), 4);
        assert_eq!(ctx.get(EventMemory::Travel, 9), 0x78);
        assert_eq!(ctx.get(EventMemory::Travel, 10), 0x56);
        assert_eq!(ctx.get(EventMemory::Travel, 22), 9);
        assert_eq!(ctx.get(EventMemory::Travel, 49), 0xAB);
        assert_eq!(ctx.get(EventMemory::SceneResult, 2), 3);
        assert_eq!(ctx.get(EventMemory::Layers, 0), 3);
        assert_eq!(ctx.get(EventMemory::MapSub, 0), 0x12);
        assert_eq!(ctx.get(EventMemory::Waves, 0), 1);
        assert_eq!(ctx.get(EventMemory::ScrollLimits, 1), 9);
        assert_eq!(ctx.get(EventMemory::GroundPush, 0), 0xFD);
        assert_eq!(ctx.get(EventMemory::Drift, 2), 0xFE);
        assert_eq!(ctx.get(EventMemory::TileSpeed, 32 + 4), 0x34);
        assert_eq!(ctx.get(EventMemory::TileSpeed, 32 + 5), 0x12);
        assert_eq!(ctx.get(EventMemory::ObjectType, 4), 4);
        assert_eq!(ctx.get(EventMemory::ObjectType, 5), 6);
        assert_eq!(ctx.get(EventMemory::ObjectFacing, 4), 2);
        assert_eq!(ctx.get(EventMemory::ObjectFacing, 5), 3);
        assert_eq!(ctx.get(EventMemory::ObjectAnimation, 4), 5);
        assert_eq!(ctx.get(EventMemory::ObjectAnimation, 5), 6);
        assert_eq!(ctx.get(EventMemory::Characters, 80 + 3), 0x34);
        assert_eq!(ctx.get(EventMemory::Characters, 80 + 4), 0x12);
        assert_eq!(ctx.get(EventMemory::Characters, 80 + 2), 5);
        assert_eq!(ctx.get(EventMemory::Characters, 80 + 29 + 2), 8);
        assert_eq!(ctx.get(EventMemory::Characters, 80 + 49), 12);
        assert_eq!(ctx.get(EventMemory::Characters, 80 + 19), 0x33);
        assert_eq!(ctx.get(EventMemory::Characters, 80 + 22), 0x66);
        assert_eq!(ctx.get(EventMemory::Characters, 80 + 23), 0x55);
        assert_eq!(ctx.get(EventMemory::TechniquesCounted, 2), 11);
        assert_eq!(ctx.get(EventMemory::March, 1), 3);
        assert_eq!(ctx.get(EventMemory::Money, 1), 0x34);
        assert_eq!(ctx.get(EventMemory::Story, 3), 0x77);
        assert_eq!(ctx.get(EventMemory::MovingColours, 12), (2 << 4) | 3);
        assert_eq!(ctx.get(EventMemory::Mixing, 0), 0x43);
        ctx.set(EventMemory::Story, 10, 0xAA);
        assert_eq!(ctx.get(EventMemory::Story, 10), 0xAA);
        ctx.set(EventMemory::Money, 0, 0x78);
        assert_eq!(ctx.game.money, 0x0012_3478);
        ctx.set(EventMemory::ObjectType, 4, 0x85);
        assert!(ctx.state.field_objects[2].out_of_play);
        assert_eq!(ctx.state.field_objects[2].object_type, 5);
        ctx.set(EventMemory::ObjectType, 5, 9);
        assert_eq!(ctx.state.field_objects[2].kind, 9);
        ctx.set(EventMemory::ObjectFacing, 5, 7);
        assert_eq!(ctx.state.field_objects[2].pose_ticks, 7);
        ctx.set(EventMemory::ObjectAnimation, 5, 8);
        assert_eq!(ctx.state.field_objects[2].animation_step, 8);
        ctx.set(EventMemory::Characters, 80 + 3, 0x55);
        assert_eq!(ctx.game.characters[1].hp, 0x1255);
        ctx.set(EventMemory::Characters, 80 + 29 + 2, 9);
        assert_eq!(ctx.game.characters[1].states[2], 9);
        ctx.set(EventMemory::Characters, 80 + 49, 13);
        assert_eq!(ctx.game.characters[1].raised.speed, 13);
        ctx.set(EventMemory::Travel, 9, 0x11);
        assert_eq!(ctx.game.travel.walkers[1].x, 0x5611);
        ctx.set(EventMemory::MovingColours, 12, 0x30 | 4);
        assert_eq!(ctx.state.moving_colours[1].kind, 3);
        assert_eq!(ctx.state.moving_colours[1].steps, 5);
        ctx.set(EventMemory::SongVolume, 0, 5);
        assert_eq!(ctx.field_song_volume(), 5);
        ctx.set(EventMemory::SongVolume, 0, 0);
        assert_eq!(ctx.field_song_volume(), SOUND_FULL);
        ctx.set(EventMemory::SoundSet, 0, 1);
        ctx.set(EventMemory::Mixing, 0, 0x81);
        assert_eq!(field_mixing_byte(ctx.state.field_screen.mixing), 0x81);
        ctx.set(EventMemory::Colours, 2, 0x34);
        ctx.set(EventMemory::Colours, 3, 0x12);
        assert_eq!(ctx.get(EventMemory::Colours, 2), 0x34);
        assert_eq!(ctx.get(EventMemory::Colours, 3), 0x12);
        assert_eq!(
            ctx.event_memory_get(EventMemory::Story, 3),
            0x77
        );
        ctx.state.script_data[21] = EventMemory::Story as u8;
        ctx.state.script_data[22] = 3;
        ctx.state.script_data[24] = 0;
        let next = event_read_word(&mut ctx, 20);
        assert_eq!(next.at, 25);
        assert_eq!(ctx.state.event_variables[0], 0x0077);
        ctx.state.script_data[31] = EventMemory::Story as u8;
        ctx.state.script_data[32] = 10;
        ctx.state.script_data[34] = 0x5A;
        let next = event_write_byte(&mut ctx, 30);
        assert_eq!(next.at, 35);
        assert_eq!(ctx.get(EventMemory::Story, 10), 0x5A);
        ctx.state.script_data[41] = EventMemory::Story as u8;
        ctx.state.script_data[42] = 12;
        ctx.state.script_data[44] = 0x34;
        ctx.state.script_data[45] = 0x12;
        let next = event_write_word(&mut ctx, 40);
        assert_eq!(next.at, 46);
        assert_eq!(ctx.get(EventMemory::Story, 12), 0x34);
        assert_eq!(ctx.get(EventMemory::Story, 13), 0x12);
        ctx.state.event_variables[1] = 0xAB99;
        ctx.state.script_data[51] = EventMemory::Story as u8;
        ctx.state.script_data[52] = 14;
        ctx.state.script_data[54] = 1;
        let next = event_write_variable_byte(&mut ctx, 50);
        assert_eq!(next.at, 55);
        assert_eq!(ctx.get(EventMemory::Story, 14), 0x99);
        ctx.state.script_data[61] = EventMemory::Story as u8;
        ctx.state.script_data[62] = 16;
        ctx.state.script_data[64] = 1;
        let next = event_write_variable_word(&mut ctx, 60);
        assert_eq!(next.at, 65);
        assert_eq!(ctx.get(EventMemory::Story, 16), 0x99);
        assert_eq!(ctx.get(EventMemory::Story, 17), 0xAB);
        ctx.state.script_data[71] = EventMemory::Story as u8;
        ctx.state.script_data[72] = 20;
        ctx.state.script_data[74] = 4;
        ctx.state.script_data[76] = 0xDE;
        ctx.state.script_data[77] = 0xAD;
        let next = event_copy_block(&mut ctx, 70);
        assert_eq!(next.at, 78);
        assert_eq!(ctx.get(EventMemory::Story, 20), 0xDE);
        assert_eq!(ctx.get(EventMemory::Story, 21), 0xAD);
        ctx.state.script_data[81] = EventMemory::Names as u8;
        ctx.state.script_data[84] = 2;
        let next = event_copy_block(&mut ctx, 80);
        assert_eq!(next.at, 86);
        assert_eq!(&ctx.game.names[0], b"CRONO!");
        assert_eq!(field_song_volume(&ctx), SOUND_FULL);
        ctx.state.script_data[91] = EventMemory::TextNumbers as u8;
        ctx.state.script_data[92] = 0;
        ctx.state.script_data[94] = 0x34;
        ctx.state.script_data[95] = 0x12;
        let next = event_write_word(&mut ctx, 90);
        assert_eq!(next.at, 96);
        assert_eq!(ctx.state.dialogue.writer.inserts[0], 0x1234);
        assert_eq!(sound.sets, vec![SoundEffectSet::SetOfBattles]);
        assert_eq!(state.dialogue.writer.inserts[0], 0x1234);
        assert_eq!(game.story[10], 0x5A);
    }
}
