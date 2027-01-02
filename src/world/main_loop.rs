//! `main_loop.c`, `music.c` and `place_name_banner.c`: the world's outer
//! loop bits, the region songs and the place-name banner.

use crate::data::tables::enums::WorldEngineScript;
use crate::data::tables::world::{NAME_LENGTHS, NO_WORLD_STEP, PICTURE_PLACE_NAME};
use crate::sound::{
    sound_request, SOUND_EFFECT_LOWER_VOLUME, SOUND_EFFECT_VOLUME, SOUND_FULL, SOUND_MIDDLE,
    SOUND_SONG, SOUND_SONG_VOLUME,
};
use crate::system::flow::{Flow, FlowChain, flow_done, flow_wait, flow_wait_frames};
use crate::system::frame::FrameWorkId;
use crate::system::game::story_byte::{self, BATTLE_SONG_OFF};
use crate::system::game::{Arrival, FIRST_WORLD, Game, Spot};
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

/// The menu and flow work the world main loop calls outside the world module.
pub trait WorldRunHost {
    fn world_menu_open(
        &mut self,
        ctx: &mut WorldCtx<'_, '_>,
        chain: &mut FlowChain,
        menu: u8,
        answer: &mut u8,
    ) -> Flow;
}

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

fn open_world(ctx: &mut WorldCtx<'_, '_>) {
    crate::world::map::world_set_screen(ctx);
    crate::world::objects::world_clear_objects(ctx);
    crate::world::objects::world_clear_sprites(ctx);
    crate::world::lines::world_lines_off(ctx);
    crate::world::effects::world_clear_colours(ctx);
    ctx.world.world_tilted_ground.on = false;
    ctx.world.screen_fades = 0;
    ctx.world.sound_order = None;
    crate::world::geometry::world_seed_chance(ctx.world);
    crate::world::map::world_take_event_flags(ctx.world, ctx.game);
    crate::world::map::world_load(ctx);
    ctx.system.set_frame_work(Some(FrameWorkId::World));
}

fn name_again(ctx: &mut WorldCtx<'_, '_>) {
    ctx.world.world_map.place_name_again = ctx.world.world_map.place_name != 0;
}

fn start_event(ctx: &mut WorldCtx<'_, '_>, number: u8) {
    for member in 0..crate::system::game::PARTY {
        if let Some(slot) = ctx.world.world_map.walker_scripts.get_mut(member) {
            *slot = NO_WORLD_STEP;
        }
    }
    ctx.world.world_map.event_over = false;
    ctx.game.travel.guidance = WorldGuidance::LedByScript as u8;
    ctx.world.world_map.main_state = WorldMainState::Walks;
    let map_number = ctx.world.world_map.number;
    let script = ctx
        .tables
        .world_event_scripts
        .get(usize::from(map_number))
        .and_then(|scripts| scripts.get(usize::from(number)))
        .copied()
        .unwrap_or(NO_WORLD_STEP);
    let _ = crate::world::objects::world_start_script(ctx, script);
}

fn enter_place(chain: &mut FlowChain, ctx: &mut WorldCtx<'_, '_>) -> Flow {
    const BEGIN: u16 = 0;
    const GETS_DARK: u16 = 1;
    const FRAMES: u16 = 18;
    #[derive(Clone, Copy, Default)]
    struct Keep {
        left: u16,
    }
    let (mut at, mut k) = chain.enter::<Keep>();
    let flow = loop {
        match at {
            BEGIN => {
                let index = usize::try_from(ctx.world.world_map.exit_found).unwrap_or(usize::MAX);
                let way_out = ctx.world.world_map.exits.get(index).copied().unwrap_or_default();
                if way_out.place == EXIT_STARTS_SCRIPT {
                    start_event(ctx, way_out.to_x);
                    break flow_done();
                }
                let _ = crate::world::objects::world_start_engine_script(
                    ctx,
                    WorldEngineScript::FadeOut,
                );
                k.left = FRAMES;
                at = GETS_DARK;
            }
            GETS_DARK => {
                if flow_wait_frames(&mut k.left) == Flow::Waits {
                    break flow_wait();
                }
                let index = usize::try_from(ctx.world.world_map.exit_found).unwrap_or(usize::MAX);
                let way_out = ctx.world.world_map.exits.get(index).copied().unwrap_or_default();
                world_go_to(
                    ctx,
                    Arrival {
                        place: way_out.place,
                        x: way_out.to_x,
                        y: way_out.to_y,
                        facing: way_out.facing,
                    },
                );
                break flow_done();
            }
            _ => break flow_done(),
        }
    };
    chain.leave(at, k, flow)
}

fn open_menu_flow(
    chain: &mut FlowChain,
    ctx: &mut WorldCtx<'_, '_>,
    host: &mut dyn WorldRunHost,
    menu: u8,
    leaves: &mut bool,
) -> Flow {
    const BEGIN: u16 = 0;
    const GETS_DARK: u16 = 1;
    const IN_MENU: u16 = 2;
    const GETS_LIGHT: u16 = 3;
    const FRAMES: u16 = 17;
    const MENU_GAME_BEGINS: u8 = 1;
    #[derive(Clone, Copy, Default)]
    struct Keep {
        left: u16,
        answer: u8,
    }
    let (mut at, mut k) = chain.enter::<Keep>();
    *leaves = false;
    let flow = loop {
        match at {
            BEGIN => {
                let _ = crate::world::objects::world_start_engine_script(
                    ctx,
                    WorldEngineScript::FadeOut,
                );
                k.left = FRAMES;
                at = GETS_DARK;
            }
            GETS_DARK => {
                if flow_wait_frames(&mut k.left) == Flow::Waits {
                    break flow_wait();
                }
                crate::world::map::world_keep(ctx);
                at = IN_MENU;
            }
            IN_MENU => {
                if host.world_menu_open(ctx, chain, menu, &mut k.answer) == Flow::Waits {
                    break flow_wait();
                }
                if k.answer == MENU_GAME_BEGINS {
                    *leaves = true;
                    break flow_done();
                }
                crate::world::map::world_bring_back(ctx);
                ctx.system.set_frame_work(Some(FrameWorkId::World));
                let _ = crate::world::objects::world_start_engine_script(
                    ctx,
                    WorldEngineScript::FadeIn,
                );
                name_again(ctx);
                k.left = FRAMES;
                at = GETS_LIGHT;
            }
            GETS_LIGHT => {
                if flow_wait_frames(&mut k.left) == Flow::Waits {
                    break flow_wait();
                }
                ctx.world.world_map.main_state = WorldMainState::Walks;
                break flow_done();
            }
            _ => break flow_done(),
        }
    };
    chain.leave(at, k, flow)
}

fn open_era_map(chain: &mut FlowChain, ctx: &mut WorldCtx<'_, '_>) -> Flow {
    const BEGIN: u16 = 0;
    const GETS_DARK: u16 = 1;
    const SHOWN: u16 = 2;
    const GETS_LIGHT: u16 = 3;
    const FRAMES_OUT: u16 = 34;
    const FRAMES_IN: u16 = 41;
    #[derive(Clone, Copy, Default)]
    struct Keep {
        left: u16,
    }
    let (mut at, mut k) = chain.enter::<Keep>();
    let flow = loop {
        match at {
            BEGIN => {
                let _ = crate::world::objects::world_start_engine_script(
                    ctx,
                    WorldEngineScript::BlocksOut,
                );
                k.left = FRAMES_OUT;
                at = GETS_DARK;
            }
            GETS_DARK => {
                if flow_wait_frames(&mut k.left) == Flow::Waits {
                    break flow_wait();
                }
                crate::world::map::world_keep(ctx);
                at = SHOWN;
            }
            SHOWN => {
                if crate::world::epoch::world_show_era_map(ctx, chain) == Flow::Waits {
                    break flow_wait();
                }
                crate::world::map::world_bring_back(ctx);
                let _ = crate::world::objects::world_start_engine_script(
                    ctx,
                    WorldEngineScript::BlocksIn,
                );
                name_again(ctx);
                k.left = FRAMES_IN;
                at = GETS_LIGHT;
            }
            GETS_LIGHT => {
                if flow_wait_frames(&mut k.left) == Flow::Waits {
                    break flow_wait();
                }
                ctx.world.world_map.main_state = WorldMainState::Walks;
                break flow_done();
            }
            _ => break flow_done(),
        }
    };
    chain.leave(at, k, flow)
}

fn world_stays_dark(ctx: &WorldCtx<'_, '_>) -> bool {
    const CLOSED: u8 = 0x0A;
    const ANOTHER_SONG: u8 = 0x02;
    let closed = ctx
        .game
        .story
        .get(story_byte::WORLD_CLOSED)
        .copied()
        .unwrap_or(0);
    let song = ctx
        .game
        .story
        .get(story_byte::WORLD_SONG)
        .copied()
        .unwrap_or(0);
    closed & CLOSED != 0 || song & ANOTHER_SONG != 0
}

fn open_dial(chain: &mut FlowChain, ctx: &mut WorldCtx<'_, '_>) -> Flow {
    const BEGIN: u16 = 0;
    const GETS_DARK: u16 = 1;
    const SHOWN: u16 = 2;
    const GETS_LIGHT: u16 = 3;
    const FRAMES_OUT: u16 = 18;
    const FRAMES_IN: u16 = 17;
    #[derive(Clone, Copy, Default)]
    struct Keep {
        left: u16,
    }
    let (mut at, mut k) = chain.enter::<Keep>();
    let flow = loop {
        match at {
            BEGIN => {
                let _ = crate::world::objects::world_start_engine_script(
                    ctx,
                    WorldEngineScript::FadeOut,
                );
                k.left = FRAMES_OUT;
                at = GETS_DARK;
            }
            GETS_DARK => {
                if flow_wait_frames(&mut k.left) == Flow::Waits {
                    break flow_wait();
                }
                sound_request(SOUND_EFFECT_VOLUME, 0, SOUND_FULL, 0);
                crate::world::map::world_keep(ctx);
                at = SHOWN;
            }
            SHOWN => {
                if crate::world::epoch::world_show_epoch_dial(ctx, chain) == Flow::Waits {
                    break flow_wait();
                }
                crate::world::map::world_bring_back(ctx);
                if world_stays_dark(ctx) {
                    break flow_done();
                }
                let _ = crate::world::objects::world_start_engine_script(
                    ctx,
                    WorldEngineScript::FadeIn,
                );
                name_again(ctx);
                k.left = FRAMES_IN;
                at = GETS_LIGHT;
            }
            GETS_LIGHT => {
                if flow_wait_frames(&mut k.left) == Flow::Waits {
                    break flow_wait();
                }
                ctx.world.world_map.main_state = WorldMainState::Walks;
                break flow_done();
            }
            _ => break flow_done(),
        }
    };
    chain.leave(at, k, flow)
}

fn do_state(
    chain: &mut FlowChain,
    ctx: &mut WorldCtx<'_, '_>,
    host: &mut dyn WorldRunHost,
    state: WorldMainState,
    leaves: &mut bool,
) -> Flow {
    const MENU_MAIN: u8 = 1;
    const MENU_EXCHANGE: u8 = 5;
    *leaves = false;
    match state {
        WorldMainState::Enters => enter_place(chain, ctx),
        WorldMainState::OpensMenu => open_menu_flow(chain, ctx, host, MENU_MAIN, leaves),
        WorldMainState::OpensExchange => open_menu_flow(chain, ctx, host, MENU_EXCHANGE, leaves),
        WorldMainState::OpensEraMap => open_era_map(chain, ctx),
        WorldMainState::OpensDial => open_dial(chain, ctx),
        _ => flow_done(),
    }
}

/// `WorldRun`: a world map, from opening it until the party leaves.
pub fn world_run(
    chain: &mut FlowChain,
    ctx: &mut WorldCtx<'_, '_>,
    host: &mut dyn WorldRunHost,
) -> Flow {
    const OPENS: u16 = 0;
    const GOES_ROUND: u16 = 1;
    const DOES: u16 = 2;
    #[derive(Clone, Copy, Default)]
    struct Keep {
        state: u8,
    }
    let (mut at, mut k) = chain.enter::<Keep>();
    let flow = loop {
        match at {
            OPENS => {
                open_world(ctx);
                at = GOES_ROUND;
                break flow_wait();
            }
            GOES_ROUND => {
                if ctx.world.world_map.main_state == WorldMainState::Leaves {
                    sound_request(SOUND_EFFECT_VOLUME, 0, SOUND_FULL, 0);
                    sound_request(SOUND_EFFECT_LOWER_VOLUME, 0, SOUND_FULL, 0);
                    crate::world::map::world_give_event_flags(ctx.world, ctx.game);
                    crate::world::lines::world_lines_off(ctx);
                    ctx.system.set_frame_work(None);
                    break flow_done();
                }
                k.state = ctx.world.world_map.main_state.as_u8();
                at = DOES;
            }
            DOES => {
                let mut leaves = false;
                let state = WorldMainState::from_u8(k.state).unwrap_or(WorldMainState::Walks);
                if do_state(chain, ctx, host, state, &mut leaves) == Flow::Waits {
                    break flow_wait();
                }
                if leaves {
                    break flow_done();
                }
                at = GOES_ROUND;
                break flow_wait();
            }
            _ => break flow_wait(),
        }
    };
    chain.leave(at, k, flow)
}

/// `WorldQuickNote`: notes where the party stands for a quick save.
pub fn world_quick_note(world: &WorldState, of: &mut Game) {
    const MIDDLE: i32 = 16;
    let layer = world.world_map.layers[1];
    let where_x =
        (i32::from(layer.x) / 8 + MIDDLE).rem_euclid(WORLD_COLUMNS as i32);
    let where_y = (i32::from(layer.y) / 8 + ROWS_TO_LEADER as i32)
        .rem_euclid(WORLD_ROWS as i32);
    of.arrival = Arrival {
        place: FIRST_WORLD + u16::from(world.world_map.number),
        x: where_x as u8,
        y: where_y as u8,
        facing: of.arrival.facing,
    };
    let spot = Spot {
        x: u16::from(of.arrival.x) * 8,
        y: u16::from(of.arrival.y) * 8,
    };
    if of.travel.by == WorldTravelBy::Epoch as u8 {
        of.travel.epoch = spot;
    } else if of.travel.by == WorldTravelBy::Dactyls as u8 {
        of.travel.dactyl = spot;
    }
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

/// `WorldOrderSound`: leaves one sound order for the end of the frame. The
/// original has room for only one waiting order; another replaces it unless
/// the waiting order is more important (a lower rank number).
pub fn world_order_sound(
    ctx: &mut WorldCtx<'_, '_>,
    command: u8,
    song: u8,
    volume: u8,
    balance: u8,
    rank: u8,
) -> bool {
    let order = WorldSoundOrder {
        command,
        song,
        volume,
        balance,
        rank,
    };
    if let Some(waiting) = ctx.world.sound_order
        && waiting.rank < order.rank
    {
        return true;
    }
    ctx.world.sound_order = Some(order);
    false
}

/// Hands the waiting world sound order to the sound program.
pub fn world_hand_over_sound(ctx: &mut WorldCtx<'_, '_>) {
    if let Some(order) = ctx.world.sound_order.take() {
        sound_request(order.command, order.song, order.volume, order.balance);
    }
}

fn play(ctx: &mut WorldCtx<'_, '_>, song: u8) {
    ctx.game.travel.song = song;
    sound_request(SOUND_SONG, song, SOUND_FULL, SOUND_MIDDLE);
}

fn play_ordered(ctx: &mut WorldCtx<'_, '_>, song: u8) {
    if !world_order_sound(ctx, SOUND_SONG, song, SOUND_FULL, SOUND_MIDDLE, 0) {
        ctx.game.travel.song = song;
    }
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
    play_ordered(ctx, song);
}

fn song_underfoot(ctx: &WorldCtx<'_, '_>) -> u8 {
    let x = i32::from(ctx.game.travel.walkers[0].x) / BIG_TILE;
    let y = i32::from(ctx.game.travel.walkers[0].y) / BIG_TILE - 1;
    song_of_region(ctx, x, y)
}

const MUSIC_BEGINS: u8 = 0;
const MUSIC_WATCHES: u8 = 1;
const MUSIC_FADES: u8 = 2;
const MUSIC_FADE_IN: u8 = 3;

fn watch(ctx: &mut WorldCtx<'_, '_>, index: usize) {
    const FADE_TIME: u8 = 12;
    if one_song_everywhere(ctx) {
        let song = ctx.game.song;
        if !world_order_sound(ctx, SOUND_SONG, song, SOUND_FULL, SOUND_MIDDLE, 0) {
            ctx.game.travel.song = song;
        }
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
        let _ = world_order_sound(ctx, SOUND_SONG_VOLUME, FADE_TIME, 0, 0xFF, 0);
        if let Some(music) = ctx.world.world_objects.get_mut(index) {
            music.goal = i16::from(song);
            music.frames = 0;
            music.state = MUSIC_FADES;
        }
    }
}

fn fade(ctx: &mut WorldCtx<'_, '_>, index: usize) {
    const ONE_SECOND: u16 = 60;
    if ctx.world.world_objects[index].state == MUSIC_FADE_IN {
        let _ = world_order_sound(ctx, SOUND_SONG_VOLUME, 0, SOUND_FULL, 0xFF, 0);
        ctx.world.world_objects[index].state = MUSIC_WATCHES;
        return;
    }
    if ctx.world.world_objects[index].frames < ONE_SECOND {
        return;
    }
    let song = ctx.world.world_objects[index].goal as u8;
    play_ordered(ctx, song);
    ctx.world.world_objects[index].state = MUSIC_FADE_IN;
}

/// `WorldMusicRun`.
pub fn world_music_run(ctx: &mut WorldCtx<'_, '_>, index: usize) -> bool {
    match ctx.world.world_objects[index].state {
        MUSIC_BEGINS => {
            ctx.world.world_objects[index].state = MUSIC_WATCHES;
            watch(ctx, index);
        }
        MUSIC_WATCHES => watch(ctx, index),
        MUSIC_FADES | MUSIC_FADE_IN => fade(ctx, index),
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
    world_hand_over_sound(ctx);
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
    fn world_sound_orders_share_one_waiting_slot() {
        let mut fixture = Fixture::new();
        let tables = WorldTables::minimal();
        let mut ctx = fixture.ctx(&tables);
        assert!(!world_order_sound(&mut ctx, 0x10, 5, 0xFF, 0x80, 0));
        // A second order of the same rank replaces the waiting one.
        assert!(!world_order_sound(&mut ctx, 0x18, 7, 0x80, 0, 0));
        assert_eq!(
            ctx.world.sound_order,
            Some(WorldSoundOrder {
                command: 0x18,
                song: 7,
                volume: 0x80,
                balance: 0,
                rank: 0,
            })
        );
        // A less important order is refused while a better one waits.
        assert!(world_order_sound(&mut ctx, 0x18, 9, 0x80, 0, 1));
        assert_eq!(ctx.world.sound_order.map(|order| order.song), Some(7));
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



#[cfg(test)]
mod world_run_tests {
    use super::*;
    use crate::system::frame::FrameWorkId;
    use crate::world::tables::WorldTables;
    use crate::world::test_support::Fixture;
    use crate::world::types::WorldMainState;

    struct Host {
        menu_answers: Vec<u8>,
        menu_waits: usize,
        menu_codes: Vec<u8>,
    }

    impl Default for Host {
        fn default() -> Self {
            Self {
                menu_answers: vec![0],
                menu_waits: 0,
                menu_codes: Vec::new(),
            }
        }
    }

    impl WorldRunHost for Host {
        fn world_menu_open(
            &mut self,
            _ctx: &mut WorldCtx<'_, '_>,
            _chain: &mut FlowChain,
            menu: u8,
            answer: &mut u8,
        ) -> Flow {
            self.menu_codes.push(menu);
            if self.menu_waits > 0 {
                self.menu_waits -= 1;
                return Flow::Waits;
            }
            *answer = self.menu_answers.first().copied().unwrap_or(0);
            Flow::Done
        }
    }

    #[test]
    fn world_scripts_write_story_flags_only_on_leaving_the_map() {
        let mut fixture = Fixture::new();
        fixture.game.arrival.place = FIRST_WORLD;
        let tables = WorldTables::minimal();
        let mut ctx = fixture.ctx(&tables);
        let mut host = Host::default();
        let mut chain = FlowChain::new();
        assert_eq!(world_run(&mut chain, &mut ctx, &mut host), Flow::Waits);
        ctx.world.world_event_flags[5] = 0x7F;
        assert_eq!(ctx.game.story[0x1F0 + 5], 0);
        ctx.world.world_map.main_state = WorldMainState::Leaves;
        assert_eq!(world_run(&mut chain, &mut ctx, &mut host), Flow::Done);
        assert_eq!(ctx.game.story[0x1F0 + 5], 0x7F);
    }

    #[test]
    fn world_run_opens_waits_and_closes_when_leaving() {
        let mut fixture = Fixture::new();
        fixture.game.arrival.place = FIRST_WORLD;
        let tables = WorldTables::minimal();
        let mut ctx = fixture.ctx(&tables);
        let mut host = Host::default();
        let mut chain = FlowChain::new();
        assert_eq!(world_run(&mut chain, &mut ctx, &mut host), Flow::Waits);
        assert_eq!(
            ctx.system.frame_work_now(),
            Some(FrameWorkId::World)
        );
        ctx.world.world_map.main_state = WorldMainState::Leaves;
        assert_eq!(world_run(&mut chain, &mut ctx, &mut host), Flow::Done);
        assert_eq!(ctx.system.frame_work_now(), None);
    }

    #[test]
    fn world_run_enters_a_place_after_the_fade_and_notes_quick_save() {
        let mut fixture = Fixture::new();
        fixture.game.arrival.place = FIRST_WORLD;
        let tables = WorldTables::minimal();
        let mut ctx = fixture.ctx(&tables);
        let mut host = Host::default();
        let mut chain = FlowChain::new();
        assert_eq!(world_run(&mut chain, &mut ctx, &mut host), Flow::Waits);
        let exit = crate::data::tables::world::WorldExit {
            place: 0x42,
            to_x: 7,
            to_y: 8,
            facing: 2,
            ..crate::data::tables::world::WorldExit::default()
        };
        ctx.world.world_map.exits[0] = exit;
        ctx.world.world_map.exit_found = 0;
        ctx.world.world_map.main_state = WorldMainState::Enters;
        for _ in 0..40 {
            let flow = world_run(&mut chain, &mut ctx, &mut host);
            if flow == Flow::Done || ctx.world.world_map.main_state == WorldMainState::Leaves {
                break;
            }
        }
        assert_eq!(ctx.world.world_map.main_state, WorldMainState::Leaves);
        assert_eq!(world_run(&mut chain, &mut ctx, &mut host), Flow::Done);
        assert_eq!(ctx.game.arrival.place, 0x42);
        assert_eq!(ctx.game.arrival.x, 7);
        assert_eq!(ctx.game.arrival.y, 8);
        assert_eq!(ctx.game.arrival.facing, 2);

        let mut world = ctx.world.clone();
        let mut game = Game {
            travel: crate::system::game::WorldTravel {
                by: WorldTravelBy::Epoch as u8,
                ..Default::default()
            },
            ..Game::default()
        };
        world.world_map.layers[1].x = 160;
        world.world_map.layers[1].y = 112;
        world.world_map.number = 3;
        game.arrival.facing = 1;
        world_quick_note(&world, &mut game);
        assert_eq!(game.arrival.place, FIRST_WORLD + 3);
        assert_eq!(game.arrival.x, (160 / 8 + 16) % WORLD_COLUMNS as u8);
        assert_eq!(game.arrival.y, (112 / 8 + ROWS_TO_LEADER as i32) as u8);
        assert_eq!(game.travel.epoch.x, u16::from(game.arrival.x) * 8);
        assert_eq!(game.travel.epoch.y, u16::from(game.arrival.y) * 8);
    }

    #[test]
    fn open_menu_returns_to_walking_or_leaves_for_a_loaded_game() {
        let mut fixture = Fixture::new();
        let tables = WorldTables::minimal();
        let mut chain = FlowChain::new();
        let mut host = Host {
            menu_answers: vec![0],
            menu_waits: 1,
            menu_codes: Vec::new(),
        };
        let mut leaves = false;
        let mut ctx = fixture.ctx(&tables);
        let mut flow = open_menu_flow(&mut chain, &mut ctx, &mut host, 1, &mut leaves);
        for _ in 0..80 {
            if flow == Flow::Done {
                break;
            }
            flow = open_menu_flow(&mut chain, &mut ctx, &mut host, 1, &mut leaves);
        }
        assert_eq!(flow, Flow::Done);
        assert!(!leaves);
        assert_eq!(ctx.world.world_map.main_state, WorldMainState::Walks);
        assert_eq!(host.menu_codes, vec![1, 1]);
        assert_eq!(ctx.system.frame_work_now(), Some(FrameWorkId::World));

        let mut fixture = Fixture::new();
        let mut ctx = fixture.ctx(&tables);
        let mut host = Host {
            menu_answers: vec![1],
            menu_waits: 0,
            menu_codes: Vec::new(),
        };
        let mut chain = FlowChain::new();
        let mut leaves = false;
        let mut flow = open_menu_flow(&mut chain, &mut ctx, &mut host, 5, &mut leaves);
        for _ in 0..80 {
            if flow == Flow::Done {
                break;
            }
            flow = open_menu_flow(&mut chain, &mut ctx, &mut host, 5, &mut leaves);
        }
        assert_eq!(flow, Flow::Done);
        assert!(leaves);
    }
}
