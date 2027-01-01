//! `dialogue_window.c`: the course of the dialogue window: opening, writing,
//! waiting, next page, choosing and closing.

use crate::data::format::BlockSet;
use crate::data::tables::field::DIALOGUE_LISTS;
#[cfg(feature = "touch")]
use crate::data::tables::touch_texts::{TextList, TouchTexts};
use crate::field::field_video::{
    FIELD_OVER_LETTERS, FieldVideo,
};
use crate::field::tile_graphics_load::window_clear_letters;
use crate::field::{
    Dialogue, FieldState, CHOICE_MADE, CHOICE_OPEN, CHOICE_WANTED, DIALOGUE_BOTTOM,
    DIALOGUE_BY_GAME, DIALOGUE_LINES, DIALOGUE_NEXT_PAGE, DIALOGUE_NONE, DIALOGUE_OPENS,
    DIALOGUE_ROLLS_UP,
    DIALOGUE_TOP, DIALOGUE_UNROLLS, DIALOGUE_WAITS, DIALOGUE_WRITES, DIALOGUE_OPEN_LINES,
    FIELD_OBJECTS, FOR_THE_BUTTON, NO_HAND,
};
use crate::input::pads::{Buttons, BUTTON_DOWN, BUTTON_UP, PadButtons, WORK_CONFIRM};
use crate::system::types::LanguageState;
use crate::video::picture::{VideoResources, SCREEN_COLUMNS};
use crate::world::text::{
    TEXT_MARGIN_WINDOW, TextCanvas, TextStop, TextWriter, text_canvas_clear, text_new_line,
    text_new_page, text_start, text_step,
};
use crate::world::tables::TextData;
use crate::world::TouchChoice;
use crate::system::game::Game;

const LAST_LINE: u8 = (DIALOGUE_LINES - 1) as u8;
const UNROLLED_A_FRAME: i32 = 4;

/// The tables and settings that the dialogue window reads.
pub struct DialogueWindowTables<'a, 't> {
    pub dialogue_texts: &'a [BlockSet<'t>],
    pub chest_texts: &'a BlockSet<'t>,
    #[cfg(feature = "touch")]
    pub touch_texts: &'a TouchTexts,
    pub text_data: &'a TextData<'t>,
    pub language: LanguageState,
    pub touch_shows: bool,
}

fn move_hand(state: &mut FieldState, way: i32) {
    let mut line = i32::from(state.dialogue.hand_line) + way;
    if line > i32::from(state.dialogue.last_line) {
        line = i32::from(state.dialogue.first_line);
    } else if line < i32::from(state.dialogue.first_line) {
        line = i32::from(state.dialogue.last_line);
    }
    state.dialogue.hand_line = line as u8;
}

fn touch_moves_hand(state: &mut FieldState, touch: TouchChoice) -> bool {
    let answers = i32::from(state.dialogue.last_line)
        - i32::from(state.dialogue.first_line)
        + 1;
    let taken = touch.number != state.touches_seen
        && i32::from(touch.taken) >= 0
        && i32::from(touch.taken) < answers;
    state.touches_seen = touch.number;
    if taken {
        state.dialogue.hand_line =
            (i32::from(state.dialogue.first_line) + i32::from(touch.taken)) as u8;
    } else if i32::from(touch.on) >= 0 && i32::from(touch.on) < answers {
        state.dialogue.hand_line =
            (i32::from(state.dialogue.first_line) + i32::from(touch.on)) as u8;
    }
    taken
}

fn choose(state: &mut FieldState, buttons: &PadButtons, touch: TouchChoice) {
    if touch_moves_hand(state, touch) {
        state.dialogue.choice = CHOICE_MADE;
    } else if state.pad_pressed & BUTTON_DOWN != 0 {
        move_hand(state, 1);
    } else if state.pad_pressed & BUTTON_UP != 0 {
        move_hand(state, -1);
    } else if buttons.held & WORK_CONFIRM != 0 {
        state.dialogue.choice = CHOICE_MADE;
    }
}

/// `FieldMoveChoice`: moves the hand of a choice and takes the answer.
pub fn field_move_choice(
    state: &mut FieldState,
    buttons: &PadButtons,
    touch: TouchChoice,
) {
    if state.dialogue.choice == CHOICE_OPEN {
        choose(state, buttons, touch);
        return;
    }
    if state.dialogue.choice == CHOICE_MADE
        && state.dialogue.hand_line < DIALOGUE_LINES as u8
    {
        state.dialogue.answer = state.dialogue.hand_line;
        state.dialogue.hand_line = NO_HAND;
    }
    if buttons.pressed & WORK_CONFIRM != 0 {
        state.dialogue.wait = 0;
    }
}

fn aim_at_line(state: &mut FieldState, video: &FieldVideo) {
    let line = state.dialogue.line as u32;
    state.dialogue.writer.canvas = TextCanvas {
        tiles: Some(video.over_tiles),
        first: (FIELD_OVER_LETTERS + 2 * SCREEN_COLUMNS as u32 * line) as u16,
        row_apart: SCREEN_COLUMNS as u16,
        columns: SCREEN_COLUMNS as u8,
    };
}

fn start_text_from_bytes(writer: &mut TextWriter, bytes: &[u8], number: u16) {
    writer.number = number;
    writer.at = 0;
    writer.dots = if writer.margin == TEXT_MARGIN_WINDOW {
        8
    } else {
        0
    };
    writer.stop = TextStop::Begins;
    writer.pause = 0;
    writer.letters_in_line = 0;
    writer.inserts_used = 0;
    writer.word_letters = 0;
    writer.word_at = 0;
    writer.text_bytes = bytes.to_vec();
}

fn start_text(
    state: &mut FieldState,
    video: &FieldVideo,
    tables: &DialogueWindowTables<'_, '_>,
) {
    #[cfg(feature = "touch")]
    let mut number = u16::from(state.dialogue.text);
    #[cfg(not(feature = "touch"))]
    let number = u16::from(state.dialogue.text);
    let list = usize::from(state.dialogue.list) % DIALOGUE_LISTS;
    #[cfg(feature = "touch")]
    let touch = if state.dialogue.own_text {
        None
    } else {
        tables.touch_texts.touch_text(
            TextList::Dialogue(list),
            &mut number,
            tables.touch_shows,
        )
    };
    #[cfg(not(feature = "touch"))]
    let touch: Option<&[u8]> = None;
    aim_at_line(state, video);
    state.dialogue.writer.margin = TEXT_MARGIN_WINDOW;
    state.dialogue.writer.letters_a_step = 1;
    if let Some(bytes) = touch {
        start_text_from_bytes(&mut state.dialogue.writer, bytes, number);
    } else {
        let texts = if state.dialogue.own_text {
            tables.chest_texts
        } else {
            tables
                .dialogue_texts
                .get(list)
                .unwrap_or(tables.chest_texts)
        };
        text_start(&mut state.dialogue.writer, texts, number);
    }
}

fn start_line(
    state: &mut FieldState,
    video: &FieldVideo,
    resources: &mut VideoResources,
    line: u8,
) {
    state.dialogue.line = line;
    aim_at_line(state, video);
    text_canvas_clear(&state.dialogue.writer.canvas, resources);
}

fn obey_stop(state: &mut FieldState) {
    const FRAMES_A_UNIT: u16 = 15;
    let writer = &state.dialogue.writer;
    match writer.stop {
        TextStop::Over
        | TextStop::PageWaits
        | TextStop::PageWaitsIndented
        | TextStop::LineWaits
        | TextStop::LineWaitsIndented => {
            state.dialogue.wait = FOR_THE_BUTTON;
            state.dialogue.step = DIALOGUE_WAITS;
        }
        TextStop::PageEnds | TextStop::PageEndsIndented => {
            state.dialogue.step = DIALOGUE_WAITS;
        }
        TextStop::Pause => {
            if writer.pause != 0 {
                state.dialogue.wait = u16::from(writer.pause) * FRAMES_A_UNIT;
            }
            state.dialogue.step = DIALOGUE_WAITS;
        }
        TextStop::LineEnds | TextStop::LineEndsIndented
            if state.dialogue.line == LAST_LINE =>
        {
            state.dialogue.step = DIALOGUE_WAITS;
        }
        _ => {}
    }
}

fn write_text(
    state: &mut FieldState,
    game: &Game,
    video: &FieldVideo,
    resources: &mut VideoResources,
    tables: &DialogueWindowTables<'_, '_>,
) {
    let stop = state.dialogue.writer.stop;
    if stop == TextStop::Over || (stop == TextStop::Pause && state.dialogue.writer.pause == 0) {
        return;
    }
    if text_new_page(stop) {
        start_line(state, video, resources, 0);
    } else if text_new_line(stop) {
        let line = if state.dialogue.line == LAST_LINE {
            0
        } else {
            state.dialogue.line + 1
        };
        start_line(state, video, resources, line);
    }
    text_step(
        &mut state.dialogue.writer,
        tables.text_data,
        game,
        tables.language,
        resources,
    );
    obey_stop(state);
}

fn go_on_after_wait(state: &mut FieldState) {
    let stop = state.dialogue.writer.stop;
    if text_new_page(stop) {
        state.dialogue.step = DIALOGUE_NEXT_PAGE;
    } else if text_new_line(stop) {
        state.dialogue.step = if state.dialogue.line == LAST_LINE {
            DIALOGUE_NEXT_PAGE
        } else {
            DIALOGUE_WRITES
        };
    } else if stop == TextStop::Pause && state.dialogue.writer.pause != 0 {
        state.dialogue.step = DIALOGUE_WRITES;
    } else {
        state.dialogue.step = DIALOGUE_ROLLS_UP;
    }
}

fn wait_with_text(state: &mut FieldState, touch: TouchChoice) {
    if state.dialogue.choice == CHOICE_OPEN {
        return;
    }
    if state.dialogue.choice == CHOICE_WANTED && state.dialogue.writer.stop == TextStop::Over {
        state.dialogue.hand_line = state.dialogue.first_line;
        state.dialogue.choice = CHOICE_OPEN;
        state.touches_seen = touch.number;
        return;
    }
    if state.dialogue.choice == CHOICE_MADE || state.dialogue.wait == 0 {
        go_on_after_wait(state);
    } else if state.dialogue.wait != FOR_THE_BUTTON {
        state.dialogue.wait = state.dialogue.wait.wrapping_sub(1);
    }
}

fn place_window(
    state: &mut FieldState,
    video: &FieldVideo,
    tables: &DialogueWindowTables<'_, '_>,
) {
    const LOWER_HALF: i16 = 0x80;
    state.dialogue.place = state.dialogue.place_wanted;
    if state.dialogue.place == DIALOGUE_BY_GAME {
        let speaker = if usize::from(state.dialogue.speaker) < FIELD_OBJECTS {
            state
                .field_objects
                .get(usize::from(state.dialogue.speaker))
        } else {
            None
        };
        state.dialogue.place = if speaker.is_some_and(|speaker| speaker.seen_y & LOWER_HALF != 0)
        {
            DIALOGUE_TOP
        } else {
            DIALOGUE_BOTTOM
        };
    }
    state.dialogue.open_lines = 0;
    state.dialogue.line = 0;
    start_text(state, video, tables);
}

fn unroll(state: &mut FieldState) -> bool {
    let lines = i32::from(state.dialogue.open_lines) + UNROLLED_A_FRAME;
    state.dialogue.open_lines = if lines < DIALOGUE_OPEN_LINES {
        lines as u8
    } else {
        DIALOGUE_OPEN_LINES as u8
    };
    i32::from(state.dialogue.open_lines) == DIALOGUE_OPEN_LINES
}

fn roll_up(state: &mut FieldState) -> bool {
    if i32::from(state.dialogue.open_lines) < UNROLLED_A_FRAME {
        return false;
    }
    state.dialogue.open_lines -= UNROLLED_A_FRAME as u8;
    true
}

fn close_window(state: &mut FieldState) {
    state.dialogue.step = DIALOGUE_NONE;
    state.dialogue.place = 0;
    state.dialogue.open_lines = 0;
    state.dialogue.own_text = false;
}

/// `FieldRunTextWindow`: one frame of the dialogue window.
#[allow(clippy::collapsible_match)]
pub fn field_run_text_window(
    state: &mut FieldState,
    game: &Game,
    video: &FieldVideo,
    resources: &mut VideoResources,
    tables: &DialogueWindowTables<'_, '_>,
    touch: TouchChoice,
) {
    match state.dialogue.step {
        DIALOGUE_NONE => {}
        DIALOGUE_OPENS => {
            window_clear_letters(video, resources);
            state.dialogue.step = DIALOGUE_UNROLLS;
        }
        DIALOGUE_UNROLLS => {
            if !state.dialogue.is_open() {
                place_window(state, video, tables);
            } else if unroll(state) {
                state.dialogue.step = DIALOGUE_WRITES;
                write_text(state, game, video, resources, tables);
            }
        }
        DIALOGUE_WRITES => write_text(state, game, video, resources, tables),
        DIALOGUE_WAITS => wait_with_text(state, touch),
        DIALOGUE_NEXT_PAGE => {
            window_clear_letters(video, resources);
            state.dialogue.line = LAST_LINE;
            state.dialogue.step = DIALOGUE_WRITES;
        }
        DIALOGUE_ROLLS_UP => {
            if !roll_up(state) {
                close_window(state);
            }
        }
        _ => {}
    }
}

/// `FieldDialogueStart`: opens a text for the object whose turn it is.
pub fn field_dialogue_start(
    state: &mut FieldState,
    text: u8,
    own_text: bool,
    place: u8,
) {
    state.dialogue.text = text;
    state.dialogue.own_text = own_text;
    state.dialogue.place_wanted = place;
    state.dialogue.speaker = state.current_object;
    state.dialogue.hand_line = NO_HAND;
    if !own_text {
        state.dialogue.writer.item = state.event_variables[0] as u8;
    }
    state.dialogue.step = DIALOGUE_OPENS;
}

/// `FieldDialogueClose`: closes the dialogue window.
pub fn field_dialogue_close(state: &mut FieldState) {
    close_window(state);
    state.dialogue.hand_line = NO_HAND;
}

/// `FieldDialogueAgain`: opens the window again from the beginning.
pub fn field_dialogue_again(state: &mut FieldState) {
    state.dialogue.step = DIALOGUE_OPENS;
    state.dialogue.place = 0;
    state.dialogue.open_lines = 0;
    state.dialogue.hand_line = NO_HAND;
    if state.dialogue.choice == CHOICE_OPEN {
        state.dialogue.choice = CHOICE_WANTED;
    }
}

const _: () = {
    let _ = (Buttons::default, Dialogue::default);
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::field::field_video::FieldVideo;
    use crate::field::{FieldObject, FieldState, CHOICE_NONE};
    use crate::input::pads::{BUTTON_DOWN, BUTTON_UP, WORK_CONFIRM};
    use crate::system::game::Game;
    use crate::system::types::LanguageState;
    use crate::video::picture::VideoResources;
    use crate::world::tables::TextData;

    #[test]
    fn dialogue_window_moves_choice_starts_places_and_closes() {
        let mut resources = VideoResources::new();
        let video = FieldVideo::new(&mut resources);
        let chest = BlockSet::from_parts(vec![0, 0], &[]);
        let dialogue_texts: [BlockSet<'_>; DIALOGUE_LISTS] =
            std::array::from_fn(|_| BlockSet::from_parts(vec![0, 2], b"AB"));
        #[cfg(feature = "touch")]
        let touch_texts = TouchTexts::default();
        let text_data = TextData::empty();
        let language = LanguageState::default();
        let tables = DialogueWindowTables {
            dialogue_texts: &dialogue_texts,
            chest_texts: &chest,
            #[cfg(feature = "touch")]
            touch_texts: &touch_texts,
            text_data: &text_data,
            language,
            touch_shows: false,
        };
        let game = Game::default();
        let mut state = FieldState {
            current_object: 3,
            ..FieldState::default()
        };
        state.event_variables[0] = 0x55;
        field_dialogue_start(&mut state, 7, false, DIALOGUE_TOP);
        assert_eq!(state.dialogue.text, 7);
        assert!(!state.dialogue.own_text);
        assert_eq!(state.dialogue.place_wanted, DIALOGUE_TOP);
        assert_eq!(state.dialogue.speaker, 3);
        assert_eq!(state.dialogue.hand_line, NO_HAND);
        assert_eq!(state.dialogue.writer.item, 0x55);
        assert_eq!(state.dialogue.step, DIALOGUE_OPENS);
        state.dialogue.list = 0;
        state.dialogue.first_line = 1;
        state.dialogue.last_line = 2;
        state.dialogue.choice = CHOICE_OPEN;
        state.dialogue.hand_line = 1;
        state.pad_pressed = BUTTON_DOWN;
        field_move_choice(&mut state, &PadButtons::default(), TouchChoice::default());
        assert_eq!(state.dialogue.hand_line, 2);
        state.pad_pressed = BUTTON_UP;
        field_move_choice(&mut state, &PadButtons::default(), TouchChoice::default());
        assert_eq!(state.dialogue.hand_line, 1);
        state.pad_pressed = BUTTON_UP;
        field_move_choice(&mut state, &PadButtons::default(), TouchChoice::default());
        assert_eq!(state.dialogue.hand_line, 2);
        state.pad_pressed = 0;
        let buttons = PadButtons {
            held: WORK_CONFIRM,
            ..PadButtons::default()
        };
        field_move_choice(&mut state, &buttons, TouchChoice::default());
        assert_eq!(state.dialogue.choice, CHOICE_MADE);
        state.dialogue.hand_line = 1;
        field_move_choice(&mut state, &PadButtons::default(), TouchChoice::default());
        assert_eq!(state.dialogue.answer, 1);
        assert_eq!(state.dialogue.hand_line, NO_HAND);
        state.dialogue.wait = 99;
        let buttons = PadButtons {
            pressed: WORK_CONFIRM,
            ..PadButtons::default()
        };
        field_move_choice(&mut state, &buttons, TouchChoice::default());
        assert_eq!(state.dialogue.wait, 0);
        state.dialogue.first_line = 1;
        state.dialogue.last_line = 2;
        state.dialogue.choice = CHOICE_OPEN;
        state.dialogue.hand_line = 1;
        let touch = TouchChoice {
            number: 1,
            on: -1,
            taken: 1,
        };
        field_move_choice(&mut state, &PadButtons::default(), touch);
        assert_eq!(state.dialogue.choice, CHOICE_MADE);
        assert_eq!(state.dialogue.hand_line, 2);
        state.dialogue.choice = CHOICE_NONE;
        state.dialogue.place = 0;
        state.dialogue.place_wanted = DIALOGUE_BY_GAME;
        state.dialogue.speaker = 0;
        state.dialogue.step = DIALOGUE_UNROLLS;
        state.field_objects[0] = FieldObject {
            seen_y: 0x80,
            ..FieldObject::default()
        };
        state.dialogue.own_text = true;
        field_run_text_window(&mut state, &game, &video, &mut resources, &tables, touch);
        assert_eq!(state.dialogue.place, DIALOGUE_TOP);
        assert_eq!(state.dialogue.open_lines, 0);
        assert_eq!(state.dialogue.line, 0);
        assert_eq!(
            state.dialogue.writer.canvas.tiles,
            Some(video.over_tiles)
        );
        assert_eq!(
            state.dialogue.writer.canvas.first,
            FIELD_OVER_LETTERS as u16
        );
        for _ in 0..12 {
            field_run_text_window(&mut state, &game, &video, &mut resources, &tables, touch);
        }
        assert_eq!(state.dialogue.open_lines, DIALOGUE_OPEN_LINES as u8);
        state.dialogue.step = DIALOGUE_ROLLS_UP;
        state.dialogue.open_lines = 4;
        field_run_text_window(&mut state, &game, &video, &mut resources, &tables, touch);
        assert_eq!(state.dialogue.open_lines, 0);
        field_run_text_window(&mut state, &game, &video, &mut resources, &tables, touch);
        assert_eq!(state.dialogue.step, DIALOGUE_NONE);
        assert_eq!(state.dialogue.place, 0);
        state.dialogue.choice = CHOICE_OPEN;
        field_dialogue_again(&mut state);
        assert_eq!(state.dialogue.step, DIALOGUE_OPENS);
        assert_eq!(state.dialogue.choice, CHOICE_WANTED);
        field_dialogue_close(&mut state);
        assert_eq!(state.dialogue.step, DIALOGUE_NONE);
        assert_eq!(state.dialogue.hand_line, NO_HAND);
        let _: Dialogue = state.dialogue.clone();
    }
}
