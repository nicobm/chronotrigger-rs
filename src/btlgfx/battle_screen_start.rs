//! `battle_screen_start.c`: the battle's screen as it begins: how the place
//! is shown, no effect and no message, and the colours to go back to.

use crate::btlgfx::battle_palettes::{
    battle_gfx_note_palette_states, MovingColours, MOVING_COLOURS, PLACE_COLOUR_RECORDS,
    SPRITE_COLOURS,
};
use crate::btlgfx::battle_state::{
    LAYOUT_LEAVING, SCENE_KEEPS_COLOUR_MOVES, SCENE_LIVING, SETUP_SHOW,
    STAGE_SETTING_UP,
};
use crate::btlgfx::menus::{BattleMessages, HELP_NONE};
use crate::btlgfx::screen::{
    edge_nothing, edge_whole, window_straight, BattleScreen, BattleWindows, EffectState,
    LivingScene, ScreenLookState,
};
use crate::btlgfx::scroll_tables::{battle_gfx_set_layer_defaults, FieldScroll};
use crate::data::tables::field::ColourMove;
use crate::system::game::BattleRequest;
use crate::video::lines::LINES_LAST;
use crate::video::lines::LINES_FIRST;

const PACE: u8 = 7;
const FIRST_SHOWN: u8 = 8;
const WITHOUT_LAYER_2: u8 = 0xFD;
const EFFECT_NONE: u8 = 0xFF;
const MAP_NONE: u8 = 0xFF;
const EFFECT_COLOURS_FIRST: usize = 24;
const EFFECT_COLOURS: usize = 8;
const SCENE_SET_COLOURS: usize = 14;

/// What starting the screen asks of the message band and the field music.
pub trait ScreenStartHost {
    fn clear_message(&mut self);
    fn field_battle_music(&mut self, request: &BattleRequest);
}

/// The state and tables that starting the battle's screen needs.
pub struct ScreenStartContext<'a> {
    pub look: &'a mut ScreenLookState,
    pub field: &'a FieldScroll,
    pub screen: &'a mut BattleScreen,
    pub living_scene: &'a mut LivingScene,
    pub windows: &'a mut BattleWindows,
    pub effect: &'a mut EffectState,
    pub moving_colours: &'a mut [MovingColours; MOVING_COLOURS],
    pub kept_colour_kinds: &'a mut [u8; PLACE_COLOUR_RECORDS],
    pub kept_effect_colours: &'a mut [u16; EFFECT_COLOURS],
    pub screen_colours: &'a [u16; 256],
    pub message_band: &'a mut BattleMessages,
    pub scene_colour_sets: &'a [[u16; SCENE_SET_COLOURS]],
    pub request: &'a BattleRequest,
    pub host: &'a mut dyn ScreenStartHost,
}

/// The place's moving colours in the sprites' half would run through the
/// battle's own sprites.
fn stop_sprite_colours(context: &mut ScreenStartContext<'_>) {
    if context.request.scene_marks & SCENE_KEEPS_COLOUR_MOVES != 0 {
        return;
    }
    for n in 0..PLACE_COLOUR_RECORDS {
        if let Some(moving) = context.moving_colours.get_mut(n)
            && usize::from(moving.first) >= SPRITE_COLOURS
        {
            moving.kind = ColourMove::Rest as u8;
        }
    }
}

/// `BattleGfxFindSceneStep`: finds how far the running colours have come
/// where the battle begins.
fn find_scene_step(context: &mut ScreenStartContext<'_>) {
    context.living_scene.count = 0;
    let first = 5 * 16 + 1;
    let wanted = context
        .scene_colour_sets
        .first()
        .and_then(|set| set.first())
        .copied()
        .unwrap_or(0);
    for step in 0..SCENE_SET_COLOURS {
        if context
            .screen_colours
            .get(first + step)
            .copied()
            == Some(wanted)
        {
            context.living_scene.count = step as u8;
            return;
        }
    }
}

/// `BattleGfxSceneStart`: behind the last battle layer 2 lives by itself,
/// and no effect can switch it on.
fn start_living_scene(context: &mut ScreenStartContext<'_>) {
    context.living_scene.darkened = context.request.scene_marks & SCENE_LIVING != 0;
    context.living_scene.own_colour_changes =
        context.request.scene_marks & SCENE_KEEPS_COLOUR_MOVES != 0;
    context.living_scene.shown = FIRST_SHOWN;
    find_scene_step(context);
    context.living_scene.pace = PACE;
    context.look.look_layers_allowed = if context.living_scene.darkened {
        WITHOUT_LAYER_2
    } else {
        0xFF
    };
}

/// No shape is open, nothing is cut beside the battle's own windows, and no
/// map or colours of an effect are there.
fn close_shapes(context: &mut ScreenStartContext<'_>) {
    for window in 0..2 {
        context.look.battle_look.rest[window] = edge_whole();
        for line in LINES_FIRST..=LINES_LAST {
            if let Some(row) = context.windows.window_row_mut(window, line) {
                *row = window_straight(edge_nothing());
            }
        }
    }
    context.effect.shown_map = [MAP_NONE; 4];
    context.effect.colour_sets = [EFFECT_NONE; 2];
}

/// `BattleGfxStartScreen`: sets the battle's screen up.
pub fn battle_gfx_start_screen(context: &mut ScreenStartContext<'_>) {
    battle_gfx_set_layer_defaults(&mut context.look.battle_look, context.field);
    context.screen.windows_low = context.screen.windows_low_wanted;
    context.screen.stage = STAGE_SETTING_UP;
    context.screen.layout = LAYOUT_LEAVING;
    context.screen.demo = context.request.setup & SETUP_SHOW != 0;
    start_living_scene(context);
    stop_sprite_colours(context);
    close_shapes(context);
    battle_gfx_note_palette_states(context.moving_colours, context.kept_colour_kinds);
    for (n, slot) in context.kept_effect_colours.iter_mut().enumerate() {
        *slot = context
            .screen_colours
            .get(EFFECT_COLOURS_FIRST + n)
            .copied()
            .unwrap_or(0);
    }
    context.message_band.speech_line = HELP_NONE;
    context.message_band.subject = HELP_NONE;
    context.host.clear_message();
    context.host.field_battle_music(context.request);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::btlgfx::battle_state::STAGE_SETTING_UP;
    use std::cell::RefCell;
    use std::rc::Rc;

    #[derive(Default)]
    struct Host {
        cleared: usize,
        music: usize,
    }

    struct SharedHost(Rc<RefCell<Host>>);

    impl ScreenStartHost for SharedHost {
        fn clear_message(&mut self) {
            self.0.borrow_mut().cleared += 1;
        }
        fn field_battle_music(&mut self, _request: &BattleRequest) {
            self.0.borrow_mut().music += 1;
        }
    }

    #[test]
    fn screen_start_sets_defaults_living_scene_and_shapes() {
        let mut look = ScreenLookState::default();
        let field = FieldScroll {
            main: 0x13,
            sub: 0,
            mixing_layers: 3,
            ..FieldScroll::default()
        };
        let mut screen = BattleScreen {
            windows_low_wanted: true,
            ..BattleScreen::default()
        };
        let mut living_scene = LivingScene::default();
        let mut windows = BattleWindows::default();
        let mut effect = EffectState::default();
        let mut moving = [MovingColours::default(); MOVING_COLOURS];
        moving[0].first = 200;
        moving[0].kind = 5;
        let mut kept_kinds = [0u8; PLACE_COLOUR_RECORDS];
        let mut kept_effect = [0u16; EFFECT_COLOURS];
        let mut screen_colours = [0u16; 256];
        screen_colours[24] = 77;
        screen_colours[5 * 16 + 1 + 3] = 0x1234;
        let mut message = BattleMessages::default();
        let sets = vec![[0x1234u16; SCENE_SET_COLOURS]];
        let request = BattleRequest {
            scene_marks: SCENE_LIVING | SCENE_KEEPS_COLOUR_MOVES,
            setup: SETUP_SHOW,
            ..BattleRequest::default()
        };
        let shared = Rc::new(RefCell::new(Host::default()));
        let mut host = SharedHost(Rc::clone(&shared));
        let mut context = ScreenStartContext {
            look: &mut look,
            field: &field,
            screen: &mut screen,
            living_scene: &mut living_scene,
            windows: &mut windows,
            effect: &mut effect,
            moving_colours: &mut moving,
            kept_colour_kinds: &mut kept_kinds,
            kept_effect_colours: &mut kept_effect,
            screen_colours: &screen_colours,
            message_band: &mut message,
            scene_colour_sets: &sets,
            request: &request,
            host: &mut host,
        };
        battle_gfx_start_screen(&mut context);
        assert_eq!(context.screen.stage, STAGE_SETTING_UP);
        assert_eq!(context.screen.layout, LAYOUT_LEAVING);
        assert!(context.screen.windows_low);
        assert!(context.screen.demo);
        assert_eq!(context.living_scene.count, 3);
        assert_eq!(context.living_scene.pace, PACE);
        assert_eq!(context.look.look_layers_allowed, WITHOUT_LAYER_2);
        assert_eq!(context.look.battle_look.main, 0x13);
        assert_eq!(context.look.battle_look.brightness, 15);
        assert_eq!(context.effect.shown_map, [MAP_NONE; 4]);
        assert_eq!(context.effect.colour_sets, [EFFECT_NONE; 2]);
        assert_eq!(context.kept_effect_colours[0], 77);
        assert_eq!(context.message_band.subject, HELP_NONE);
        assert_eq!(shared.borrow().cleared, 1);
        assert_eq!(shared.borrow().music, 1);
        assert_eq!(context.moving_colours[0].kind, 5);
    }
}
