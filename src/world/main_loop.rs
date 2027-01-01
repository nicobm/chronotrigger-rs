//! `main_loop.c`, `music.c` and `place_name_banner.c`: the world's outer
//! loop bits, the region songs and the place-name banner.

use crate::data::tables::world::{NAME_LENGTHS, PICTURE_PLACE_NAME};
use crate::sound::{
    sound_request, SOUND_FULL, SOUND_MIDDLE, SOUND_SONG, SOUND_SONG_VOLUME,
};
use crate::system::game::{Arrival, FIRST_WORLD};
use crate::system::game::story_byte::BATTLE_SONG_OFF;
use crate::world::context::WorldCtx;
use crate::world::text::{
    text_canvas_clear, text_start, text_step, TextCanvas, TextStop, TEXT_MARGIN_NONE,
};
use crate::world::types::*;

const BIG_TILE: i32 = 16;
const NAME_TILES: u16 = 480;
const NAME_ROW_APART: u16 = 16;
const NAME_COLUMNS: u8 = 12;
const ROWS_TO_LEADER: u32 = 14;
const ROWS_BELOW_DOOR: u32 = ROWS_TO_LEADER + 2;

// ---- main_loop.c ----

fn place_in_middle(ctx: &WorldCtx<'_, '_>, rows: u32) -> Arrival {
    const MIDDLE: i32 = 16;
    let where_x = (i32::from(ctx.world.world_map.layers[1].x) / 8 + MIDDLE)
        .rem_euclid(WORLD_COLUMNS as i32);
    let where_y = (i32::from(ctx.world.world_map.layers[1].y) / 8 + rows as i32)
        .rem_euclid(WORLD_ROWS as i32);
    Arrival {
        place: FIRST_WORLD + u16::from(ctx.world.world_map.number),
        x: where_x as u8,
        y: where_y as u8,
        facing: ctx.game.arrival.facing,
    }
}

/// `WorldGoTo`: notes where the party goes and where it comes from.
pub fn world_go_to(ctx: &mut WorldCtx<'_, '_>, to: Arrival) {
    const WAY: u8 = 3;
    let here = place_in_middle(ctx, ROWS_BELOW_DOOR);
    ctx.game.entered = here.clone();
    let look = ctx
        .tables
        .world_way_to_look
        .get(usize::from(to.facing & WAY))
        .copied()
        .unwrap_or(0);
    ctx.game.left = Arrival {
        place: here.place,
        x: here.x,
        y: here.y,
        facing: look,
    };
    ctx.game.arrival = to;
    ctx.world.world_map.main_state = WorldMainState::Leaves;
}

/// `WorldMayQuickSave`.
#[must_use]
pub fn world_may_quick_save(ctx: &WorldCtx<'_, '_>) -> bool {
    let by = ctx.game.travel.by;
    ctx.world.world_shown == WorldShown::World
        && ctx.world.world_map.main_state == WorldMainState::Walks
        && ctx.game.travel.guidance == WorldGuidance::LedByPad as u8
        && matches!(
            WorldTravelBy::from_u8(by),
            Some(WorldTravelBy::Foot | WorldTravelBy::Epoch | WorldTravelBy::Dactyls)
        )
}

// ---- music.c ----

fn one_song_everywhere(ctx: &WorldCtx<'_, '_>) -> bool {
    ctx.game.story.get(BATTLE_SONG_OFF).copied().unwrap_or(0) != 0
}

fn song_of_region(ctx: &WorldCtx<'_, '_>, column: i32, row: i32) -> u8 {
    if one_song_everywhere(ctx) {
        ctx.game.song
    } else {
        let region = usize::from(crate::world::map::world_read_region(ctx, column, row));
        ctx.world
            .world_map
            .region_songs
            .get(region)
            .copied()
            .unwrap_or(0)
    }
}

fn play(ctx: &mut WorldCtx<'_, '_>, song: u8) {
    ctx.game.travel.song = song;
    sound_request(SOUND_SONG, song, SOUND_FULL, SOUND_MIDDLE);
}

/// `WorldStartRegionSong`.
pub fn world_start_region_song(ctx: &mut WorldCtx<'_, '_>, _given: i32) {
    let column = i32::from(ctx.game.arrival.x) / 2;
    let row = i32::from(ctx.game.arrival.y) / 2;
    let song = song_of_region(ctx, column, row);
    play(ctx, song);
}

/// `WorldOrderPictureSong`.
pub fn world_order_picture_song(ctx: &mut WorldCtx<'_, '_>) {
    const MIDDLE_COLUMN: i32 = 8;
    const MIDDLE_ROW: i32 = 7;
    let column = i32::from(ctx.world.world_map.layers[0].x) / BIG_TILE + MIDDLE_COLUMN;
    let row = i32::from(ctx.world.world_map.layers[0].y) / BIG_TILE + MIDDLE_ROW;
    let song = song_of_region(ctx, column, row);
    play(ctx, song);
}

fn song_underfoot(ctx: &WorldCtx<'_, '_>) -> u8 {
    let x = i32::from(ctx.game.travel.walkers[0].x) / BIG_TILE;
    let y = i32::from(ctx.game.travel.walkers[0].y) / BIG_TILE - 1;
    song_of_region(ctx, x, y)
}

const MUSIC_BEGINS: u8 = 0;
const MUSIC_WATCHES: u8 = 1;
const MUSIC_FADES: u8 = 2;

fn watch(ctx: &mut WorldCtx<'_, '_>, index: usize) {
    const FADE_TIME: u8 = 12;
    if one_song_everywhere(ctx) {
        let song = ctx.game.song;
        play(ctx, song);
        return;
    }
    let state = ctx.world.world_map.main_state;
    if (state != WorldMainState::Begins
        && state != WorldMainState::Walks
        && state != WorldMainState::Scene)
        || ctx.game.travel.by != WorldTravelBy::Foot as u8
    {
        return;
    }
    let song = song_underfoot(ctx);
    if song != ctx.game.travel.song {
        sound_request(SOUND_SONG_VOLUME, FADE_TIME, 0, 0);
        if let Some(music) = ctx.world.world_objects.get_mut(index) {
            music.goal = i16::from(song);
            music.frames = 0;
            music.state = MUSIC_FADES;
        }
    }
}

fn fade(ctx: &mut WorldCtx<'_, '_>, index: usize) {
    const ONE_SECOND: u16 = 60;
    if ctx.world.world_objects[index].frames < ONE_SECOND {
        return;
    }
    let song = ctx.world.world_objects[index].goal as u8;
    play(ctx, song);
    sound_request(SOUND_SONG_VOLUME, 0, SOUND_FULL, 0);
    ctx.world.world_objects[index].state = MUSIC_WATCHES;
}

/// `WorldMusicRun`.
pub fn world_music_run(ctx: &mut WorldCtx<'_, '_>, index: usize) -> bool {
    match ctx.world.world_objects[index].state {
        MUSIC_BEGINS => {
            ctx.world.world_objects[index].state = MUSIC_WATCHES;
            watch(ctx, index);
        }
        MUSIC_WATCHES => watch(ctx, index),
        MUSIC_FADES => fade(ctx, index),
        _ => {}
    }
    false
}

// ---- place_name_banner.c ----

fn clear_name(ctx: &mut WorldCtx<'_, '_>) {
    let canvas = TextCanvas {
        tiles: Some(ctx.world.world_sprite_tiles),
        first: NAME_TILES,
        row_apart: NAME_ROW_APART,
        columns: NAME_COLUMNS,
    };
    text_canvas_clear(&canvas, ctx.resources);
}

fn begin_name(ctx: &mut WorldCtx<'_, '_>) {
    clear_name(ctx);
    let canvas = TextCanvas {
        tiles: Some(ctx.world.world_sprite_tiles),
        first: NAME_TILES,
        row_apart: NAME_ROW_APART,
        columns: NAME_COLUMNS,
    };
    ctx.text.world_name.canvas = canvas;
    ctx.text.world_name.margin = TEXT_MARGIN_NONE;
    ctx.text.world_name.letters_a_step = 1;
    let name = u16::from(ctx.world.world_map.place_name);
    if let Some(names) = ctx.tables.world_place_names {
        text_start(&mut ctx.text.world_name, names, name);
    }
}

fn place_name(ctx: &mut WorldCtx<'_, '_>, index: usize) -> u32 {
    const PARTS_MOST: u32 = NAME_COLUMNS as u32 / 2;
    const BELOW_EPOCH: i32 = 64;
    let mut banner = ctx.world.world_objects[index];
    let place = if ctx.game.travel.by == WorldTravelBy::Epoch as u8 {
        (ctx.game.travel.epoch.x, ctx.game.travel.epoch.y.saturating_add(BELOW_EPOCH as u16))
    } else {
        (
            ctx.game.travel.walkers[0].x,
            ctx.game.travel.walkers[0].y,
        )
    };
    crate::world::objects::world_put_object(&mut banner, i32::from(place.0), i32::from(place.1));
    if !ctx.language.japanese {
        banner.x = banner
            .x
            .wrapping_sub(i32::from(ctx.text.world_name.dots) * (WORLD_DOT / 2));
        ctx.world.world_objects[index] = banner;
        return PARTS_MOST;
    }
    let letters = usize::from(ctx.text.world_name.letters_in_line)
        .min(NAME_LENGTHS.saturating_sub(1));
    let offset = ctx
        .tables
        .world_name_offsets
        .get(letters)
        .copied()
        .unwrap_or(0);
    banner.x = banner.x.wrapping_add(i32::from(offset) * WORLD_DOT);
    ctx.world.world_objects[index] = banner;
    u32::from(
        ctx.tables
            .world_name_sprites
            .get(letters)
            .copied()
            .unwrap_or(0),
    )
}

fn show_name(ctx: &mut WorldCtx<'_, '_>, index: usize) {
    if ctx.game.travel.epoch_status & EPOCH_IN_TIME != 0 {
        return;
    }
    let source = ctx
        .tables
        .world_picture_scripts
        .get(PICTURE_PLACE_NAME)
        .copied()
        .unwrap_or(0);
    let number = ctx
        .tables
        .world_picture_steps
        .get(usize::from(source))
        .map_or(0, |step| step.to);
    let parts = place_name(ctx, index);
    let count = ctx
        .tables
        .world_pictures
        .get(usize::from(number))
        .map_or(0, |picture| u32::from(picture.count));
    crate::world::objects::world_show_picture_parts(ctx, index, number, parts.min(count));
}

/// `WorldPlaceNameRun`.
pub fn world_place_name_run(ctx: &mut WorldCtx<'_, '_>, index: usize) -> bool {
    const BEGINS: u8 = 0;
    const WAITS: u8 = 1;
    const IS_WRITTEN: u8 = 2;
    match ctx.world.world_objects[index].state {
        BEGINS => {
            let mut banner = ctx.world.world_objects[index];
            crate::world::people::world_walker_look(&mut banner, DEPTH_IN_AIR, 0, 0);
            banner.on_map = true;
            ctx.world.world_objects[index] = banner;
            ctx.world.world_objects[index].state = WAITS;
            world_place_name_run(ctx, index)
        }
        WAITS => {
            if ctx.world.world_map.place_name == 0 {
                return false;
            }
            begin_name(ctx);
            ctx.world.world_objects[index].state = IS_WRITTEN;
            world_place_name_run(ctx, index)
        }
        IS_WRITTEN => {
            let data = ctx.tables.text;
            let game = &*ctx.game;
            let language = ctx.language;
            text_step(
                &mut ctx.text.world_name,
                &data,
                game,
                language,
                ctx.resources,
            );
            if ctx.text.world_name.stop == TextStop::StepDone {
                return false;
            }
            ctx.world.world_objects[index].state = 3;
            false
        }
        _ => {
            if ctx.world.world_map.place_name == 0 || ctx.world.world_map.place_name_again {
                ctx.world.world_map.place_name_again = false;
                ctx.world.world_objects[index].state = WAITS;
                return false;
            }
            show_name(ctx, index);
            false
        }
    }
}

/// `WorldFrameWork`: the whole work of a world frame: the buttons, every
/// object's turn, and the picture that comes of it.
pub fn world_frame_work(
    ctx: &mut WorldCtx<'_, '_>,
    menu_pad: &mut crate::input::pads::MenuPadState,
    pads: &crate::input::pads::PadsState,
    layout: &[u8; 8],
    pad_buttons: &mut crate::input::pads::PadButtons,
    play_time_stopped: bool,
) {
    menu_pad.read_joypad(pads, layout, pad_buttons);
    ctx.buttons = *pad_buttons;
    crate::system::game::play_time_goes_on(ctx.game, play_time_stopped);
    crate::world::objects::world_clear_sprites(ctx);
    crate::world::objects::world_run_objects(ctx);
    crate::world::effects::world_run_fades(ctx);
    crate::world::lines::world_show_lines(ctx);
    if ctx.world.world_shown == WorldShown::World {
        crate::world::map::world_show_layers(ctx);
    }
    crate::world::objects::world_lay_out_sprites(ctx);
}

/// `WorldLanguageChanged`.
pub fn world_language_changed(ctx: &mut WorldCtx<'_, '_>) {
    if ctx.world.world_shown != WorldShown::World {
        crate::world::epoch::world_screen_language_changed(ctx);
    }
    crate::world::map::world_load_year_sign(ctx);
    ctx.world.world_map.place_name_again = ctx.world.world_map.place_name != 0;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::tables::enums::WorldObjectKind;
    use crate::world::tables::WorldTables;
    use crate::world::test_support::Fixture;

    #[test]
    fn go_to_keeps_the_way_back_below_the_door() {
        let mut fixture = Fixture::new();
        let tables = WorldTables {
            world_way_to_look: &[1, 2, 3, 0],
            ..WorldTables::minimal()
        };
        let mut ctx = fixture.ctx(&tables);
        ctx.world.world_map.number = 3;
        ctx.world.world_map.layers[1].x = 160;
        ctx.world.world_map.layers[1].y = 112;
        ctx.game.arrival = Arrival {
            place: FIRST_WORLD + 3,
            x: 20,
            y: 14,
            facing: 2,
        };
        let to = Arrival {
            place: 0x123,
            x: 7,
            y: 8,
            facing: 1,
        };
        world_go_to(&mut ctx, to.clone());
        assert_eq!(ctx.game.arrival, to);
        assert_eq!(ctx.game.left.place, FIRST_WORLD + 3);
        assert_eq!(ctx.game.left.x, (160 / 8 + 16) % WORLD_COLUMNS as u8);
        assert_eq!(ctx.game.left.y, (112 / 8 + ROWS_BELOW_DOOR as u8) % WORLD_ROWS as u8);
        assert_eq!(ctx.game.left.facing, 2);
        assert_eq!(ctx.game.entered.facing, 2);
        assert_eq!(ctx.world.world_map.main_state, WorldMainState::Leaves);
        assert!(!world_may_quick_save(&ctx));
    }

    #[test]
    fn world_frame_work_reads_pad_counts_clock_and_runs_world_steps() {
        let mut fixture = Fixture::new();
        let tables = WorldTables::minimal();
        let mut ctx = fixture.ctx(&tables);
        ctx.game.time.frames = 59;
        let mut menu_pad = crate::input::pads::MenuPadState::new();
        let pads = crate::input::pads::PadsState::default();
        let mut buttons = crate::input::pads::PadButtons::default();
        world_frame_work(
            &mut ctx,
            &mut menu_pad,
            &pads,
            &crate::input::pads::FIRST_LAYOUT,
            &mut buttons,
            false,
        );
        assert_eq!(ctx.game.time.frames, 0);
        assert_eq!(ctx.game.time.seconds, 1);
        assert_eq!(ctx.world.world_shown, WorldShown::World);
    }

    #[test]
    fn place_name_banner_waits_without_a_name() {
        let mut fixture = Fixture::new();
        let tables = WorldTables::minimal();
        let mut ctx = fixture.ctx(&tables);
        let index = ctx
            .world
            .world_objects
            .iter()
            .position(|object| object.kind == WorldObjectKind::None as u8)
            .unwrap_or(0);
        ctx.world.world_objects[index].kind = WorldObjectKind::PlaceName as u8;
        assert!(!world_place_name_run(&mut ctx, index));
        let banner = ctx.world.world_objects[index];
        assert!(banner.on_map);
        assert_eq!(banner.state, 1);
        assert_eq!(banner.depth, DEPTH_IN_AIR);
        assert_eq!(ctx.world.world_map.place_name, 0);
    }
}

