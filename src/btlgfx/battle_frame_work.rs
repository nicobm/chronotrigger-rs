//! `battle_frame_work.c`: what moves by itself in a battle's picture, once a
//! frame: colours that glow or turn round, the counts of frames, running
//! away, the numbers that bounce, the hops and the trails of the figures.

use crate::btlgfx::art::{
    PALETTE_ACTION, PALETTE_ENEMIES, PALETTE_HANDS, PALETTE_OWN, PALETTE_ROUND,
};
use crate::btlgfx::battle_palettes::SPRITE_COLOURS;
use crate::btlgfx::battle_state::{
    FightersState, SETUP_NO_ESCAPE, SETUP_SHOW,
};
use crate::btlgfx::figures::{
    EFFECT_SPRITES, ENEMIES, FIGHTERS, FIRST_ENEMY, FigureMotionState,
    FigurePicture, LEADER_NONE, LEADER_SPRITE, MEMBERS, TRAIL_COPIES,
};
use crate::btlgfx::menus::MenusState;
use crate::btlgfx::screen::{BattleScreen, ScreenLookState};
use crate::btlgfx::scripts::ScriptState;
use crate::btlgfx::ways::{Point, WaysState};
use crate::data::tables::battle_gfx::{BOUNCE_STEPS, GLOW_STEPS, HOP_STEPS, HopStep};
use crate::data::tables::field::FIGURE_COLOURS;
use crate::input::pads::PadButtons;
use crate::input::{BUTTON_L, BUTTON_R};
use crate::system::game::BattleRequest;

const ROW_COLOURS: usize = 16;
const ROUND_FIRST: usize = SPRITE_COLOURS + PALETTE_ROUND as usize * ROW_COLOURS + 1;
const ROUND_COLOURS: usize = 12;
const GLOW_COLOUR: usize = 1;
const GLOW_COLOUR_2: usize = 12;
const POINTER_COLOUR: usize = 14;
const FIRST_PAUSE: u8 = 15;
const NEXT_PAUSE: u8 = 1;
const LONG_PAUSE: u8 = 24;
const TWO_SECONDS: u16 = 120;
const BLINK_FRAMES: u8 = 12;
const MENU_FRAMES: u32 = 4;
const JOINED_OTHER: usize = FIRST_ENEMY + 6;
const PART_MOST: u16 = 31;

/// What the battle's own frame work asks of the other modules.
pub trait BattleFrameWorkHost {
    fn step_paths(&mut self);
    fn build_sprite_list(&mut self);
    fn hold_palette_animations(&mut self);
    fn field_move_colours(&mut self);
    fn system_restart(&mut self);
}

/// The state and tables that the battle's frame work reads and changes.
pub struct BattleFrameWorkContext<'a> {
    pub figures: &'a mut FigureMotionState,
    pub pictures: &'a mut [FigurePicture; FIGHTERS],
    pub ways: &'a mut WaysState,
    pub script: &'a mut ScriptState,
    pub menus: &'a mut MenusState,
    pub screen: &'a mut BattleScreen,
    pub look: &'a mut ScreenLookState,
    pub request: &'a BattleRequest,
    pub fighters: &'a mut FightersState,
    pub screen_colours: &'a mut [u16; 256],
    pub shown_colours: &'a mut [u16; 256],
    pub more_colours: &'a mut [u16],
    pub buttons: &'a PadButtons,
    pub glow_colours: &'a [[u16; GLOW_STEPS]],
    pub pointer_colours: &'a [u16],
    pub number_bounces: &'a [[i8; BOUNCE_STEPS]],
    pub hop_ways: &'a [[HopStep; HOP_STEPS]],
    pub figure_colours: &'a [[u16; FIGURE_COLOURS]],
    pub host: &'a mut dyn BattleFrameWorkHost,
}

/// The colours from first to last move up by one place, and the last comes in
/// at the front.
fn turn_colours(colours: &mut [u16; 256], first: usize, last: usize) {
    if first > last || last >= colours.len() {
        return;
    }
    let came_out = colours[last];
    for at in (first + 1..=last).rev() {
        colours[at] = colours[at - 1];
    }
    colours[first] = came_out;
}

/// Twelve colours of the sprites go round, and if it is asked for those of
/// the background too.
fn step_colour_round(context: &mut BattleFrameWorkContext<'_>) {
    if !context.figures.colour_round.on {
        return;
    }
    let countdown = context.figures.colour_round.countdown.wrapping_sub(1);
    context.figures.colour_round.countdown = countdown;
    if countdown != 0 {
        return;
    }
    context.figures.colour_round.countdown = context.figures.colour_round.period;
    turn_colours(
        context.shown_colours,
        ROUND_FIRST,
        ROUND_FIRST + ROUND_COLOURS - 1,
    );
    if context.figures.colour_round.background_too {
        let first = usize::from(context.figures.special_enemy.first_colour);
        let end = first | (ROW_COLOURS - 1);
        turn_colours(context.shown_colours, first, end);
        let mut end = end + ROW_COLOURS;
        while end < SPRITE_COLOURS {
            turn_colours(context.shown_colours, end - (ROW_COLOURS - 2), end);
            end += ROW_COLOURS;
        }
    }
}

/// `BattleGfxGlowMembers`: makes two colours of the members glow whose state
/// asks for it.
fn battle_gfx_glow_members(context: &mut BattleFrameWorkContext<'_>) {
    for member in 0..MEMBERS {
        if !context.figures.glows[member]
            || context.figures.palettes_swapped
            || context.pictures[member].palette == PALETTE_ROUND
        {
            continue;
        }
        let palette = usize::from(context.pictures[member].palette);
        let base = SPRITE_COLOURS + palette * ROW_COLOURS;
        let look = usize::from(context.figures.look_wanted[member]);
        let step = usize::from(context.figures.glow_step[member]);
        let Some(&colour) = context
            .glow_colours
            .get(look)
            .and_then(|colours| colours.get(step))
        else {
            continue;
        };
        if let Some(slot) = context.shown_colours.get_mut(base + GLOW_COLOUR) {
            *slot = colour;
        }
        if let Some(slot) = context.shown_colours.get_mut(base + GLOW_COLOUR_2) {
            *slot = colour;
        }
        context.figures.glow_step[member] =
            (context.figures.glow_step[member] + 1) % GLOW_STEPS as u8;
    }
}

/// One part of a colour, changed as far on the way to black or to full light
/// as `now` is from `usual`.
fn change_part(part: u16, usual: u32, now: u32, count: u32) -> u16 {
    let full = 31 * count;
    if now <= usual {
        (u32::from(part) * now)
            .checked_div(usual)
            .map_or(part, |scaled| scaled as u16)
    } else if full > usual {
        (u32::from(part) + (31 - u32::from(part)) * (now - usual) / (full - usual)) as u16
    } else {
        part
    }
}

/// `BattleGfxOwnColours`: shows the enemies that have colours of their own.
pub fn battle_gfx_own_colours(context: &mut BattleFrameWorkContext<'_>) {
    const FIRST: usize = SPRITE_COLOURS + PALETTE_ENEMIES as usize * ROW_COLOURS + 1;
    let mut usual = [0u32; 3];
    let mut now = [0u32; 3];
    for n in 0..FIGURE_COLOURS {
        for (part, shift) in (0..3).map(|part| (part, part * 5)) {
            if let Some(&value) = context.screen_colours.get(FIRST + n) {
                usual[part] += u32::from((value >> shift) & PART_MOST);
            }
            if let Some(&value) = context.shown_colours.get(FIRST + n) {
                now[part] += u32::from((value >> shift) & PART_MOST);
            }
        }
    }
    for enemy in 0..ENEMIES {
        let figure = FIRST_ENEMY + enemy;
        if !context.figures.present[figure] || context.pictures[figure].palette != PALETTE_ACTION {
            continue;
        }
        let colours = usize::from(context.request.enemies[enemy].colours);
        let meant = context.figure_colours.get(colours).copied().unwrap_or_default();
        let base = (usize::from(PALETTE_OWN) + enemy - 8) * ROW_COLOURS;
        for (n, &own) in meant.iter().enumerate() {
            let mut colour = 0u16;
            for part in 0..3 {
                let shifted = (own >> (part * 5)) & PART_MOST;
                colour |= change_part(shifted, usual[part], now[part], FIGURE_COLOURS as u32)
                    << (part * 5);
            }
            if let Some(slot) = context.more_colours.get_mut(base + 1 + n) {
                *slot = colour;
            }
        }
    }
}

/// The hands and the marker have a colour that runs.
fn glow_pointer(context: &mut BattleFrameWorkContext<'_>) {
    context.figures.pointer_step =
        (context.figures.pointer_step + 1) % GLOW_STEPS as u8;
    let colour = context
        .pointer_colours
        .get(usize::from(context.figures.pointer_step))
        .copied()
        .unwrap_or(0);
    let base = (usize::from(PALETTE_HANDS) - 8) * ROW_COLOURS;
    if let Some(slot) = context.more_colours.get_mut(base + POINTER_COLOUR) {
        *slot = colour;
    }
}

/// In a battle that plays by itself any button ends it.
fn demo_was_ended(context: &mut BattleFrameWorkContext<'_>) -> bool {
    if context.request.setup & SETUP_SHOW == 0 {
        return false;
    }
    if context.buttons.bare != 0 {
        context.screen.demo_ends = true;
    }
    if !context.screen.demo_ends {
        return false;
    }
    if context.look.battle_look.brightness > 0 {
        context.look.battle_look.brightness -= 1;
    }
    context.look.battle_look.brightness == 0
}

/// L and R held together: after two seconds the party tries to run.
fn count_escape(context: &mut BattleFrameWorkContext<'_>) {
    if context.buttons.bare & BUTTON_L == 0 || context.buttons.bare & BUTTON_R == 0 {
        context.menus.escape_tried = false;
        context.menus.escape_held_frames = 0;
        return;
    }
    context.menus.escape_held_frames = context.menus.escape_held_frames.wrapping_add(1);
    if context.menus.escape_held_frames >= TWO_SECONDS
        && context.request.setup & SETUP_NO_ESCAPE == 0
    {
        context.fighters.escape_effort = context.fighters.escape_effort.wrapping_add(1);
    }
}

fn count_frames(context: &mut BattleFrameWorkContext<'_>) {
    let countdown = context.figures.blink_countdown.wrapping_sub(1);
    context.figures.blink_countdown = countdown;
    if countdown == 0 {
        context.figures.blink_countdown = BLINK_FRAMES;
        context.menus.battle_menu.low_life_blink = !context.menus.battle_menu.low_life_blink;
    }
    context.fighters.battle_frames = context.fighters.battle_frames.wrapping_add(1);
    context.script.action_show.frames = context.script.action_show.frames.wrapping_add(1);
    if context.script.action_show.frames.is_multiple_of(MENU_FRAMES) {
        context.menus.battle_menu.turn_waits = true;
    }
}

/// `BattleGfxStepFigures`: moves figures on a hop from square to square by
/// one of its steps.
fn battle_gfx_step_figures(context: &mut BattleFrameWorkContext<'_>) {
    for n in 0..FIGHTERS {
        let picture = context.pictures[n];
        if !picture.path_on || picture.path_countdown < 0 {
            continue;
        }
        let countdown = usize::from(picture.path_countdown as u8);
        let turn = usize::from(picture.path_turn);
        let step = context
            .hop_ways
            .get(turn)
            .and_then(|ways| ways.get(HOP_STEPS - 1 - countdown.min(HOP_STEPS - 1)))
            .copied()
            .unwrap_or_default();
        if let Some(mover) = context.ways.figure_mover_mut(n) {
            mover.x = mover.x.wrapping_add(i16::from(step.x));
            mover.y = mover.y.wrapping_add(i16::from(step.y));
        }
        context.pictures[n].path_countdown = picture.path_countdown.wrapping_sub(1);
    }
}

/// `BattleGfxCarryEffects`: keeps effect sprites that hang on something at
/// its place.
fn battle_gfx_carry_effects(context: &mut BattleFrameWorkContext<'_>) {
    for n in (0..EFFECT_SPRITES).rev() {
        let leader = context.figures.effect_sprites[n].leader;
        if leader == LEADER_NONE {
            continue;
        }
        let source = if leader >= LEADER_SPRITE {
            usize::from(leader - LEADER_SPRITE) + crate::btlgfx::ways::MOVER_FIGURES
        } else {
            usize::from(leader)
        };
        let Some(mover) = context.ways.movers.get(source) else {
            continue;
        };
        let x = mover.x;
        let y = mover.y;
        if let Some(target) = context.ways.sprite_mover_mut(n) {
            target.x = x;
            target.y = y;
        }
    }
}

/// `BattleGfxKeepTrails`: remembers where figures with trails have been.
fn battle_gfx_keep_trails(context: &mut BattleFrameWorkContext<'_>) {
    for n in 0..FIGHTERS {
        if !context.pictures[n].trail.on {
            continue;
        }
        let countdown = context.pictures[n].trail.countdown.wrapping_sub(1);
        context.pictures[n].trail.countdown = countdown;
        if countdown != 0 {
            continue;
        }
        context.pictures[n].trail.countdown = context.pictures[n].trail.delay;
        for copy in (1..TRAIL_COPIES).rev() {
            context.pictures[n].trail.places[copy] = context.pictures[n].trail.places[copy - 1];
        }
        let mover = context.ways.figure_mover(n).copied().unwrap_or_default();
        context.pictures[n].trail.places[0] = Point {
            x: mover.x.wrapping_add(i16::from(context.figures.shifts.x[n])),
            y: mover.y.wrapping_add(i16::from(context.figures.shifts.y[n])),
        };
    }
}

/// `BattleGfxBounceNumbers`: lets numbers over figures bounce a step a frame.
fn battle_gfx_bounce_numbers(context: &mut BattleFrameWorkContext<'_>) {
    if !context.script.action_show.numbers_bounce {
        return;
    }
    if usize::from(context.script.action_show.number_step) == BOUNCE_STEPS {
        context.script.action_show.numbers_bounce = false;
        return;
    }
    let step = usize::from(context.script.action_show.number_step);
    for n in 0..FIGHTERS {
        let low = usize::from(context.pictures[n].number_bounces_low);
        let by = context
            .number_bounces
            .get(low)
            .and_then(|steps| steps.get(step))
            .copied()
            .unwrap_or(0);
        for digit in &mut context.pictures[n].number.digits {
            digit.y = digit.y.wrapping_add(i16::from(by));
        }
    }
    context.script.action_show.number_step =
        context.script.action_show.number_step.wrapping_add(1);
}

/// `BattleGfxKeepFormation`: keeps all enemies at their distances from one
/// of them.
fn battle_gfx_keep_formation(context: &mut BattleFrameWorkContext<'_>) {
    let leader_figure = FIRST_ENEMY + usize::from(context.figures.leader);
    let leader = context.ways.figure_mover(leader_figure).copied().unwrap_or_default();
    for enemy in (0..ENEMIES).rev() {
        let figure = FIRST_ENEMY + enemy;
        if context.figures.present[figure] {
            let dx = context.figures.enemy_motion[enemy].leader_x;
            let dy = context.figures.enemy_motion[enemy].leader_y;
            if let Some(mover) = context.ways.figure_mover_mut(figure) {
                mover.x = leader.x.wrapping_add(dx);
                mover.y = leader.y.wrapping_add(dy);
            }
        }
    }
}

/// `BattleGfxFrameSprites`: a frame of all that goes on by itself.
pub fn battle_gfx_frame_sprites(context: &mut BattleFrameWorkContext<'_>) {
    count_frames(context);
    if context.figures.joined_enemy {
        context.pictures[JOINED_OTHER].palette = context.pictures[FIRST_ENEMY].palette;
    }
    battle_gfx_glow_members(context);
    glow_pointer(context);
    step_colour_round(context);
    if demo_was_ended(context) {
        context.host.system_restart();
        return;
    }
    if !context.script.action_show.playing {
        count_escape(context);
    }
    context.host.step_paths();
    if context.script.action_show.playing {
        battle_gfx_step_figures(context);
        battle_gfx_carry_effects(context);
        battle_gfx_keep_trails(context);
        battle_gfx_bounce_numbers(context);
    }
    if context.figures.leader_present {
        battle_gfx_keep_formation(context);
    }
    if !context.figures.sprites_held {
        context.host.build_sprite_list();
    }
}

/// Keep the repeat-button constants visible to callers.
pub const FIRST_BUTTON_PAUSE: u8 = FIRST_PAUSE;
pub const NEXT_BUTTON_PAUSE: u8 = NEXT_PAUSE;
pub const LONG_BUTTON_PAUSE: u8 = LONG_PAUSE;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::btlgfx::figures::{FigureMotionState, FigurePicture};
    use crate::btlgfx::menus::MenusState;
    use crate::btlgfx::screen::{BattleScreen, ScreenLookState};
    use crate::btlgfx::scripts::ScriptState;
    use crate::btlgfx::ways::{Mover, WaysState, MOVER_FIGURES};
    use crate::data::tables::battle_gfx::HopStep;
    use crate::system::game::BattleRequest;
    use std::cell::RefCell;
    use std::rc::Rc;

    #[derive(Default)]
    struct Host {
        steps: usize,
        lists: usize,
        holds: usize,
        moves: usize,
        restarts: usize,
    }

    struct SharedHost(Rc<RefCell<Host>>);

    impl BattleFrameWorkHost for SharedHost {
        fn step_paths(&mut self) {
            self.0.borrow_mut().steps += 1;
        }
        fn build_sprite_list(&mut self) {
            self.0.borrow_mut().lists += 1;
        }
        fn hold_palette_animations(&mut self) {
            self.0.borrow_mut().holds += 1;
        }
        fn field_move_colours(&mut self) {
            self.0.borrow_mut().moves += 1;
        }
        fn system_restart(&mut self) {
            self.0.borrow_mut().restarts += 1;
        }
    }

    #[test]
    fn frame_sprites_counts_glows_moves_hops_trails_and_bounces() {
        let mut figures = FigureMotionState {
            blink_countdown: 1,
            leader_present: true,
            joined_enemy: true,
            ..FigureMotionState::default()
        };
        figures.glows[0] = true;
        figures.colour_round.on = true;
        figures.colour_round.countdown = 1;
        figures.colour_round.period = 3;
        figures.present[FIRST_ENEMY] = true;
        figures.present[FIRST_ENEMY + 6] = true;
        figures.enemy_motion[0].leader_x = 5;
        figures.enemy_motion[0].leader_y = 6;
        figures.shifts.x[0] = 1;
        figures.shifts.y[0] = 2;
        let mut pictures = [FigurePicture::default(); FIGHTERS];
        pictures[0].palette = 5;
        pictures[0].path_on = true;
        pictures[0].path_countdown = 0;
        pictures[0].path_turn = 0;
        pictures[0].trail.on = true;
        pictures[0].trail.countdown = 1;
        pictures[0].trail.delay = 4;
        pictures[0].number.digits[0].y = 10;
        pictures[FIRST_ENEMY].palette = 2;
        let mut ways = WaysState::default();
        ways.movers[0] = Mover {
            x: 10,
            y: 20,
            ..Mover::default()
        };
        ways.movers[FIRST_ENEMY] = Mover {
            x: 50,
            y: 60,
            ..Mover::default()
        };
        ways.movers[MOVER_FIGURES + 1] = Mover::default();
        let mut script = ScriptState::default();
        let mut menus = MenusState {
            escape_held_frames: 119,
            ..MenusState::default()
        };
        let mut screen = BattleScreen::default();
        let mut look = ScreenLookState::default();
        look.battle_look.brightness = 15;
        let request = BattleRequest::default();
        let mut fighters = FightersState::default();
        let mut screen_colours = [0u16; 256];
        let mut shown_colours = [0u16; 256];
        for (n, value) in shown_colours[ROUND_FIRST..ROUND_FIRST + ROUND_COLOURS]
            .iter_mut()
            .enumerate()
        {
            *value = 100 + n as u16;
        }
        let mut more = vec![0u16; 16 * 16];
        let buttons = PadButtons {
            bare: BUTTON_L | BUTTON_R,
            ..PadButtons::default()
        };
        let mut glow = vec![[0u16; GLOW_STEPS]; 16];
        glow[0][0] = 77;
        let pointer_colours: Vec<u16> = (0..GLOW_STEPS as u16).collect();
        let number_bounces = vec![[2i8; BOUNCE_STEPS]; 2];
        let mut hop_ways = vec![[HopStep::default(); HOP_STEPS]; 32];
        hop_ways[0][HOP_STEPS - 1] = HopStep { x: 2, y: 3 };
        let figure_colours = vec![[0u16; FIGURE_COLOURS]; 4];
        let shared = Rc::new(RefCell::new(Host::default()));
        let mut host = SharedHost(Rc::clone(&shared));
        let mut context = BattleFrameWorkContext {
            figures: &mut figures,
            pictures: &mut pictures,
            ways: &mut ways,
            script: &mut script,
            menus: &mut menus,
            screen: &mut screen,
            look: &mut look,
            request: &request,
            fighters: &mut fighters,
            screen_colours: &mut screen_colours,
            shown_colours: &mut shown_colours,
            more_colours: &mut more,
            buttons: &buttons,
            glow_colours: &glow,
            pointer_colours: &pointer_colours,
            number_bounces: &number_bounces,
            hop_ways: &hop_ways,
            figure_colours: &figure_colours,
            host: &mut host,
        };
        battle_gfx_frame_sprites(&mut context);
        assert_eq!(context.fighters.escape_effort, 1);
        assert!(context.menus.battle_menu.low_life_blink);
        assert_eq!(context.figures.blink_countdown, 12);
        assert_eq!(context.shown_colours[spark_base(5) + 1], 77);
        assert_eq!(context.more_colours[14], pointer_colours[1]);
        assert_eq!(context.shown_colours[ROUND_FIRST], 111);
        assert_eq!(context.pictures[JOINED_OTHER].palette, 2);
        assert_eq!(context.ways.movers[FIRST_ENEMY].x, 55);
        assert_eq!(context.ways.movers[FIRST_ENEMY].y, 66);
        assert_eq!(context.fighters.battle_frames, 1);
        assert_eq!(shared.borrow().steps, 1);
        assert_eq!(shared.borrow().lists, 1);
        context.script.action_show.playing = true;
        context.script.action_show.numbers_bounce = true;
        context.script.action_show.number_step = 0;
        battle_gfx_frame_sprites(&mut context);
        assert_eq!(context.ways.movers[0].x, 12);
        assert_eq!(context.ways.movers[0].y, 23);
        assert_eq!(context.pictures[0].path_countdown, -1);
        assert_eq!(context.pictures[0].trail.countdown, 4);
        assert_eq!(context.pictures[0].trail.places[0], Point { x: 13, y: 25 });
        assert_eq!(context.pictures[0].number.digits[0].y, 12);
        assert_eq!(context.script.action_show.number_step, 1);
        assert_eq!(context.ways.movers[MOVER_FIGURES + 1].x, 12);
        assert_eq!(context.ways.movers[MOVER_FIGURES + 1].y, 23);
        assert_eq!(context.fighters.battle_frames, 2);
        assert_eq!(shared.borrow().steps, 2);
        assert_eq!(shared.borrow().lists, 2);

        let mut own = [0u16; 256];
        own[SPRITE_COLOURS + 16 + 1] = 5;
        context.screen_colours = &mut own;
        battle_gfx_own_colours(&mut context);
        context.pictures[FIRST_ENEMY] = FigurePicture {
            palette: 0,
            ..FigurePicture::default()
        };
        context.figures.present[FIRST_ENEMY] = true;
        battle_gfx_own_colours(&mut context);
        assert_eq!(FIRST_BUTTON_PAUSE, 15);
        assert_eq!(NEXT_BUTTON_PAUSE, 1);
        assert_eq!(LONG_BUTTON_PAUSE, 24);
    }

    fn spark_base(palette: u8) -> usize {
        SPRITE_COLOURS + usize::from(palette) * ROW_COLOURS
    }
}
