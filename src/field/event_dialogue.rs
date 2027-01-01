//! `event_dialogue.c`: event commands that show a text in the dialogue
//! window, with or without a choice of answers, and wait for it.

use crate::field::{
    event_byte, event_go_on, event_low_byte, event_stop, EventNext, FieldState,
    CHOICE_NONE, CHOICE_WANTED, DIALOGUE_BOTTOM, DIALOGUE_BY_GAME, DIALOGUE_TOP, NO_DIALOGUE_LIST,
};

/// What starting the dialogue window asks of the dialogue module.
pub trait FieldDialogueHost {
    fn field_dialogue_start(
        &mut self,
        state: &mut FieldState,
        text: u8,
        own_text: bool,
        place: u8,
    );
}

/// `EventSetText`: says which list the place's texts are in.
pub fn event_set_text(state: &mut FieldState, at: u16) -> EventNext {
    state.dialogue.list = event_byte(state, at.wrapping_add(1));
    event_go_on(at.wrapping_add(4))
}

fn window_is_free(state: &FieldState) -> bool {
    state.dialogue.list != NO_DIALOGUE_LIST && state.dialogue.step == 0
}

fn show_text(
    state: &mut FieldState,
    host: &mut dyn FieldDialogueHost,
    at: u16,
    place: u8,
) -> EventNext {
    if !window_is_free(state) {
        return event_stop(at);
    }
    let current = usize::from(state.current_object);
    let Some(object) = state.field_objects.get_mut(current) else {
        return event_stop(at);
    };
    if object.text_shown {
        object.text_shown = false;
        return event_go_on(at.wrapping_add(2));
    }
    object.text_shown = true;
    let text = event_byte(state, at.wrapping_add(1));
    host.field_dialogue_start(state, text, false, place);
    event_stop(at)
}

/// `EventShowText`: shows a text in the window.
pub fn event_show_text(
    state: &mut FieldState,
    host: &mut dyn FieldDialogueHost,
    at: u16,
) -> EventNext {
    show_text(state, host, at, DIALOGUE_BY_GAME)
}

/// `EventShowTextTop`: shows a text at the top of the screen.
pub fn event_show_text_top(
    state: &mut FieldState,
    host: &mut dyn FieldDialogueHost,
    at: u16,
) -> EventNext {
    show_text(state, host, at, DIALOGUE_TOP)
}

/// `EventShowTextBottom`: shows a text at the bottom of the screen.
pub fn event_show_text_bottom(
    state: &mut FieldState,
    host: &mut dyn FieldDialogueHost,
    at: u16,
) -> EventNext {
    show_text(state, host, at, DIALOGUE_BOTTOM)
}

fn ask(
    state: &mut FieldState,
    host: &mut dyn FieldDialogueHost,
    at: u16,
    place: u8,
) -> EventNext {
    if !window_is_free(state) {
        return event_stop(at);
    }
    let lines = event_byte(state, at.wrapping_add(2));
    let current = usize::from(state.current_object);
    let Some(object) = state.field_objects.get_mut(current) else {
        return event_stop(at);
    };
    if object.text_shown {
        object.text_shown = false;
        let answer = state.dialogue.answer;
        event_low_byte(&mut object.result, answer);
        state.dialogue.choice = CHOICE_NONE;
        return event_go_on(at.wrapping_add(3));
    }
    object.text_shown = true;
    state.dialogue.last_line = lines & 3;
    state.dialogue.first_line = (lines >> 2) & 3;
    state.dialogue.choice = CHOICE_WANTED;
    let text = event_byte(state, at.wrapping_add(1));
    host.field_dialogue_start(state, text, false, place);
    event_stop(at)
}

/// `EventAsk`: shows a text with a choice of answers.
pub fn event_ask(
    state: &mut FieldState,
    host: &mut dyn FieldDialogueHost,
    at: u16,
) -> EventNext {
    ask(state, host, at, DIALOGUE_BY_GAME)
}

/// `EventAskTop`: the same in the window at the top.
pub fn event_ask_top(
    state: &mut FieldState,
    host: &mut dyn FieldDialogueHost,
    at: u16,
) -> EventNext {
    ask(state, host, at, DIALOGUE_TOP)
}

/// `EventAskBottom`: the same in the window at the bottom.
pub fn event_ask_bottom(
    state: &mut FieldState,
    host: &mut dyn FieldDialogueHost,
    at: u16,
) -> EventNext {
    ask(state, host, at, DIALOGUE_BOTTOM)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::field::{FieldState, CHOICE_OPEN};

    struct Host {
        starts: Vec<(u8, bool, u8)>,
    }
    impl FieldDialogueHost for Host {
        fn field_dialogue_start(
            &mut self,
            _state: &mut FieldState,
            text: u8,
            own_text: bool,
            place: u8,
        ) {
            self.starts.push((text, own_text, place));
        }
    }

    #[test]
    fn text_and_ask_start_then_continue_after_reading() {
        let mut state = FieldState::default();
        let mut host = Host { starts: Vec::new() };
        state.dialogue.list = 0;
        state.script_data[11] = 12;
        state.script_data[1] = 12;
        state.script_data[2] = 0x15;
        let next = event_set_text(&mut state, 0);
        assert_eq!(next.at, 4);
        assert_eq!(state.dialogue.list, 12);
        state.dialogue.list = 0;
        state.dialogue.step = 0;
        let next = event_show_text(&mut state, &mut host, 10);
        assert!(!next.more);
        assert_eq!(host.starts[0], (12, false, DIALOGUE_BY_GAME));
        let next = event_show_text(&mut state, &mut host, 10);
        assert!(next.more);
        assert_eq!(next.at, 12);
        state.dialogue.step = 1;
        assert!(!event_show_text_bottom(&mut state, &mut host, 10).more);
        state.dialogue.step = 0;
        let next = event_ask(&mut state, &mut host, 0);
        assert!(!next.more);
        assert_eq!(state.dialogue.last_line, 1);
        assert_eq!(state.dialogue.first_line, 1);
        assert_eq!(state.dialogue.choice, CHOICE_WANTED);
        state.dialogue.answer = 2;
        state.dialogue.choice = CHOICE_OPEN;
        let next = event_ask(&mut state, &mut host, 0);
        assert!(next.more);
        assert_eq!(next.at, 3);
        assert_eq!(state.field_objects[0].result & 0xFF, 2);
        assert_eq!(state.dialogue.choice, CHOICE_NONE);
    }
}
