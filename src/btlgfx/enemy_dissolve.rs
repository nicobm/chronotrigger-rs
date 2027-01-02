//! `enemy_dissolve.c`: the end of a beaten enemy: its picture dissolves, a
//! few dots of each tile at a time, or it goes in an effect of the whole
//! screen.

use crate::btlgfx::battle_palettes::MovingColours;
use crate::btlgfx::battle_state::{KIND_LOOK_1, SCENE_SPECIAL_END};
use crate::btlgfx::effect_waits::{
    MenuStepHost, battle_gfx_wait_frame_with_menus, battle_gfx_wait_frames,
};
use crate::btlgfx::fighter_pictures::forget_picture;
use crate::btlgfx::figures::{FIGHTERS, NO_PICTURE};
use crate::runtime::battle::BattleGfxState;
use crate::system::flow::{Flow, FlowChain, flow_done};
use std::ops::{Deref, DerefMut};
use crate::system::game::BattleRequest;
use crate::video::picture::SCREEN_WIDTH;

const NO_OBJECT: u8 = 0xFF;
const DISSOLVE_FADE_PART: u8 = 0xFF;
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
    fn clear_dot(&mut self, gfx: &mut BattleGfxState, figure: usize, point: u8);
    fn tiles_changed(&mut self, gfx: &mut BattleGfxState, figure: usize);
    fn hide_layer3(&mut self, look_main: u8);
    fn screen_work(
        &mut self,
        gfx: &mut BattleGfxState,
        battle: &mut crate::battle::state::BattleState,
        screen_colours: &mut [u16; 256],
        shown_colours: &mut [u16; 256],
        flow: &mut FlowChain,
    ) -> Flow;
    fn play_screen_effect(
        &mut self,
        gfx: &mut BattleGfxState,
        battle: &mut crate::battle::state::BattleState,
        screen_colours: &mut [u16; 256],
        shown_colours: &mut [u16; 256],
        effect: u8,
        flow: &mut FlowChain,
    ) -> Flow;
    fn play_sound(&mut self, sound: u8, place: u8);
}

/// The state and tables that dissolving an enemy needs.
pub struct EnemyDissolveContext<'a> {
    pub gfx: &'a mut BattleGfxState,
    pub battle: &'a mut crate::battle::state::BattleState,
    pub request: &'a BattleRequest,
    pub screen_colours: &'a mut [u16; 256],
    pub shown_colours: &'a mut [u16; 256],
    pub dissolve_steps: &'a [u8],
    pub dissolve_fade: &'a [crate::data::tables::battle_gfx::DissolveFade],
    pub look_main: u8,
    pub host: &'a mut dyn EnemyDissolveHost,
}

impl Deref for EnemyDissolveContext<'_> {
    type Target = BattleGfxState;

    fn deref(&self) -> &Self::Target {
        self.gfx
    }
}

impl DerefMut for EnemyDissolveContext<'_> {
    fn deref_mut(&mut self) -> &mut Self::Target {
        self.gfx
    }
}

/// The place's colours, or rather those of the line that the enemy is
/// drawn in, fade meanwhile.
fn order_fade(context: &mut EnemyDissolveContext<'_>) {
    let Some(table) = context.dissolve_fade.first() else {
        return;
    };
    let change = table.change;
    context.ordered_fade = MovingColours {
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
    context.fade_ordered = true;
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
                    context.host.clear_dot(context.gfx, figure, keep.point);
                }
                context.host.tiles_changed(context.gfx, figure);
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
                if context.host.screen_work(context.gfx, context.battle, context.screen_colours, context.shown_colours, flow) == Flow::Waits {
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
        .battle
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
                context.effect.dissolving = figure as u8;
                at = FRAME;
            }
            FRAME => {
                if battle_gfx_wait_frame_with_menus(context.host, flow) == Flow::Waits {
                    break Flow::Waits;
                }
                at = WORK;
            }
            WORK => {
                if context.host.screen_work(context.gfx, context.battle, context.screen_colours, context.shown_colours, flow) == Flow::Waits {
                    break Flow::Waits;
                }
                if context.effect.layers_to_restore {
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
                if context.host.play_screen_effect(context.gfx, context.battle, context.screen_colours, context.shown_colours, effect, flow) == Flow::Waits {
                    break Flow::Waits;
                }
                if keep.way == GOES_SPECIAL {
                    context.host.hide_layer3(context.look_main);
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
        fn clear_dot(&mut self, _gfx: &mut BattleGfxState, _figure: usize, _point: u8) {}
        fn tiles_changed(&mut self, _gfx: &mut BattleGfxState, _figure: usize) {}
        fn hide_layer3(&mut self, _look_main: u8) {}
        fn screen_work(
            &mut self,
            _gfx: &mut BattleGfxState,
            _battle: &mut crate::battle::state::BattleState,
            _screen_colours: &mut [u16; 256],
            _shown_colours: &mut [u16; 256],
            _flow: &mut FlowChain,
        ) -> Flow {
            self.0.borrow_mut().work += 1;
            Flow::Done
        }
        fn play_screen_effect(
            &mut self,
            _gfx: &mut BattleGfxState,
            _battle: &mut crate::battle::state::BattleState,
            _screen_colours: &mut [u16; 256],
            _shown_colours: &mut [u16; 256],
            effect: u8,
            _flow: &mut FlowChain,
        ) -> Flow {
            self.0.borrow_mut().effects.push(effect);
            Flow::Done
        }
        fn play_sound(&mut self, sound: u8, place: u8) {
            self.0.borrow_mut().sounds.push((sound, place));
        }
    }

    #[test]
    fn ordinary_enemy_dissolves_its_picture_and_fades_colours() {
        let mut resources = crate::video::picture::VideoResources::new();
        let mut gfx = BattleGfxState::new(&mut resources);
        gfx.pictures[3].sprite_count = 1;
        gfx.pictures[3].room = 0;
        gfx.pictures[3].picture = 2;
        gfx.pictures[3].look.size = 0;
        let mut battle = crate::battle::state::BattleState::default();
        let request = BattleRequest::default();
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
        let mut screen_colours = [0u16; 256];
        let mut shown_colours = [0u16; 256];
        let mut context = EnemyDissolveContext {
            gfx: &mut gfx,
            battle: &mut battle,
            request: &request,
            screen_colours: &mut screen_colours,
            shown_colours: &mut shown_colours,
            dissolve_steps: &steps,
            dissolve_fade: &fades,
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
        assert!(context.fade_ordered);
        assert_eq!(shared.borrow().sounds, vec![(SOUND_DISSOLVE, 0)]);
        assert!(shared.borrow().effects.is_empty());
        let _ = (SCREEN_LIMIT, FIGHTER_LIMIT, NO_FIGHT_PICTURE, Tile::default());
    }
}
