//! `action_start.c`: what an action needs to be seen: which script, pictures,
//! colours and frames belong to it, and the start of its script's sixteen
//! parts.

use crate::btlgfx::action_actors::{ACTION_ATTACK, ACTION_ITEM, ACTION_TECHNIQUE};
use crate::btlgfx::figures::{FIGHTERS, FIRST_ENEMY};
use crate::btlgfx::scripts::{ActionLook, SCRIPT_PARTS};
use crate::data::tables::battle_gfx::{
    ActionArt, ActionScriptHead, FIRST_ITEM_LOOK, NO_LAYER_EFFECT, SCRIPT_NO_PART,
};
use crate::runtime::battle::BattleGfxState;
use crate::system::game::Game;
use crate::system::flow::{Flow, FlowChain, flow_done, flow_wait};
use std::ops::{Deref, DerefMut};

const FRAMES_AHEAD: u8 = 11;
const TECHNIQUE_OWN_LAYER: u8 = 0x37;
const BLOW_FROM_AFAR: usize = 0;
const BLOW_NEAR: usize = 1;
const BLOW_CRITICAL: usize = 2;

/// What starting an action asks of the rest of the battle.
pub trait ActionStartHost {
    fn mark_taken_squares(&mut self, gfx: &mut BattleGfxState, battle: &mut crate::battle::state::BattleState);
    fn aim_attacker(&mut self, gfx: &mut BattleGfxState, battle: &mut crate::battle::state::BattleState);
    fn load_four_sprite_sets(
        &mut self,
        gfx: &mut BattleGfxState,
        battle: &mut crate::battle::state::BattleState,
        pictures: u8,
    );
    fn load_two_sprite_sets(
        &mut self,
        gfx: &mut BattleGfxState,
        battle: &mut crate::battle::state::BattleState,
        pictures_2: u8,
    );
    fn start_screen_effect(
        &mut self,
        gfx: &mut BattleGfxState,
        battle: &mut crate::battle::state::BattleState,
        effect: u8,
        flow: &mut FlowChain,
    ) -> Flow;
    fn menu_and_effect_step(
        &mut self,
        gfx: &mut BattleGfxState,
        battle: &mut crate::battle::state::BattleState,
        game: &Game,
        flow: &mut FlowChain,
    ) -> Flow;
}

/// The state and tables that starting an action needs.
pub struct ActionStartContext<'a> {
    pub gfx: &'a mut BattleGfxState,
    pub battle: &'a mut crate::battle::state::BattleState,
    pub game: &'a Game,
    pub action: &'a crate::btlgfx::action_actors::BattleAction,
    pub weapon_looks: &'a [[ActionArt; 3]],
    pub character_attack_scripts: &'a [[u8; 7]],
    pub party_technique_looks: &'a [ActionArt],
    pub item_looks: &'a [ActionArt],
    pub enemy_attack_looks: &'a [[ActionArt; 2]],
    pub enemy_technique_looks: &'a [ActionArt],
    pub action_script_heads: &'a [ActionScriptHead],
    pub host: &'a mut dyn ActionStartHost,
}

impl Deref for ActionStartContext<'_> {
    type Target = BattleGfxState;

    fn deref(&self) -> &Self::Target {
        self.gfx
    }
}

impl DerefMut for ActionStartContext<'_> {
    fn deref_mut(&mut self) -> &mut Self::Target {
        self.gfx
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Chosen {
    art: Option<ActionArt>,
    script: usize,
}

fn is_enemy(fighter: u8) -> bool {
    fighter >= FIRST_ENEMY as u8 && fighter < FIGHTERS as u8
}

/// `BattleGfxStartAttack`: finds the look of a plain attack.
fn battle_gfx_start_attack(context: &mut ActionStartContext<'_>) -> Chosen {
    let actor = context.action.actor;
    if is_enemy(actor) {
        let enemy = usize::from(actor) - FIRST_ENEMY;
        let kind = usize::from(
            context
                .figures
                .enemy_motion
                .get(enemy)
                .map_or(0, |own| own.kind),
        );
        let which = usize::from(context.action.number != 0);
        let art = context
            .enemy_attack_looks
            .get(kind)
            .and_then(|looks| looks.get(which))
            .copied();
        return Chosen {
            art,
            script: art.map_or(0, |art| usize::from(art.script)),
        };
    }
    context.host.mark_taken_squares(context.gfx, context.battle);
    context.host.aim_attacker(context.gfx, context.battle);
    let actor_usize = usize::from(actor);
    let weapon = context
        .battle
        .fighters
        .fighters
        .get(actor_usize)
        .map_or(0, |fighter| fighter.weapon);
    context.script.action_show.weapon = weapon;
    let look = if context.action.critical {
        BLOW_CRITICAL
    } else if context.script.action_show.attack_reach == 0 {
        BLOW_FROM_AFAR
    } else {
        BLOW_NEAR
    };
    let art = context
        .weapon_looks
        .get(usize::from(weapon))
        .and_then(|looks| looks.get(look))
        .copied();
    let character = usize::from(
        context
            .figures
            .member_figures
            .get(actor_usize)
            .map_or(0, |member| member.character),
    );
    let script = context
        .character_attack_scripts
        .get(look)
        .and_then(|scripts| scripts.get(character))
        .copied()
        .unwrap_or(0);
    Chosen {
        art,
        script: usize::from(script),
    }
}

/// `choose_look`: finds the look of any action by its kind and number.
fn choose_look(context: &mut ActionStartContext<'_>) -> Chosen {
    match context.action.kind {
        ACTION_ATTACK => battle_gfx_start_attack(context),
        ACTION_TECHNIQUE => {
            let art = if is_enemy(context.action.actor) {
                context
                    .enemy_technique_looks
                    .get(usize::from(context.action.number))
            } else {
                context
                    .party_technique_looks
                    .get(usize::from(context.action.number))
            }
            .copied();
            Chosen {
                art,
                script: art.map_or(0, |art| usize::from(art.script)),
            }
        }
        ACTION_ITEM => {
            let art = context
                .action
                .number
                .checked_sub(FIRST_ITEM_LOOK)
                .and_then(|index| context.item_looks.get(usize::from(index)))
                .copied();
            Chosen {
                art,
                script: art.map_or(0, |art| usize::from(art.script)),
            }
        }
        _ => Chosen {
            art: None,
            script: 0,
        },
    }
}

/// The parts of a script begin, of its first set or of the one for an action
/// that goes another way.
fn start_parts(context: &mut ActionStartContext<'_>, number: usize) {
    let second = usize::from(context.action.second_look);
    let places = context
        .action_script_heads
        .get(number)
        .and_then(|head| head.parts.get(second))
        .copied()
        .unwrap_or([SCRIPT_NO_PART; SCRIPT_PARTS]);
    for (part, slot) in context.script.script.parts.iter_mut().enumerate().take(SCRIPT_PARTS) {
        let place = places.get(part).copied().unwrap_or(SCRIPT_NO_PART);
        slot.active = place != SCRIPT_NO_PART;
        slot.place = if place != SCRIPT_NO_PART { place } else { 0 };
    }
}

/// The effect on the layers belongs to the first set of parts; one
/// technique has it with either.
fn layer_effect_of(context: &ActionStartContext<'_>, art: &ActionArt) -> u8 {
    if !context.action.second_look || context.action.number == TECHNIQUE_OWN_LAYER {
        art.layer_effect
    } else {
        NO_LAYER_EFFECT
    }
}

#[derive(Clone, Copy, Default)]
struct StartActionKeep {
    effect: u8,
    frames: u8,
}

/// `BattleGfxLoadAction`, `BattleGfxStartAction`: begins the animation of
/// the action that is to be shown.
pub fn battle_gfx_start_action(
    context: &mut ActionStartContext<'_>,
    flow: &mut FlowChain,
) -> Flow {
    const CHOOSE: u16 = 0;
    const EFFECT: u16 = 1;
    const AHEAD: u16 = 2;
    let (mut at, mut keep) = flow.enter::<StartActionKeep>();
    let result = loop {
        match at {
            CHOOSE => {
                let chosen = choose_look(context);
                let Some(art) = chosen.art else {
                    // The original's BackGfxStartNothing leaves the animation's end
                    // mark untouched: the show loop of an action of kind "nothing"
                    // waits for an end that never comes.
                    break flow_done();
                };
                context.script.action_look = ActionLook {
                    colour_list: art.colours,
                    frames: art.frames,
                    layouts: art.layouts,
                };
                context.host.load_four_sprite_sets(context.gfx, context.battle, art.pictures);
                context.host.load_two_sprite_sets(context.gfx, context.battle, art.pictures_2);
                start_parts(context, chosen.script);
                keep.effect = layer_effect_of(context, &art);
                if keep.effect == NO_LAYER_EFFECT {
                    break flow_done();
                }
                at = EFFECT;
            }
            EFFECT => {
                if context.host.start_screen_effect(context.gfx, context.battle, keep.effect, flow) == Flow::Waits {
                    break Flow::Waits;
                }
                at = AHEAD;
                keep.frames = 1;
                break flow_wait();
            }
            AHEAD => {
                if context.host.menu_and_effect_step(context.gfx, context.battle, context.game, flow) == Flow::Waits {
                    break Flow::Waits;
                }
                if keep.frames == FRAMES_AHEAD {
                    break flow_done();
                }
                keep.frames = keep.frames.wrapping_add(1);
                break flow_wait();
            }
            _ => break flow_done(),
        }
    };
    flow.leave(at, keep, result)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::btlgfx::action_actors::BattleAction;
    use crate::btlgfx::figures::MemberFigure;
    use std::cell::RefCell;
    use std::rc::Rc;

    #[derive(Default)]
    struct Host {
        marks: usize,
        aims: usize,
        four: Vec<u8>,
        two: Vec<u8>,
        effects: Vec<u8>,
        steps: usize,
    }

    struct SharedHost(Rc<RefCell<Host>>);

    impl ActionStartHost for SharedHost {
        fn mark_taken_squares(
            &mut self,
            _gfx: &mut BattleGfxState,
            _battle: &mut crate::battle::state::BattleState,
        ) {
            self.0.borrow_mut().marks += 1;
        }
        fn aim_attacker(
            &mut self,
            _gfx: &mut BattleGfxState,
            _battle: &mut crate::battle::state::BattleState,
        ) {
            self.0.borrow_mut().aims += 1;
        }
        fn load_four_sprite_sets(
            &mut self,
            _gfx: &mut BattleGfxState,
            _battle: &mut crate::battle::state::BattleState,
            pictures: u8,
        ) {
            self.0.borrow_mut().four.push(pictures);
        }
        fn load_two_sprite_sets(
            &mut self,
            _gfx: &mut BattleGfxState,
            _battle: &mut crate::battle::state::BattleState,
            pictures_2: u8,
        ) {
            self.0.borrow_mut().two.push(pictures_2);
        }
        fn start_screen_effect(
            &mut self,
            _gfx: &mut BattleGfxState,
            _battle: &mut crate::battle::state::BattleState,
            effect: u8,
            _flow: &mut FlowChain,
        ) -> Flow {
            self.0.borrow_mut().effects.push(effect);
            Flow::Done
        }
        fn menu_and_effect_step(
            &mut self,
            _gfx: &mut BattleGfxState,
            _battle: &mut crate::battle::state::BattleState,
            _game: &Game,
            _flow: &mut FlowChain,
        ) -> Flow {
            self.0.borrow_mut().steps += 1;
            Flow::Done
        }
    }

    #[test]
    fn attack_and_technique_choose_art_and_start_parts() {
        let mut resources = crate::video::picture::VideoResources::new();
        let mut gfx = BattleGfxState::new(&mut resources);
        let mut battle = crate::battle::state::BattleState::default();
        let game = Game::default();
        gfx.script.action_show.attack_reach = 1;
        gfx.figures.member_figures[0] = MemberFigure {
            character: 2,
            ..MemberFigure::default()
        };
        battle.fighters.fighters[0].weapon = 1;
        let mut weapon_looks = vec![[ActionArt::default(); 3]; 95];
        weapon_looks[1][BLOW_NEAR] = ActionArt {
            script: 7,
            layouts: 2,
            colours: 3,
            frames: 4,
            pictures: 5,
            pictures_2: 6,
            layer_effect: NO_LAYER_EFFECT,
        };
        let mut character_scripts = vec![[0u8; 7]; 3];
        character_scripts[BLOW_NEAR][2] = 9;
        let party = vec![ActionArt {
            script: 2,
            layouts: 1,
            colours: 4,
            frames: 5,
            pictures: 6,
            pictures_2: 7,
            layer_effect: 0x44,
        }];
        let items = Vec::new();
        let enemy_attacks = Vec::new();
        let enemy_techs = Vec::new();
        let mut heads = vec![ActionScriptHead::default(); 10];
        heads[9].parts[0][3] = 123;
        let shared = Rc::new(RefCell::new(Host::default()));
        let mut host = SharedHost(Rc::clone(&shared));
        let action = BattleAction {
            actor: 0,
            kind: ACTION_ATTACK,
            ..BattleAction::default()
        };
        let mut context = ActionStartContext {
            gfx: &mut gfx,
            battle: &mut battle,
            game: &game,
            action: &action,
            weapon_looks: &weapon_looks,
            character_attack_scripts: &character_scripts,
            party_technique_looks: &party,
            item_looks: &items,
            enemy_attack_looks: &enemy_attacks,
            enemy_technique_looks: &enemy_techs,
            action_script_heads: &heads,
            host: &mut host,
        };
        let mut flow = FlowChain::new();
        assert_eq!(battle_gfx_start_action(&mut context, &mut flow), Flow::Done);
        assert_eq!(context.script.action_look.layouts, 2);
        assert_eq!(context.script.action_look.colour_list, 3);
        assert_eq!(context.script.action_show.weapon, 1);
        assert!(context.script.script.parts[3].active);
        assert_eq!(context.script.script.parts[3].place, 123);
        assert_eq!(shared.borrow().marks, 1);
        assert_eq!(shared.borrow().aims, 1);
        assert_eq!(shared.borrow().four, vec![5]);
        let tech = BattleAction {
            actor: 0,
            kind: ACTION_TECHNIQUE,
            number: 0,
            ..BattleAction::default()
        };
        context.action = &tech;
        let mut flow = FlowChain::new();
        assert_eq!(battle_gfx_start_action(&mut context, &mut flow), Flow::Waits);
        for _ in 0..10 {
            assert_eq!(battle_gfx_start_action(&mut context, &mut flow), Flow::Waits);
        }
        assert_eq!(battle_gfx_start_action(&mut context, &mut flow), Flow::Done);
        assert_eq!(shared.borrow().effects, vec![0x44]);
        assert_eq!(shared.borrow().steps, 11);
        let nothing = BattleAction {
            actor: 0,
            kind: super::super::action_actors::ACTION_NOTHING,
            ..BattleAction::default()
        };
        context.action = &nothing;
        context.script.action_show.ended = false;
        let mut flow = FlowChain::new();
        assert_eq!(battle_gfx_start_action(&mut context, &mut flow), Flow::Done);
        // The original left the end mark alone, so the show loop waits.
        assert!(!context.script.action_show.ended);
    }
}
