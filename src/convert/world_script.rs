//! `world_script.py`: the scripts of the world maps, as steps of numbers
//! (`data/world_script_tables.h`), and the pictures of what goes about on
//! them. Both cartridges have the same ones, but for the signs with the years.

use std::collections::{HashMap, HashSet};

use crate::convert::cartridge::Cartridge;
use crate::convert::pack::Pack;
use crate::convert::CResult;

const ENGINE_BANK: u32 = 0xC2;
const WORLD_BANK: u32 = 0x7F;
const PICTURE_BANK: u32 = 0xC3;
const FIRST_STORED: u32 = 0x0400;
const RECORDS: u32 = 0xC6FD00;
const PLACES: u32 = 0xC6FFC0;
const SCRIPTS: u32 = 0xC6FFE0;
const RECORD_PLACES: usize = 21;
const RECORD_SCRIPTS: usize = 22;
const PICTURE_LIST: u32 = 0xC3E000;
const PICTURES: usize = 166;
const MARK_PICTURES: ((u32, u32), (u32, u32)) = ((0xC26A18, 0xC26A20), (0xC2696C, 0xC26974));
const NAME_PARTS: (u32, u32) = (0xC257C7, 0xC257D0);
const NAME_PART_COUNT: usize = 6;
const WORLDS: usize = 8;
const NO_STEP: i64 = 0xFFFF;

const ENGINE_SCRIPTS: [u32; 16] = [
    0x2EC1, 0x2EC4, 0x2EC7, 0x2ED0, 0x31A8, 0x4A9B, 0x4AAD, 0x4B8C, 0x4C8F, 0x69F8, 0x69FF, 0x6A0A,
    0x74B3, 0x74B8, 0x7504, 0x74AE,
];
const TRAIL_SCRIPT: u32 = 0x4C48;
const GROUND_SCRIPT: u32 = 0x159E;

const COMMANDS_TEXT: &str = r#"
Reset:1 Palette:2 Depth:2 Upload:10 Colours:6 OpenMap:5 Halt:1 SetTile:5 TakeOver:4 StartScript:4 Clear:2 Up:2 Down:2 Set:3
SetBits:3 ClearBits:3 ClearByte:3 UpByte:3 DownByte:3 SetByte:4 SetByteBits:4 ClearByteBits:4 CopyOut:4 CopyIn:4 CopyField:3
CopyByte:5 GoTo:3 Loop:3:2 IfZero:3:2 IfNotZero:3:2 IfNot:4:3 If:4:3 IfBits:4:3 IfNoBits:4:3 IfByteZero:4:3 IfByteNotZero:4:3
IfByteNot:5:4 IfByte:5:4 IfByteBits:5:4 IfNoByteBits:5:4 FadeOut:2 FadeIn:2 IntoBlocks:3 FromBlocks:3 SetPlace:5 Skip:2
SpeedAcross:5 SpeedDown:5 SetPicture:2 Move:2 ScrollMap:2 SendTiles:8 Run:3 StartObject:3 Call:3 Return:1 Wait:2 Show:2
StopIfOlder:3 Sound:3 SoundOther:3 SongIfFree:2 DrawLayer:2 GoAcross:5 GoDown:5 HaltAgain:1 StartObjectKept:3
StartScriptKept:4 PlaceOn:3 PlaceOff:3 Add:3 Take:3 AddByte:4 TakeByte:4 Song:2 SoundAny:5 IfByteBelow:5:4 IfByteFrom:5:4
RunFar:4 CopyTiles:9 ShowTile:5 ScrollLayer:3 End:1
"#;
const LAST: [&str; 3] = ["End", "Return", "GoTo"];

const COLOURS: [(u32, u32, &str, i64); 5] = [
    (0x7EC000, 48, "BESIDE", 0),
    (0x7EC600, 16, "OF_ALL", 0),
    (0x7F8C00, 8, "ASKED_FOR", 0),
    (0x7F8D00, 8, "OF_WORLD", 8),
    (0xC6F5E0, 3, "FIXED", 0),
];

const BYTES_MAP: [(u32, &str); 26] = [
    (0x0000, "ANSWER"),
    (0x0041, "MAIN"),
    (0x0042, "SUB"),
    (0x0043, "WINDOW_MAIN"),
    (0x0044, "WINDOW_SUB"),
    (0x0047, "FIXED_BLUE"),
    (0x0048, "FIXED_RED"),
    (0x0049, "FIXED_GREEN"),
    (0x001E, "MODE"),
    (0x00F0, "BUTTONS"),
    (0x00F1, "OTHER_BUTTONS"),
    (0x0102, "PLACE_X"),
    (0x0103, "PLACE_Y"),
    (0x0104, "PARTY_WAY"),
    (0x027C, "MAIN_STATE"),
    (0x027E, "TRAVEL_BY"),
    (0x027F, "TRAVEL_BY_BEFORE"),
    (0x028F, "CRAFT"),
    (0x0294, "EPOCH_STATUS"),
    (0x029E, "DACTYL_STATUS"),
    (0x1B30, "CHANCE"),
    (0x1B43, "EVENT_OVER"),
    (0x1B48, "MARK"),
    (0x1B58, "PLACE_NAME"),
    (0x1BA6, "STORY_POINT"),
    (0x1BF7, "STILL"),
];

const WORDS_MAP: [(u32, &str, i64); 17] = [
    (0x0100, "PLACE", 0),
    (0x0290, "EPOCH_X", 0),
    (0x0292, "EPOCH_Y", 0),
    (0x029F, "WORLD_OF_EPOCH", 0),
    (0x02A2, "AIR_PLACE_X", 0),
    (0x02A4, "AIR_PLACE_Y", 0),
    (0x02AF, "CHOSEN_TIME", 0),
    (0x1BF1, "MOVED_X", 0),
    (0x1BF3, "MOVED_Y", 0),
    (0x00E3, "LAYER_1_COLUMN", 0),
    (0x00E5, "LAYER_2_COLUMN", 0),
    (0x00E7, "LAYER_1_ROW", 0),
    (0x00E9, "LAYER_2_ROW", 0),
    (0x0920, "COLOUR", 0),
    (0x0922, "COLOUR", 1),
    (0x0924, "COLOUR", 2),
    (0x0926, "COLOUR", 3),
];

const RUNS: [(u32, u32, &str); 3] = [
    (0x1B9B, 11, "REGION_SONG"),
    (0x1BA3, 3, "PARTY_MEMBER"),
    (0x1BA7, 16, "EVENT_FLAGS"),
];

const NUMBERS_FROM: i64 = 34;
const NUMBERS: i64 = 16;
const LOOP_BYTE: i64 = 30;
const WAY: i64 = 40;
const LOOK: i64 = 15;
const TILE_LOW: i64 = 16;
const TILE_HIGH: i64 = 17;
const X_LOW: i64 = 20;
const X_HIGH: i64 = 21;
const Y_LOW: i64 = 24;
const Y_HIGH: i64 = 25;
const GROUND_BYTES: [(i64, &str); 4] = [
    (26, "GROUND_TILT"),
    (36, "GROUND_SIZE"),
    (42, "GROUND_X"),
    (44, "GROUND_Y"),
];

const PICTURE_BYTES: [usize; 8] = [2, 2, 2, 2, 4, 2, 8, 1];
const FIELD_CLEAR: u8 = 0;
const FIELD_UP: u8 = 1;
const FIELD_DOWN: u8 = 2;
const GO_BACK: u8 = 3;
const SHOW: u8 = 4;
const NOTHING: u8 = 5;
const OVER: u8 = 7;
const KEPT_TILES: i64 = 0x7EC800;

const ENUM_VALUES: &[(&str, i64)] = &[
    // WorldValue
    ("VALUE_NUMBER", 0),
    ("VALUE_X", 17),
    ("VALUE_Y", 18),
    ("VALUE_TILE", 19),
    ("VALUE_IN_FRONT", 20),
    ("VALUE_UNSORTED", 21),
    ("VALUE_LARGE", 22),
    ("VALUE_ON_MAP", 23),
    ("VALUE_STOPPED", 24),
    ("VALUE_WAY", 25),
    ("VALUE_TRAVEL_BY", 26),
    ("VALUE_TRAVEL_BY_BEFORE", 27),
    ("VALUE_CRAFT", 28),
    ("VALUE_CHOSEN_TIME", 29),
    ("VALUE_EPOCH_STATUS", 30),
    ("VALUE_EPOCH_X", 31),
    ("VALUE_EPOCH_Y", 32),
    ("VALUE_WORLD_OF_EPOCH", 33),
    ("VALUE_DACTYL_STATUS", 34),
    ("VALUE_AIR_PLACE_X", 35),
    ("VALUE_AIR_PLACE_Y", 36),
    ("VALUE_PLACE", 37),
    ("VALUE_PLACE_X", 38),
    ("VALUE_PLACE_Y", 39),
    ("VALUE_PARTY_WAY", 40),
    ("VALUE_PARTY_MEMBER", 41),
    ("VALUE_PARTY_MEMBER_END", 44),
    ("VALUE_ANSWER", 44),
    ("VALUE_MAIN_STATE", 45),
    ("VALUE_EVENT_OVER", 46),
    ("VALUE_PLACE_NAME", 47),
    ("VALUE_STILL", 48),
    ("VALUE_MARK", 49),
    ("VALUE_CHANCE", 50),
    ("VALUE_BUTTONS", 51),
    ("VALUE_OTHER_BUTTONS", 52),
    ("VALUE_MOVED_X", 53),
    ("VALUE_MOVED_Y", 54),
    ("VALUE_LAYER_1_COLUMN", 55),
    ("VALUE_LAYER_2_COLUMN", 56),
    ("VALUE_LAYER_1_ROW", 57),
    ("VALUE_LAYER_2_ROW", 58),
    ("VALUE_STORY_POINT", 59),
    ("VALUE_REGION_SONG", 60),
    ("VALUE_REGION_SONG_END", 71),
    ("VALUE_EVENT_FLAGS", 71),
    ("VALUE_EVENT_FLAGS_END", 87),
    ("VALUE_COLOUR", 87),
    ("VALUE_COLOUR_END", 91),
    ("VALUE_MODE", 91),
    ("VALUE_MAIN", 92),
    ("VALUE_SUB", 93),
    ("VALUE_WINDOW_ALL", 94),
    ("VALUE_WINDOW_USE_1", 95),
    ("VALUE_WINDOW_USE_2", 96),
    ("VALUE_WINDOW_USE_3", 97),
    ("VALUE_WINDOW_USE_SPRITES", 98),
    ("VALUE_WINDOW_USE_COLOUR", 99),
    ("VALUE_WINDOW_JOIN_COLOUR", 100),
    ("VALUE_WINDOW_MAIN", 101),
    ("VALUE_WINDOW_SUB", 102),
    ("VALUE_MATHS_OFF", 103),
    ("VALUE_MATHS_WITH_SUB", 104),
    ("VALUE_MATHS_SUBTRACT", 105),
    ("VALUE_MATHS_HALF", 106),
    ("VALUE_MATHS_LAYERS", 107),
    ("VALUE_FIXED_RED", 108),
    ("VALUE_FIXED_GREEN", 109),
    ("VALUE_FIXED_BLUE", 110),
    ("VALUE_LINES_1", 111),
    ("VALUE_LINES_2", 112),
    ("VALUE_GROUND_TILT", 113),
    ("VALUE_GROUND_SIZE", 114),
    ("VALUE_GROUND_X", 115),
    ("VALUE_GROUND_Y", 116),
    // WorldCommand
    ("STEP_END", 0),
    ("STEP_RESET", 1),
    ("STEP_SET_PALETTE", 2),
    ("STEP_SET_DEPTH", 3),
    ("STEP_PUT_TILES", 4),
    ("STEP_COLOURS", 5),
    ("STEP_OPEN_MAP", 6),
    ("STEP_SET_TILE", 7),
    ("STEP_COPY_TILES", 8),
    ("STEP_TAKE_OVER", 9),
    ("STEP_START_SCRIPT", 10),
    ("STEP_START_SCRIPT_KEPT", 11),
    ("STEP_START_OBJECT", 12),
    ("STEP_SET", 13),
    ("STEP_ADD", 14),
    ("STEP_SET_BITS", 15),
    ("STEP_CLEAR_BITS", 16),
    ("STEP_COPY", 17),
    ("STEP_GO_TO", 18),
    ("STEP_LOOP", 19),
    ("STEP_IF", 20),
    ("STEP_IF_NOT", 21),
    ("STEP_IF_BITS", 22),
    ("STEP_IF_NO_BITS", 23),
    ("STEP_IF_BELOW", 24),
    ("STEP_IF_FROM", 25),
    ("STEP_CALL", 26),
    ("STEP_RETURN", 27),
    ("STEP_FADE_OUT", 28),
    ("STEP_FADE_IN", 29),
    ("STEP_INTO_BLOCKS", 30),
    ("STEP_FROM_BLOCKS", 31),
    ("STEP_SET_PLACE", 32),
    ("STEP_SPEED_ACROSS", 33),
    ("STEP_SPEED_DOWN", 34),
    ("STEP_SET_PICTURE", 35),
    ("STEP_MOVE", 36),
    ("STEP_SHOW", 37),
    ("STEP_WAIT", 38),
    ("STEP_GO_ACROSS", 39),
    ("STEP_GO_DOWN", 40),
    ("STEP_SCROLL_MAP", 41),
    ("STEP_SCROLL_LAYER", 42),
    ("STEP_DRAW_LAYER", 43),
    ("STEP_RUN", 44),
    ("STEP_PLACE_ON", 45),
    ("STEP_PLACE_OFF", 46),
    ("STEP_SOUND", 47),
    ("STEP_SONG", 48),
    // WorldColours
    ("COLOURS_OF_WORLD", 0),
    ("COLOURS_BESIDE", 1),
    ("COLOURS_OF_ALL", 2),
    ("COLOURS_ASKED_FOR", 3),
    ("COLOURS_FIXED", 4),
    ("COLOURS_OF_DIAL", 5),
    // WorldPlaceList
    ("LIST_EXITS", 0),
    ("LIST_EVENTS", 1),
    // WorldTilesTo
    ("TILES_TO_SPRITES", 0),
    ("TILES_TO_LAYER_3", 1),
    ("CELLS_TO_LAYER_3", 2),
    // WorldObjectKind
    ("OBJECT_NONE", 0),
    ("OBJECT_SCRIPT", 1),
    ("OBJECT_MUSIC", 2),
    ("OBJECT_TRAVEL", 3),
    ("OBJECT_PLACE_WATCH", 4),
    ("OBJECT_PLACE_NAME", 5),
    ("OBJECT_LEADER", 6),
    ("OBJECT_FOLLOWER", 7),
    ("OBJECT_EPOCH", 8),
    ("OBJECT_EPOCH_SHADOW", 9),
    ("OBJECT_AIR_PLACE_WATCH", 10),
    ("OBJECT_DACTYL", 11),
    ("OBJECT_DACTYL_SHADOW", 12),
    ("OBJECT_WING_DACTYL", 13),
    ("OBJECT_WING_SHADOW", 14),
    ("OBJECT_LAYER_3_DRIFT", 15),
    ("OBJECT_LAYER_3_WAVE_DRIFT", 16),
    ("OBJECT_LAYER_3_WAVE", 17),
    ("OBJECT_LAYER_3_SLIDE", 18),
    ("OBJECT_LAYER_3_INTERLACE", 19),
    ("OBJECT_LAYER_3_SLIDE_FAST", 20),
    ("OBJECT_LAYER_1_CREEP", 21),
    ("OBJECT_FADE_OUT", 22),
    ("OBJECT_FADE_IN", 23),
    ("OBJECT_INTO_BLOCKS", 24),
    ("OBJECT_FROM_BLOCKS", 25),
    ("OBJECT_ERA_TURN", 26),
    ("OBJECT_ERA_PARTY", 27),
    ("OBJECT_ERA_CRAFT", 28),
    ("OBJECT_ERA_NAME", 29),
    ("OBJECT_NEEDLE", 30),
    ("OBJECT_RIPPLE", 31),
    ("OBJECT_SIGN", 32),
    // WorldRoutine
    ("ROUTINE_ASK_TILES", 0),
    ("ROUTINE_ASK_LAYER_3", 1),
    ("ROUTINE_ASK_SPRITES", 2),
    ("ROUTINE_ASK_COLOURS", 3),
    ("ROUTINE_MAKE_BLOCK_PATTERN", 4),
    ("ROUTINE_KEEP_PARTY", 5),
    ("ROUTINE_FLAG_A", 6),
    ("ROUTINE_FLAG_B", 7),
    ("ROUTINE_ASK_FLAG", 8),
    ("ROUTINE_BYTE_A", 9),
    ("ROUTINE_BYTE_B", 10),
    ("ROUTINE_STORY_BYTE", 11),
    ("ROUTINE_ASK_STORY_NUMBER", 12),
    ("ROUTINE_CLEAR_SHARED", 13),
    ("ROUTINE_SONG_PLAYING", 14),
    ("ROUTINE_KEEP_SONG_IN_BATTLE", 15),
    ("ROUTINE_CHANGE_SONG_IN_BATTLE", 16),
    ("ROUTINE_NOTE_LEFT_PLACE", 17),
    ("ROUTINE_REGION_SONG", 18),
    ("ROUTINE_DRAW_WORLD_SMALL", 19),
    ("ROUTINE_ERA_BACKDROP", 20),
    ("ROUTINE_ERA_TILE_MAP", 21),
    ("ROUTINE_PLACE_BELOW", 22),
    ("ROUTINE_PLACE_BELOW_AT_SPOT", 23),
    ("ROUTINE_PICK_SPEED", 24),
    ("ROUTINE_IS_ON_SCREEN", 25),
    ("ROUTINE_SPEED_UP_DOWN", 26),
    ("ROUTINE_NUDGE_RIGHT", 27),
    ("ROUTINE_PLACE_IN_FIRST_SQUARE", 28),
    ("ROUTINE_PLACE_IN_SECOND_SQUARE", 29),
    ("ROUTINE_PLACE_IN_VIEW", 30),
    ("ROUTINE_SPEED_UP_BY_SLOT", 31),
    ("ROUTINE_PLACE_ON_RIM", 32),
    ("ROUTINE_DRIFT_FASTER", 33),
    ("ROUTINE_START_WINDOW_1", 34),
    ("ROUTINE_START_WINDOW_2", 35),
    ("ROUTINE_CIRCLE", 36),
    ("ROUTINE_SECOND_CIRCLE", 37),
    ("ROUTINE_FLAT_CIRCLE_1", 38),
    ("ROUTINE_FLAT_CIRCLE_2", 39),
    ("ROUTINE_LONG_CIRCLE_1", 40),
    ("ROUTINE_LONG_CIRCLE_2", 41),
    ("ROUTINE_NOISE_START", 42),
    ("ROUTINE_NOISE_MOVE", 43),
    ("ROUTINE_NOISE_SHOW", 44),
    ("ROUTINE_NOISE_REST", 45),
    ("ROUTINE_SWAY_START", 46),
    ("ROUTINE_SWAY_MOVE", 47),
    ("ROUTINE_HEAVE_START", 48),
    ("ROUTINE_HEAVE_MOVE", 49),
    ("ROUTINE_LIGHT_START", 50),
    ("ROUTINE_LIGHT_MOVE", 51),
    ("ROUTINE_GROUND_LIGHT_START", 52),
    ("ROUTINE_GROUND_LIGHT_MOVE", 53),
    ("ROUTINE_WIPE_START", 54),
    ("ROUTINE_WIPE_STEP", 55),
    ("ROUTINE_LAYER_1_HEAVE_START", 56),
    ("ROUTINE_LAYER_1_HEAVE_MOVE", 57),
    ("ROUTINE_GROUND_START", 58),
    ("ROUTINE_GROUND_DRAW", 59),
    ("ROUTINE_GROUND_TURN", 60),
    ("ROUTINE_EPOCH_SHOW_WAY", 61),
    ("ROUTINE_EPOCH_LEAP_AHEAD", 62),
    // WorldPictureCommand
    ("PICTURE_END", 0),
    ("PICTURE_SHOW", 1),
    ("PICTURE_NOTHING", 2),
    ("PICTURE_GO_TO", 3),
    ("PICTURE_ADD", 4),
    ("PICTURE_CLEAR", 5),
    ("PICTURE_PUT_TILES", 6),
];

fn enum_value(name: &str) -> CResult<i64> {
    ENUM_VALUES
        .iter()
        .find(|(key, _)| *key == name)
        .map(|(_, value)| *value)
        .ok_or_else(|| format!("world_script: unknown enum name {name}"))
}

fn is_nothing_left(place: u32) -> bool {
    matches!(
        place,
        0x003B
            | 0x004C
            | 0x2101
            | 0x0010..=0x001A
            | 0x0020
            | 0x0021
            | 0x0026
            | 0x0027
            | 0x0034
            | 0x0036
    )
}

fn signed(byte: u8) -> i64 {
    if byte & 0x80 != 0 {
        i64::from(byte) - 256
    } else {
        i64::from(byte)
    }
}

fn byte_at(data: &[u8], index: usize) -> CResult<i64> {
    data.get(index)
        .map(|value| i64::from(*value))
        .ok_or_else(|| format!("world_script: command is missing byte {index}"))
}

fn word_at(data: &[u8], index: usize) -> CResult<u32> {
    let low = byte_at(data, index)?;
    let high = byte_at(data, index + 1)?;
    Ok((low as u32) | ((high as u32) << 8))
}

#[derive(Clone, Debug)]
struct CommandSpec {
    name: String,
    size: usize,
    jump: Option<usize>,
}

fn parse_command_specs() -> CResult<Vec<CommandSpec>> {
    let mut out = Vec::new();
    for entry in COMMANDS_TEXT.split_whitespace() {
        let mut parts = entry.split(':');
        let name = parts
            .next()
            .ok_or_else(|| "world_script: empty command entry".to_owned())?
            .to_owned();
        let size = parts
            .next()
            .ok_or_else(|| format!("world_script: command {name} has no size"))?
            .parse::<usize>()
            .map_err(|_| format!("world_script: bad size for command {name}"))?;
        let jump = match parts.next() {
            Some(text) => Some(
                text.parse::<usize>()
                    .map_err(|_| format!("world_script: bad jump index for {name}"))?,
            ),
            None => None,
        };
        out.push(CommandSpec { name, size, jump });
    }
    Ok(out)
}

fn leads_to(name: &str, data: &[u8], jump: Option<usize>, at: u32) -> CResult<Option<u32>> {
    if name == "GoTo" {
        return Ok(Some(word_at(data, 1)? + 1));
    }
    if matches!(name, "Call" | "TakeOver" | "StartScript" | "StartScriptKept") {
        return Ok(Some(word_at(data, 1)?));
    }
    if let Some(index) = jump {
        let byte = *data
            .get(index)
            .ok_or_else(|| "world_script: jump byte out of range".to_owned())?;
        let target = i64::from(at) + signed(byte);
        let target = u32::try_from(target)
            .map_err(|_| "world_script: jump target out of range".to_owned())?;
        return Ok(Some(target));
    }
    Ok(None)
}

#[derive(Clone, Debug)]
struct Found {
    name: String,
    data: Vec<u8>,
    size: u32,
}

#[derive(Clone, Debug)]
enum ToRef {
    Value(i64),
    At(u32),
}

#[derive(Clone, Debug)]
struct Step {
    command: i64,
    what: i64,
    to: ToRef,
    x: i64,
    y: i64,
}

enum Source<'a> {
    Stored(&'a [u8]),
    Rom(&'a Cartridge),
}

impl Source<'_> {
    fn get(&self, place: u32) -> CResult<Vec<u8>> {
        match self {
            Self::Stored(stored) => {
                let offset = place
                    .checked_sub(FIRST_STORED)
                    .ok_or_else(|| "world_script: stored script before its first place".to_owned())?;
                let start = offset as usize;
                if start >= stored.len() {
                    return Ok(Vec::new());
                }
                let end = start.saturating_add(10).min(stored.len());
                Ok(stored
                    .get(start..end)
                    .ok_or_else(|| "world_script: stored script out of range".to_owned())?
                    .to_vec())
            }
            Self::Rom(rom) => Ok(rom.bytes(ENGINE_BANK << 16 | place, 10)?.to_vec()),
        }
    }
}

enum RoutineValue {
    None,
    Plain(&'static str),
    Given(&'static str, i64),
}

fn routine_of(kind: bool, address: u32) -> CResult<RoutineValue> {
    let result = if kind {
        // ROUTINES
        match address {
            0x26A8 | 0x27DE | 0x6400 | 0x7B9F => RoutineValue::None,
            0x2F0F => RoutineValue::Plain("REGION_SONG"),
            0x48A9 => RoutineValue::Plain("EPOCH_SHOW_WAY"),
            0x48CD => RoutineValue::Plain("EPOCH_LEAP_AHEAD"),
            0x65B2 => RoutineValue::Plain("ERA_TILE_MAP"),
            0x68F4 => RoutineValue::Plain("ERA_BACKDROP"),
            0x754D => RoutineValue::Plain("PLACE_BELOW"),
            0x7575 => RoutineValue::Plain("PLACE_BELOW_AT_SPOT"),
            0x7598 => RoutineValue::Plain("PICK_SPEED"),
            0x786F => RoutineValue::Plain("KEEP_PARTY"),
            0x78A1 => RoutineValue::Plain("IS_ON_SCREEN"),
            0x7911 => RoutineValue::Plain("CIRCLE"),
            0x7957 => RoutineValue::Plain("START_WINDOW_2"),
            0x7981 => RoutineValue::Plain("SECOND_CIRCLE"),
            0x79C8 => RoutineValue::Plain("SPEED_UP_DOWN"),
            0x79E0 => RoutineValue::Plain("NUDGE_RIGHT"),
            0x7A0C => RoutineValue::Plain("PLACE_IN_FIRST_SQUARE"),
            0x7A31 => RoutineValue::Plain("PLACE_IN_SECOND_SQUARE"),
            0x7A56 => RoutineValue::Plain("NOISE_START"),
            0x7AAF => RoutineValue::Plain("NOISE_MOVE"),
            0x7ADA => RoutineValue::Plain("NOISE_SHOW"),
            0x7AEB => RoutineValue::Plain("NOISE_REST"),
            0x7AFC => RoutineValue::Plain("ASK_TILES"),
            0x7B20 => RoutineValue::Plain("ASK_LAYER_3"),
            0x7B44 => RoutineValue::Plain("FLAG_A"),
            0x7B4F => RoutineValue::Plain("FLAG_B"),
            0x7B5A => RoutineValue::Given("ASK_SPRITES", 3),
            0x7BC4 => RoutineValue::Plain("ASK_FLAG"),
            0x7BD1 => RoutineValue::Plain("SONG_PLAYING"),
            0x7BD8 => RoutineValue::Plain("MAKE_BLOCK_PATTERN"),
            0x7C48 => RoutineValue::Plain("BYTE_A"),
            0x7C4F => RoutineValue::Plain("BYTE_B"),
            0x7C56 => RoutineValue::Plain("SWAY_START"),
            0x7C97 => RoutineValue::Plain("HEAVE_START"),
            0x7CD8 => RoutineValue::Plain("SWAY_MOVE"),
            0x7D5E => RoutineValue::Plain("HEAVE_MOVE"),
            _ => return Err(format!("world_script: unknown routine {address:04X}")),
        }
    } else {
        // FAR_ROUTINES
        match address {
            0xE000 | 0xE318 | 0xE448 => RoutineValue::Plain("START_WINDOW_1"),
            0xE028 => RoutineValue::Given("ASK_SPRITES", 2),
            0xE04D => RoutineValue::Given("ASK_COLOURS", 1),
            0xE072 => RoutineValue::Plain("LIGHT_START"),
            0xE101 => RoutineValue::Plain("PLACE_ON_RIM"),
            0xE170 => RoutineValue::Plain("GROUND_LIGHT_START"),
            0xE1FF => RoutineValue::Plain("GROUND_LIGHT_MOVE"),
            0xE237 => RoutineValue::Plain("ASK_STORY_NUMBER"),
            0xE241 => RoutineValue::Plain("WIPE_START"),
            0xE27E => RoutineValue::Plain("WIPE_STEP"),
            0xE2AF => RoutineValue::Plain("CLEAR_SHARED"),
            0xE2B5 => RoutineValue::Plain("DRIFT_FASTER"),
            0xE340 | 0xE470 => RoutineValue::Plain("START_WINDOW_2"),
            0xE368 => RoutineValue::Plain("FLAT_CIRCLE_1"),
            0xE391 => RoutineValue::Plain("FLAT_CIRCLE_2"),
            0xE498 => RoutineValue::Plain("LONG_CIRCLE_1"),
            0xE4BE => RoutineValue::Plain("LONG_CIRCLE_2"),
            0xE568 => RoutineValue::Plain("LIGHT_MOVE"),
            0xE595 => RoutineValue::Plain("LAYER_1_HEAVE_START"),
            0xE5C5 => RoutineValue::Plain("LAYER_1_HEAVE_MOVE"),
            0xE63D => RoutineValue::Plain("KEEP_SONG_IN_BATTLE"),
            0xE644 => RoutineValue::Plain("CHANGE_SONG_IN_BATTLE"),
            0xE64A => RoutineValue::Given("ASK_SPRITES", 13),
            0xE66F => RoutineValue::Given("ASK_COLOURS", 2),
            0xE694 => RoutineValue::Plain("PLACE_IN_VIEW"),
            0xE77F => RoutineValue::Plain("SPEED_UP_BY_SLOT"),
            0xE7FA => RoutineValue::Plain("DRAW_WORLD_SMALL"),
            0xE90F => RoutineValue::Plain("GROUND_START"),
            0xE9F5 => RoutineValue::Plain("GROUND_DRAW"),
            0xEE23 => RoutineValue::Plain("GROUND_TURN"),
            0xEE31 => RoutineValue::Plain("STORY_BYTE"),
            _ => return Err(format!("world_script: unknown far routine {address:04X}")),
        }
    };
    Ok(result)
}

fn object_name(address: u32) -> CResult<&'static str> {
    match address {
        0x2F94 => Ok("MUSIC"),
        0x309E => Ok("TRAVEL"),
        0x3264 => Ok("PLACE_WATCH"),
        0x5628 => Ok("PLACE_NAME"),
        0x3404 => Ok("LEADER"),
        0x3AE2 => Ok("FOLLOWER"),
        0x42DD => Ok("EPOCH"),
        0x495E => Ok("EPOCH_SHADOW"),
        0x49CF => Ok("AIR_PLACE_WATCH"),
        0x4CC5 => Ok("DACTYL"),
        0x504B => Ok("DACTYL_SHADOW"),
        0x5097 => Ok("WING_DACTYL"),
        0x5494 => Ok("WING_SHADOW"),
        0x75C3 => Ok("LAYER_3_DRIFT"),
        0x75FD => Ok("LAYER_3_WAVE_DRIFT"),
        0x7652 => Ok("LAYER_3_WAVE"),
        0x7702 => Ok("LAYER_3_SLIDE"),
        0x7759 => Ok("LAYER_3_INTERLACE"),
        0x77F2 => Ok("LAYER_3_SLIDE_FAST"),
        0x7849 => Ok("LAYER_1_CREEP"),
        0x67FA => Ok("ERA_PARTY"),
        0x683B => Ok("ERA_CRAFT"),
        0x68A3 => Ok("ERA_NAME"),
        _ => Err(format!("world_script: unknown object routine {address:04X}")),
    }
}

struct Script<'a> {
    source: Source<'a>,
    bank: u32,
    specs: &'a [CommandSpec],
    found: HashMap<u32, Found>,
    labels: HashSet<u32>,
    copies: &'a mut Vec<Vec<i64>>,
    ground: HashSet<u32>,
}

impl<'a> Script<'a> {
    fn new(
        source: Source<'a>,
        bank: u32,
        specs: &'a [CommandSpec],
        copies: &'a mut Vec<Vec<i64>>,
    ) -> Self {
        Self {
            source,
            bank,
            specs,
            found: HashMap::new(),
            labels: HashSet::new(),
            copies,
            ground: HashSet::new(),
        }
    }

    fn follow(&mut self, start: u32) -> CResult<()> {
        let mut todo = vec![start];
        self.labels.insert(start);
        while let Some(mut at) = todo.pop() {
            while !self.found.contains_key(&at) {
                let data = self.source.get(at)?;
                let code = *data
                    .first()
                    .ok_or_else(|| "world_script: script byte out of range".to_owned())?;
                let spec = self
                    .specs
                    .get(usize::from(code))
                    .ok_or_else(|| format!("world_script: unknown command {code}"))?;
                let name = spec.name.clone();
                let size = spec.size;
                let command = data.iter().take(size).copied().collect::<Vec<u8>>();
                let size_u32 = u32::try_from(size)
                    .map_err(|_| "world_script: command too long".to_owned())?;
                self.found.insert(
                    at,
                    Found {
                        name: name.clone(),
                        data: command,
                        size: size_u32,
                    },
                );
                if let Some(target) = leads_to(&name, &data, spec.jump, at)? {
                    self.labels.insert(target);
                    todo.push(target);
                }
                let stops = LAST.contains(&name.as_str())
                    || (matches!(name.as_str(), "Show" | "Wait" | "Move")
                        && byte_at(&data, 1)? == 0);
                if stops {
                    break;
                }
                at = at
                    .checked_add(size_u32)
                    .ok_or_else(|| "world_script: script address overflow".to_owned())?;
            }
        }
        Ok(())
    }

    /// What one object does that starts there.
    fn reached(&self, start: u32) -> CResult<HashSet<u32>> {
        let mut seen = HashSet::new();
        let mut todo = vec![start];
        while let Some(mut at) = todo.pop() {
            while !seen.contains(&at) {
                let Some(found) = self.found.get(&at) else {
                    break;
                };
                seen.insert(at);
                let code = *found
                    .data
                    .first()
                    .ok_or_else(|| "world_script: script byte out of range".to_owned())?;
                let spec = self
                    .specs
                    .get(usize::from(code))
                    .ok_or_else(|| format!("world_script: unknown command {code}"))?;
                if (matches!(found.name.as_str(), "GoTo" | "Call") || spec.jump.is_some())
                    && let Some(target) = leads_to(&found.name, &found.data, spec.jump, at)?
                {
                    todo.push(target);
                }
                if LAST.contains(&found.name.as_str()) {
                    break;
                }
                at = at
                    .checked_add(found.size)
                    .ok_or_else(|| "world_script: script address overflow".to_owned())?;
            }
        }
        Ok(seen)
    }

    fn value(&self, name: &str, further: i64) -> CResult<i64> {
        Ok(enum_value(&format!("VALUE_{name}"))? + further)
    }

    /// `(value, whether it is a word's lower byte)`
    fn of_byte(&self, place: u32) -> CResult<(i64, bool)> {
        for (first, count, name) in RUNS {
            if first <= place && place < first + count {
                return Ok((self.value(name, i64::from(place - first))?, false));
            }
        }
        if let Some((_, name, further)) = WORDS_MAP
            .iter()
            .find(|(key, _, _)| *key == place)
        {
            return Ok((self.value(name, *further)?, true));
        }
        if let Some((_, name)) = BYTES_MAP.iter().find(|(key, _)| *key == place) {
            return Ok((self.value(name, 0)?, false));
        }
        Err(format!("world_script: unknown byte {place:04X}"))
    }

    fn of_field(&self, field: i64, at: u32) -> CResult<i64> {
        if self.ground.contains(&at)
            && let Some((_, name)) = GROUND_BYTES.iter().find(|(key, _)| *key == field)
        {
            return self.value(name, 0);
        }
        if self.bank == ENGINE_BANK && field == WAY {
            return self.value("WAY", 0);
        }
        if field == LOOP_BYTE {
            return self.value("NUMBER", NUMBERS);
        }
        let short = match field {
            X_LOW => Some("X"),
            Y_LOW => Some("Y"),
            TILE_LOW => Some("TILE"),
            _ => None,
        };
        if let Some(name) = short {
            return self.value(name, 0);
        }
        if (NUMBERS_FROM..NUMBERS_FROM + NUMBERS).contains(&field) {
            return self.value("NUMBER", field - NUMBERS_FROM);
        }
        Err(format!("world_script: byte {field} of a slot at {at:04X}"))
    }

    /// `[(place or None, step)]` with the places of other steps as `ToRef::At`.
    fn steps(mut self, ground: &HashSet<u32>) -> CResult<Vec<(u32, Vec<Step>)>> {
        self.ground = ground.clone();
        let mut places: Vec<u32> = self.found.keys().copied().collect();
        places.sort_unstable();
        let mut out = Vec::new();
        let mut i = 0usize;
        while i < places.len() {
            let at = places[i];
            let mut ahead_places = vec![at];
            let limit = (i + 6).min(places.len());
            for &later in places.get(i + 1..limit).unwrap_or(&[]) {
                let last = *ahead_places
                    .last()
                    .ok_or_else(|| "world_script: empty ahead list".to_owned())?;
                let last_size = self
                    .found
                    .get(&last)
                    .ok_or_else(|| "world_script: missing command".to_owned())?
                    .size;
                if self.labels.contains(&later)
                    || later != last.wrapping_add(last_size)
                {
                    break;
                }
                ahead_places.push(later);
            }
            let ahead = ahead_places
                .iter()
                .map(|place| {
                    self.found
                        .get(place)
                        .cloned()
                        .ok_or_else(|| "world_script: missing command".to_owned())
                })
                .collect::<CResult<Vec<Found>>>()?;
            let (made, used) = self.convert(&ahead, at)?;
            out.push((at, made));
            let last_place = *places
                .get(i + used - 1)
                .ok_or_else(|| "world_script: converted too many commands".to_owned())?;
            let last = self
                .found
                .get(&last_place)
                .cloned()
                .ok_or_else(|| "world_script: missing last command".to_owned())?;
            i += used;
            let end = last_place
                .checked_add(last.size)
                .ok_or_else(|| "world_script: script address overflow".to_owned())?;
            let stops = LAST.contains(&last.name.as_str())
                || (matches!(last.name.as_str(), "Show" | "Wait" | "Move")
                    && byte_at(&last.data, 1)? == 0);
            if !stops && (i == places.len() || places.get(i) != Some(&end)) {
                return Err(format!("a script goes on into nothing at {end:04X}"));
            }
        }
        Ok(out)
    }

    fn step_n(&self, command: &str, what: i64, to: i64, x: i64, y: i64) -> CResult<Step> {
        Ok(Step {
            command: enum_value(&format!("STEP_{command}"))?,
            what,
            to: ToRef::Value(to),
            x,
            y,
        })
    }

    fn step_at(&self, command: &str, what: i64, to: u32, x: i64, y: i64) -> CResult<Step> {
        Ok(Step {
            command: enum_value(&format!("STEP_{command}"))?,
            what,
            to: ToRef::At(to),
            x,
            y,
        })
    }

    fn set_value_step(&self, name: &str, number: i64) -> CResult<Step> {
        self.step_n("SET", self.value(name, 0)?, 0, number, 0)
    }

    fn one(step: Step) -> (Vec<Step>, usize) {
        (vec![step], 1)
    }

    fn put_tiles(&self, source: i64, target: i64, size: i64) -> CResult<Step> {
        let asked = source - 0x7F9000;
        if target >= 0x7800 {
            self.step_n(
                "PUT_TILES",
                enum_value("CELLS_TO_LAYER_3")?,
                asked.div_euclid(2),
                target - 0x7800,
                size.div_euclid(2),
            )
        } else if target >= 0x7000 {
            self.step_n(
                "PUT_TILES",
                enum_value("TILES_TO_LAYER_3")?,
                asked.div_euclid(16),
                (target - 0x7000).div_euclid(8),
                size.div_euclid(16),
            )
        } else {
            self.step_n(
                "PUT_TILES",
                enum_value("TILES_TO_SPRITES")?,
                asked.div_euclid(32),
                target.rem_euclid(0x2000).div_euclid(16),
                size.div_euclid(32),
            )
        }
    }

    fn run(&self, data: &[u8], given: i64) -> CResult<Vec<Step>> {
        let address = word_at(data, 1)?;
        let routine = routine_of(data.len() == 3, address)?;
        let (name, given) = match routine {
            RoutineValue::None => return Ok(Vec::new()),
            RoutineValue::Plain(name) => (name, given),
            RoutineValue::Given(name, value) => (name, value),
        };
        let step = self.step_n("RUN", enum_value(&format!("ROUTINE_{name}"))?, 0, given, 0)?;
        Ok(vec![step])
    }

    fn set_byte(&mut self, ahead: &[Found]) -> CResult<(Vec<Step>, usize)> {
        let place = |command: &Found| -> CResult<i64> {
            Ok(byte_at(&command.data, 1)? | (byte_at(&command.data, 2)? << 8))
        };
        let new = |command: &Found| -> CResult<i64> {
            if command.name == "SetByte" {
                byte_at(&command.data, 3)
            } else {
                Ok(0)
            }
        };
        let first = ahead
            .first()
            .ok_or_else(|| "world_script: empty ahead list".to_owned())?;
        let at = place(first)?;
        let value = new(first)?;
        let second = if ahead.len() > 1
            && matches!(ahead[1].name.as_str(), "SetByte" | "ClearByte")
        {
            Some(&ahead[1])
        } else {
            None
        };

        // What a routine is given.
        for size in [1usize, 2] {
            if ahead.len() > size && matches!(ahead[size].name.as_str(), "Run" | "RunFar") {
                let routine_address = u32::try_from(place(&ahead[size])?)
                    .map_err(|_| "world_script: routine address out of range".to_owned())?;
                let routine = routine_of(ahead[size].name == "Run", routine_address)?;
                let plain = match routine {
                    RoutineValue::Plain(name) => Some(name),
                    _ => None,
                };
                if size == 1
                    && at == 0x0000
                    && plain.is_some_and(|name| {
                        ["SONG_PLAYING", "BYTE_A", "BYTE_B", "STORY_BYTE"].contains(&name)
                    })
                {
                    let run_data = &ahead
                        .get(1)
                        .ok_or_else(|| "world_script: missing run command".to_owned())?
                        .data;
                    return Ok((self.run(run_data, value)?, 2));
                }
                if size == 2 && at == 0x0008 && place(&ahead[1])? == 0x0009 {
                    let word = value | (new(&ahead[1])? << 8);
                    if let Some(name) = plain {
                        if ["ASK_TILES", "ASK_LAYER_3"].contains(&name) {
                            let run_data = &ahead
                                .get(2)
                                .ok_or_else(|| "world_script: missing run command".to_owned())?
                                .data;
                            return Ok((self.run(run_data, word.div_euclid(3))?, 3));
                        }
                        if ["GROUND_TURN"].contains(&name) {
                            let run_data = &ahead
                                .get(2)
                                .ok_or_else(|| "world_script: missing run command".to_owned())?
                                .data;
                            let signed_word = word - ((word >> 15) << 16);
                            return Ok((self.run(run_data, signed_word)?, 3));
                        }
                    }
                }
            }
        }
        if is_nothing_left(
            u32::try_from(at).map_err(|_| "world_script: byte address out of range".to_owned())?,
        ) {
            return Ok((Vec::new(), 1));
        }
        if let Some((_, _, _)) = WORDS_MAP.iter().find(|(key, _, _)| i64::from(*key) == at) {
            let second = second
                .ok_or_else(|| format!("half a word is set at {at:04X}"))?;
            if place(second)? != at + 1 {
                return Err(format!("half a word is set at {at:04X}"));
            }
            let word = value | (new(second)? << 8);
            let step = self.step_n(
                "SET",
                self.of_byte(
                    u32::try_from(at)
                        .map_err(|_| "world_script: byte address out of range".to_owned())?,
                )?
                .0,
                0,
                word,
                0,
            )?;
            return Ok((vec![step], 2));
        }

        // The windows and the mathematics.
        let use_bits = |bits: i64| -> i64 {
            ((bits >> 1) & 1)
                | ((bits & 1) << 1)
                | (((bits >> 3) & 1) << 2)
                | (((bits >> 2) & 1) << 3)
        };
        if at == 0x0038 {
            return Ok((
                vec![
                    self.set_value_step("WINDOW_USE_1", use_bits(value))?,
                    self.set_value_step("WINDOW_USE_2", use_bits(value >> 4))?,
                ],
                1,
            ));
        }
        if at == 0x0039 {
            return Ok((
                vec![self.set_value_step("WINDOW_USE_3", use_bits(value))?],
                1,
            ));
        }
        if at == 0x003A {
            return Ok((
                vec![
                    self.set_value_step("WINDOW_USE_SPRITES", use_bits(value))?,
                    self.set_value_step("WINDOW_USE_COLOUR", use_bits(value >> 4))?,
                ],
                1,
            ));
        }
        if at == 0x003C {
            return Ok((
                vec![self.set_value_step("WINDOW_ALL", i64::from(value == 0xFF))?],
                1,
            ));
        }
        if at == 0x0040 {
            return Ok((
                vec![self.set_value_step("WINDOW_JOIN_COLOUR", ((value >> 2) & 3) << 4)?],
                1,
            ));
        }
        if at == 0x0045 {
            if value >> 6 != 0 {
                return Err("the main screen is made black".to_owned());
            }
            return Ok((
                vec![
                    self.set_value_step("MATHS_OFF", (value >> 4) & 3)?,
                    self.set_value_step("MATHS_WITH_SUB", (value >> 1) & 1)?,
                ],
                1,
            ));
        }
        if at == 0x0046 {
            return Ok((
                vec![
                    self.set_value_step("MATHS_SUBTRACT", value >> 7)?,
                    self.set_value_step("MATHS_HALF", (value >> 6) & 1)?,
                    self.set_value_step("MATHS_LAYERS", value & 0x3F)?,
                ],
                1,
            ));
        }
        let mut value = value;
        if matches!(at, 0x0047..=0x0049) {
            value &= 0x1F;
        }
        if at == 0x004A {
            return Ok((
                vec![
                    self.set_value_step("LINES_1", (value >> 1) & 1)?,
                    self.set_value_step("LINES_2", (value >> 2) & 1)?,
                ],
                1,
            ));
        }
        let step = self.step_n(
            "SET",
            self.of_byte(
                u32::try_from(at)
                    .map_err(|_| "world_script: byte address out of range".to_owned())?,
            )?
            .0,
            0,
            value,
            0,
        )?;
        Ok((vec![step], 1))
    }

    fn set_field(&self, ahead: &[Found], at: u32) -> CResult<(Vec<Step>, usize)> {
        let data = &ahead[0].data;
        let field = byte_at(data, 1)?;
        let value = if ahead[0].name == "Set" {
            byte_at(data, 2)?
        } else {
            0
        };
        if field == TILE_HIGH {
            let step = self.step_n("SET", self.value("UNSORTED", 0)?, 0, value >> 7, 0)?;
            return Ok((vec![step], 1));
        }
        if field == Y_LOW
            && ahead.len() > 1
            && ahead[1].name == "Set"
            && byte_at(&ahead[1].data, 1)? == Y_HIGH
        {
            let high = byte_at(&ahead[1].data, 2)?;
            let step = self.step_n("SET", self.value("Y", 0)?, 0, value | (high << 8), 0)?;
            return Ok((vec![step], 2));
        }
        let step = self.step_n("SET", self.of_field(field, at)?, 0, value, 0)?;
        Ok((vec![step], 1))
    }

    fn copy_bytes(&self, ahead: &[Found]) -> CResult<(Vec<Step>, usize)> {
        let mut pairs: Vec<(i64, i64)> = Vec::new();
        for command in ahead {
            if command.name != "CopyByte" {
                break;
            }
            let to = byte_at(&command.data, 1)? | (byte_at(&command.data, 2)? << 8);
            let source = byte_at(&command.data, 3)? | (byte_at(&command.data, 4)? << 8);
            pairs.push((to, source));
        }
        let first = *pairs
            .first()
            .ok_or_else(|| "world_script: no copy bytes".to_owned())?;
        if first == (0x0105, 0x0100) {
            let expected = [
                (0x0107, 0x0102),
                (0x0108, 0x0103),
                (0x0109, 0x0104),
            ];
            let used = if pairs.get(2..5) == Some(expected.as_slice()) {
                5
            } else {
                2
            };
            let step = self.step_n(
                "RUN",
                enum_value("ROUTINE_NOTE_LEFT_PLACE")?,
                0,
                i64::from(used == 2),
                0,
            )?;
            return Ok((vec![step], used));
        }
        let second = *pairs
            .get(1)
            .ok_or_else(|| "half a word is copied".to_owned())?;
        let (to, source) = first;
        if second != (to + 1, source + 1) {
            return Err("half a word is copied".to_owned());
        }
        let to = u32::try_from(to).map_err(|_| "world_script: copy address out of range".to_owned())?;
        let source =
            u32::try_from(source).map_err(|_| "world_script: copy address out of range".to_owned())?;
        let step = self.step_n(
            "COPY",
            self.of_byte(to)?.0,
            self.of_byte(source)?.0,
            0,
            0,
        )?;
        Ok((vec![step], 2))
    }

    /// The steps for the command there, and how many commands they are for.
    fn convert(&mut self, ahead: &[Found], at: u32) -> CResult<(Vec<Step>, usize)> {
        let name = ahead
            .first()
            .ok_or_else(|| "world_script: empty ahead list".to_owned())?
            .name
            .clone();
        let data = ahead
            .first()
            .ok_or_else(|| "world_script: empty ahead list".to_owned())?
            .data
            .clone();
        let name = name.as_str();
        let data = data.as_slice();
        match name {
            "ClearByte" | "SetByte" => self.set_byte(ahead),
            "Clear" | "Set" => self.set_field(ahead, at),
            "CopyByte" => self.copy_bytes(ahead),
            "End" => Ok(Self::one(self.step_n("END", 0, 0, 0, 0)?)),
            "Reset" => Ok(Self::one(self.step_n("RESET", 0, 0, 0, 0)?)),
            "Palette" => {
                let value = byte_at(data, 1)?;
                Ok(Self::one(self.step_n("SET_PALETTE", value >> 1, 0, 0, 0)?))
            }
            "Depth" => {
                let value = byte_at(data, 1)?;
                Ok(Self::one(self.step_n(
                    "SET_DEPTH",
                    (value >> 4) & 3,
                    value >> 7,
                    value & 1,
                    0,
                )?))
            }
            "Upload" => {
                let source = (byte_at(data, 3)? << 16) | i64::from(word_at(data, 1)?);
                let target = i64::from(word_at(data, 4)?);
                let size = i64::from(word_at(data, 8)?) * 32;
                Ok(Self::one(self.put_tiles(source, target, size)?))
            }
            "SendTiles" => {
                let source = (byte_at(data, 1)? << 16) | i64::from(word_at(data, 2)?);
                let target = i64::from(word_at(data, 4)?);
                let size = i64::from(word_at(data, 6)?);
                Ok(Self::one(self.put_tiles(source, target, size)?))
            }
            "Colours" => {
                let source = (byte_at(data, 3)? << 16) | i64::from(word_at(data, 1)?);
                let mut sets: Vec<(i64, &str, i64)> = Vec::new();
                for (first, count, kind, line) in COLOURS {
                    let first = i64::from(first);
                    let end = first + 32 * i64::from(count);
                    if first <= source && source < end {
                        sets.push((first, kind, line));
                    }
                }
                if self.bank == ENGINE_BANK && byte_at(data, 3)? == 0x7E {
                    sets = vec![(0x7EC000, "OF_DIAL", 0)];
                }
                let &(first, kind, line) = sets
                    .first()
                    .ok_or_else(|| format!("world_script: no colour set for {source:06X}"))?;
                let step = self.step_n(
                    "COLOURS",
                    byte_at(data, 4)?,
                    line + (source - first).div_euclid(32),
                    enum_value(&format!("COLOURS_{kind}"))?,
                    byte_at(data, 5)?,
                )?;
                Ok(Self::one(step))
            }
            "OpenMap" => Ok(Self::one(self.step_n(
                "OPEN_MAP",
                byte_at(data, 2)? >> 1,
                i64::from(word_at(data, 1)?) & 0x1FF,
                byte_at(data, 3)?,
                byte_at(data, 4)?,
            )?)),
            "SetTile" => Ok(Self::one(self.step_n(
                "SET_TILE",
                byte_at(data, 1)? - 1,
                byte_at(data, 4)?,
                byte_at(data, 2)?,
                byte_at(data, 3)?,
            )?)),
            "CopyTiles" => {
                self.copies.push(vec![
                    byte_at(data, 1)? - 1,
                    byte_at(data, 2)?,
                    byte_at(data, 3)?,
                    byte_at(data, 4)? - 1,
                    byte_at(data, 5)?,
                    byte_at(data, 6)?,
                    byte_at(data, 7)?,
                    byte_at(data, 8)?,
                ]);
                let index = i64::try_from(self.copies.len() - 1)
                    .map_err(|_| "world_script: too many tile copies".to_owned())?;
                Ok(Self::one(self.step_n("COPY_TILES", 0, index, 0, 0)?))
            }
            "TakeOver" => Ok(Self::one(self.step_at(
                "TAKE_OVER",
                byte_at(data, 3)?,
                word_at(data, 1)?,
                0,
                0,
            )?)),
            "StartScript" | "StartScriptKept" => {
                let command = if name == "StartScript" {
                    "START_SCRIPT"
                } else {
                    "START_SCRIPT_KEPT"
                };
                Ok(Self::one(self.step_at(
                    command,
                    0,
                    word_at(data, 1)?,
                    0,
                    0,
                )?))
            }
            "StartObject" => {
                let routine = object_name(word_at(data, 1)?)?;
                let what = enum_value(&format!("OBJECT_{routine}"))?;
                Ok(Self::one(self.step_n("START_OBJECT", what, 0, 0, 0)?))
            }
            "Up" | "Down" | "Add" | "Take" => {
                let more = if matches!(name, "Up" | "Down") {
                    1
                } else {
                    byte_at(data, 2)?
                };
                let amount = if matches!(name, "Down" | "Take") {
                    -more
                } else {
                    more
                };
                Ok(Self::one(self.step_n(
                    "ADD",
                    self.of_field(byte_at(data, 1)?, at)?,
                    0,
                    amount,
                    0,
                )?))
            }
            "SetBits" | "ClearBits" => {
                let field = byte_at(data, 1)?;
                let bit = byte_at(data, 2)?;
                let value_name = if field == LOOK {
                    match bit {
                        0x01 => "IN_FRONT",
                        0x40 => "STOPPED",
                        0x80 => "ON_MAP",
                        _ => return Err(format!("world_script: unknown look bit {bit}")),
                    }
                } else {
                    match bit {
                        0x40 => "LARGE",
                        0x80 => "UNSORTED",
                        _ => return Err(format!("world_script: unknown tile bit {bit}")),
                    }
                };
                Ok(Self::one(self.step_n(
                    "SET",
                    self.value(value_name, 0)?,
                    0,
                    i64::from(name == "SetBits"),
                    0,
                )?))
            }
            "UpByte" | "DownByte" | "AddByte" | "TakeByte" => {
                let place = word_at(data, 1)?;
                if is_nothing_left(place) {
                    return Ok((Vec::new(), 1));
                }
                let more = if matches!(name, "UpByte" | "DownByte") {
                    1
                } else {
                    byte_at(data, 3)?
                };
                let amount = if matches!(name, "DownByte" | "TakeByte") {
                    -more
                } else {
                    more
                };
                Ok(Self::one(self.step_n(
                    "ADD",
                    self.of_byte(place)?.0,
                    0,
                    amount,
                    0,
                )?))
            }
            "SetByteBits" | "ClearByteBits" => {
                let place = word_at(data, 1)?;
                if is_nothing_left(place) {
                    return Ok((Vec::new(), 1));
                }
                if place == 0x004A {
                    let on = i64::from(name == "SetByteBits");
                    let bits = byte_at(data, 3)?;
                    let mut made = Vec::new();
                    for line in [1, 2] {
                        if (bits >> line) & 1 != 0 {
                            made.push(self.set_value_step(&format!("LINES_{line}"), on)?);
                        }
                    }
                    return Ok((made, 1));
                }
                let command = if name == "SetByteBits" {
                    "SET_BITS"
                } else {
                    "CLEAR_BITS"
                };
                Ok(Self::one(self.step_n(
                    command,
                    self.of_byte(place)?.0,
                    0,
                    byte_at(data, 3)?,
                    0,
                )?))
            }
            "CopyOut" => {
                let field = byte_at(data, 1)?;
                if field == X_HIGH || field == Y_HIGH {
                    return Ok((Vec::new(), 1));
                }
                Ok(Self::one(self.step_n(
                    "COPY",
                    self.of_byte(word_at(data, 2)?)?.0,
                    self.of_field(field, at)?,
                    0,
                    0,
                )?))
            }
            "CopyIn" => Ok(Self::one(self.step_n(
                "COPY",
                self.of_field(byte_at(data, 1)?, at)?,
                self.of_byte(word_at(data, 2)?)?.0,
                0,
                0,
            )?)),
            "GoTo" => Ok(Self::one(self.step_at(
                "GO_TO",
                0,
                word_at(data, 1)? + 1,
                0,
                0,
            )?)),
            "Loop" => {
                let target_i = i64::from(at) + signed(
                    u8::try_from(byte_at(data, 2)?)
                        .map_err(|_| "world_script: bad loop offset".to_owned())?,
                );
                let target = u32::try_from(target_i)
                    .map_err(|_| "world_script: loop target out of range".to_owned())?;
                Ok(Self::one(self.step_at(
                    "LOOP",
                    self.of_field(byte_at(data, 1)?, at)?,
                    target,
                    0,
                    0,
                )?))
            }
            "IfZero" | "IfNotZero" => {
                let delta = u8::try_from(byte_at(data, 2)?)
                    .map_err(|_| "world_script: bad branch offset".to_owned())?;
                let target_i = i64::from(at) + signed(delta);
                let target = u32::try_from(target_i)
                    .map_err(|_| "world_script: branch target out of range".to_owned())?;
                let command = if name == "IfZero" { "IF" } else { "IF_NOT" };
                Ok(Self::one(self.step_at(
                    command,
                    self.of_field(byte_at(data, 1)?, at)?,
                    target,
                    0,
                    0,
                )?))
            }
            "If" | "IfNot" | "IfBits" => {
                let delta = u8::try_from(byte_at(data, 3)?)
                    .map_err(|_| "world_script: bad branch offset".to_owned())?;
                let target_i = i64::from(at) + signed(delta);
                let target = u32::try_from(target_i)
                    .map_err(|_| "world_script: branch target out of range".to_owned())?;
                let command = match name {
                    "If" => "IF",
                    "IfNot" => "IF_NOT",
                    _ => "IF_BITS",
                };
                Ok(Self::one(self.step_at(
                    command,
                    self.of_field(byte_at(data, 1)?, at)?,
                    target,
                    byte_at(data, 2)?,
                    0,
                )?))
            }
            "IfByteZero" | "IfByteNotZero" => {
                let delta = u8::try_from(byte_at(data, 3)?)
                    .map_err(|_| "world_script: bad branch offset".to_owned())?;
                let target_i = i64::from(at) + signed(delta);
                let target = u32::try_from(target_i)
                    .map_err(|_| "world_script: branch target out of range".to_owned())?;
                let command = if name == "IfByteZero" {
                    "IF"
                } else {
                    "IF_NOT"
                };
                Ok(Self::one(self.step_at(
                    command,
                    self.of_byte(word_at(data, 1)?)?.0,
                    target,
                    0,
                    0,
                )?))
            }
            "IfByte" | "IfByteNot" | "IfByteBits" | "IfNoByteBits" | "IfByteBelow"
            | "IfByteFrom" => {
                let delta = u8::try_from(byte_at(data, 4)?)
                    .map_err(|_| "world_script: bad branch offset".to_owned())?;
                let target_i = i64::from(at) + signed(delta);
                let target = u32::try_from(target_i)
                    .map_err(|_| "world_script: branch target out of range".to_owned())?;
                let command = match name {
                    "IfByte" => "IF",
                    "IfByteNot" => "IF_NOT",
                    "IfByteBits" => "IF_BITS",
                    "IfNoByteBits" => "IF_NO_BITS",
                    "IfByteBelow" => "IF_BELOW",
                    _ => "IF_FROM",
                };
                let (value, is_word) = self.of_byte(word_at(data, 1)?)?;
                let mut asked = byte_at(data, 3)?;
                if is_word {
                    asked = if asked == 0xFF { 0xFFFF } else { 0x100 | asked };
                }
                Ok(Self::one(self.step_at(command, value, target, asked, 0)?))
            }
            "Call" => Ok(Self::one(self.step_at(
                "CALL",
                0,
                word_at(data, 1)?,
                0,
                0,
            )?)),
            "Return" => Ok(Self::one(self.step_n("RETURN", 0, 0, 0, 0)?)),
            "FadeOut" | "FadeIn" => {
                let command = if name == "FadeOut" {
                    "FADE_OUT"
                } else {
                    "FADE_IN"
                };
                Ok(Self::one(self.step_n(
                    command,
                    0,
                    0,
                    byte_at(data, 1)?,
                    0,
                )?))
            }
            "IntoBlocks" | "FromBlocks" => {
                let command = if name == "IntoBlocks" {
                    "INTO_BLOCKS"
                } else {
                    "FROM_BLOCKS"
                };
                Ok(Self::one(self.step_n(
                    command,
                    byte_at(data, 1)?,
                    0,
                    byte_at(data, 2)?,
                    0,
                )?))
            }
            "SetPlace" => {
                let x = i64::from(word_at(data, 1)?);
                let y = i64::from(word_at(data, 3)?);
                let x = x - ((x >> 15) << 16);
                let y = y - ((y >> 15) << 16);
                Ok(Self::one(self.step_n("SET_PLACE", 0, 0, x, y)?))
            }
            "SpeedAcross" | "SpeedDown" => {
                let speed = i64::from(word_at(data, 1)?) | (i64::from(word_at(data, 3)?) << 16);
                let speed = speed - ((speed >> 31) << 32);
                let command = if name == "SpeedAcross" {
                    "SPEED_ACROSS"
                } else {
                    "SPEED_DOWN"
                };
                Ok(Self::one(self.step_n(command, 0, 0, speed, 0)?))
            }
            "SetPicture" => Ok(Self::one(self.step_n(
                "SET_PICTURE",
                byte_at(data, 1)?,
                0,
                0,
                0,
            )?)),
            "Move" | "Show" | "Wait" | "ScrollMap" => {
                let command = match name {
                    "Move" => "MOVE",
                    "Show" => "SHOW",
                    "Wait" => "WAIT",
                    _ => "SCROLL_MAP",
                };
                Ok(Self::one(self.step_n(
                    command,
                    0,
                    0,
                    byte_at(data, 1)?,
                    0,
                )?))
            }
            "ScrollLayer" => Ok(Self::one(self.step_n(
                "SCROLL_LAYER",
                byte_at(data, 1)? - 1,
                0,
                byte_at(data, 2)?,
                0,
            )?)),
            "DrawLayer" => Ok(Self::one(self.step_n(
                "DRAW_LAYER",
                byte_at(data, 1)? - 1,
                0,
                0,
                0,
            )?)),
            "GoAcross" | "GoDown" => {
                let command = if name == "GoAcross" {
                    "GO_ACROSS"
                } else {
                    "GO_DOWN"
                };
                Ok(Self::one(self.step_n(
                    command,
                    byte_at(data, 3)?,
                    byte_at(data, 4)?,
                    i64::from(word_at(data, 1)?),
                    0,
                )?))
            }
            "PlaceOn" | "PlaceOff" => {
                let command = if name == "PlaceOn" {
                    "PLACE_ON"
                } else {
                    "PLACE_OFF"
                };
                let list = match byte_at(data, 1)? {
                    0 => "LIST_EXITS",
                    1 => "LIST_EVENTS",
                    other => {
                        return Err(format!("world_script: unknown place list {other}"));
                    }
                };
                Ok(Self::one(self.step_n(
                    command,
                    enum_value(list)?,
                    byte_at(data, 2)?,
                    0,
                    0,
                )?))
            }
            "Sound" | "SoundOther" => {
                let what = if name == "Sound" { 0x18 } else { 0x19 };
                Ok(Self::one(self.step_n(
                    "SOUND",
                    what,
                    0,
                    i64::from(word_at(data, 1)?),
                    0,
                )?))
            }
            "SoundAny" => Ok(Self::one(self.step_n(
                "SOUND",
                byte_at(data, 1)?,
                0,
                byte_at(data, 2)? | (byte_at(data, 3)? << 8) | (byte_at(data, 4)? << 16),
                0,
            )?)),
            "Song" | "SongIfFree" => Ok(Self::one(self.step_n(
                "SONG",
                byte_at(data, 1)?,
                i64::from(name == "SongIfFree"),
                0,
                0,
            )?)),
            "Run" | "RunFar" => Ok((self.run(data, 0)?, 1)),
            other => Err(format!("command {other} at {at:04X} is used by no script")),
        }
    }
}

fn unpacked_place(rom: &Cartridge, place: u32, count: usize, index: usize) -> CResult<Vec<u8>> {
    let packed = rom.u24(place, count)?;
    let at = *packed
        .get(index)
        .ok_or_else(|| "world_script: block index out of range".to_owned())?;
    rom.unpack(at)
}

struct ScriptResults {
    steps: Vec<Vec<i64>>,
    starts: Vec<(Vec<i64>, Vec<i64>)>,
    copies: Vec<Vec<i64>>,
}

fn collect_script(
    script: Script<'_>,
    ground: &HashSet<u32>,
    first: &[u32],
    events: &[u32],
    steps: &mut Vec<Vec<i64>>,
    starts: &mut Vec<(Vec<i64>, Vec<i64>)>,
) -> CResult<()> {
    let made = script.steps(ground)?;
    let mut begins: HashMap<u32, i64> = HashMap::new();
    let mut count = i64::try_from(steps.len())
        .map_err(|_| "world_script: too many steps".to_owned())?;
    for (place, some) in &made {
        begins.insert(*place, count);
        count += i64::try_from(some.len())
            .map_err(|_| "world_script: too many steps".to_owned())?;
    }
    for (_, some) in &made {
        for step in some {
            let to = match &step.to {
                ToRef::Value(value) => *value,
                ToRef::At(target) => *begins
                    .get(target)
                    .ok_or_else(|| format!("world_script: no step at {target:04X}"))?,
            };
            steps.push(vec![step.command, step.what, to, step.x, step.y]);
        }
    }
    let first_starts = first
        .iter()
        .map(|place| {
            begins
                .get(place)
                .copied()
                .ok_or_else(|| format!("world_script: first script not found at {place:04X}"))
        })
        .collect::<CResult<Vec<i64>>>()?;
    let event_starts = events
        .iter()
        .map(|place| {
            if *place == 0 {
                Ok(NO_STEP)
            } else {
                begins
                    .get(place)
                    .copied()
                    .ok_or_else(|| format!("world_script: event script not found at {place:04X}"))
            }
        })
        .collect::<CResult<Vec<i64>>>()?;
    starts.push((first_starts, event_starts));
    Ok(())
}

fn scripts(rom: &Cartridge) -> CResult<ScriptResults> {
    let specs = parse_command_specs()?;
    let mut copies: Vec<Vec<i64>> = Vec::new();
    let mut steps: Vec<Vec<i64>> = Vec::new();
    let mut starts: Vec<(Vec<i64>, Vec<i64>)> = Vec::new();
    let records = rom.u16(RECORDS, WORLDS)?;
    for world in 0..WORLDS {
        let record_number = u32::from(
            *records
                .get(world)
                .ok_or_else(|| "world_script: missing world record".to_owned())?,
        );
        let record = rom.u8(0xC60000 | record_number, 23)?;
        let place_index = usize::from(
            *record
                .get(RECORD_PLACES)
                .ok_or_else(|| "world_script: short record for places".to_owned())?,
        );
        let script_index = usize::from(
            *record
                .get(RECORD_SCRIPTS)
                .ok_or_else(|| "world_script: short record for scripts".to_owned())?,
        );
        let places = unpacked_place(rom, PLACES, 10, place_index)?;
        let stored = unpacked_place(rom, SCRIPTS, 10, script_index)?;
        let mut at = 0usize;
        for size in [7usize, 3, 3] {
            let count = usize::from(
                *places
                    .get(at)
                    .ok_or_else(|| "world_script: missing place count".to_owned())?,
            );
            at += 1;
            at = at
                .checked_add(count * size)
                .ok_or_else(|| "world_script: place list overflow".to_owned())?;
        }
        let event_count = usize::from(
            *places
                .get(at)
                .ok_or_else(|| "world_script: missing event count".to_owned())?,
        );
        let mut events = Vec::with_capacity(event_count);
        for n in 0..event_count {
            let low = *places
                .get(at + 1 + 2 * n)
                .ok_or_else(|| "world_script: event script list out of range".to_owned())?;
            let high = *places
                .get(at + 2 + 2 * n)
                .ok_or_else(|| "world_script: event script list out of range".to_owned())?;
            events.push(u32::from(u16::from(low) | (u16::from(high) << 8)));
        }
        let mut script = Script::new(
            Source::Stored(&stored),
            WORLD_BANK,
            &specs,
            &mut copies,
        );
        script.follow(FIRST_STORED)?;
        for event in &events {
            if *event != 0 {
                script.follow(*event)?;
            }
        }
        let ground = if world == 0 {
            script.reached(GROUND_SCRIPT)?
        } else {
            HashSet::new()
        };
        let first = [FIRST_STORED];
        collect_script(
            script,
            &ground,
            &first,
            &events,
            &mut steps,
            &mut starts,
        )?;
    }
    let mut engine = Script::new(Source::Rom(rom), ENGINE_BANK, &specs, &mut copies);
    for place in ENGINE_SCRIPTS
        .iter()
        .copied()
        .chain(std::iter::once(TRAIL_SCRIPT))
    {
        engine.follow(place)?;
    }
    let empty = HashSet::new();
    collect_script(
        engine,
        &empty,
        &ENGINE_SCRIPTS,
        &[],
        &mut steps,
        &mut starts,
    )?;
    Ok(ScriptResults {
        steps,
        starts,
        copies,
    })
}

#[derive(Clone)]
enum PicTo {
    Value(i64),
    At(u32),
}

#[derive(Clone)]
struct PicCommand {
    kind: i64,
    count: i64,
    to: PicTo,
    x: i64,
}

enum OrderEntry {
    At(u32),
    To(u32),
}

fn picture_parts(
    rom: &Cartridge,
    place: u32,
    indices: &mut HashMap<u32, usize>,
    drawn: &mut Vec<Vec<Vec<i64>>>,
) -> CResult<usize> {
    if let Some(index) = indices.get(&place) {
        return Ok(*index);
    }
    let count = usize::from(
        *rom
            .u8(place, 1)?
            .first()
            .ok_or_else(|| "world_script: missing picture count".to_owned())?,
    );
    let mut parts = Vec::with_capacity(count);
    for n in 0..count as u32 {
        let xy = rom.s8(place + 1 + 4 * n, 2)?;
        let tile = *rom
            .u16(place + 3 + 4 * n, 1)?
            .first()
            .ok_or_else(|| "world_script: missing picture tile".to_owned())?;
        if tile & 0x3E00 != 0 {
            return Err(format!(
                "a part of the picture at {place:06X} has colours of its own"
            ));
        }
        let x = i64::from(*xy.first().ok_or("world_script: short part")?);
        let y = i64::from(*xy.get(1).ok_or("world_script: short part")?);
        parts.push(vec![
            x,
            y,
            i64::from((tile >> 14) & 1),
            i64::from(tile >> 15),
            i64::from(tile & 0x1FF),
        ]);
    }
    let index = drawn.len();
    drawn.push(parts);
    indices.insert(place, index);
    Ok(index)
}

type PictureResult = (Vec<i64>, Vec<Vec<i64>>, Vec<Vec<i64>>, Vec<Vec<i64>>);

fn pictures(rom: &Cartridge) -> CResult<PictureResult> {
    let kinds = |name: &str| enum_value(&format!("PICTURE_{name}"));
    let mut commands: HashMap<u32, PicCommand> = HashMap::new();
    let mut order: Vec<OrderEntry> = Vec::new();
    let mut drawn: Vec<Vec<Vec<i64>>> = Vec::new();
    let mut indices: HashMap<u32, usize> = HashMap::new();
    let mut starts: Vec<u32> = rom
        .u16(PICTURE_LIST, PICTURES)?
        .into_iter()
        .map(|place| PICTURE_BANK << 16 | u32::from(place))
        .collect();
    let mark_pictures = rom.ver(MARK_PICTURES.0, MARK_PICTURES.1);
    starts.push(mark_pictures.0);
    starts.push(mark_pictures.1);
    for start in &starts {
        let start = *start;
        let mut at = start;
        let mut broke = false;
        while !commands.contains_key(&at) {
            let data = rom.bytes(at, 8)?;
            let code = *data
                .first()
                .ok_or_else(|| "world_script: short picture command".to_owned())?;
            order.push(OrderEntry::At(at));
            let bank = at & 0xFF0000;
            let mut ends = false;
            if code == SHOW {
                let target = bank | u32::from(data[1]) | (u32::from(data[2]) << 8);
                let picture = i64::try_from(picture_parts(
                    rom,
                    target,
                    &mut indices,
                    &mut drawn,
                )?)
                .map_err(|_| "world_script: too many pictures".to_owned())?;
                commands.insert(
                    at,
                    PicCommand {
                        kind: kinds("SHOW")?,
                        count: 0,
                        to: PicTo::Value(picture),
                        x: i64::from(data[3]),
                    },
                );
                ends = data[3] == 0;
            } else if code == NOTHING {
                commands.insert(
                    at,
                    PicCommand {
                        kind: kinds("NOTHING")?,
                        count: 0,
                        to: PicTo::Value(0),
                        x: i64::from(data[1]),
                    },
                );
            } else if code == GO_BACK && data[1] & 0x80 != 0 {
                let target_i = i64::from(at) + signed(data[1]);
                let target = u32::try_from(target_i)
                    .map_err(|_| "world_script: picture jump out of range".to_owned())?;
                commands.insert(
                    at,
                    PicCommand {
                        kind: kinds("GO_TO")?,
                        count: 0,
                        to: PicTo::At(target),
                        x: 0,
                    },
                );
                ends = true;
            } else if code == GO_BACK || code == OVER {
                commands.insert(
                    at,
                    PicCommand {
                        kind: kinds("END")?,
                        count: 0,
                        to: PicTo::Value(0),
                        x: 0,
                    },
                );
                ends = true;
            } else if code == FIELD_CLEAR || code == FIELD_UP || code == FIELD_DOWN {
                let value = enum_value("VALUE_NUMBER")? + i64::from(data[1]) - NUMBERS_FROM;
                let kind = if code == FIELD_CLEAR {
                    kinds("CLEAR")?
                } else {
                    kinds("ADD")?
                };
                let x = match code {
                    FIELD_CLEAR => 0,
                    FIELD_UP => 1,
                    _ => 0xFFFF,
                };
                commands.insert(
                    at,
                    PicCommand {
                        kind,
                        count: 0,
                        to: PicTo::Value(value),
                        x,
                    },
                );
            } else {
                let source = (i64::from(data[1]) << 16)
                    | i64::from(data[2])
                    | (i64::from(data[3]) << 8);
                let target = i64::from(data[4]) | (i64::from(data[5]) << 8);
                let size = i64::from(data[6]) | (i64::from(data[7]) << 8);
                commands.insert(
                    at,
                    PicCommand {
                        kind: kinds("PUT_TILES")?,
                        count: size.div_euclid(32),
                        to: PicTo::Value((source - KEPT_TILES).div_euclid(32)),
                        x: target.div_euclid(16),
                    },
                );
            }
            if ends {
                broke = true;
                break;
            }
            let step = *PICTURE_BYTES
                .get(usize::from(code))
                .ok_or_else(|| format!("world_script: bad picture command {code}"))?;
            at = at
                .checked_add(u32::try_from(step).map_err(|_| "world_script: bad picture size".to_owned())?)
                .ok_or_else(|| "world_script: picture address overflow".to_owned())?;
        }
        if !broke && !order.is_empty() && at != start {
            let Some(OrderEntry::At(last)) = order.last() else {
                return Err("world_script: picture order ends at a link".to_owned());
            };
            let last = *last;
            let code = *rom
                .u8(last, 1)?
                .first()
                .ok_or_else(|| "world_script: short picture command".to_owned())?;
            let step = *PICTURE_BYTES
                .get(usize::from(code))
                .ok_or_else(|| format!("world_script: bad picture command {code}"))?;
            if last
                .checked_add(
                    u32::try_from(step)
                        .map_err(|_| "world_script: bad picture size".to_owned())?,
                )
                == Some(at)
            {
                order.push(OrderEntry::To(at));
            }
        }
    }
    let name_at = rom.ver(NAME_PARTS.0, NAME_PARTS.1);
    let mut name_parts: Vec<Vec<i64>> = Vec::with_capacity(NAME_PART_COUNT);
    for n in 0..NAME_PART_COUNT as u32 {
        let x = *rom
            .s8(name_at + 4 * n, 1)?
            .first()
            .ok_or("world_script: short name part")?;
        let y = *rom
            .s8(name_at + 1 + 4 * n, 1)?
            .first()
            .ok_or("world_script: short name part")?;
        let tile = *rom
            .u16(name_at + 2 + 4 * n, 1)?
            .first()
            .ok_or("world_script: short name part")?
            & 0x1FF;
        name_parts.push(vec![i64::from(x), i64::from(y), 0, 0, i64::from(tile)]);
    }
    let mut place_of: HashMap<u32, i64> = HashMap::new();
    for (n, entry) in order.iter().enumerate() {
        if let OrderEntry::At(at) = entry {
            place_of.insert(*at, i64::try_from(n).map_err(|_| "world_script: too many steps".to_owned())?);
        }
    }
    let mut steps: Vec<Vec<i64>> = Vec::new();
    for entry in &order {
        match entry {
            OrderEntry::To(at) => {
                let target = *place_of
                    .get(at)
                    .ok_or_else(|| "world_script: picture link target missing".to_owned())?;
                steps.push(vec![kinds("GO_TO")?, 0, target, 0]);
            }
            OrderEntry::At(at) => {
                let command = commands
                    .get(at)
                    .ok_or_else(|| "world_script: picture command missing".to_owned())?;
                let to = match &command.to {
                    PicTo::Value(value) => *value,
                    PicTo::At(target) => *place_of
                        .get(target)
                        .ok_or_else(|| "world_script: picture target missing".to_owned())?,
                };
                steps.push(vec![command.kind, command.count, to, command.x]);
            }
        }
    }
    let mut first: Vec<i64> = Vec::with_capacity(starts.len() + 1);
    for start in &starts {
        first.push(
            *place_of
                .get(start)
                .ok_or_else(|| "world_script: picture start missing".to_owned())?,
        );
    }
    first.push(
        i64::try_from(steps.len()).map_err(|_| "world_script: too many picture steps".to_owned())?,
    );
    steps.push(vec![
        kinds("SHOW")?,
        0,
        i64::try_from(drawn.len()).map_err(|_| "world_script: too many pictures".to_owned())?,
        0,
    ]);
    let mut all_parts: Vec<Vec<i64>> = Vec::new();
    let mut rows: Vec<Vec<i64>> = Vec::new();
    for parts in drawn.iter().chain(std::iter::once(&name_parts)) {
        rows.push(vec![
            i64::try_from(all_parts.len()).map_err(|_| "world_script: too many parts".to_owned())?,
            i64::try_from(parts.len()).map_err(|_| "world_script: too many parts".to_owned())?,
        ]);
        all_parts.extend(parts.iter().cloned());
    }
    Ok((first, steps, rows, all_parts))
}

pub fn build(rom: &Cartridge, pack: &mut Pack) -> CResult<()> {
    let (first, picture_steps, rows, parts) = pictures(rom)?;
    pack.numbers("world_picture_scripts", "u16", &first)?;
    pack.records_vec("world_picture_steps", "BBHH", &picture_steps)?;
    pack.records_vec("world_pictures", "HH", &rows)?;
    pack.records_vec("world_parts", "bb??H", &parts)?;
    if rom.jp() {
        return Ok(());
    }
    let results = scripts(rom)?;
    pack.records_vec("world_steps", "BBHii", &results.steps)?;
    let first_steps = results
        .starts
        .iter()
        .take(WORLDS)
        .map(|(first, _)| {
            first
                .first()
                .copied()
                .ok_or_else(|| "world_script: missing world first step".to_owned())
        })
        .collect::<CResult<Vec<i64>>>()?;
    pack.numbers("world_first_steps", "u16", &first_steps)?;
    let mut event_rows: Vec<Vec<i64>> = Vec::new();
    for (_, events) in results.starts.iter().take(WORLDS) {
        let mut row = vec![NO_STEP, NO_STEP];
        for (index, value) in events.iter().take(2).enumerate() {
            if let Some(slot) = row.get_mut(index) {
                *slot = *value;
            }
        }
        event_rows.push(row);
    }
    pack.records_vec("world_event_scripts", "HH", &event_rows)?;
    let engine = results
        .starts
        .get(WORLDS)
        .ok_or_else(|| "world_script: missing engine scripts".to_owned())?;
    pack.numbers("world_engine_scripts", "u16", &engine.0)?;
    pack.records_vec("world_tile_copies", "8B", &results.copies)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn command_table_parses_and_enums_match_header() {
        let specs = parse_command_specs().expect("specs");
        assert_eq!(specs.len(), 83);
        assert_eq!(specs[0].name, "Reset");
        assert_eq!(specs[0].size, 1);
        let goto = specs.iter().find(|spec| spec.name == "GoTo").expect("GoTo");
        assert_eq!(goto.size, 3);
        assert_eq!(goto.jump, None);
        let conditional = specs.iter().find(|spec| spec.name == "If").expect("If");
        assert_eq!(conditional.size, 4);
        assert_eq!(conditional.jump, Some(3));
        assert_eq!(enum_value("STEP_END").expect("end"), 0);
        assert_eq!(enum_value("STEP_SONG").expect("song"), 48);
        assert_eq!(enum_value("VALUE_GROUND_Y").expect("ground"), 116);
        assert_eq!(enum_value("ROUTINE_EPOCH_LEAP_AHEAD").expect("routine"), 62);
        assert_eq!(enum_value("OBJECT_MUSIC").expect("object"), 2);
        assert_eq!(enum_value("COLOURS_OF_DIAL").expect("colours"), 5);
        assert_eq!(enum_value("PICTURE_PUT_TILES").expect("picture"), 6);
    }

    #[test]
    fn script_follows_and_converts_plain_commands() {
        // SetByte 0 = 1; End
        let stored = vec![0x13, 0x00, 0x00, 0x01, 0x52, 0, 0, 0, 0, 0];
        let specs = parse_command_specs().expect("specs");
        let mut copies = Vec::new();
        let mut script = Script::new(
            Source::Stored(&stored),
            WORLD_BANK,
            &specs,
            &mut copies,
        );
        script.follow(FIRST_STORED).expect("follow");
        let ground = HashSet::new();
        let made = script.steps(&ground).expect("steps");
        assert_eq!(made.len(), 2);
        let set_step = &made[0].1[0];
        assert_eq!(set_step.command, enum_value("STEP_SET").expect("set"));
        assert_eq!(set_step.what, enum_value("VALUE_ANSWER").expect("answer"));
        assert_eq!(set_step.x, 1);
        let end_step = &made[1].1[0];
        assert_eq!(end_step.command, enum_value("STEP_END").expect("end"));
        let _ = copies;
    }
}
