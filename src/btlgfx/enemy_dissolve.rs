//! `enemy_dissolve.c`: the end of a beaten enemy: its picture dissolves, a
//! few dots of each tile at a time, or it goes in an effect of the whole
//! screen.

use crate::btlgfx::art::{figure_tile, BattleArt, FIGURE_ROOM};
use crate::btlgfx::battle_palettes::MovingColours;
use crate::btlgfx::battle_state::{
    FightersState, KIND_LOOK_1, SCENE_SPECIAL_END,
};
use crate::btlgfx::effect_waits::{
    MenuStepHost, battle_gfx_wait_frame_with_menus, battle_gfx_wait_frames,
};
use crate::btlgfx::fighter_pictures::forget_picture;
use crate::btlgfx::figures::{
    FIGHTERS, FigureMotionState, FigurePicture, NO_PICTURE,
};
use crate::btlgfx::screen::EffectState;
use crate::btlgfx::ways::WaysState;
use crate::system::flow::{Flow, FlowChain, flow_done};
use crate::system::game::BattleRequest;
use crate::video::picture::{VideoResources, SCREEN_WIDTH, SHOW_1};

const NO_OBJECT: u8 = 0xFF;
const DISSOLVE_FADE_PART: u8 = 0xFF;
const TILES_PER_LARGE_SPRITE: [u32; 4] = [0, 1, 16, 17];
const FIRST_PAUSE: u16 = 10;
const STEPS: u8 = 32;
const DOTS: u8 = 2;
const PATTERN: usize = 7;
const STEP_FRAMES: [u16; 4] = [1, 1, 2, 4];
const SOUND_DISSOLVE: u8 = 0x95;
const DISSOLVES_AS_OTHERS: u8 = 2;
const GOES_WITH_SOUND: u8 = 0;
const GOES_SPECIAL: u8 = 1;
const GOES_IN_EFFECT: u8 = 2;
const EFFECT_VANISHES: u8 = 0x38;
const EFFECT_SPECIAL_END: u8 = 0x40;

/// What dissolving a beaten enemy asks of the rest of the battle.
pub trait EnemyDissolveHost: MenuStepHost {
    fn screen_work(&mut self) -> Flow;
    fn play_screen_effect(&mut self, effect: u8, flow: &mut FlowChain) -> Flow;
    fn play_sound(&mut self, sound: u8, place: u8);
}

/// The state and tables that dissolving an enemy needs.
pub struct EnemyDissolveContext<'a> {
    pub figures: &'a FigureMotionState,
    pub pictures: &'a mut [FigurePicture; FIGHTERS],
    pub fighters: &'a FightersState,
    pub ways: &'a WaysState,
    pub request: &'a BattleRequest,
    pub screen_effect: &'a mut EffectState,
    pub resources: &'a mut VideoResources,
    pub art: BattleArt,
    pub dissolve_steps: &'a [u8],
    pub dissolve_fade: &'a [crate::data::tables::battle_gfx::DissolveFade],
    pub ordered_fade: &'a mut MovingColours,
    pub fade_ordered: &'a mut bool,
    pub field_main: &'a mut u8,
    pub look_main: u8,
    pub host: &'a mut dyn EnemyDissolveHost,
}

/// The place's colours, or rather those of the line that the enemy is
/// drawn in, fade meanwhile.
fn order_fade(context: &mut EnemyDissolveContext<'_>) {
    let Some(table) = context.dissolve_fade.first() else {
        return;
    };
    let change = table.change;
    *context.ordered_fade = MovingColours {
        kind: table.kind >> 4,
        steps: 0,
        first: change.first,
        count: change.count,
        step: change.step,
        clock: change.clock,
        frames: change.frames,
        level_fixed: false,
        parts: change.parts,
        level: change.level,
        end_level: change.end_level,
        pictures: 0,
        list: 0,
        object: NO_OBJECT,
    };
    *context.fade_ordered = true;
}

/// One dot of every tile of a figure's picture is cleared.
fn clear_dot(context: &mut EnemyDissolveContext<'_>, figure: usize, point: u8) {
    let column = usize::from(point & 7);
    let row = usize::from(point >> 3 & 7);
    let sprite_count = usize::from(context.pictures[figure].sprite_count);
    let room = u32::from(context.pictures[figure].room);
    for n in 0..sprite_count {
        let first = u32::from(figure_tile(figure as u32, room, n as u32));
        for offset in TILES_PER_LARGE_SPRITE {
            if let Some(tile) = context.resources.tile_at(context.art.sprite_tiles, first + offset)
                && let Some(dot) = tile.dots.get_mut(row).and_then(|line| line.get_mut(column))
            {
                *dot = 0;
            }
        }
    }
}

#[derive(Clone, Copy, Default)]
struct DissolveKeep {
    steps: u8,
    point: u8,
}

/// `BattleGfxDissolve`, `BattleGfxDissolveStep`, `BattleGfxClearPointInTiles`:
/// dissolves a fighter's picture in 32 steps.
fn battle_gfx_dissolve(
    context: &mut EnemyDissolveContext<'_>,
    flow: &mut FlowChain,
    figure: usize,
) -> Flow {
    const BEGINS: u16 = 0;
    const PAUSE: u16 = 1;
    const CLEARS: u16 = 2;
    const SHOWN: u16 = 3;
    const WORK: u16 = 4;
    let (mut at, mut keep) = flow.enter::<DissolveKeep>();
    let result = loop {
        match at {
            BEGINS => {
                if context.figures.special_enemy.kind == 0
                    && !context.figures.special_enemy.ends
                {
                    order_fade(context);
                }
                at = PAUSE;
            }
            PAUSE => {
                if battle_gfx_wait_frames(context.host, flow, FIRST_PAUSE) == Flow::Waits {
                    break Flow::Waits;
                }
                at = CLEARS;
            }
            CLEARS => {
                if keep.steps == STEPS {
                    forget_picture(&mut context.pictures[figure]);
                    break flow_done();
                }
                keep.steps += 1;
                let step = context
                    .dissolve_steps
                    .get(PATTERN)
                    .copied()
                    .unwrap_or(0);
                for _ in 0..DOTS {
                    keep.point = keep.point.wrapping_add(step);
                    clear_dot(context, figure, keep.point);
                }
                let room = u32::from(context.pictures[figure].room);
                context.resources.tiles_changed(
                    context.art.sprite_tiles,
                    u32::from(figure_tile(figure as u32, room, 0)),
                    FIGURE_ROOM,
                );
                at = SHOWN;
            }
            SHOWN => {
                let size = usize::from(context.pictures[figure].look.size & 3);
                let frames = STEP_FRAMES.get(size).copied().unwrap_or(1);
                if battle_gfx_wait_frames(context.host, flow, frames) == Flow::Waits {
                    break Flow::Waits;
                }
                at = WORK;
            }
            WORK => {
                if context.host.screen_work() == Flow::Waits {
                    break Flow::Waits;
                }
                at = CLEARS;
            }
            _ => break flow_done(),
        }
    };
    let _ = (DISSOLVE_FADE_PART, NO_PICTURE);
    flow.leave(at, keep, result)
}

fn dissolve_sound(context: &mut EnemyDissolveContext<'_>, figure: usize) {
    let x = context
        .ways
        .figure_mover(figure)
        .map_or(0, |mover| i32::from(mover.x));
    let place = x.clamp(0, SCREEN_WIDTH as i32 - 1) as u8;
    context.host.play_sound(SOUND_DISSOLVE, place);
}

/// How a beaten enemy goes.
fn way_out(context: &EnemyDissolveContext<'_>, figure: usize) -> u8 {
    let special = context.figures.special_enemy.ends
        || (context.figures.special_enemy.kind != 0
            && context.figures.special_enemy.kind != DISSOLVES_AS_OTHERS);
    if special && context.request.scene_marks & SCENE_SPECIAL_END != 0 {
        return GOES_WITH_SOUND;
    }
    if special && context.pictures[figure].part_of_special_enemy {
        return GOES_SPECIAL;
    }
    if context
        .fighters
        .fighters
        .get(figure)
        .is_some_and(|fighter| fighter.enemy_kind & KIND_LOOK_1 != 0)
    {
        GOES_IN_EFFECT
    } else {
        GOES_WITH_SOUND
    }
}

#[derive(Clone, Copy, Default)]
struct BattlerKeep {
    way: u8,
}

/// `BattleGfxDissolveBattler`: makes a beaten enemy vanish.
pub fn battle_gfx_dissolve_battler(
    context: &mut EnemyDissolveContext<'_>,
    flow: &mut FlowChain,
    figure: usize,
) -> Flow {
    const BEGINS: u16 = 0;
    const FRAME: u16 = 1;
    const WORK: u16 = 2;
    const DISSOLVES: u16 = 3;
    const EFFECT: u16 = 4;
    let (mut at, mut keep) = flow.enter::<BattlerKeep>();
    let result = loop {
        match at {
            BEGINS => {
                context.screen_effect.dissolving = figure as u8;
                at = FRAME;
            }
            FRAME => {
                if battle_gfx_wait_frame_with_menus(context.host, flow) == Flow::Waits {
                    break Flow::Waits;
                }
                at = WORK;
            }
            WORK => {
                if context.host.screen_work() == Flow::Waits {
                    break Flow::Waits;
                }
                if context.screen_effect.layers_to_restore {
                    at = FRAME;
                    continue;
                }
                keep.way = way_out(context, figure);
                if keep.way == GOES_WITH_SOUND {
                    dissolve_sound(context, figure);
                }
                at = if keep.way == GOES_IN_EFFECT {
                    EFFECT
                } else {
                    DISSOLVES
                };
            }
            DISSOLVES => {
                if battle_gfx_dissolve(context, flow, figure) == Flow::Waits {
                    break Flow::Waits;
                }
                if keep.way == GOES_WITH_SOUND {
                    break flow_done();
                }
                at = EFFECT;
            }
            EFFECT => {
                let effect = if keep.way == GOES_SPECIAL {
                    EFFECT_SPECIAL_END
                } else {
                    EFFECT_VANISHES
                };
                if context.host.play_screen_effect(effect, flow) == Flow::Waits {
                    break Flow::Waits;
                }
                if keep.way == GOES_SPECIAL {
                    *context.field_main = context.look_main & !SHOW_1;
                }
                break flow_done();
            }
            _ => break flow_done(),
        }
    };
    flow.leave(at, keep, result)
}

/// Keep the screen width and fighter count visible to callers.
pub const SCREEN_LIMIT: usize = SCREEN_WIDTH - 1;
pub const FIGHTER_LIMIT: usize = FIGHTERS;
pub const NO_FIGHT_PICTURE: u8 = NO_PICTURE;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::btlgfx::figures::{FigureMotionState, FigurePicture};
    use crate::data::tables::battle_gfx::{ColourChange, DissolveFade};
    use crate::video::lines::Tile;
    use std::cell::RefCell;
    use std::rc::Rc;

    #[derive(Default)]
    struct Host {
        steps: usize,
        work: usize,
        sounds: Vec<(u8, u8)>,
        effects: Vec<u8>,
    }

    struct SharedHost(Rc<RefCell<Host>>);

    impl MenuStepHost for SharedHost {
        fn menu_step(&mut self) {
            self.0.borrow_mut().steps += 1;
        }
    }

    impl EnemyDissolveHost for SharedHost {
        fn screen_work(&mut self) -> Flow {
            self.0.borrow_mut().work += 1;
            Flow::Done
        }
        fn play_screen_effect(&mut self, effect: u8, _flow: &mut FlowChain) -> Flow {
            self.0.borrow_mut().effects.push(effect);
            Flow::Done
        }
        fn play_sound(&mut self, sound: u8, place: u8) {
            self.0.borrow_mut().sounds.push((sound, place));
        }
    }

    #[test]
    fn ordinary_enemy_dissolves_its_picture_and_fades_colours() {
        let figures = FigureMotionState::default();
        let mut pictures = [FigurePicture::default(); FIGHTERS];
        pictures[3].sprite_count = 1;
        pictures[3].room = 0;
        pictures[3].picture = 2;
        pictures[3].look.size = 0;
        let fighters = FightersState::default();
        let ways = WaysState::default();
        let request = BattleRequest::default();
        let mut effect = EffectState::default();
        let mut resources = VideoResources::new();
        let art = BattleArt::new(&mut resources);
        let mut ordered_fade = MovingColours::default();
        let mut fade_ordered = false;
        let mut field_main = 1;
        let steps = vec![23u8; 8];
        let fades = vec![DissolveFade {
            kind: 0x50,
            change: ColourChange {
                first: 10,
                count: 2,
                step: 1,
                clock: 2,
                frames: 3,
                parts: 1,
                level: 4,
                end_level: 5,
            },
        }];
        let shared = Rc::new(RefCell::new(Host::default()));
        let mut host = SharedHost(Rc::clone(&shared));
        let mut context = EnemyDissolveContext {
            figures: &figures,
            pictures: &mut pictures,
            fighters: &fighters,
            ways: &ways,
            request: &request,
            screen_effect: &mut effect,
            resources: &mut resources,
            art,
            dissolve_steps: &steps,
            dissolve_fade: &fades,
            ordered_fade: &mut ordered_fade,
            fade_ordered: &mut fade_ordered,
            field_main: &mut field_main,
            look_main: 3,
            host: &mut host,
        };
        let mut flow = FlowChain::new();
        let mut frames = 0;
        while battle_gfx_dissolve_battler(&mut context, &mut flow, 3) == Flow::Waits
            && frames < 500
        {
            frames += 1;
        }
        assert!(frames > 10);
        assert_eq!(context.pictures[3].picture, NO_PICTURE);
        assert_eq!(context.ordered_fade.kind, 5);
        assert_eq!(context.ordered_fade.first, 10);
        assert_eq!(context.ordered_fade.object, NO_OBJECT);
        assert!(fade_ordered);
        assert_eq!(shared.borrow().sounds, vec![(SOUND_DISSOLVE, 0)]);
        assert!(shared.borrow().effects.is_empty());
        let _ = (SCREEN_LIMIT, FIGHTER_LIMIT, NO_FIGHT_PICTURE, Tile::default());
    }
}
