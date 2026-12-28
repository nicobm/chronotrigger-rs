//! Battle graphics tables: `btlgfx_actions`, `btlgfx_effects`,
//! `btlgfx_figures`, `btlgfx_windows` and `btlgfx_scene`.

use super::super::cursor::DataRecord;
use super::super::format::{BlockSet, Data, DataError};
use super::{Cell, Tile, block_records, read_bool, record};

// ---- btlgfx_actions_tables.h ----

pub const NO_LAYER_EFFECT: u8 = 0xFF;
pub const WEAPON_LOOKS: usize = 95;
pub const PARTY_TECHNIQUE_LOOKS: usize = 128;
pub const ITEM_LOOKS: usize = 32;
pub const FIRST_ITEM_LOOK: u8 = 0xBC;
pub const ENEMY_ATTACK_LOOKS: usize = 256;
pub const ENEMY_TECHNIQUE_LOOKS: usize = 256;
pub const SCRIPT_NO_PART: u32 = 0xFFFF_FFFF;
pub const COMMON_PIECES: usize = 78;
pub const FRAME_LIST_ENDS: u8 = 0x80 | 0x20;
pub const FRAME_LIST_MIDDLE: u8 = 0x40;
pub const FIGHTER_COLOUR_SETS: usize = 32;
pub const SINGLE_PIECES: usize = 16;
pub const LAYOUTS_IN_SET: usize = 32;
pub const BLOW_FROM_AFAR: usize = 0;
pub const BLOW_NEAR: usize = 1;
pub const BLOW_CRITICAL: usize = 2;
pub const BLOW_LOOKS: usize = 3;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum BlowLook {
    #[default]
    FromAfar = 0,
    Near = 1,
    Critical = 2,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ActionArt {
    pub script: u16,
    pub layouts: u16,
    pub colours: u16,
    pub frames: u16,
    pub pictures: u8,
    pub pictures_2: u8,
    pub layer_effect: u8,
}

record!(ActionArt, 12, r => {
    let script = r.u16()?;
    let layouts = r.u16()?;
    let colours = r.u16()?;
    let frames = r.u16()?;
    let pictures = r.u8()?;
    let pictures_2 = r.u8()?;
    let layer_effect = r.u8()?;
    r.skip(1)?;
    ActionArt { script, layouts, colours, frames, pictures, pictures_2, layer_effect }
});

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ActionScriptHead {
    pub parts: [[u32; 16]; 2],
}

impl DataRecord for ActionScriptHead {
    const SIZE: usize = 2 * 16 * 4;

    fn read(reader: &mut super::super::cursor::Reader<'_>) -> Option<Self> {
        let parts = <[[u32; 16]; 2] as DataRecord>::read(reader)?;
        Some(Self { parts })
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ActionFrame {
    pub picture: u8,
    pub x: i8,
    pub y: i8,
    pub frames: u8,
    pub single: bool,
    pub mark: u8,
}

record!(ActionFrame, 6, r => {
    let picture = r.u8()?;
    let x = r.i8()?;
    let y = r.i8()?;
    let frames = r.u8()?;
    let single = read_bool(r)?;
    let mark = r.u8()?;
    ActionFrame { picture, x, y, frames, single, mark }
});

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ActionFrameSet {
    pub first: [u32; 16],
    pub steps_a_facing: [u8; 16],
}

impl DataRecord for ActionFrameSet {
    const SIZE: usize = 16 * 4 + 16;

    fn read(reader: &mut super::super::cursor::Reader<'_>) -> Option<Self> {
        let first = <[u32; 16] as DataRecord>::read(reader)?;
        let steps_a_facing = <[u8; 16] as DataRecord>::read(reader)?;
        Some(Self { first, steps_a_facing })
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ActionColour {
    pub set: u8,
    pub quarter: u8,
    pub large: bool,
    pub unused: u8,
}

record!(ActionColour, 4, r => {
    let set = r.u8()?;
    let quarter = r.u8()?;
    let large = read_bool(r)?;
    let unused = r.u8()?;
    ActionColour { set, quarter, large, unused }
});

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EffectPiece {
    pub x: u8,
    pub y: u8,
    pub tile: u16,
    pub palette: u8,
    pub priority: u8,
    pub hflip: bool,
    pub vflip: bool,
}

record!(EffectPiece, 8, r => {
    let x = r.u8()?;
    let y = r.u8()?;
    let tile = r.u16()?;
    let palette = r.u8()?;
    let priority = r.u8()?;
    let hflip = read_bool(r)?;
    let vflip = read_bool(r)?;
    EffectPiece { x, y, tile, palette, priority, hflip, vflip }
});

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EffectLayout {
    pub first: u16,
    pub count: u16,
}

record!(EffectLayout, 4, r => {
    let first = r.u16()?;
    let count = r.u16()?;
    EffectLayout { first, count }
});

#[derive(Clone, Debug)]
pub struct BtlgfxActionsTables {
    pub weapon_looks: Vec<[ActionArt; BLOW_LOOKS]>,
    pub character_attack_scripts: Vec<[u8; 7]>,
    pub party_technique_looks: Vec<ActionArt>,
    pub item_looks: Vec<ActionArt>,
    pub enemy_attack_looks: Vec<[ActionArt; 2]>,
    pub enemy_technique_looks: Vec<ActionArt>,
    pub weapon_sounds: Vec<[u8; 2]>,
    pub weapon_colours: Vec<[u16; 3]>,
    pub action_scripts: Vec<u8>,
    pub action_script_heads: Vec<ActionScriptHead>,
    pub script_common_pieces: Vec<u32>,
    pub action_frames: Vec<ActionFrame>,
    pub action_frame_sets: Vec<ActionFrameSet>,
    pub action_colours: Vec<ActionColour>,
    pub effect_small_colours: Vec<[u16; 3]>,
    pub effect_large_colours: Vec<[u16; 7]>,
    pub fighter_effect_colours: Vec<[u16; 12]>,
    pub effect_pieces: Vec<EffectPiece>,
    pub effect_layouts: Vec<EffectLayout>,
}

impl BtlgfxActionsTables {
    pub fn load(data: &Data) -> Result<Self, DataError> {
        Ok(Self {
            weapon_looks: data.records::<[ActionArt; BLOW_LOOKS]>(
                "weapon_looks",
                WEAPON_LOOKS as u32,
            )?,
            character_attack_scripts: data
                .records::<[u8; 7]>("character_attack_scripts", BLOW_LOOKS as u32)?,
            party_technique_looks: data.records::<ActionArt>(
                "party_technique_looks",
                PARTY_TECHNIQUE_LOOKS as u32,
            )?,
            item_looks: data.records::<ActionArt>("item_looks", ITEM_LOOKS as u32)?,
            enemy_attack_looks: data.records::<[ActionArt; 2]>(
                "enemy_attack_looks",
                ENEMY_ATTACK_LOOKS as u32,
            )?,
            enemy_technique_looks: data.records::<ActionArt>(
                "enemy_technique_looks",
                ENEMY_TECHNIQUE_LOOKS as u32,
            )?,
            weapon_sounds: data
                .records::<[u8; 2]>("weapon_sounds", WEAPON_LOOKS as u32)?,
            weapon_colours: data
                .records::<[u16; 3]>("weapon_colours", WEAPON_LOOKS as u32)?,
            action_scripts: data.records::<u8>("action_scripts", 0)?,
            action_script_heads: data.records::<ActionScriptHead>("action_script_heads", 0)?,
            script_common_pieces: data
                .records::<u32>("script_common_pieces", COMMON_PIECES as u32)?,
            action_frames: data.records::<ActionFrame>("action_frames", 0)?,
            action_frame_sets: data.records::<ActionFrameSet>("action_frame_sets", 0)?,
            action_colours: data.records::<ActionColour>("action_colours", 0)?,
            effect_small_colours: data
                .records::<[u16; 3]>("effect_small_colours", 128)?,
            effect_large_colours: data
                .records::<[u16; 7]>("effect_large_colours", 128)?,
            fighter_effect_colours: data
                .records::<[u16; 12]>("fighter_effect_colours", FIGHTER_COLOUR_SETS as u32)?,
            effect_pieces: data.records::<EffectPiece>("effect_pieces", 0)?,
            effect_layouts: data.records::<EffectLayout>("effect_layouts", 0)?,
        })
    }

    #[must_use]
    pub fn effect_layout(&self, set: usize, picture: usize) -> Option<&EffectLayout> {
        let index = if picture >= LAYOUTS_IN_SET {
            picture - LAYOUTS_IN_SET
        } else {
            SINGLE_PIECES.checked_add(set.checked_mul(LAYOUTS_IN_SET)?)?.checked_add(picture)?
        };
        self.effect_layouts.get(index)
    }
}

// ---- btlgfx_effects_tables.h ----

pub const EFFECT_SPRITE_SETS: usize = 256;
pub const EFFECT_SET_TILES: usize = 32;
pub const SCREEN_EFFECTS: usize = 139;
pub const EFFECT_SCREEN_SETS: usize = 128;
pub const EFFECT_COLOUR_SETS: usize = 71;
pub const EFFECT_NONE: u8 = 0xFF;
pub const EFFECT_PICTURE_SIDE: usize = 16;
pub const SCREEN_SCRIPT_COUNT: usize = 148;
pub const SCREEN_OPCODES: usize = 122;
pub const FALL_STEPS: usize = 124;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum SceneFade {
    #[default]
    Out = 0,
    Back = 1,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EffectRecord {
    pub scripts: [u8; 2],
    pub colours: [u8; 2],
    pub first_set: u16,
    pub maps: u16,
}

record!(EffectRecord, 8, r => {
    let scripts = <[u8; 2] as DataRecord>::read(r)?;
    let colours = <[u8; 2] as DataRecord>::read(r)?;
    let first_set = r.u16()?;
    let maps = r.u16()?;
    EffectRecord { scripts, colours, first_set, maps }
});

pub type EffectPicture = [[Cell; EFFECT_PICTURE_SIDE]; EFFECT_PICTURE_SIDE];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ModelCorner {
    pub across: i8,
    pub down: i8,
    pub depth: i8,
    pub end: i8,
}

record!(ModelCorner, 4, r => {
    let across = r.i8()?;
    let down = r.i8()?;
    let depth = r.i8()?;
    let end = r.i8()?;
    ModelCorner { across, down, depth, end }
});

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ColourChange {
    pub first: u8,
    pub count: u8,
    pub step: u8,
    pub clock: u8,
    pub frames: u8,
    pub parts: u8,
    pub level: u8,
    pub end_level: u8,
}

record!(ColourChange, 8, r => {
    let first = r.u8()?;
    let count = r.u8()?;
    let step = r.u8()?;
    let clock = r.u8()?;
    let frames = r.u8()?;
    let parts = r.u8()?;
    let level = r.u8()?;
    let end_level = r.u8()?;
    ColourChange {
        first,
        count,
        step,
        clock,
        frames,
        parts,
        level,
        end_level,
    }
});

#[derive(Clone, Debug)]
pub struct BtlgfxEffectsTables<'a> {
    pub effect_sprite_tiles: Vec<[Tile; EFFECT_SET_TILES]>,
    pub effect_screen_tiles: Vec<[Tile; EFFECT_SET_TILES]>,
    pub effect_records: Vec<EffectRecord>,
    pub effect_colours: Vec<[u16; 3]>,
    pub effect_maps: BlockSet<'a>,
    pub effect_side_maps: BlockSet<'a>,
    pub screen_script_code: Vec<u8>,
    pub screen_script_starts: Vec<u16>,
    pub screen_opcode_operands: Vec<u8>,
    pub fall_curve: Vec<i8>,
    pub screen_edge_points: Vec<[u8; 2]>,
    pub battle_sines: Vec<u8>,
    pub triangle_models: Vec<[ModelCorner; 4]>,
    pub scene_fades: Vec<[ColourChange; 2]>,
    pub flash_kinds: Vec<[ColourChange; 2]>,
}

impl<'a> BtlgfxEffectsTables<'a> {
    pub fn load(data: &'a Data) -> Result<Self, DataError> {
        Ok(Self {
            effect_sprite_tiles: data.records::<[Tile; EFFECT_SET_TILES]>(
                "effect_sprite_tiles",
                EFFECT_SPRITE_SETS as u32,
            )?,
            effect_screen_tiles: data.records::<[Tile; EFFECT_SET_TILES]>(
                "effect_screen_tiles",
                EFFECT_SCREEN_SETS as u32,
            )?,
            effect_records: data.records::<EffectRecord>(
                "effect_records",
                SCREEN_EFFECTS as u32,
            )?,
            effect_colours: data
                .records::<[u16; 3]>("effect_colours", EFFECT_COLOUR_SETS as u32)?,
            effect_maps: data.blocks("effect_maps", SCREEN_EFFECTS as u32)?,
            effect_side_maps: data.blocks("effect_side_maps", SCREEN_EFFECTS as u32)?,
            screen_script_code: data.records::<u8>("screen_script_code", 0)?,
            screen_script_starts: data
                .records::<u16>("screen_script_starts", SCREEN_SCRIPT_COUNT as u32)?,
            screen_opcode_operands: data
                .records::<u8>("screen_opcode_operands", SCREEN_OPCODES as u32)?,
            fall_curve: data.records::<i8>("fall_curve", FALL_STEPS as u32)?,
            screen_edge_points: data.records::<[u8; 2]>("screen_edge_points", 256)?,
            battle_sines: data.records::<u8>("battle_sines", 256)?,
            triangle_models: data.records::<[ModelCorner; 4]>("triangle_models", 7)?,
            scene_fades: data.records::<[ColourChange; 2]>("scene_fades", 4)?,
            flash_kinds: data.records::<[ColourChange; 2]>("flash_kinds", 4)?,
        })
    }

    #[must_use]
    pub fn effect_pictures(&self, effect: usize) -> Option<Vec<EffectPicture>> {
        block_records(&self.effect_maps, effect)
    }

    #[must_use]
    pub fn effect_picture(&self, effect: usize, n: usize) -> Option<EffectPicture> {
        let block = self.effect_maps.get(effect)?;
        let size = <EffectPicture as DataRecord>::SIZE;
        let start = n.checked_mul(size)?;
        let end = start.checked_add(size)?;
        let slice = block.get(start..end)?;
        super::super::cursor::parse_records(slice).ok()?.into_iter().next()
    }

    #[must_use]
    pub fn effect_sides(&self, effect: usize) -> Option<usize> {
        let count = usize::from(self.effect_records.get(effect)?.maps);
        if count == 0 {
            return Some(0);
        }
        let block = self.effect_side_maps.get(effect)?;
        block.len().checked_div(<EffectPicture as DataRecord>::SIZE * count)
    }

    #[must_use]
    pub fn effect_side_pictures(&self, effect: usize) -> Option<Vec<EffectPicture>> {
        block_records(&self.effect_side_maps, effect)
    }

    #[must_use]
    pub fn effect_side_picture(
        &self,
        effect: usize,
        n: usize,
        side: usize,
    ) -> Option<EffectPicture> {
        let sides = self.effect_sides(effect)?;
        if sides == 0 {
            return None;
        }
        let index = n.checked_mul(sides)?.checked_add(side)?;
        self.effect_picture_in(&self.effect_side_maps, effect, index)
    }

    fn effect_picture_in(
        &self,
        set: &BlockSet<'a>,
        effect: usize,
        n: usize,
    ) -> Option<EffectPicture> {
        let block = set.get(effect)?;
        let size = <EffectPicture as DataRecord>::SIZE;
        let start = n.checked_mul(size)?;
        let end = start.checked_add(size)?;
        let slice = block.get(start..end)?;
        super::super::cursor::parse_records(slice).ok()?.into_iter().next()
    }
}

// ---- btlgfx_figures_tables.h ----

pub const STATE_LOOK_ROWS: usize = 16;
pub const STATE_MARKS: usize = 8;
pub const GLOW_STEPS: usize = 62;
pub const GLOWS: usize = 14;
pub const HOPS: usize = 32;
pub const HOP_STEPS: usize = 8;
pub const BOUNCE_STEPS: usize = 56;
pub const SPECIAL_ENEMIES: usize = 10;
pub const WISH_NO_ESCAPE: u8 = 3;
pub const WISH_JOINED: u8 = 4;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct StateLook {
    pub row: u8,
    pub bits: u8,
    pub look: u8,
    pub pose: u8,
}

record!(StateLook, 4, r => {
    let row = r.u8()?;
    let bits = r.u8()?;
    let look = r.u8()?;
    let pose = r.u8()?;
    StateLook { row, bits, look, pose }
});

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MarkSprite {
    pub x: i8,
    pub y: i8,
    pub tile: u16,
    pub second_palette: u8,
    pub end: u8,
}

record!(MarkSprite, 6, r => {
    let x = r.i8()?;
    let y = r.i8()?;
    let tile = r.u16()?;
    let second_palette = r.u8()?;
    let end = r.u8()?;
    MarkSprite { x, y, tile, second_palette, end }
});

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct HopStep {
    pub x: i8,
    pub y: i8,
}

record!(HopStep, 2, r => {
    let x = r.i8()?;
    let y = r.i8()?;
    HopStep { x, y }
});

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PathTurn {
    pub way_back: u8,
    pub facing: u8,
}

record!(PathTurn, 2, r => {
    let way_back = r.u8()?;
    let facing = r.u8()?;
    PathTurn { way_back, facing }
});

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PathLook {
    pub ahead: i8,
    pub side: i8,
    pub other_side: i8,
    pub end: i8,
    pub corner_side: i8,
    pub corner_other_side: i8,
}

record!(PathLook, 6, r => {
    let ahead = r.i8()?;
    let side = r.i8()?;
    let other_side = r.i8()?;
    let end = r.i8()?;
    let corner_side = r.i8()?;
    let corner_other_side = r.i8()?;
    PathLook { ahead, side, other_side, end, corner_side, corner_other_side }
});

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EnemyMove {
    pub frames: u8,
    pub routine: u8,
}

record!(EnemyMove, 2, r => {
    let frames = r.u8()?;
    let routine = r.u8()?;
    EnemyMove { frames, routine }
});

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SpeedStep {
    pub dots: u8,
    pub delay: u8,
}

record!(SpeedStep, 2, r => {
    let dots = r.u8()?;
    let delay = r.u8()?;
    SpeedStep { dots, delay }
});

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DissolveFade {
    pub kind: u8,
    pub change: ColourChange,
}

record!(DissolveFade, 9, r => {
    let kind = r.u8()?;
    let change = ColourChange::read(r)?;
    DissolveFade { kind, change }
});

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FlashTime {
    pub clock: u8,
    pub frames: u8,
}

record!(FlashTime, 2, r => {
    let clock = r.u8()?;
    let frames = r.u8()?;
    FlashTime { clock, frames }
});

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SpecialEnemyWish {
    pub kind: u16,
    pub wish: u8,
    pub first_colour: u8,
}

record!(SpecialEnemyWish, 4, r => {
    let kind = r.u16()?;
    let wish = r.u8()?;
    let first_colour = r.u8()?;
    SpecialEnemyWish { kind, wish, first_colour }
});

#[derive(Clone, Debug)]
pub struct BtlgfxFiguresTables {
    pub state_looks: Vec<StateLook>,
    pub state_marks: Vec<[MarkSprite; 4]>,
    pub state_mark_frames: Vec<u8>,
    pub glow_colours: Vec<[u16; GLOW_STEPS]>,
    pub state_figure_colours: Vec<u16>,
    pub pointer_colours: Vec<u16>,
    pub mark_colours: Vec<[u16; 3]>,
    pub number_colours: Vec<[u16; 4]>,
    pub panel_colours: Vec<u16>,
    pub hop_ways: Vec<[HopStep; HOP_STEPS]>,
    pub number_bounces: Vec<[i8; BOUNCE_STEPS]>,
    pub fallen_pictures: Vec<[u8; 4]>,
    pub path_turns: Vec<PathTurn>,
    pub path_looks: Vec<PathLook>,
    pub strikes_from_near: Vec<u8>,
    pub enemy_moves: Vec<EnemyMove>,
    pub speed_steps: Vec<SpeedStep>,
    pub walk_pauses: Vec<[u8; 4]>,
    pub shake_frames: Vec<[u8; 8]>,
    pub shake_layers: Vec<[u8; 4]>,
    pub dissolve_fade: Vec<DissolveFade>,
    pub dissolve_steps: Vec<u8>,
    pub flash_times: Vec<[FlashTime; 2]>,
    pub flash_steps: Vec<[u8; 2]>,
    pub special_enemies: Vec<SpecialEnemyWish>,
    pub enemy_names_hidden: Vec<u8>,
}

impl BtlgfxFiguresTables {
    pub fn load(data: &Data) -> Result<Self, DataError> {
        Ok(Self {
            state_looks: data.records::<StateLook>("state_looks", STATE_LOOK_ROWS as u32)?,
            state_marks: data
                .records::<[MarkSprite; 4]>("state_marks", STATE_MARKS as u32)?,
            state_mark_frames: data.records::<u8>("state_mark_frames", 7)?,
            glow_colours: data
                .records::<[u16; GLOW_STEPS]>("glow_colours", GLOWS as u32)?,
            state_figure_colours: data.records::<u16>("state_figure_colours", 2)?,
            pointer_colours: data.records::<u16>("pointer_colours", GLOW_STEPS as u32)?,
            mark_colours: data.records::<[u16; 3]>("mark_colours", 2)?,
            number_colours: data.records::<[u16; 4]>("number_colours", 2)?,
            panel_colours: data.records::<u16>("panel_colours", 3)?,
            hop_ways: data.records::<[HopStep; HOP_STEPS]>("hop_ways", HOPS as u32)?,
            number_bounces: data
                .records::<[i8; BOUNCE_STEPS]>("number_bounces", 2)?,
            fallen_pictures: data.records::<[u8; 4]>("fallen_pictures", 7)?,
            path_turns: data.records::<PathTurn>("path_turns", HOPS as u32)?,
            path_looks: data.records::<PathLook>("path_looks", 4)?,
            strikes_from_near: data.records::<u8>("strikes_from_near", 7)?,
            enemy_moves: data.records::<EnemyMove>("enemy_moves", 26)?,
            speed_steps: data.records::<SpeedStep>("speed_steps", 8)?,
            walk_pauses: data.records::<[u8; 4]>("walk_pauses", 4)?,
            shake_frames: data.records::<[u8; 8]>("shake_frames", 2)?,
            shake_layers: data.records::<[u8; 4]>("shake_layers", 2)?,
            dissolve_fade: data.records::<DissolveFade>("dissolve_fade", 1)?,
            dissolve_steps: data.records::<u8>("dissolve_steps", 8)?,
            flash_times: data.records::<[FlashTime; 2]>("flash_times", 8)?,
            flash_steps: data.records::<[u8; 2]>("flash_steps", 8)?,
            special_enemies: data
                .records::<SpecialEnemyWish>("special_enemies", SPECIAL_ENEMIES as u32)?,
            enemy_names_hidden: data.records::<u8>("enemy_names_hidden", 251)?,
        })
    }
}

// ---- btlgfx_windows_tables.h ----

pub const BATTLE_LETTERS: usize = 256;
pub const BATTLE_COMMON_TILES: usize = 0x200;
pub const WINDOW_FRAMES: usize = 3;
pub const HEADING_LETTERS: usize = 18;
pub const COMMAND_WINDOW_ROWS: usize = 6;
pub const COMMAND_WINDOW_COLUMNS: usize = 7;
pub const MESSAGE_COLUMNS: usize = 32;
pub const MESSAGE_ROWS: usize = 3;
pub const COMMAND_WORDS_ROWS: usize = 6;
pub const COMMAND_WORDS_LETTERS: usize = 7;
pub const TECHNIQUE_SIDE_ROWS: usize = 6;
pub const TECHNIQUE_SIDE_LETTERS: usize = 9;

pub const FRAME_PANEL: usize = 0;
pub const FRAME_TECHNIQUES: usize = 1;
pub const FRAME_ITEMS: usize = 2;

pub const WORDS_TECHNIQUE: u8 = 0;
pub const WORDS_COMBO: u8 = 1;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum WindowFrame {
    #[default]
    Panel = 0,
    Techniques = 1,
    Items = 2,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum CommandWords {
    #[default]
    Technique = 0,
    Combo = 1,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TechniqueHeading {
    pub letters: [u8; HEADING_LETTERS],
    pub marks: [u8; HEADING_LETTERS],
}

record!(TechniqueHeading, 36, r => {
    let letters = <[u8; HEADING_LETTERS] as DataRecord>::read(r)?;
    let marks = <[u8; HEADING_LETTERS] as DataRecord>::read(r)?;
    TechniqueHeading { letters, marks }
});

pub type WindowFrameCells = [[Cell; MESSAGE_COLUMNS]; COMMAND_WINDOW_ROWS];

#[derive(Clone, Debug)]
pub struct BtlgfxWindowsTables<'a> {
    pub battle_font: Vec<Tile>,
    pub battle_common_tiles: Vec<Tile>,
    pub battle_text_colours: Vec<[u16; 4]>,
    pub window_frames: Vec<WindowFrameCells>,
    pub message_frame: Vec<[Cell; MESSAGE_COLUMNS]>,
    pub command_window_frame: Vec<[Cell; COMMAND_WINDOW_COLUMNS]>,
    pub command_words: Vec<[[u8; COMMAND_WORDS_LETTERS]; COMMAND_WORDS_ROWS]>,
    pub technique_window_side: Vec<[u8; TECHNIQUE_SIDE_LETTERS]>,
    pub technique_headings: Vec<TechniqueHeading>,
    pub message_times: Vec<u8>,
    pub message_sounds: Vec<u8>,
    pub battle_messages: BlockSet<'a>,
    pub enemy_speeches: BlockSet<'a>,
    pub technique_helps: BlockSet<'a>,
}

impl<'a> BtlgfxWindowsTables<'a> {
    pub fn load(data: &'a Data) -> Result<Self, DataError> {
        Ok(Self {
            battle_font: data.records::<Tile>("battle_font", BATTLE_LETTERS as u32)?,
            battle_common_tiles: data
                .records::<Tile>("battle_common_tiles", BATTLE_COMMON_TILES as u32)?,
            battle_text_colours: data.records::<[u16; 4]>("battle_text_colours", 2)?,
            window_frames: data
                .records::<WindowFrameCells>("window_frames", WINDOW_FRAMES as u32)?,
            message_frame: data
                .records::<[Cell; MESSAGE_COLUMNS]>("message_frame", MESSAGE_ROWS as u32)?,
            command_window_frame: data.records::<[Cell; COMMAND_WINDOW_COLUMNS]>(
                "command_window_frame",
                COMMAND_WINDOW_ROWS as u32,
            )?,
            command_words: data.records::<[[u8; COMMAND_WORDS_LETTERS]; COMMAND_WORDS_ROWS]>(
                "command_words",
                2,
            )?,
            technique_window_side: data.records::<[u8; TECHNIQUE_SIDE_LETTERS]>(
                "technique_window_side",
                TECHNIQUE_SIDE_ROWS as u32,
            )?,
            technique_headings: data
                .records::<TechniqueHeading>("technique_headings", 2)?,
            message_times: data.records::<u8>("message_times", 8)?,
            message_sounds: data.records::<u8>("message_sounds", 16)?,
            battle_messages: data.blocks("battle_messages", 14)?,
            enemy_speeches: data.blocks("enemy_speeches", 0)?,
            technique_helps: data.blocks("technique_helps", 0)?,
        })
    }
}

// ---- btlgfx_scene_tables.h ----

pub const SCENE_PICTURES: usize = 5;
pub const SCENE_SHEETS: usize = 4;
pub const SCENE_SHEET_TILES: usize = 128;
pub const SCENE_FIRST_TILE: u16 = 0x100;
pub const SCENE_MAP_CELLS: usize = 32;
pub const SCENE_COLOUR_SETS: usize = 9;
pub const SCENE_WAVE_LINES: usize = 32;
pub const SCENE_AROUND: usize = 28;
pub const SCENE_WIDE_CELLS: usize = SCENE_MAP_CELLS + 2 * SCENE_AROUND;

pub type LastBattleMap = [[Cell; SCENE_MAP_CELLS]; SCENE_MAP_CELLS];
pub type SceneWideMap = [[Cell; SCENE_WIDE_CELLS]; SCENE_MAP_CELLS];
pub type SceneColours = [[u16; 16]; 3];

#[derive(Clone, Debug)]
pub struct BtlgfxSceneTables<'a> {
    pub scene_pictures: Vec<[u8; SCENE_SHEETS]>,
    pub last_battle_maps: Vec<LastBattleMap>,
    pub scene_wide_maps: Vec<SceneWideMap>,
    pub scene_side_art: BlockSet<'a>,
    pub scene_colours: Vec<SceneColours>,
    pub scene_other_colours: Vec<[u16; 16]>,
    pub scene_colour_sets: Vec<[u16; 14]>,
    pub scene_starts: Vec<[u8; 14]>,
    pub scene_waves: Vec<[i8; 2]>,
}

impl<'a> BtlgfxSceneTables<'a> {
    pub fn load(data: &'a Data) -> Result<Self, DataError> {
        Ok(Self {
            scene_pictures: data
                .records::<[u8; SCENE_SHEETS]>("scene_pictures", SCENE_PICTURES as u32)?,
            last_battle_maps: data
                .records::<LastBattleMap>("last_battle_maps", SCENE_PICTURES as u32)?,
            scene_wide_maps: data
                .records::<SceneWideMap>("scene_wide_maps", SCENE_PICTURES as u32)?,
            scene_side_art: data.blocks("scene_side_art", SCENE_PICTURES as u32)?,
            scene_colours: data
                .records::<SceneColours>("scene_colours", SCENE_PICTURES as u32)?,
            scene_other_colours: data.records::<[u16; 16]>("scene_other_colours", 3)?,
            scene_colour_sets: data
                .records::<[u16; 14]>("scene_colour_sets", SCENE_COLOUR_SETS as u32)?,
            scene_starts: data.records::<[u8; 14]>("scene_starts", 3)?,
            scene_waves: data
                .records::<[i8; 2]>("scene_waves", SCENE_WAVE_LINES as u32)?,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn battle_gfx_record_sizes_match_convert_formats() {
        assert_eq!(ActionArt::SIZE, 12);
        assert_eq!(ActionScriptHead::SIZE, 128);
        assert_eq!(ActionFrame::SIZE, 6);
        assert_eq!(ActionFrameSet::SIZE, 80);
        assert_eq!(ActionColour::SIZE, 4);
        assert_eq!(EffectPiece::SIZE, 8);
        assert_eq!(EffectLayout::SIZE, 4);
        assert_eq!(EffectRecord::SIZE, 8);
        assert_eq!(<EffectPicture as DataRecord>::SIZE, 16 * 16 * 6);
        assert_eq!(ModelCorner::SIZE, 4);
        assert_eq!(ColourChange::SIZE, 8);
        assert_eq!(StateLook::SIZE, 4);
        assert_eq!(MarkSprite::SIZE, 6);
        assert_eq!(HopStep::SIZE, 2);
        assert_eq!(PathTurn::SIZE, 2);
        assert_eq!(PathLook::SIZE, 6);
        assert_eq!(EnemyMove::SIZE, 2);
        assert_eq!(SpeedStep::SIZE, 2);
        assert_eq!(DissolveFade::SIZE, 9);
        assert_eq!(FlashTime::SIZE, 2);
        assert_eq!(SpecialEnemyWish::SIZE, 4);
        assert_eq!(TechniqueHeading::SIZE, 36);
        assert_eq!(<LastBattleMap as DataRecord>::SIZE, 32 * 32 * 6);
        assert_eq!(<SceneWideMap as DataRecord>::SIZE, 32 * 88 * 6);
        assert_eq!(<SceneColours as DataRecord>::SIZE, 3 * 16 * 2);
    }
}
