//! `screen_effect_start.c`: an effect over the whole screen from its
//! beginning to its end: the place makes room for it, its scripts are
//! started, and the place comes back when it is over.

use crate::btlgfx::battle_palettes::MovingColours;
use crate::btlgfx::effect_waits::{
    MenuStepHost, battle_gfx_wait_frame_with_menus, battle_gfx_wait_frames,
};
use crate::btlgfx::figures::FIRST_ENEMY;
use crate::btlgfx::screen::{BattleLook, ScreenScript};
use crate::btlgfx::screen_script::battle_gfx_start_screen_script;
use crate::btlgfx::screen_script_scroll::SCROLL_PLACE;
use crate::btlgfx::scroll_tables::{battle_gfx_set_layer_defaults, FieldScroll};
use crate::data::tables::battle_gfx::{EffectRecord, SceneFade};
use crate::data::tables::field::ColourMove;
use crate::video::picture::{SHOW_1, SHOW_2, SHOW_3, SHOW_SPRITES};
use crate::runtime::battle::BattleGfxState;
use crate::system::flow::{Flow, FlowChain, flow_done};
use std::ops::{Deref, DerefMut};

const WITHOUT: u16 = 0x86;
const FIRST_WITHOUT: u16 = 0x7B;
const LAST_WITHOUT: u16 = 0x7F;
const EFFECT_COLOURS_FIRST: usize = 24;
const EFFECT_COLOURS: usize = 8;
const THREE_FORMS: u8 = 0x88;
const WANTED: u8 = FIRST_ENEMY as u8 + 4;
const FRAMES_DARK: u16 = 15;
const FRAMES_LAST_BATTLE: u16 = 31;
const DIMMEST: u8 = 31;
const FRAMES_BACK: u16 = 15;
const NO_OBJECT: u8 = 0xFF;
const CUT: u8 = SHOW_1 | SHOW_2 | SHOW_3 | SHOW_SPRITES;
const EFFECT_NONE: u8 = 0xFF;

/// What starting and running a screen effect asks of the other screen
/// modules.
pub trait ScreenEffectHost: MenuStepHost {
    fn load_effect_tiles(&mut self, gfx: &mut BattleGfxState, number: u16);
    fn clear_effect_maps(&mut self, gfx: &mut BattleGfxState);
    fn load_effect_colours(
        &mut self,
        gfx: &mut BattleGfxState,
        screen_colours: &mut [u16; 256],
        shown_colours: &mut [u16; 256],
    );
    fn screen_work(
        &mut self,
        gfx: &mut BattleGfxState,
        screen_colours: &mut [u16; 256],
        shown_colours: &mut [u16; 256],
        flow: &mut FlowChain,
    ) -> Flow;
    fn play_asked_sound(&mut self, gfx: &mut BattleGfxState);
    fn load_scene(
        &mut self,
        gfx: &mut BattleGfxState,
        screen_colours: &mut [u16; 256],
        shown_colours: &mut [u16; 256],
        picture: u8,
        flow: &mut FlowChain,
    ) -> Flow;
}

/// The state and tables that starting, playing and restoring screen effects
/// need.
pub struct ScreenEffectContext<'a> {
    pub gfx: &'a mut BattleGfxState,
    pub field: &'a FieldScroll,
    pub records: &'a [EffectRecord],
    pub scene_fades: &'a [[crate::data::tables::battle_gfx::ColourChange; 2]],
    pub screen_script_code: &'a [u8],
    pub screen_script_starts: &'a [u16],
    pub kept_effect_colours: &'a [u16; EFFECT_COLOURS],
    pub screen_colours: &'a mut [u16; 256],
    pub shown_colours: &'a mut [u16; 256],
    pub host: &'a mut dyn ScreenEffectHost,
}

impl Deref for ScreenEffectContext<'_> {
    type Target = BattleGfxState;

    fn deref(&self) -> &Self::Target {
        self.gfx
    }
}

impl DerefMut for ScreenEffectContext<'_> {
    fn deref_mut(&mut self) -> &mut Self::Target {
        self.gfx
    }
}

/// `BattleGfxEffectUsesLayers`: tells whether the effect draws on the layers.
#[must_use]
pub const fn battle_gfx_effect_uses_layers(number: u16) -> bool {
    number != WITHOUT && (number < FIRST_WITHOUT || number > LAST_WITHOUT)
}

/// `BattleGfxRestoreEffectColours`: puts back the eight colours that an
/// effect borrows.
fn battle_gfx_restore_effect_colours(context: &mut ScreenEffectContext<'_>) {
    for (n, &colour) in context.kept_effect_colours.iter().enumerate() {
        if let Some(slot) = context.screen_colours.get_mut(EFFECT_COLOURS_FIRST + n) {
            *slot = colour;
        }
        if let Some(slot) = context.shown_colours.get_mut(EFFECT_COLOURS_FIRST + n) {
            *slot = colour;
        }
    }
}

/// `BattleGfxFindSceneFade`, `BattleGfxOrderFade`: orders a fade of the
/// place's colours to black or back.
fn order_scene_fade(context: &mut ScreenEffectContext<'_>, way: SceneFade) {
    let place = if context.living_scene.darkened { 2 } else { 0 };
    let change = context
        .scene_fades
        .get(place)
        .and_then(|fades| fades.get(way as usize))
        .copied()
        .unwrap_or_default();
    battle_gfx_restore_effect_colours(context);
    if context.field.half {
        return;
    }
    context.ordered_fade = MovingColours {
        kind: ColourMove::Darken as u8,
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

/// `BattleGfxFadeSceneOut`: starts the fade that darkens the place.
pub fn battle_gfx_fade_scene_out(context: &mut ScreenEffectContext<'_>) {
    order_scene_fade(context, SceneFade::Out);
}

/// `BattleGfxFadeSceneBack`: starts the fade that brings the colours back.
pub fn battle_gfx_fade_scene_back(context: &mut ScreenEffectContext<'_>) {
    order_scene_fade(context, SceneFade::Back);
}

fn place_has_layer_3(context: &ScreenEffectContext<'_>) -> bool {
    (context.field.main | context.field.sub) & SHOW_3 != 0
}

fn choose_form(context: &ScreenEffectContext<'_>, number: u8) -> u16 {
    if number != THREE_FORMS {
        return u16::from(number);
    }
    let targets = &context.script.action_show.targets;
    if targets.get(1).copied() == Some(WANTED) {
        0x88
    } else if targets.first().copied() == Some(WANTED) {
        0x89
    } else {
        0x8A
    }
}

fn clear_counts(context: &mut ScreenEffectContext<'_>) {
    context.waves.spiral_count = 0;
    context.effect.colour_count = 0;
    context.waves.layer_waves.fill(false);
    context.effect.band_half_height = 0;
    context.effect.band_side = 0;
    context.effect.bar_across = 0;
    context.effect.bar_upright = 0;
    context.line_waves.wave_count = 0;
    context.line_waves.wave_clock = 0;
}

fn take_layers(context: &mut ScreenEffectContext<'_>) {
    let number = context.effect.number;
    context.look.battle_look.layer_3_front = true;
    context.look.battle_look.window_main = CUT;
    context.look.battle_look.window_sub = CUT;
    context.host.load_effect_tiles(context.gfx, number);
    context.host.clear_effect_maps(context.gfx);
    context.host.load_effect_colours(context.gfx, context.screen_colours, context.shown_colours);
    context.effect.layers_taken = true;
}

/// `BattleGfxLoadScreenEffect`: gets an effect ready.
pub fn battle_gfx_load_screen_effect(
    context: &mut ScreenEffectContext<'_>,
    flow: &mut FlowChain,
    number: u8,
) -> Flow {
    const BEGINS: u16 = 0;
    const FADES: u16 = 1;
    const BARE: u16 = 2;
    const UNMIXED: u16 = 3;
    const TAKES: u16 = 4;
    let (mut at, keep) = flow.enter::<()>();
    let result = loop {
        match at {
            BEGINS => {
                context.effect.number = choose_form(context, number);
                clear_counts(context);
                let record = context
                    .records
                    .get(usize::from(context.effect.number))
                    .copied()
                    .unwrap_or_default();
                context.effect.colour_sets = record.colours;
                context.specials.colour_band_dimming = DIMMEST;
                if !battle_gfx_effect_uses_layers(context.effect.number) {
                    break flow_done();
                }
                if context.living_scene.darkened || place_has_layer_3(context) {
                    battle_gfx_fade_scene_out(context);
                }
                at = FADES;
            }
            FADES => {
                let darkened = context.living_scene.darkened;
                if (darkened || place_has_layer_3(context))
                    && battle_gfx_wait_frames(
                        context.host,
                        flow,
                        if darkened { FRAMES_LAST_BATTLE } else { FRAMES_DARK },
                    ) == Flow::Waits
                {
                    break Flow::Waits;
                }
                if context.living_scene.darkened {
                    context.look.battle_look.main &= !SHOW_2;
                } else {
                    context.look.battle_look.main = SHOW_1 | SHOW_2 | SHOW_SPRITES;
                }
                context.look.battle_look.window_main = 0;
                context.look.battle_look.window_sub = 0;
                at = BARE;
            }
            BARE => {
                if battle_gfx_wait_frame_with_menus(context.host, flow) == Flow::Waits {
                    break Flow::Waits;
                }
                crate::btlgfx::screen::look_take_tint(&mut context.look.battle_look, 0);
                crate::btlgfx::screen::look_take_control(&mut context.look.battle_look, 0);
                crate::btlgfx::screen::look_take_math(&mut context.look.battle_look, 0);
                at = UNMIXED;
            }
            UNMIXED => {
                if battle_gfx_wait_frame_with_menus(context.host, flow) == Flow::Waits {
                    break Flow::Waits;
                }
                at = TAKES;
            }
            TAKES => {
                take_layers(context);
                break flow_done();
            }
            _ => break flow_done(),
        }
    };
    flow.leave(at, keep, result)
}

/// `BattleGfxStartEffectScripts`: starts the one or two scripts of the effect
/// that is ready, with everything of theirs at its beginning.
pub fn battle_gfx_start_effect_scripts(context: &mut ScreenEffectContext<'_>) {
    let number = usize::from(context.effect.number);
    let record = context.records.get(number).copied().unwrap_or_default();
    context.scripts = [ScreenScript::default(); 2];
    for n in 0..2 {
        let script_number = record.scripts[n];
        if script_number != EFFECT_NONE {
            battle_gfx_start_screen_script(
                context.screen_script_code,
                context.screen_script_starts,
                usize::from(script_number),
                &mut context.gfx.scripts[n],
            );
        }
    }
}

/// `BattleGfxStartScreenEffect`: gets an action's effect ready.
pub fn battle_gfx_start_screen_effect(
    context: &mut ScreenEffectContext<'_>,
    flow: &mut FlowChain,
    number: u8,
) -> Flow {
    const BEGINS: u16 = 0;
    const LOADS: u16 = 1;
    let (mut at, keep) = flow.enter::<()>();
    let result = loop {
        match at {
            BEGINS => {
                context.effect.running = false;
                at = LOADS;
            }
            LOADS => {
                if battle_gfx_load_screen_effect(context, flow, number) == Flow::Waits {
                    break Flow::Waits;
                }
                battle_gfx_start_effect_scripts(context);
                break flow_done();
            }
            _ => break flow_done(),
        }
    };
    flow.leave(at, keep, result)
}

/// `BattleGfxPlayScreenEffect`, `BattleGfxWaitEffectEnd`: plays an effect
/// from its beginning to its end.
pub fn battle_gfx_play_screen_effect(
    context: &mut ScreenEffectContext<'_>,
    flow: &mut FlowChain,
    number: u8,
) -> Flow {
    const OTHER_RUNS: u16 = 0;
    const LOADS: u16 = 1;
    const FRAME: u16 = 2;
    const WORK: u16 = 3;
    let (mut at, keep) = flow.enter::<()>();
    let result = loop {
        match at {
            OTHER_RUNS => {
                if context.effect.running {
                    if battle_gfx_wait_frame_with_menus(context.host, flow) == Flow::Waits {
                        break Flow::Waits;
                    }
                    continue;
                }
                at = LOADS;
            }
            LOADS => {
                if battle_gfx_load_screen_effect(context, flow, number) == Flow::Waits {
                    break Flow::Waits;
                }
                battle_gfx_start_effect_scripts(context);
                context.effect.running = true;
                at = FRAME;
            }
            FRAME => {
                if battle_gfx_wait_frame_with_menus(context.host, flow) == Flow::Waits {
                    break Flow::Waits;
                }
                at = WORK;
            }
            WORK => {
                if context.host.screen_work(context.gfx, context.screen_colours, context.shown_colours, flow) == Flow::Waits {
                    break Flow::Waits;
                }
                if !context.effect.running {
                    break flow_done();
                }
                at = FRAME;
            }
            _ => break flow_done(),
        }
    };
    flow.leave(at, keep, result)
}

fn give_layers_back(context: &mut ScreenEffectContext<'_>) {
    context.effect.layers_taken = false;
    context.waves.scroll_way = SCROLL_PLACE;
}

fn give_layers_back_unseen(context: &mut ScreenEffectContext<'_>) {
    give_layers_back(context);
    context.look.battle_look.main &= !SHOW_3;
    context.look.battle_look.sub &= !SHOW_3;
}

fn forget_effect(context: &mut ScreenEffectContext<'_>) {
    context.effect.number = 0;
    context.effect.layers_to_restore = false;
    battle_gfx_restore_effect_colours(context);
}

/// `BattleGfxRestoreLayers`: brings the place back after an effect.
pub fn battle_gfx_restore_layers(
    context: &mut ScreenEffectContext<'_>,
    flow: &mut FlowChain,
) -> Flow {
    const BEGINS: u16 = 0;
    const FADES: u16 = 1;
    const SHOWN: u16 = 2;
    const LAST: u16 = 3;
    let (mut at, keep) = flow.enter::<()>();
    let result = loop {
        match at {
            BEGINS => {
                if context.gfx.figures.special_enemy.ends || context.effect.keeps_picture {
                    give_layers_back_unseen(context);
                    forget_effect(context);
                    at = LAST;
                    continue;
                }
                if battle_gfx_effect_uses_layers(context.effect.number)
                    && (context.living_scene.darkened || place_has_layer_3(context))
                {
                    battle_gfx_fade_scene_back(context);
                }
                at = FADES;
            }
            FADES => {
                if battle_gfx_wait_frame_with_menus(context.host, flow) == Flow::Waits {
                    break Flow::Waits;
                }
                give_layers_back(context);
                battle_gfx_set_layer_defaults(&mut context.gfx.look.battle_look, context.field);
                at = SHOWN;
            }
            SHOWN => {
                if battle_gfx_wait_frames(context.host, flow, FRAMES_BACK) == Flow::Waits {
                    break Flow::Waits;
                }
                forget_effect(context);
                at = LAST;
            }
            LAST => {
                if battle_gfx_wait_frame_with_menus(context.host, flow) == Flow::Waits {
                    break Flow::Waits;
                }
                break flow_done();
            }
            _ => break flow_done(),
        }
    };
    flow.leave(at, keep, result)
}

/// `BattleGfxScreenWork`: what the main program does for the screen between
/// two frames.
pub fn battle_gfx_screen_work(
    context: &mut ScreenEffectContext<'_>,
    flow: &mut FlowChain,
) -> Flow {
    const BEGINS: u16 = 0;
    const RESTORES: u16 = 1;
    const SCENE: u16 = 2;
    let (mut at, keep) = flow.enter::<()>();
    let result = loop {
        match at {
            BEGINS => {
                context.host.play_asked_sound(context.gfx);
                at = if context.effect.layers_to_restore && !context.script.action_show.playing {
                    RESTORES
                } else {
                    SCENE
                };
            }
            RESTORES => {
                if battle_gfx_restore_layers(context, flow) == Flow::Waits {
                    break Flow::Waits;
                }
                at = SCENE;
            }
            SCENE => {
                if context.living_scene.asked && !context.living_scene.loads {
                    let picture = context.living_scene.picture_wanted;
                    if context.host.load_scene(context.gfx, context.screen_colours, context.shown_colours, picture, flow) == Flow::Waits {
                        break Flow::Waits;
                    }
                    context.living_scene.asked = false;
                }
                break flow_done();
            }
            _ => break flow_done(),
        }
    };
    flow.leave(at, keep, result)
}

/// Keep the battle look alias visible to callers.
pub const LOOK_LAYER_3_FRONT: bool = true;
pub const _BATTLE_LOOK: Option<BattleLook> = None;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::btlgfx::battle_palettes::MOVING_COLOURS;
    use crate::data::tables::battle_gfx::{ColourChange, EffectRecord};
    use crate::data::tables::field::ColourMove;
    use crate::system::flow::FlowChain;
    use std::cell::RefCell;
    use std::rc::Rc;

    #[derive(Default)]
    struct Host {
        steps: usize,
        tiles: Vec<u16>,
        clears: usize,
        colours: usize,
        works: usize,
        sounds: usize,
        scenes: Vec<u8>,
    }

    struct SharedHost(Rc<RefCell<Host>>);

    impl MenuStepHost for SharedHost {
        fn menu_step(&mut self) {
            self.0.borrow_mut().steps += 1;
        }
    }

    impl ScreenEffectHost for SharedHost {
        fn load_effect_tiles(&mut self, _gfx: &mut BattleGfxState, number: u16) {
            self.0.borrow_mut().tiles.push(number);
        }
        fn clear_effect_maps(&mut self, _gfx: &mut BattleGfxState) {
            self.0.borrow_mut().clears += 1;
        }
        fn load_effect_colours(
            &mut self,
            _gfx: &mut BattleGfxState,
            _screen_colours: &mut [u16; 256],
            _shown_colours: &mut [u16; 256],
        ) {
            self.0.borrow_mut().colours += 1;
        }
        fn screen_work(
            &mut self,
            _gfx: &mut BattleGfxState,
            _screen_colours: &mut [u16; 256],
            _shown_colours: &mut [u16; 256],
            _flow: &mut FlowChain,
        ) -> Flow {
            self.0.borrow_mut().works += 1;
            Flow::Done
        }
        fn play_asked_sound(&mut self, _gfx: &mut BattleGfxState) {
            self.0.borrow_mut().sounds += 1;
        }
        fn load_scene(
            &mut self,
            _gfx: &mut BattleGfxState,
            _screen_colours: &mut [u16; 256],
            _shown_colours: &mut [u16; 256],
            picture: u8,
            _flow: &mut FlowChain,
        ) -> Flow {
            self.0.borrow_mut().scenes.push(picture);
            Flow::Done
        }
    }

    #[test]
    fn effect_start_take_layers_restore_and_work_flow() {
        let records = vec![EffectRecord {
            colours: [0, 0xFF],
            scripts: [0xFF, 0xFF],
            ..EffectRecord::default()
        }];
        let change = ColourChange::default();
        let fades = vec![[change, change]; 4];
        let code = [0u8; 4];
        let starts = [0u16; 2];
        let kept = [0u16; 8];
        let mut screen_colours = [0u16; 256];
        let mut shown_colours = [0u16; 256];
        let field = FieldScroll::default();
        let mut resources = crate::video::picture::VideoResources::new();
        let mut gfx = BattleGfxState::new(&mut resources);
        let shared = Rc::new(RefCell::new(Host::default()));
        let mut host = SharedHost(Rc::clone(&shared));
        let mut context = ScreenEffectContext {
            gfx: &mut gfx,
            field: &field,
            records: &records,
            scene_fades: &fades,
            screen_script_code: &code,
            screen_script_starts: &starts,
            kept_effect_colours: &kept,
            screen_colours: &mut screen_colours,
            shown_colours: &mut shown_colours,
            host: &mut host,
        };
        let mut flow = FlowChain::new();
        let mut frames = 0;
        while battle_gfx_start_screen_effect(&mut context, &mut flow, 0) == Flow::Waits
            && frames < 20
        {
            frames += 1;
        }
        assert!(frames >= 2);
        assert_eq!(context.effect.number, 0);
        assert!(context.effect.layers_taken);
        assert_eq!(shared.borrow().tiles, vec![0]);
        assert_eq!(shared.borrow().clears, 1);
        assert_eq!(shared.borrow().colours, 1);
        assert_eq!(context.specials.colour_band_dimming, DIMMEST);
        assert!(battle_gfx_effect_uses_layers(0));
        assert!(!battle_gfx_effect_uses_layers(0x86));
        assert!(!battle_gfx_effect_uses_layers(0x7C));
        context.effect.running = true;
        context.living_scene.asked = true;
        context.living_scene.picture_wanted = 3;
        let mut flow = FlowChain::new();
        assert_eq!(
            battle_gfx_screen_work(&mut context, &mut flow),
            Flow::Done
        );
        assert_eq!(shared.borrow().sounds, 1);
        assert_eq!(shared.borrow().scenes, vec![3]);
        assert!(!context.living_scene.asked);
        context.effect.layers_to_restore = true;
        let mut flow = FlowChain::new();
        let mut frames = 0;
        while battle_gfx_restore_layers(&mut context, &mut flow) == Flow::Waits && frames < 100 {
            frames += 1;
        }
        assert!(frames > 15);
        assert_eq!(context.effect.number, 0);
        assert!(!context.effect.layers_to_restore);
        assert!(context.look.battle_look.layer_3_front);
        let _ = (ColourMove::Darken, MOVING_COLOURS, LOOK_LAYER_3_FRONT, _BATTLE_LOOK);
    }
}
