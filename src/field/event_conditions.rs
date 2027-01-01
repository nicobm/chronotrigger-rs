//! `event_conditions.c`: event commands that go on or jump by whether an object
//! shows, stands well on screen, or by which buttons are held or pressed.

use crate::field::object_ahead::{object_column, object_row};
use crate::field::{
    event_byte, event_go_on, event_if, event_object_at, EventNext, FieldMap, FieldState,
};
use crate::input::pads::{
    Buttons, PadButtons, PadsState, BUTTON_A, BUTTON_B, BUTTON_L, BUTTON_R, BUTTON_X, BUTTON_Y,
    WORK_CONFIRM, WORK_DASH,
};
use crate::system::game::Game;

/// `SCRIPT_ASKS_ANY`: the touch controls are told that a script asks for any button.
pub const SCRIPT_ASKS_ANY: Buttons = 0x0001;
/// `SCRIPT_ASKS_CONFIRM`: the touch controls are told that confirm is wanted.
pub const SCRIPT_ASKS_CONFIRM: Buttons = 0x0002;
/// `SCRIPT_ASKS_DASH`: the touch controls are told that dash is wanted.
pub const SCRIPT_ASKS_DASH: Buttons = 0x0004;
/// `SCRIPT_ASKS_TO_SAVE`: the touch controls are told that saving is wanted.
pub const SCRIPT_ASKS_TO_SAVE: Buttons = 0x0008;

/// What the condition commands ask of the touch controls.
pub trait FieldTouchAsksHost {
    fn touch_script_asks(&mut self, place: u16, button: Buttons);
}

/// `EventIfShown`: event command $27.
#[must_use]
pub fn event_if_shown(state: &FieldState, at: u16) -> EventNext {
    let object = event_object_at(state, at.wrapping_add(1));
    let shown = state
        .field_objects
        .get(object)
        .is_some_and(|object| object.on_screen);
    event_if(state, shown, at.wrapping_add(2))
}

/// `EventIfOnScreen`: event command $28.
#[must_use]
pub fn event_if_on_screen(state: &FieldState, field_map: &FieldMap, at: u16) -> EventNext {
    const FIRST: u8 = 2;
    const COLUMNS_END: u8 = 14;
    const ROWS_END: u8 = 13;
    let object = event_object_at(state, at.wrapping_add(1));
    let Some(object) = state.field_objects.get(object) else {
        return event_if(state, false, at.wrapping_add(2));
    };
    let column = object_column(object).wrapping_sub(field_map.view_left() >> 1);
    let row = object_row(object).wrapping_sub(field_map.view_top() >> 1);
    event_if(
        state,
        (FIRST..COLUMNS_END).contains(&column) && (FIRST..ROWS_END).contains(&row),
        at.wrapping_add(2),
    )
}

/// `EventIfAnyButton`: event command $2D.
#[must_use]
pub fn event_if_any_button(
    state: &FieldState,
    game: &Game,
    buttons: &PadButtons,
    touch: &mut dyn FieldTouchAsksHost,
    at: u16,
) -> EventNext {
    touch.touch_script_asks(game.arrival.place, SCRIPT_ASKS_ANY);
    event_if(state, buttons.held != 0, at.wrapping_add(1))
}

/// `EventIfDashHeld`: event command $30.
#[must_use]
pub fn event_if_dash_held(
    state: &FieldState,
    game: &Game,
    buttons: &PadButtons,
    touch: &mut dyn FieldTouchAsksHost,
    at: u16,
) -> EventNext {
    touch.touch_script_asks(game.arrival.place, SCRIPT_ASKS_DASH);
    event_if(state, buttons.held & WORK_DASH != 0, at.wrapping_add(1))
}

fn confirm_wanted(state: &FieldState, at: u16) -> Buttons {
    const COMMAND_WINDOW: u8 = 0xC8;
    const WINDOW_SAVE: u8 = 0x40;
    let saves = event_byte(state, at.wrapping_add(2)) == COMMAND_WINDOW
        && event_byte(state, at.wrapping_add(3)) == WINDOW_SAVE;
    if saves {
        SCRIPT_ASKS_TO_SAVE
    } else {
        SCRIPT_ASKS_CONFIRM
    }
}

/// `EventIfConfirmHeld`: event command $31.
#[must_use]
pub fn event_if_confirm_held(
    state: &FieldState,
    game: &Game,
    buttons: &PadButtons,
    touch: &mut dyn FieldTouchAsksHost,
    at: u16,
) -> EventNext {
    touch.touch_script_asks(game.arrival.place, confirm_wanted(state, at));
    event_if(state, buttons.held & WORK_CONFIRM != 0, at.wrapping_add(1))
}

fn if_held(
    state: &FieldState,
    game: &Game,
    pads: &PadsState,
    touch: &mut dyn FieldTouchAsksHost,
    button: Buttons,
    at: u16,
) -> EventNext {
    touch.touch_script_asks(game.arrival.place, button);
    event_if(state, pads.pad_held(0) & button != 0, at.wrapping_add(1))
}

/// `EventIfAHeld`: event command $34.
#[must_use]
pub fn event_if_a_held(
    state: &FieldState,
    game: &Game,
    pads: &PadsState,
    touch: &mut dyn FieldTouchAsksHost,
    at: u16,
) -> EventNext {
    if_held(state, game, pads, touch, BUTTON_A, at)
}

/// `EventIfBHeld`: event command $35.
#[must_use]
pub fn event_if_b_held(
    state: &FieldState,
    game: &Game,
    pads: &PadsState,
    touch: &mut dyn FieldTouchAsksHost,
    at: u16,
) -> EventNext {
    if_held(state, game, pads, touch, BUTTON_B, at)
}

/// `EventIfXHeld`: event command $36.
#[must_use]
pub fn event_if_x_held(
    state: &FieldState,
    game: &Game,
    pads: &PadsState,
    touch: &mut dyn FieldTouchAsksHost,
    at: u16,
) -> EventNext {
    if_held(state, game, pads, touch, BUTTON_X, at)
}

/// `EventIfYHeld`: event command $37.
#[must_use]
pub fn event_if_y_held(
    state: &FieldState,
    game: &Game,
    pads: &PadsState,
    touch: &mut dyn FieldTouchAsksHost,
    at: u16,
) -> EventNext {
    if_held(state, game, pads, touch, BUTTON_Y, at)
}

/// `EventIfLHeld`: event command $38.
#[must_use]
pub fn event_if_l_held(
    state: &FieldState,
    game: &Game,
    pads: &PadsState,
    touch: &mut dyn FieldTouchAsksHost,
    at: u16,
) -> EventNext {
    if_held(state, game, pads, touch, BUTTON_L, at)
}

/// `EventIfRHeld`: event command $39.
#[must_use]
pub fn event_if_r_held(
    state: &FieldState,
    game: &Game,
    pads: &PadsState,
    touch: &mut dyn FieldTouchAsksHost,
    at: u16,
) -> EventNext {
    if_held(state, game, pads, touch, BUTTON_R, at)
}

fn take_press(pressed: &mut Buttons, button: Buttons) -> bool {
    let found = (*pressed & button) != 0;
    *pressed &= !button;
    found
}

/// `EventIfDashPressed`: event command $3B.
#[must_use]
pub fn event_if_dash_pressed(
    state: &mut FieldState,
    game: &Game,
    touch: &mut dyn FieldTouchAsksHost,
    at: u16,
) -> EventNext {
    touch.touch_script_asks(game.arrival.place, SCRIPT_ASKS_DASH);
    let found = take_press(&mut state.script_action_pressed, WORK_DASH);
    event_if(state, found, at.wrapping_add(1))
}

/// `EventIfConfirmPressed`: event command $3C.
#[must_use]
pub fn event_if_confirm_pressed(
    state: &mut FieldState,
    game: &Game,
    touch: &mut dyn FieldTouchAsksHost,
    at: u16,
) -> EventNext {
    touch.touch_script_asks(game.arrival.place, confirm_wanted(state, at));
    let found = take_press(&mut state.script_action_pressed, WORK_CONFIRM);
    event_if(state, found, at.wrapping_add(1))
}

fn if_pressed(
    state: &mut FieldState,
    game: &Game,
    touch: &mut dyn FieldTouchAsksHost,
    button: Buttons,
    at: u16,
) -> EventNext {
    touch.touch_script_asks(game.arrival.place, button);
    let found = take_press(&mut state.script_pad_pressed, button);
    event_if(state, found, at.wrapping_add(1))
}

/// `EventIfAPressed`: event command $3F.
#[must_use]
pub fn event_if_a_pressed(
    state: &mut FieldState,
    game: &Game,
    touch: &mut dyn FieldTouchAsksHost,
    at: u16,
) -> EventNext {
    if_pressed(state, game, touch, BUTTON_A, at)
}

/// `EventIfBPressed`: event command $40.
#[must_use]
pub fn event_if_b_pressed(
    state: &mut FieldState,
    game: &Game,
    touch: &mut dyn FieldTouchAsksHost,
    at: u16,
) -> EventNext {
    if_pressed(state, game, touch, BUTTON_B, at)
}

/// `EventIfXPressed`: event command $41.
#[must_use]
pub fn event_if_x_pressed(
    state: &mut FieldState,
    game: &Game,
    touch: &mut dyn FieldTouchAsksHost,
    at: u16,
) -> EventNext {
    if_pressed(state, game, touch, BUTTON_X, at)
}

/// `EventIfYPressed`: event command $42.
#[must_use]
pub fn event_if_y_pressed(
    state: &mut FieldState,
    game: &Game,
    touch: &mut dyn FieldTouchAsksHost,
    at: u16,
) -> EventNext {
    if_pressed(state, game, touch, BUTTON_Y, at)
}

/// `EventIfLPressed`: event command $43.
#[must_use]
pub fn event_if_l_pressed(
    state: &mut FieldState,
    game: &Game,
    touch: &mut dyn FieldTouchAsksHost,
    at: u16,
) -> EventNext {
    if_pressed(state, game, touch, BUTTON_L, at)
}

/// `EventIfRPressed`: event command $44.
#[must_use]
pub fn event_if_r_pressed(
    state: &mut FieldState,
    game: &Game,
    touch: &mut dyn FieldTouchAsksHost,
    at: u16,
) -> EventNext {
    if_pressed(state, game, touch, BUTTON_R, at)
}

const _: () = {
    let _ = event_go_on;
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::field::{FieldObject, FieldState, MapLayer};

    struct Touch {
        asks: Vec<(u16, Buttons)>,
    }
    impl FieldTouchAsksHost for Touch {
        fn touch_script_asks(&mut self, place: u16, button: Buttons) {
            self.asks.push((place, button));
        }
    }

    #[test]
    fn conditions_check_screen_and_buttons() {
        let mut state = FieldState::default();
        let mut game = Game::default();
        let mut touch = Touch { asks: Vec::new() };
        state.field_objects[0] = FieldObject {
            on_screen: true,
            x: 0x0200,
            y: 0x0200,
            ..FieldObject::default()
        };
        state.script_data[1] = 0;
        state.script_data[2] = 0;
        assert!(event_if_shown(&state, 0).more);
        let mut map = FieldMap::default();
        map.layers[0] = MapLayer {
            x: 3 << 3,
            y: 3 << 3,
            ..MapLayer::default()
        };
        let next = event_if_on_screen(&state, &map, 0);
        assert!(next.more);
        let buttons = PadButtons {
            held: WORK_DASH | BUTTON_A,
            ..PadButtons::default()
        };
        assert!(event_if_any_button(&state, &game, &buttons, &mut touch, 0).more);
        assert!(event_if_dash_held(&state, &game, &buttons, &mut touch, 0).more);
        assert!(event_if_confirm_held(&state, &game, &buttons, &mut touch, 0).more);
        let pads = PadsState::default();
        let next = event_if_a_held(&state, &game, &pads, &mut touch, 0);
        assert!(next.more);
        assert_eq!(next.at, 1);
        game.arrival.place = 7;
        state.script_action_pressed = WORK_CONFIRM;
        state.script_data[2] = 0xC8;
        state.script_data[3] = 0x40;
        assert!(event_if_confirm_pressed(&mut state, &game, &mut touch, 0).more);
        assert_eq!(state.script_action_pressed, 0);
        assert_eq!(touch.asks.last().copied(), Some((7, SCRIPT_ASKS_TO_SAVE)));
        state.script_pad_pressed = BUTTON_A;
        assert!(event_if_a_pressed(&mut state, &game, &mut touch, 0).more);
        assert_eq!(state.script_pad_pressed, 0);
        assert_eq!(touch.asks[0], (0, SCRIPT_ASKS_ANY));
    }
}
