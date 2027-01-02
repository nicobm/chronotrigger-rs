//! The world scripts (`script_run.c`, `script_places.c`, `script_branches.c`,
//! `script_motion.c`, `script_map.c`, `script_loads.c`, `native_loads.c`,
//! `chance_places.c`, `native_places.c`).

use crate::data::tables::enums::{WorldCommand, WorldObjectKind, WorldRoutine, WorldValue};
use crate::data::tables::world::{WorldStep, WorldTileCopy};
use crate::system::game::{Arrival, Spot, PARTY};
use crate::video::lines::ColourRegion;
use crate::video::picture::{Picture, PICTURE_LEFT, PICTURE_RIGHT, SHOW_1, SHOW_2, SHOW_3, SHOW_SPRITES};
use crate::world::context::WorldCtx;
use crate::world::geometry::{
    world_chance_number, world_wrap_x, world_wrap_y, world_whole,
};
use crate::world::objects::{
    world_move_object, world_number_pair, world_picture_script, world_put_object,
    world_set_picture, world_start_object, world_start_script,
    world_start_script_in_kept_place, world_wrap_place,
};
use crate::world::types::*;

const GROUND_MODE: i32 = 7;
const WINDOWS_JOINED: u8 = 0x30;

pub use crate::world::map::world_step_put_tiles;

/// `WorldRunScript`: a frame of a script, its commands one after another
/// until one has to wait.
pub fn world_run_script(ctx: &mut WorldCtx<'_, '_>, index: usize) -> bool {
    loop {
        let step = match ctx
            .world
            .world_objects
            .get(index)
            .and_then(|object| ctx.tables.world_steps.get(usize::from(object.step)).copied())
        {
            Some(step) => step,
            None => return true,
        };
        let goes = run_command(ctx, index, step);
        match goes {
            ScriptGoes::Waits => return false,
            ScriptGoes::Over => return true,
            ScriptGoes::GoesOn => {
                let object = &mut ctx.world.world_objects[index];
                object.step = object.step.wrapping_add(1);
            }
            ScriptGoes::Jumped => {}
        }
        let object = &mut ctx.world.world_objects[index];
        object.wait = 0;
        object.command_state = 0;
    }
}

fn run_command(ctx: &mut WorldCtx<'_, '_>, index: usize, step: WorldStep) -> ScriptGoes {
    match step.command {
        c if c == WorldCommand::End as u8 => ScriptGoes::Over,
        c if c == WorldCommand::Reset as u8 => step_reset(ctx, index, step),
        c if c == WorldCommand::SetPalette as u8 => step_set_palette(ctx, index, step),
        c if c == WorldCommand::SetDepth as u8 => step_set_depth(ctx, index, step),
        c if c == WorldCommand::PutTiles as u8 => world_step_put_tiles(ctx, &step),
        c if c == WorldCommand::Colours as u8 => step_colours(ctx, step),
        c if c == WorldCommand::OpenMap as u8 => step_open_map(ctx, step),
        c if c == WorldCommand::SetTile as u8 => step_set_tile(ctx, step),
        c if c == WorldCommand::CopyTiles as u8 => step_copy_tiles(ctx, step),
        c if c == WorldCommand::TakeOver as u8 => step_take_over(ctx, step),
        c if c == WorldCommand::StartScript as u8 => {
            let _ = world_start_script(ctx, step.to);
            ScriptGoes::GoesOn
        }
        c if c == WorldCommand::StartScriptKept as u8 => {
            let _ = world_start_script_in_kept_place(ctx, step.to);
            ScriptGoes::GoesOn
        }
        c if c == WorldCommand::StartObject as u8 => {
            if let Some(kind) = object_kind_from_u8(step.what) {
                let _ = world_start_object(ctx, kind);
            }
            ScriptGoes::GoesOn
        }
        c if c == WorldCommand::Set as u8 => {
            world_value_set(ctx, index, step.what, step.x);
            ScriptGoes::GoesOn
        }
        c if c == WorldCommand::Add as u8 => {
            let now = world_value_get(ctx, index, step.what);
            world_value_set(ctx, index, step.what, now.wrapping_add(step.x));
            ScriptGoes::GoesOn
        }
        c if c == WorldCommand::SetBits as u8 => {
            let now = world_value_get(ctx, index, step.what);
            world_value_set(ctx, index, step.what, now | step.x);
            ScriptGoes::GoesOn
        }
        c if c == WorldCommand::ClearBits as u8 => {
            let now = world_value_get(ctx, index, step.what);
            world_value_set(ctx, index, step.what, now & !step.x);
            ScriptGoes::GoesOn
        }
        c if c == WorldCommand::Copy as u8 => {
            let value = world_value_get(ctx, index, step.to as u8);
            world_value_set(ctx, index, step.what, value);
            ScriptGoes::GoesOn
        }
        c if c == WorldCommand::GoTo as u8 => {
            ctx.world.world_objects[index].step = step.to;
            ScriptGoes::Jumped
        }
        c if c == WorldCommand::Call as u8 => {
            let object = &mut ctx.world.world_objects[index];
            object.back = object.step.wrapping_add(1);
            object.step = step.to;
            ScriptGoes::Jumped
        }
        c if c == WorldCommand::Return as u8 => {
            let back = ctx.world.world_objects[index].back;
            ctx.world.world_objects[index].step = back;
            ScriptGoes::Jumped
        }
        c if c == WorldCommand::Loop as u8 => step_loop(ctx, index, step),
        c if c == WorldCommand::If as u8 => step_if(ctx, index, step),
        c if c == WorldCommand::IfNot as u8 => step_if_not(ctx, index, step),
        c if c == WorldCommand::IfBits as u8 => step_if_bits(ctx, index, step),
        c if c == WorldCommand::IfNoBits as u8 => step_if_no_bits(ctx, index, step),
        c if c == WorldCommand::IfBelow as u8 => step_if_below(ctx, index, step),
        c if c == WorldCommand::IfFrom as u8 => step_if_from(ctx, index, step),
        c if c == WorldCommand::FadeOut as u8 => step_screen_start(ctx, index, step, WorldObjectKind::FadeOut),
        c if c == WorldCommand::FadeIn as u8 => step_screen_start(ctx, index, step, WorldObjectKind::FadeIn),
        c if c == WorldCommand::IntoBlocks as u8 => {
            step_screen_start(ctx, index, step, WorldObjectKind::IntoBlocks)
        }
        c if c == WorldCommand::FromBlocks as u8 => {
            step_screen_start(ctx, index, step, WorldObjectKind::FromBlocks)
        }
        c if c == WorldCommand::SetPlace as u8 => step_set_place(ctx, index, step),
        c if c == WorldCommand::SpeedAcross as u8 => step_speed_across(ctx, index, step),
        c if c == WorldCommand::SpeedDown as u8 => step_speed_down(ctx, index, step),
        c if c == WorldCommand::SetPicture as u8 => {
            world_set_picture(ctx, index, step.what);
            ScriptGoes::GoesOn
        }
        c if c == WorldCommand::Move as u8 => step_move(ctx, index, step),
        c if c == WorldCommand::Show as u8 => step_show(ctx, index, step),
        c if c == WorldCommand::Wait as u8 => step_wait(ctx, index, step),
        c if c == WorldCommand::GoAcross as u8 => step_go(ctx, index, step, true),
        c if c == WorldCommand::GoDown as u8 => step_go(ctx, index, step, false),
        c if c == WorldCommand::ScrollMap as u8 => step_scroll_map(ctx, index, step),
        c if c == WorldCommand::ScrollLayer as u8 => step_scroll_layer(ctx, index, step),
        c if c == WorldCommand::DrawLayer as u8 => {
            crate::world::map::world_draw_layer(ctx, usize::from(step.what));
            ScriptGoes::GoesOn
        }
        c if c == WorldCommand::Run as u8 => {
            run_routine(ctx, index, step.what, step.x);
            ScriptGoes::GoesOn
        }
        c if c == WorldCommand::PlaceOn as u8 => step_place(ctx, step, true),
        c if c == WorldCommand::PlaceOff as u8 => step_place(ctx, step, false),
        c if c == WorldCommand::Sound as u8 => step_sound(ctx, step),
        c if c == WorldCommand::Song as u8 => step_song(ctx, step),
        _ => ScriptGoes::Over,
    }
}

fn run_routine(ctx: &mut WorldCtx<'_, '_>, index: usize, routine: u8, given: i32) {
    let Some(routine) = routine_from_u8(routine) else {
        return;
    };
    match routine {
        WorldRoutine::AskTiles => ask(ctx, AskedKind::Tiles, given),
        WorldRoutine::AskLayer3 => ask(ctx, AskedKind::Layer3, given),
        WorldRoutine::AskSprites => ask(ctx, AskedKind::Sprites, given),
        WorldRoutine::AskColours => ask_colours(ctx, given),
        WorldRoutine::MakeBlockPattern => ask(ctx, AskedKind::BlockPattern, 0),
        WorldRoutine::KeepParty => keep_party(ctx),
        WorldRoutine::FlagA => set_flag_a(ctx),
        WorldRoutine::FlagB => set_flag_b(ctx),
        WorldRoutine::AskFlag => ask_flag(ctx),
        WorldRoutine::ByteA => set_byte_a(ctx, given),
        WorldRoutine::ByteB => set_byte_b(ctx, given),
        WorldRoutine::StoryByte => set_story_byte(ctx, given),
        WorldRoutine::AskStoryNumber => ask_story_number(ctx),
        WorldRoutine::ClearShared => {}
        WorldRoutine::SongPlaying => set_song_playing(ctx, given),
        WorldRoutine::KeepSongInBattle => keep_song_in_battle(ctx),
        WorldRoutine::ChangeSongInBattle => change_song_in_battle(ctx),
        WorldRoutine::NoteLeftPlace => note_left_place(ctx, given),
        WorldRoutine::RegionSong => crate::world::main_loop::world_start_region_song(ctx, given),
        WorldRoutine::DrawWorldSmall => {
            crate::world::map::world_draw_plane(ctx, WorldPlaneLayers::Layer1Over2)
        }
        WorldRoutine::EraBackdrop => crate::world::effects::world_set_era_backdrop(ctx),
        WorldRoutine::EraTileMap => {}
        WorldRoutine::PlaceBelow => place_below_screen(ctx, index),
        WorldRoutine::PlaceBelowAtSpot => place_below_at_spot(ctx, index),
        WorldRoutine::PickSpeed => pick_speed(ctx, index),
        WorldRoutine::IsOnScreen => is_on_screen(ctx, index),
        WorldRoutine::SpeedUpDown => speed_up_down(ctx, index),
        WorldRoutine::NudgeRight => nudge_right(ctx, index),
        WorldRoutine::PlaceInFirstSquare => put_in_square(ctx, index, 544, 56),
        WorldRoutine::PlaceInSecondSquare => put_in_square(ctx, index, 224, -72),
        WorldRoutine::PlaceInView => place_by_chance_in_view(ctx, index),
        WorldRoutine::SpeedUpBySlot => speed_up_by_slot(ctx, index),
        WorldRoutine::PlaceOnRim => crate::world::lines::world_place_on_rim(ctx, index, given),
        WorldRoutine::DriftFaster => layer3_drift_faster(ctx, index),
        WorldRoutine::StartWindow1 => crate::world::lines::world_start_window1(ctx),
        WorldRoutine::StartWindow2 => crate::world::lines::world_start_window2(ctx),
        WorldRoutine::Circle => crate::world::lines::world_circle_draw(ctx, index),
        WorldRoutine::SecondCircle => crate::world::lines::world_second_circle_draw(ctx, index),
        WorldRoutine::FlatCircle1 => crate::world::lines::world_flat_circle_window1(ctx, index),
        WorldRoutine::FlatCircle2 => crate::world::lines::world_flat_circle_window2(ctx, index),
        WorldRoutine::LongCircle1 => crate::world::lines::world_long_circle_window1(ctx, index),
        WorldRoutine::LongCircle2 => crate::world::lines::world_long_circle_window2(ctx, index),
        WorldRoutine::NoiseStart => crate::world::lines::world_noise_start(ctx),
        WorldRoutine::NoiseMove => crate::world::lines::world_noise_move(ctx),
        WorldRoutine::NoiseShow => crate::world::lines::world_noise_show(ctx),
        WorldRoutine::NoiseRest => crate::world::lines::world_noise_rest(ctx),
        WorldRoutine::SwayStart => crate::world::lines::world_sway_start(ctx),
        WorldRoutine::SwayMove => crate::world::lines::world_sway_move(ctx, index),
        WorldRoutine::HeaveStart => crate::world::lines::world_heave_start(ctx),
        WorldRoutine::HeaveMove => crate::world::lines::world_heave_move(ctx, index),
        WorldRoutine::LightStart => crate::world::lines::world_light_list_start(ctx),
        WorldRoutine::LightMove => crate::world::lines::world_light_list_move(ctx),
        WorldRoutine::GroundLightStart => crate::world::lines::world_ground_light_start(ctx),
        WorldRoutine::GroundLightMove => crate::world::lines::world_ground_light_move(ctx, index),
        WorldRoutine::WipeStart => crate::world::lines::world_line_wipe_start(ctx, index, given),
        WorldRoutine::WipeStep => crate::world::lines::world_line_wipe_step(ctx),
        WorldRoutine::Layer1HeaveStart => crate::world::lines::world_layer1_heave_start(ctx),
        WorldRoutine::Layer1HeaveMove => crate::world::lines::world_layer1_heave_move(ctx),
        WorldRoutine::GroundStart => crate::world::effects::world_tilted_ground_start(ctx, index, given),
        WorldRoutine::GroundDraw => crate::world::effects::world_tilted_ground_draw(ctx, index, given),
        WorldRoutine::GroundTurn => crate::world::effects::world_tilted_ground_turn(ctx, given),
        WorldRoutine::EpochShowWay => crate::world::epoch::world_epoch_show_way(ctx, index),
        WorldRoutine::EpochLeapAhead => crate::world::epoch::world_epoch_leap_ahead(ctx, index),
        WorldRoutine::WorldRoutines => {}
    }
}

// ---- values (`script_places.c`) ----

fn fixed_part(picture: &Picture, from: u32) -> i32 {
    i32::from((picture.fixed_colour >> from) & 31)
}

fn set_fixed_part(picture: &mut Picture, from: u32, to: i32) {
    let mask = 31u16 << from;
    picture.fixed_colour =
        (picture.fixed_colour & !mask) | ((to as u16 & 31) << from);
}

fn set_window_use(picture: &mut Picture, layer: usize, to: i32, bits: u8) {
    if let Some(slot) = picture.window_use.get_mut(layer) {
        *slot = (*slot & !bits) | ((to as u8) & bits);
    }
}

fn set_mode(ctx: &mut WorldCtx<'_, '_>, to: i32) {
    if to == GROUND_MODE {
        ctx.picture.main &= SHOW_1 | SHOW_SPRITES;
        ctx.picture.sub &= SHOW_1 | SHOW_SPRITES;
        return;
    }
    if ctx.world.world_tilted_ground.on {
        ctx.world.world_tilted_ground.on = false;
        ctx.picture.ground_off();
    }
    ctx.picture.mode = to as u8;
}

fn set_column(ctx: &mut WorldCtx<'_, '_>, layer: usize, to: i32) {
    if layer < 2 {
        ctx.world.world_map.layers[layer].x = world_wrap_x(to * 8) as u16;
        ctx.picture.layer[layer].scroll_x_part = 0;
    }
}

fn set_row(ctx: &mut WorldCtx<'_, '_>, layer: usize, to: i32) {
    if layer < 2 {
        ctx.world.world_map.layers[layer].y = world_wrap_y(to * 8) as u16;
        ctx.picture.layer[layer].scroll_y_part = 0;
    }
}

fn with_whole(place: i32, to: i32) -> i32 {
    to.wrapping_mul(WORLD_DOT).wrapping_add(place & (WORLD_DOT - 1))
}

/// `WorldValueGet`.
pub fn world_value_get(ctx: &WorldCtx<'_, '_>, index: usize, value: u8) -> i32 {
    let Some(object) = ctx.world.world_objects.get(index) else {
        return 0;
    };
    let v = u32::from(value);
    if value < WorldValue::X as u8 {
        return i32::from(object.numbers.get(usize::from(value)).copied().unwrap_or(0));
    }
    if value >= WorldValue::PartyMember as u8 && value < WorldValue::PartyMemberEnd as u8 {
        let i = usize::from(value - WorldValue::PartyMember as u8);
        return i32::from(ctx.world.world_map.party_kept.get(i).copied().unwrap_or(0));
    }
    if value >= WorldValue::RegionSong as u8 && value < WorldValue::RegionSongEnd as u8 {
        let i = usize::from(value - WorldValue::RegionSong as u8);
        return i32::from(ctx.world.world_map.region_songs.get(i).copied().unwrap_or(0));
    }
    if value >= WorldValue::RegionSongEnd as u8 && value < WorldValue::EventFlagsEnd as u8 {
        let i = usize::from(value - WorldValue::RegionSongEnd as u8);
        return i32::from(WorldState::event_flags(ctx.world).get(i).copied().unwrap_or(0));
    }
    if value >= WorldValue::EventFlagsEnd as u8 && value < WorldValue::ColourEnd as u8 {
        let i = usize::from(value - WorldValue::EventFlagsEnd as u8);
        return i32::from(ctx.picture.colours.get(i).copied().unwrap_or(0));
    }
    let _ = v;
    match value {
        17 => world_whole(object.x),
        18 => world_whole(object.y),
        19 => i32::from(object.tile),
        20 => i32::from(object.in_front),
        21 => i32::from(object.unsorted),
        22 => i32::from(object.large),
        23 => i32::from(object.on_map),
        24 => i32::from(object.stopped),
        25 => i32::from(object.walk.way),
        26 => i32::from(ctx.game.travel.by),
        27 => i32::from(ctx.game.travel.by_before),
        28 => i32::from(ctx.game.travel.craft),
        29 => i32::from(ctx.game.travel.chosen_time),
        30 => i32::from(ctx.game.travel.epoch_status),
        31 => i32::from(ctx.game.travel.epoch.x),
        32 => i32::from(ctx.game.travel.epoch.y),
        33 => i32::from(ctx.game.travel.world_of_epoch),
        34 => i32::from(ctx.game.travel.dactyl_status),
        35 => i32::from(ctx.game.travel.air_place.x),
        36 => i32::from(ctx.game.travel.air_place.y),
        37 => i32::from(ctx.game.arrival.place),
        38 => i32::from(ctx.game.arrival.x),
        39 => i32::from(ctx.game.arrival.y),
        40 => i32::from(ctx.game.arrival.facing),
        44 => i32::from(ctx.world.world_map.answer),
        45 => i32::from(ctx.world.world_map.main_state.as_u8()),
        46 => i32::from(ctx.world.world_map.event_over),
        47 => i32::from(ctx.world.world_map.place_name),
        48 => i32::from(ctx.world.world_map.frames_still),
        49 => i32::from(ctx.world.world_map.mark),
        50 => i32::from(ctx.world.world_map.chance_place),
        51 => i32::from(ctx.buttons.pressed & 0xFF),
        52 => i32::from(ctx.buttons.pressed >> 8),
        53 => i32::from(ctx.world.world_map.moved_x),
        54 => i32::from(ctx.world.world_map.moved_y),
        55 => i32::from(ctx.world.world_map.layers[0].x / 8),
        56 => i32::from(ctx.world.world_map.layers[1].x / 8),
        57 => i32::from(ctx.world.world_map.layers[0].y / 8),
        58 => i32::from(ctx.world.world_map.layers[1].y / 8),
        59 => i32::from(ctx.game.story.first().copied().unwrap_or(0)),
        91 => {
            if ctx.world.world_tilted_ground.on {
                GROUND_MODE
            } else {
                i32::from(ctx.picture.mode)
            }
        }
        92 => i32::from(ctx.picture.main),
        93 => i32::from(ctx.picture.sub),
        94 => i32::from(ctx.picture.window[0].left <= ctx.picture.window[0].right),
        95 => i32::from(ctx.picture.window_use[0]),
        96 => i32::from(ctx.picture.window_use[1]),
        97 => i32::from(ctx.picture.window_use[2]),
        98 => i32::from(ctx.picture.window_use[4]),
        99 => i32::from(ctx.picture.window_use[5] & !WINDOWS_JOINED),
        100 => i32::from(ctx.picture.window_use[5] & WINDOWS_JOINED),
        101 => i32::from(ctx.picture.window_main),
        102 => i32::from(ctx.picture.window_sub),
        103 => ctx.picture.math_off as i32,
        104 => i32::from(ctx.picture.math_with_sub),
        105 => i32::from(ctx.picture.math_subtract),
        106 => i32::from(ctx.picture.math_half),
        107 => i32::from(ctx.picture.math_layers),
        108 => fixed_part(ctx.picture, 0),
        109 => fixed_part(ctx.picture, 5),
        110 => fixed_part(ctx.picture, 10),
        111 => i32::from(ctx.world.world_line_channels[LINE_CHANNEL_1].shown),
        112 => i32::from(ctx.world.world_line_channels[LINE_CHANNEL_2].shown),
        113 => i32::from(ctx.world.world_tilted_ground.tilt),
        114 => i32::from(ctx.world.world_tilted_ground.size),
        115 => ctx.world.world_tilted_ground.x as i32,
        116 => ctx.world.world_tilted_ground.y as i32,
        _ => 0,
    }
}

/// `WorldValueSet`.
pub fn world_value_set(ctx: &mut WorldCtx<'_, '_>, index: usize, value: u8, to: i32) {
    if value < WorldValue::X as u8 {
        if let Some(object) = ctx.world.world_objects.get_mut(index)
            && let Some(slot) = object.numbers.get_mut(usize::from(value))
        {
            *slot = to as u8;
        }
        return;
    }
    if value >= WorldValue::PartyMember as u8 && value < WorldValue::PartyMemberEnd as u8 {
        let i = usize::from(value - WorldValue::PartyMember as u8);
        if let Some(slot) = ctx.world.world_map.party_kept.get_mut(i) {
            *slot = to as u8;
        }
        return;
    }
    if value >= WorldValue::RegionSong as u8 && value < WorldValue::RegionSongEnd as u8 {
        let i = usize::from(value - WorldValue::RegionSong as u8);
        if let Some(slot) = ctx.world.world_map.region_songs.get_mut(i) {
            *slot = to as u8;
        }
        return;
    }
    if value >= WorldValue::RegionSongEnd as u8 && value < WorldValue::EventFlagsEnd as u8 {
        let i = usize::from(value - WorldValue::RegionSongEnd as u8);
        if let Some(slot) = WorldState::event_flags_mut(ctx.world).get_mut(i) {
            *slot = to as u8;
        }
        return;
    }
    if value >= WorldValue::EventFlagsEnd as u8 && value < WorldValue::ColourEnd as u8 {
        let i = usize::from(value - WorldValue::EventFlagsEnd as u8);
        if let Some(slot) = ctx.picture.colours.get_mut(i) {
            *slot = (to & 0x7FFF) as u16;
        }
        return;
    }
    match value {
        17 => {
            if let Some(object) = ctx.world.world_objects.get_mut(index) {
                object.x = with_whole(object.x, to);
            }
        }
        18 => {
            if let Some(object) = ctx.world.world_objects.get_mut(index) {
                object.y = with_whole(object.y, to);
            }
        }
        19 => {
            if let Some(object) = ctx.world.world_objects.get_mut(index) {
                object.tile = to as u16;
            }
        }
        20 => {
            if let Some(o) = ctx.world.world_objects.get_mut(index) { o.in_front = to != 0; }
        }
        21 => {
            if let Some(o) = ctx.world.world_objects.get_mut(index) { o.unsorted = to != 0; }
        }
        22 => {
            if let Some(o) = ctx.world.world_objects.get_mut(index) { o.large = to != 0; }
        }
        23 => {
            if let Some(o) = ctx.world.world_objects.get_mut(index) { o.on_map = to != 0; }
        }
        24 => {
            if let Some(o) = ctx.world.world_objects.get_mut(index) { o.stopped = to != 0; }
        }
        25 => {
            if let Some(o) = ctx.world.world_objects.get_mut(index) { o.walk.way = to as u8; }
        }
        26 => ctx.game.travel.by = to as u8,
        27 => ctx.game.travel.by_before = to as u8,
        28 => ctx.game.travel.craft = to as u8,
        29 => ctx.game.travel.chosen_time = to as u16,
        30 => ctx.game.travel.epoch_status = to as u8,
        31 => ctx.game.travel.epoch.x = to as u16,
        32 => ctx.game.travel.epoch.y = to as u16,
        33 => ctx.game.travel.world_of_epoch = to as u16,
        34 => ctx.game.travel.dactyl_status = to as u8,
        35 => ctx.game.travel.air_place.x = to as u16,
        36 => ctx.game.travel.air_place.y = to as u16,
        37 => ctx.game.arrival.place = to as u16,
        38 => ctx.game.arrival.x = to as u8,
        39 => ctx.game.arrival.y = to as u8,
        40 => ctx.game.arrival.facing = to as u8,
        44 => ctx.world.world_map.answer = to as u8,
        45 => {
            if let Some(state) = WorldMainState::from_u8(to as u8) {
                ctx.world.world_map.main_state = state;
            }
        }
        46 => ctx.world.world_map.event_over = to != 0,
        47 => ctx.world.world_map.place_name = to as u8,
        48 => ctx.world.world_map.frames_still = to as u8,
        49 => ctx.world.world_map.mark = to as u8,
        50 => ctx.world.world_map.chance_place = to as u8,
        51 | 52 => {}
        53 => ctx.world.world_map.moved_x = to as i16,
        54 => ctx.world.world_map.moved_y = to as i16,
        55 => set_column(ctx, 0, to),
        56 => set_column(ctx, 1, to),
        57 => set_row(ctx, 0, to),
        58 => set_row(ctx, 1, to),
        59 => {
            if let Some(slot) = ctx.game.story.first_mut() {
                *slot = to as u8;
            }
        }
        91 => set_mode(ctx, to),
        92 => ctx.picture.main = to as u8,
        93 => ctx.picture.sub = to as u8,
        94 => {
            ctx.picture.window[0] = if to != 0 {
                crate::video::picture::Window {
                    left: PICTURE_LEFT,
                    right: PICTURE_RIGHT,
                }
            } else {
                crate::video::picture::Window { left: 1, right: 0 }
            };
        }
        95 => set_window_use(ctx.picture, 0, to, !WINDOWS_JOINED),
        96 => set_window_use(ctx.picture, 1, to, !WINDOWS_JOINED),
        97 => set_window_use(ctx.picture, 2, to, !WINDOWS_JOINED),
        98 => set_window_use(ctx.picture, 4, to, !WINDOWS_JOINED),
        99 => set_window_use(ctx.picture, 5, to, !WINDOWS_JOINED),
        100 => set_window_use(ctx.picture, 5, to, WINDOWS_JOINED),
        101 => ctx.picture.window_main = to as u8,
        102 => ctx.picture.window_sub = to as u8,
        103 => ctx.picture.math_off = ColourRegion::from_i32(to),
        104 => ctx.picture.math_with_sub = to != 0,
        105 => ctx.picture.math_subtract = to != 0,
        106 => ctx.picture.math_half = to != 0,
        107 => ctx.picture.math_layers = to as u8,
        108 => set_fixed_part(ctx.picture, 0, to),
        109 => set_fixed_part(ctx.picture, 5, to),
        110 => set_fixed_part(ctx.picture, 10, to),
        111 => ctx.world.world_line_channels[LINE_CHANNEL_1].shown = to != 0,
        112 => ctx.world.world_line_channels[LINE_CHANNEL_2].shown = to != 0,
        113 => ctx.world.world_tilted_ground.tilt = to as u8,
        114 => ctx.world.world_tilted_ground.size = (to as u8) as i16,
        115 => ctx.world.world_tilted_ground.x = (to as u8) as f32,
        116 => ctx.world.world_tilted_ground.y = (to as u8) as f32,
        _ => {}
    }
}

// ---- branches (`script_branches.c`) ----

fn jump_if(object: &mut WorldObject, step: WorldStep, jumps: bool) -> ScriptGoes {
    if !jumps {
        return ScriptGoes::GoesOn;
    }
    object.step = step.to;
    ScriptGoes::Jumped
}

fn step_loop(ctx: &mut WorldCtx<'_, '_>, index: usize, step: WorldStep) -> ScriptGoes {
    let now = world_value_get(ctx, index, step.what);
    world_value_set(ctx, index, step.what, now.saturating_sub(1));
    let after = world_value_get(ctx, index, step.what);
    if let Some(object) = ctx.world.world_objects.get_mut(index) {
        jump_if(object, step, after != 0)
    } else {
        ScriptGoes::GoesOn
    }
}

fn branch(ctx: &mut WorldCtx<'_, '_>, index: usize, step: WorldStep, condition: impl Fn(i32) -> bool) -> ScriptGoes {
    let value = world_value_get(ctx, index, step.what);
    let jumps = condition(value);
    if let Some(object) = ctx.world.world_objects.get_mut(index) {
        jump_if(object, step, jumps)
    } else {
        ScriptGoes::GoesOn
    }
}

fn step_if(ctx: &mut WorldCtx<'_, '_>, index: usize, step: WorldStep) -> ScriptGoes {
    branch(ctx, index, step, |v| v == step.x)
}
fn step_if_not(ctx: &mut WorldCtx<'_, '_>, index: usize, step: WorldStep) -> ScriptGoes {
    branch(ctx, index, step, |v| v != step.x)
}
fn step_if_bits(ctx: &mut WorldCtx<'_, '_>, index: usize, step: WorldStep) -> ScriptGoes {
    branch(ctx, index, step, |v| (v & step.x) != 0)
}
fn step_if_no_bits(ctx: &mut WorldCtx<'_, '_>, index: usize, step: WorldStep) -> ScriptGoes {
    branch(ctx, index, step, |v| (v & step.x) == 0)
}
fn step_if_below(ctx: &mut WorldCtx<'_, '_>, index: usize, step: WorldStep) -> ScriptGoes {
    branch(ctx, index, step, |v| v < step.x)
}
fn step_if_from(ctx: &mut WorldCtx<'_, '_>, index: usize, step: WorldStep) -> ScriptGoes {
    branch(ctx, index, step, |v| v >= step.x)
}

// ---- motion (`script_motion.c`) ----

fn step_reset(ctx: &mut WorldCtx<'_, '_>, index: usize, _step: WorldStep) -> ScriptGoes {
    if let Some(object) = ctx.world.world_objects.get_mut(index) {
        let old_kind = object.kind;
        let old_state = object.state;
        let old_frames = object.frames;
        let old_step = object.step;
        let old_wait = object.wait;
        let old_command_state = object.command_state;
        *object = WorldObject {
            kind: old_kind,
            state: old_state,
            frames: old_frames,
            step: old_step,
            wait: old_wait,
            command_state: old_command_state,
            ..WorldObject::default()
        };
    }
    ScriptGoes::GoesOn
}

fn step_set_palette(ctx: &mut WorldCtx<'_, '_>, index: usize, step: WorldStep) -> ScriptGoes {
    if let Some(object) = ctx.world.world_objects.get_mut(index) {
        object.palette = step.what;
    }
    ScriptGoes::GoesOn
}

fn step_set_depth(ctx: &mut WorldCtx<'_, '_>, index: usize, step: WorldStep) -> ScriptGoes {
    if let Some(object) = ctx.world.world_objects.get_mut(index) {
        object.depth = step.what;
        object.on_map = step.to != 0;
        object.in_front = step.x != 0;
    }
    ScriptGoes::GoesOn
}

fn step_set_place(ctx: &mut WorldCtx<'_, '_>, index: usize, step: WorldStep) -> ScriptGoes {
    if let Some(object) = ctx.world.world_objects.get_mut(index) {
        world_put_object(object, step.x, step.y);
    }
    ScriptGoes::GoesOn
}

fn step_speed_across(ctx: &mut WorldCtx<'_, '_>, index: usize, step: WorldStep) -> ScriptGoes {
    if let Some(object) = ctx.world.world_objects.get_mut(index) {
        object.x_speed = step.x;
    }
    ScriptGoes::GoesOn
}

fn step_speed_down(ctx: &mut WorldCtx<'_, '_>, index: usize, step: WorldStep) -> ScriptGoes {
    if let Some(object) = ctx.world.world_objects.get_mut(index) {
        object.y_speed = step.x;
    }
    ScriptGoes::GoesOn
}

fn time_is_over(object: &mut WorldObject, step: WorldStep) -> bool {
    if object.wait == 0 {
        object.wait = step.x as u8;
        return false;
    }
    object.wait = object.wait.saturating_sub(1);
    object.wait == 0
}

fn step_move(ctx: &mut WorldCtx<'_, '_>, index: usize, step: WorldStep) -> ScriptGoes {
    let over = match ctx.world.world_objects.get_mut(index) {
        Some(object) => time_is_over(object, step),
        None => return ScriptGoes::GoesOn,
    };
    if over {
        return ScriptGoes::GoesOn;
    }
    if let Some(object) = ctx.world.world_objects.get_mut(index) {
        world_move_object(object);
        world_wrap_place(object);
    }
    world_picture_script(ctx, index);
    ScriptGoes::Waits
}

fn step_show(ctx: &mut WorldCtx<'_, '_>, index: usize, step: WorldStep) -> ScriptGoes {
    let over = match ctx.world.world_objects.get_mut(index) {
        Some(object) => time_is_over(object, step),
        None => return ScriptGoes::GoesOn,
    };
    if over {
        return ScriptGoes::GoesOn;
    }
    world_picture_script(ctx, index);
    ScriptGoes::Waits
}

fn step_wait(ctx: &mut WorldCtx<'_, '_>, index: usize, step: WorldStep) -> ScriptGoes {
    let over = match ctx.world.world_objects.get_mut(index) {
        Some(object) => time_is_over(object, step),
        None => return ScriptGoes::GoesOn,
    };
    if over {
        ScriptGoes::GoesOn
    } else {
        ScriptGoes::Waits
    }
}

fn step_go(ctx: &mut WorldCtx<'_, '_>, index: usize, step: WorldStep, across: bool) -> ScriptGoes {
    let (place, speed) = match ctx.world.world_objects.get(index) {
        Some(object) => {
            if across {
                (object.x, object.x_speed)
            } else {
                (object.y, object.y_speed)
            }
        }
        None => return ScriptGoes::GoesOn,
    };
    let back = step.x < world_whole(place);
    let picture = {
        let Some(object) = ctx.world.world_objects.get_mut(index) else {
            return ScriptGoes::GoesOn;
        };
        if object.command_state == 0 {
            object.command_state = 1;
            object.goal = step.x as i16;
            if back != (speed < 0) {
                if across {
                    object.x_speed = object.x_speed.wrapping_neg();
                } else {
                    object.y_speed = object.y_speed.wrapping_neg();
                }
            }
            Some(if back { step.what } else { step.to as u8 })
        } else {
            None
        }
    };
    if let Some(number) = picture {
        world_set_picture(ctx, index, number);
    }
    let at_goal = {
        let Some(object) = ctx.world.world_objects.get(index) else {
            return ScriptGoes::GoesOn;
        };
        world_whole(if across { object.x } else { object.y }) == i32::from(object.goal)
    };
    if at_goal {
        return ScriptGoes::GoesOn;
    }
    if let Some(object) = ctx.world.world_objects.get_mut(index) {
        if across {
            object.x = object.x.wrapping_add(object.x_speed);
        } else {
            object.y = object.y.wrapping_add(object.y_speed);
        }
        world_wrap_place(object);
    }
    world_picture_script(ctx, index);
    ScriptGoes::Waits
}

fn scroll_speed(speed: i32) -> i32 {
    if speed < -WORLD_DOT {
        world_whole(speed).wrapping_mul(WORLD_DOT)
    } else {
        speed
    }
}

fn scroll_layers(ctx: &mut WorldCtx<'_, '_>, index: usize, step: WorldStep, layers: u8) -> ScriptGoes {
    let begins = ctx
        .world
        .world_objects
        .get(index)
        .is_some_and(|object| object.wait == 0);
    let over = match ctx.world.world_objects.get_mut(index) {
        Some(object) => time_is_over(object, step),
        None => return ScriptGoes::GoesOn,
    };
    if begins
        && let Some(object) = ctx.world.world_objects.get_mut(index)
    {
        object.x = 0;
        object.y = 0;
    }
    let (across, down) = if over {
        let object = &ctx.world.world_objects[index];
        (-object.x, -object.y)
    } else {
        let object = &mut ctx.world.world_objects[index];
        let across = scroll_speed(object.x_speed);
        let down = scroll_speed(object.y_speed);
        object.x = (object.x.wrapping_add(across)) % WORLD_DOT;
        object.y = (object.y.wrapping_add(down)) % WORLD_DOT;
        (across, down)
    };
    const PARTS: i32 = WORLD_DOT / 256;
    for layer in 0..=2 {
        if (layers >> layer) & 1 != 0 {
            crate::world::effects::world_move_layer(ctx, layer, across / PARTS, down / PARTS);
        }
    }
    if over { ScriptGoes::GoesOn } else { ScriptGoes::Waits }
}

fn layer_3_goes_along(ctx: &WorldCtx<'_, '_>) -> bool {
    let flags = WorldState::event_flags(ctx.world);
    flags.first().copied().unwrap_or(0) & 0x10 == 0
        && flags.get(3).copied().unwrap_or(0) & 0x20 == 0
        && flags.get(8).copied().unwrap_or(0) & 0x02 == 0
}

fn step_scroll_map(ctx: &mut WorldCtx<'_, '_>, index: usize, step: WorldStep) -> ScriptGoes {
    let layers = if layer_3_goes_along(ctx) {
        SHOW_1 | SHOW_2 | SHOW_3
    } else {
        SHOW_1 | SHOW_2
    };
    scroll_layers(ctx, index, step, layers)
}

fn step_scroll_layer(ctx: &mut WorldCtx<'_, '_>, index: usize, step: WorldStep) -> ScriptGoes {
    let layers = 1u8 << (step.what & 7);
    scroll_layers(ctx, index, step, layers)
}

// ---- map (`script_map.c`) ----

fn step_open_map(ctx: &mut WorldCtx<'_, '_>, step: WorldStep) -> ScriptGoes {
    crate::world::main_loop::world_go_to(
        ctx,
        Arrival {
            place: step.to,
            x: step.x as u8,
            y: step.y as u8,
            facing: step.what,
        },
    );
    ScriptGoes::GoesOn
}

fn step_set_tile(ctx: &mut WorldCtx<'_, '_>, step: WorldStep) -> ScriptGoes {
    crate::world::map::world_put_big_tile(
        ctx,
        usize::from(step.what),
        step.x as u32,
        step.y as u32,
        step.to as u8,
    );
    ScriptGoes::GoesOn
}

fn step_copy_tiles(ctx: &mut WorldCtx<'_, '_>, step: WorldStep) -> ScriptGoes {
    let Some(copy) = ctx.tables.world_tile_copies.get(usize::from(step.to)).copied() else {
        return ScriptGoes::GoesOn;
    };
    let copy: WorldTileCopy = copy;
    for row in 0..usize::from(copy.height) {
        for column in 0..usize::from(copy.width) {
            let source_row = (usize::from(copy.row) + row) % WORLD_BIG_ROWS;
            let source_col = (usize::from(copy.column) + column) % WORLD_BIG_COLUMNS;
            let tile = ctx
                .world
                .world_map
                .map
                .get(usize::from(copy.layer))
                .and_then(|layer| layer.get(source_row))
                .and_then(|line| line.get(source_col))
                .copied()
                .unwrap_or(0);
            crate::world::map::world_put_big_tile(
                ctx,
                usize::from(copy.to_layer),
                u32::from(copy.to_column) + column as u32,
                u32::from(copy.to_row) + row as u32,
                tile,
            );
        }
    }
    ScriptGoes::GoesOn
}

fn step_take_over(ctx: &mut WorldCtx<'_, '_>, step: WorldStep) -> ScriptGoes {
    const NOBODY_OF_THE_PARTY: u8 = 7;
    if step.what == NOBODY_OF_THE_PARTY {
        ctx.world.world_map.other_script = step.to;
        return ScriptGoes::GoesOn;
    }
    for member in 0..PARTY {
        if ctx.game.march.get(member).copied() == Some(step.what) {
            if let Some(slot) = ctx.world.world_map.walker_scripts.get_mut(member) {
                *slot = step.to;
            }
            break;
        }
    }
    ScriptGoes::GoesOn
}

fn step_place(ctx: &mut WorldCtx<'_, '_>, step: WorldStep, on: bool) -> ScriptGoes {
    if step.what == crate::world::types::LIST_EXITS {
        if let Some(exit) = ctx.world.world_map.exits.get_mut(usize::from(step.to)) {
            exit.on = on;
        }
    } else if let Some(event) = ctx.world.world_map.events.get_mut(usize::from(step.to)) {
        event.on = on;
    }
    ScriptGoes::GoesOn
}

// ---- loads and story (`script_loads.c`, `native_loads.c`) ----

pub fn ask(ctx: &mut WorldCtx<'_, '_>, kind: AskedKind, given: i32) {
    ctx.world.world_map.asked_kind = kind.as_u8();
    ctx.world.world_map.asked = given as u8;
}

pub fn ask_colours(ctx: &mut WorldCtx<'_, '_>, given: i32) {
    ctx.world.world_map.asked_colours = given as u8;
}

pub fn keep_party(ctx: &mut WorldCtx<'_, '_>) {
    for member in 0..PARTY {
        ctx.world.world_map.party_kept[member] = ctx.game.march.get(member).copied().unwrap_or(0);
    }
}

pub fn set_flag_a(ctx: &mut WorldCtx<'_, '_>) {
    if let Some(slot) = ctx.game.story.get_mut(0x0AA) {
        *slot |= 0x01;
    }
}
pub fn set_flag_b(ctx: &mut WorldCtx<'_, '_>) {
    if let Some(slot) = ctx.game.story.get_mut(0x19A) {
        *slot |= 0x08;
    }
}
pub fn ask_flag(ctx: &mut WorldCtx<'_, '_>) {
    let value = ctx.game.story.get(0x0F7).copied().unwrap_or(0) & 0x02 != 0;
    ctx.world.world_map.answer = u8::from(value);
}
pub fn set_byte_a(ctx: &mut WorldCtx<'_, '_>, given: i32) {
    if let Some(slot) = ctx.game.story.get_mut(0x0CE) {
        *slot = given as u8;
    }
}
pub fn set_byte_b(ctx: &mut WorldCtx<'_, '_>, given: i32) {
    if let Some(slot) = ctx.game.story.get_mut(0x0DA) {
        *slot = given as u8;
    }
}
pub fn set_song_playing(ctx: &mut WorldCtx<'_, '_>, given: i32) {
    ctx.game.song = given as u8;
}
pub fn set_story_byte(ctx: &mut WorldCtx<'_, '_>, given: i32) {
    if let Some(slot) = ctx.game.story.get_mut(0x0CD) {
        *slot = given as u8;
    }
}
pub fn ask_story_number(ctx: &mut WorldCtx<'_, '_>) {
    let byte = WorldState::event_flags(ctx.world).get(2).copied().unwrap_or(0);
    ctx.world.world_map.answer = (byte >> 2) & 15;
}
pub fn keep_song_in_battle(ctx: &mut WorldCtx<'_, '_>) {
    if let Some(slot) = ctx.game.story.get_mut(crate::system::game::story_byte::BATTLE_SONG_OFF) {
        *slot = 1;
    }
}
pub fn change_song_in_battle(ctx: &mut WorldCtx<'_, '_>) {
    if let Some(slot) = ctx.game.story.get_mut(crate::system::game::story_byte::BATTLE_SONG_OFF) {
        *slot = 0;
    }
}
pub fn note_left_place(ctx: &mut WorldCtx<'_, '_>, given: i32) {
    if given == 1 {
        ctx.game.left.place = ctx.game.arrival.place;
    } else {
        ctx.game.left = ctx.game.arrival.clone();
    }
}

// ---- chance places (`chance_places.c`) ----

fn below_screen(ctx: &WorldCtx<'_, '_>) -> i32 {
    const OUT_OF_SIGHT: i32 = 33;
    (i32::from(ctx.world.world_map.layers[1].y) / 8 * 8)
        + ctx.picture.last_line(ctx.view)
        + OUT_OF_SIGHT
}

fn put_wrapped(object: &mut WorldObject, x: i32, y: i32) {
    world_put_object(object, world_wrap_x(x), world_wrap_y(y));
}

fn place_below_screen(ctx: &mut WorldCtx<'_, '_>, index: usize) {
    const FROM: i32 = 64;
    const WIDE: i32 = 128;
    let chance = world_chance_number(ctx.world, ctx.tables);
    let x = i32::from(ctx.world.world_map.layers[1].x) / 8 * 8 + FROM
        + i32::from(chance) % WIDE;
    let y = below_screen(ctx);
    if let Some(object) = ctx.world.world_objects.get_mut(index) {
        put_wrapped(object, x, y);
    }
}

fn place_below_at_spot(ctx: &mut WorldCtx<'_, '_>, index: usize) {
    const COLUMN: i32 = 47;
    let chance = world_chance_number(ctx.world, ctx.tables);
    let y = below_screen(ctx);
    if let Some(object) = ctx.world.world_objects.get_mut(index) {
        put_wrapped(object, COLUMN * 8 + i32::from(chance), y);
    }
}

fn pick_speed(ctx: &mut WorldCtx<'_, '_>, index: usize) {
    let chance = world_chance_number(ctx.world, ctx.tables);
    let which = usize::from(chance) % 16;
    if let Some(speed) = ctx.tables.world_chance_speeds.get(which).copied()
        && let Some(object) = ctx.world.world_objects.get_mut(index)
    {
        object.x_speed = speed.x;
        object.y_speed = speed.y;
    }
}

fn is_on_screen(ctx: &mut WorldCtx<'_, '_>, index: usize) {
    const NEAR: i32 = 16;
    const NEAR_BELOW: i32 = 32;
    let Some(object) = ctx.world.world_objects.get(index) else {
        return;
    };
    let x = crate::world::map::world_on_screen_x(ctx, world_whole(object.x));
    let y = crate::world::map::world_on_screen_y(ctx, world_whole(object.y));
    let answer = x >= ctx.picture.first_column(ctx.view) - NEAR
        && x <= ctx.picture.last_column(ctx.view) + NEAR
        && y >= ctx.picture.first_line(ctx.view) - NEAR
        && y <= ctx.picture.last_line(ctx.view) + NEAR_BELOW;
    ctx.world.world_map.answer = u8::from(answer);
}

fn speed_up_down(ctx: &mut WorldCtx<'_, '_>, index: usize) {
    if let Some(object) = ctx.world.world_objects.get_mut(index) {
        object.y_speed = object.y_speed.wrapping_add(WORLD_DOT / 8);
    }
}

fn nudge_right(ctx: &mut WorldCtx<'_, '_>, index: usize) {
    const FARTHEST: i32 = 48;
    const CHANCES: i32 = 256;
    let chance = i32::from(world_chance_number(ctx.world, ctx.tables));
    let dots = (chance * FARTHEST + CHANCES / 2) / CHANCES;
    if let Some(object) = ctx.world.world_objects.get_mut(index) {
        object.x = object
            .x
            .wrapping_add(dots.wrapping_mul(WORLD_DOT));
    }
}

fn scattered(mut number: u32) -> u32 {
    number = number.wrapping_add(1).wrapping_mul(0x9E37_79B1);
    number = (number ^ (number >> 15)).wrapping_mul(0x85EB_CA77);
    number = (number ^ (number >> 13)).wrapping_mul(0xC2B2_AE3D);
    number ^ (number >> 16)
}

fn start_beside(ctx: &mut WorldCtx<'_, '_>, index: usize, x: i32, y: i32) {
    const SQUARE: i32 = 256;
    let Some(object) = ctx.world.world_objects.get(index).copied() else {
        return;
    };
    let next = ctx
        .tables
        .world_steps
        .get(usize::from(object.step.wrapping_add(1)))
        .copied();
    let left = object.x;
    let up = object.y;
    let Some(next) = next else {
        return;
    };
    if next.command == WorldCommand::StartScript as u8 && ctx.view.margin > 0 {
        for turn in [-1, 1] {
            let number = u32::from(object.numbers[0])
                .wrapping_mul(2)
                .wrapping_add(u32::from(turn > 0));
            let place = scattered(number);
            let px = x + turn * SQUARE + (place % SQUARE as u32) as i32;
            let py = y + ((place / SQUARE as u32) % SQUARE as u32) as i32;
            if let Some(object) = ctx.world.world_objects.get_mut(index) {
                put_wrapped(object, px, py);
            }
            let _ = world_start_script(ctx, next.to);
        }
    }
    if let Some(object) = ctx.world.world_objects.get_mut(index) {
        object.x = left;
        object.y = up;
    }
}

fn put_in_square(ctx: &mut WorldCtx<'_, '_>, index: usize, x: i32, y: i32) {
    let across = i32::from(world_chance_number(ctx.world, ctx.tables));
    let down = i32::from(world_chance_number(ctx.world, ctx.tables));
    if let Some(object) = ctx.world.world_objects.get_mut(index) {
        put_wrapped(object, x + across, y + down);
    }
    start_beside(ctx, index, x, y);
}

fn place_by_chance_in_view(ctx: &mut WorldCtx<'_, '_>, index: usize) {
    const ACROSS: i32 = 0x7F;
    const DOWN: i32 = 0x3F;
    const LEFT: i32 = 0x40;
    const TOP: i32 = 0x60;
    let chance_x = i32::from(world_chance_number(ctx.world, ctx.tables));
    let chance_y = i32::from(world_chance_number(ctx.world, ctx.tables));
    let x = (i32::from(ctx.world.world_map.layers[1].x) & !7) + LEFT + (chance_x & ACROSS);
    let y = TOP + (chance_y & DOWN);
    if let Some(object) = ctx.world.world_objects.get_mut(index) {
        world_put_object(object, x, y);
    }
}

fn speed_up_by_slot(ctx: &mut WorldCtx<'_, '_>, index: usize) {
    let Some(object) = ctx.world.world_objects.get(index) else {
        return;
    };
    let low = world_number_pair(object, 0) as u16;
    let high = world_number_pair(object, 2) as u16;
    let more = u32::from(low) | (u32::from(high) << 16);
    if let Some(object) = ctx.world.world_objects.get_mut(index) {
        object.y_speed = object.y_speed.wrapping_add(more as i32);
    }
}

/// `WorldEpochMayNotLand`: whether a place is in the closed part of its
/// world.
#[must_use]
pub fn world_epoch_may_not_land(ctx: &WorldCtx<'_, '_>, place: Spot) -> bool {
    const CLOSED: [(u8, u8, u8, u8); 8] = [
        (0x41, 0x72, 0x64, 0x7F),
        (0x60, 0x6E, 0x76, 0x7F),
        (0, 0, 0, 0),
        (0x00, 0x0E, 0x00, 0x34),
        (0x00, 0x20, 0x60, 0x7F),
        (0, 0, 0, 0),
        (0, 0, 0, 0),
        (0, 0, 0, 0),
    ];
    let column = place.x / 8;
    let row = place.y / 8;
    let Some(&(left, right, top, foot)) = CLOSED.get(usize::from(ctx.world.world_map.number)) else {
        return false;
    };
    column >= u16::from(left)
        && column < u16::from(right)
        && row >= u16::from(top)
        && row < u16::from(foot)
}

/// `WorldLayer3DriftFaster`.
pub fn layer3_drift_faster(ctx: &mut WorldCtx<'_, '_>, index: usize) {
    const MORE_ACROSS: i32 = 0x0DDB;
    const MORE_DOWN: i32 = 0x0800;
    let Some(object) = ctx.world.world_objects.get_mut(index) else {
        return;
    };
    object.x = i32::from(object.x as u16).wrapping_add(object.x_speed);
    object.y = i32::from(object.y as u16).wrapping_add(object.y_speed);
    let moved_x = ctx.world.world_map.moved_x;
    let moved_y = ctx.world.world_map.moved_y;
    let layer = &mut ctx.picture.layer[3];
    layer.scroll_x = layer
        .scroll_x
        .wrapping_add(world_whole(object.x) as i16)
        .wrapping_add(moved_x);
    layer.scroll_y = layer
        .scroll_y
        .wrapping_add(world_whole(object.y) as i16)
        .wrapping_add(moved_y);
    layer.scroll_x_part = (object.x >> 8) as u8;
    layer.scroll_y_part = (object.y >> 8) as u8;
    ctx.world.world_map.moved_x = 0;
    ctx.world.world_map.moved_y = 0;
    object.x_speed = object.x_speed.wrapping_add(MORE_ACROSS);
    object.y_speed = object.y_speed.wrapping_add(MORE_DOWN);
}

// ---- screen fade command start (`screen_fade.c`) ----

fn step_screen_start(
    ctx: &mut WorldCtx<'_, '_>,
    _index: usize,
    step: WorldStep,
    kind: WorldObjectKind,
) -> ScriptGoes {
    if let Some(object_index) = world_start_object(ctx, kind) {
        let object = &mut ctx.world.world_objects[object_index];
        object.numbers[0] = step.x as u8;
        object.numbers[1] = step.what;
    }
    ScriptGoes::GoesOn
}

// ---- music commands (`music.c`) ----

fn step_sound(ctx: &mut WorldCtx<'_, '_>, step: WorldStep) -> ScriptGoes {
    let x = step.x as u32;
    let _ = crate::world::main_loop::world_order_sound(
        ctx,
        step.what,
        x as u8,
        (x >> 8) as u8,
        (x >> 16) as u8,
        0,
    );
    ScriptGoes::GoesOn
}

fn step_song(ctx: &mut WorldCtx<'_, '_>, step: WorldStep) -> ScriptGoes {
    if step.to != 1 || !one_song_everywhere(ctx) {
        ctx.game.travel.song = step.what;
        let _ = crate::world::main_loop::world_order_sound(
            ctx,
            crate::sound::SOUND_SONG,
            step.what,
            crate::sound::SOUND_FULL,
            crate::sound::SOUND_FULL,
            0,
        );
    }
    ScriptGoes::GoesOn
}

fn one_song_everywhere(ctx: &WorldCtx<'_, '_>) -> bool {
    ctx.game
        .story
        .get(crate::system::game::story_byte::BATTLE_SONG_OFF)
        .copied()
        .unwrap_or(0)
        != 0
}

// ---- palette command (`palette_fade.c`) ----

fn step_colours(ctx: &mut WorldCtx<'_, '_>, step: WorldStep) -> ScriptGoes {
    let line = usize::from(step.what);
    let source = step.x as u8;
    let mut colours = Vec::new();
    match source {
        0 => {
            // COLOURS_OF_WORLD
            let base = usize::from(step.to) * LINE_COLOURS;
            colours.extend_from_slice(
                ctx.world
                    .world_map
                    .colours
                    .get(base..base + LINE_COLOURS)
                    .unwrap_or(&[]),
            );
        }
        1 => {
            // COLOURS_BESIDE
            let record = ctx.world.record(ctx.tables).copied();
            if let Some(record) = record {
                colours = crate::world::map::colour_line(
                    ctx.tables,
                    record.second_colours,
                    usize::from(step.to),
                );
            }
        }
        2 => {
            // COLOURS_OF_ALL
            colours = crate::world::map::colour_line(
                ctx.tables,
                COLOURS_SHARED as u8,
                usize::from(step.to),
            );
        }
        3 => {
            // COLOURS_ASKED_FOR
            colours = crate::world::map::colour_line(
                ctx.tables,
                ctx.world.world_map.asked_colours,
                usize::from(step.to),
            );
        }
        4 => {
            // COLOURS_FIXED
            if let Some(fixed) = ctx.tables.world_fixed_colours.get(usize::from(step.to)) {
                colours.extend_from_slice(fixed);
            }
        }
        5 => {
            // COLOURS_OF_DIAL
            let base = usize::from(step.to) * LINE_COLOURS;
            colours.extend_from_slice(
                ctx.tables
                    .dial_colours
                    .get(base..base + LINE_COLOURS)
                    .unwrap_or(&[]),
            );
        }
        _ => {}
    }
    crate::world::effects::world_change_colours(ctx, line, &colours, step.y as u8);
    ScriptGoes::GoesOn
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::tables::WorldTables;
    use crate::world::test_support::Fixture;

    #[test]
    fn values_round_trip_ranges_and_object_fields() {
        let mut fixture = Fixture::new();
        let tables = WorldTables::minimal();
        let mut ctx = fixture.ctx(&tables);
        let index = 0;
        ctx.world.world_objects[index].x = 5 * WORLD_DOT + 123;
        ctx.world.world_objects[index].y = 7 * WORLD_DOT + 456;
        assert_eq!(world_value_get(&ctx, index, WorldValue::X as u8), 5);
        world_value_set(&mut ctx, index, WorldValue::X as u8, 9);
        assert_eq!(world_value_get(&ctx, index, WorldValue::X as u8), 9);
        assert_eq!(ctx.world.world_objects[index].x, 9 * WORLD_DOT + 123);
        world_value_set(&mut ctx, index, 3, 42);
        assert_eq!(world_value_get(&ctx, index, 3), 42);
        world_value_set(&mut ctx, index, WorldValue::RegionSong as u8 + 2, 9);
        assert_eq!(ctx.world.world_map.region_songs[2], 9);
        assert_eq!(
            world_value_get(&ctx, index, WorldValue::RegionSong as u8 + 2),
            9
        );
        world_value_set(&mut ctx, index, WorldValue::RegionSongEnd as u8 + 5, 0x7F);
        assert_eq!(WorldState::event_flags(ctx.world)[5], 0x7F);
        assert_eq!(ctx.game.story[0x1F0 + 5], 0);
        assert_eq!(
            world_value_get(&ctx, index, WorldValue::RegionSongEnd as u8 + 5),
            0x7F
        );
        world_value_set(&mut ctx, index, WorldValue::EventFlagsEnd as u8 + 3, 0x7FFF);
        assert_eq!(ctx.picture.colours[3], 0x7FFF);
        assert_eq!(
            world_value_get(&ctx, index, WorldValue::EventFlagsEnd as u8 + 3),
            0x7FFF
        );
        world_value_set(&mut ctx, index, WorldValue::Mark as u8, 3);
        assert_eq!(world_value_get(&ctx, index, WorldValue::Mark as u8), 3);
        assert_eq!(ctx.world.world_map.mark, 3);
    }

    #[test]
    fn branches_loops_and_reset_change_the_object() {
        let mut fixture = Fixture::new();
        let tables = WorldTables::minimal();
        let mut ctx = fixture.ctx(&tables);
        let index = 0;
        ctx.world.world_objects[index].numbers[0] = 5;
        let if_step = WorldStep {
            command: WorldCommand::If as u8,
            what: 0,
            to: 12,
            x: 5,
            ..WorldStep::default()
        };
        assert_eq!(step_if(&mut ctx, index, if_step), ScriptGoes::Jumped);
        assert_eq!(ctx.world.world_objects[index].step, 12);
        let loop_step = WorldStep {
            command: WorldCommand::Loop as u8,
            what: 0,
            to: 20,
            ..WorldStep::default()
        };
        ctx.world.world_objects[index].numbers[0] = 2;
        assert_eq!(step_loop(&mut ctx, index, loop_step), ScriptGoes::Jumped);
        assert_eq!(ctx.world.world_objects[index].numbers[0], 1);
        ctx.world.world_objects[index].numbers[0] = 1;
        assert_eq!(step_loop(&mut ctx, index, loop_step), ScriptGoes::GoesOn);
        assert_eq!(ctx.world.world_objects[index].numbers[0], 0);

        ctx.world.world_objects[index].x = 777;
        ctx.world.world_objects[index].x_speed = 55;
        ctx.world.world_objects[index].kind = WorldObjectKind::Script as u8;
        let reset = WorldStep {
            command: WorldCommand::Reset as u8,
            ..WorldStep::default()
        };
        step_reset(&mut ctx, index, reset);
        let object = ctx.world.world_objects[index];
        assert_eq!(object.x, 0);
        assert_eq!(object.x_speed, 0);
        assert_eq!(object.kind, WorldObjectKind::Script as u8);
        assert_eq!(object.step, 20);
    }

    #[test]
    fn world_run_script_executes_end_and_waits() {
        let mut fixture = Fixture::new();
        let steps = [
            WorldStep {
                command: WorldCommand::End as u8,
                ..WorldStep::default()
            },
            WorldStep {
                command: WorldCommand::Wait as u8,
                ..WorldStep::default()
            },
        ];
        let tables = WorldTables {
            world_steps: &steps,
            ..WorldTables::minimal()
        };
        let mut ctx = fixture.ctx(&tables);
        let index = 0;
        ctx.world.world_objects[index].kind = WorldObjectKind::Script as u8;
        ctx.world.world_objects[index].step = 0;
        assert!(world_run_script(&mut ctx, index));
        ctx.world.world_objects[index].step = 1;
        assert!(!world_run_script(&mut ctx, index));
    }
}
