//! `field_touch.c`: what a place says of itself to the controls on a touch
//! screen (`input/touch_game.h`).

use crate::data::tables::field::PlaceChest;
use crate::field::event_movies::WAY_NONE;
use crate::field::map_layers_load::map_chest_taken;
use crate::field::talk_and_chests::{field_chest_ahead, field_talk_partner};
use crate::field::{
    event_byte, event_function, party_object, Dialogue, FieldMap, FieldState, CHOICE_OPEN,
    DIALOGUE_BOTTOM, DIALOGUE_NONE, DIALOGUE_WAITS, FACE_DOWN, FOR_THE_BUTTON, LAYER_1,
    NO_OBJECT, OBJECT_BARE, TILE_DOTS,
};
use crate::input::touch_asked::TouchAsked;
use crate::input::touch_game::{
    spot_bit, touch_line_target, TouchDeed, TouchGame, TouchLayout, TouchPrompt, TouchSpot,
    TOUCH_TARGETS,
};
use crate::system::game::story_byte::PROGRESS;
use crate::system::game::Game;

const FULL_BRIGHTNESS: u8 = 15;

/// The globals `FieldTouchGame` reads: the place state, the saved game and
/// map, the chest table, and the view's slide.
pub struct FieldTouchView<'a> {
    pub state: &'a FieldState,
    pub game: &'a Game,
    pub field_map: &'a FieldMap,
    pub chests: &'a [PlaceChest],
    pub slide_x: i16,
    pub slide_y: i16,
}

/// A dialogue: the arrow while its text waits, or its answers, a line of 16
/// dots each.
fn say_dialogue(state: &FieldState, say: &mut TouchGame) {
    const ANSWER_X: i16 = 16;
    const ANSWER_WIDTH: i16 = 224;
    const LINE_HEIGHT: i16 = 16;
    const TOP_WINDOW_Y: i16 = 14;
    const BOTTOM_WINDOW_Y: i16 = 137;
    let dialogue: &Dialogue = &state.dialogue;
    let base_y = if dialogue.place == DIALOGUE_BOTTOM {
        BOTTOM_WINDOW_Y
    } else {
        TOP_WINDOW_Y
    };
    let y = i32::from(base_y) + i32::from(dialogue.first_line) * i32::from(LINE_HEIGHT);
    say.layout = TouchLayout::Talk;
    if dialogue.is_open() {
        say.spots |= spot_bit(TouchSpot::Move);
    }
    if dialogue.choice == CHOICE_OPEN {
        say.target_count = dialogue
            .last_line
            .wrapping_sub(dialogue.first_line)
            .wrapping_add(1);
        say.chosen = dialogue.hand_line.wrapping_sub(dialogue.first_line);
        for n in 0..usize::from(say.target_count).min(TOUCH_TARGETS) {
            say.targets[n] = touch_line_target(ANSWER_X, y as i16, ANSWER_WIDTH, LINE_HEIGHT, n as i32);
        }
    } else if dialogue.step == DIALOGUE_WAITS && dialogue.wait == FOR_THE_BUTTON {
        say.spots |= spot_bit(TouchSpot::Next);
    }
}

/// Over something whose foot is at that spot of the screen; under it, where
/// the leader stands above it.
fn prompt_at(view: &FieldTouchView<'_>, say: &mut TouchGame, x: i32, foot: i32, height: i32) {
    let hangs = party_object(view.state, 0)
        .and_then(|index| view.state.field_objects.get(index))
        .is_some_and(|object| object.facing == FACE_DOWN);
    let y = if hangs { foot } else { foot - height };
    say.prompt = TouchPrompt {
        x: (x + i32::from(view.slide_x)) as i16,
        y: (y + i32::from(view.slide_y)) as i16,
        hangs,
    };
    say.prompt_shown = true;
}

/// Whom the leader could talk to: somebody whose script has something for it.
fn who_answers(state: &FieldState) -> Option<u8> {
    let number = if state.field_party.talk != NO_OBJECT {
        state.field_party.talk
    } else {
        field_talk_partner(state)
    };
    if number == NO_OBJECT {
        return None;
    }
    let object = state.field_objects.get(usize::from(number))?;
    if object.functions_off
        || object.out_of_play
        || object.script_off
        || event_byte(state, event_function(state, number, 1)) == 0
    {
        return None;
    }
    Some(number)
}

/// What the button for talking would do.
fn say_deed(view: &FieldTouchView<'_>, asked: &TouchAsked, say: &mut TouchGame) {
    const FIGURE_HEIGHT: i32 = 34;
    const SPOT_HEIGHT: i32 = 18;
    let state = view.state;
    let script_deed = asked.touch_script_deed();
    if script_deed != TouchDeed::None {
        say.deed = script_deed;
        if let Some(index) = party_object(state, 0)
            && let Some(leader) = state.field_objects.get(index)
        {
            prompt_at(
                view,
                say,
                i32::from(leader.screen_x),
                i32::from(leader.screen_y),
                FIGURE_HEIGHT,
            );
        }
    } else if let Some(chest) = field_chest_ahead(state, view.field_map, view.chests)
        && !map_chest_taken(view.game, chest.number)
    {
        say.deed = TouchDeed::Open;
        let layer = &view.field_map.layers[LAYER_1];
        prompt_at(
            view,
            say,
            i32::from(chest.column) * TILE_DOTS + TILE_DOTS / 2 - layer.x,
            (i32::from(chest.row) + 1) * TILE_DOTS - layer.y,
            SPOT_HEIGHT,
        );
    } else if let Some(number) = who_answers(state)
        && let Some(object) = state.field_objects.get(usize::from(number))
    {
        let somebody = object.object_type < OBJECT_BARE && object.drawing_state > 0;
        say.deed = if somebody {
            TouchDeed::Talk
        } else {
            TouchDeed::Look
        };
        prompt_at(
            view,
            say,
            i32::from(object.screen_x),
            i32::from(object.screen_y),
            if somebody { FIGURE_HEIGHT } else { SPOT_HEIGHT },
        );
    }
    if say.deed != TouchDeed::None {
        say.spots |= spot_bit(TouchSpot::Hand);
    }
}

/// The two consoles that want a code, as long as the power for them is on.
fn console_wants_code(state: &FieldState, game: &Game) -> bool {
    const CONSOLES_PLACE: u16 = 0x0D8;
    const CONSOLE_1: u8 = 8;
    const CONSOLE_2: u8 = 9;
    const STORY_POWER: usize = 0x0EC;
    const POWER_IS_ON: u8 = 0x40;
    if game.arrival.place != CONSOLES_PLACE
        || game.story.get(STORY_POWER).copied().unwrap_or(0) & POWER_IS_ON == 0
    {
        return false;
    }
    let partner = if state.field_party.talk != NO_OBJECT {
        state.field_party.talk
    } else {
        field_talk_partner(state)
    };
    partner == CONSOLE_1 || partner == CONSOLE_2
}

/// `FieldTouchGame`: the touch layout and spots for a place.
pub fn field_touch_game(view: &FieldTouchView<'_>, asked: &TouchAsked) -> TouchGame {
    const PARTY_CAN_BE_CHANGED: u8 = 0x49;
    let state = view.state;
    let game = view.game;
    let mut say = TouchGame {
        layout: TouchLayout::Watch,
        leader: game.march.first().copied().unwrap_or(0) & 7,
        spots: asked.touch_asked_spots(),
        ..TouchGame::default()
    };

    if state.dialogue.step != DIALOGUE_NONE {
        say_dialogue(state, &mut say);
        return say;
    }
    if state.field_leaves.way != WAY_NONE
        || state.field_screen.brightness < FULL_BRIGHTNESS
        || party_object(state, 0).is_none()
        || !state.field_party.player_control
    {
        say.may_pass = true;
        return say;
    }
    say.layout = TouchLayout::Walk;
    say.eight_ways = true;
    say.spots |= spot_bit(TouchSpot::Dash);
    if !state.menu_forbidden {
        say.spots |= spot_bit(TouchSpot::Menu);
        if game.story.get(PROGRESS).copied().unwrap_or(0) >= PARTY_CAN_BE_CHANGED {
            say.spots |= spot_bit(TouchSpot::Party);
        }
    }
    say_deed(view, asked, &mut say);
    if console_wants_code(state, game) {
        say.spots |= spot_bit(TouchSpot::Code);
    }
    say
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::field::{FieldObject, DIALOGUE_TOP, FACE_DOWN, NO_CHEST};
    use crate::system::game::story_byte;

    fn walking_view<'a>(
        state: &'a FieldState,
        game: &'a Game,
        map: &'a FieldMap,
        chests: &'a [PlaceChest],
    ) -> FieldTouchView<'a> {
        FieldTouchView {
            state,
            game,
            field_map: map,
            chests,
            slide_x: 2,
            slide_y: -3,
        }
    }

    fn walking_base() -> (FieldState, Game, FieldMap) {
        let mut state = FieldState::default();
        state.field_screen.brightness = FULL_BRIGHTNESS;
        state.field_party.player_control = true;
        state.field_party.members[0] = 0;
        state.field_objects[0] = FieldObject {
            object_type: 0,
            x: (2 << 8) | 0x80,
            y: 1 << 8,
            facing: FACE_DOWN,
            drawing_state: 1,
            screen_x: 64,
            screen_y: 80,
            ..FieldObject::default()
        };
        let game = Game::default();
        let map = FieldMap::default();
        (state, game, map)
    }

    #[test]
    fn dialogue_says_talk_with_choice_targets_or_next() {
        let (mut state, game, map) = walking_base();
        state.dialogue.step = DIALOGUE_WAITS;
        state.dialogue.place = DIALOGUE_TOP;
        state.dialogue.wait = FOR_THE_BUTTON;
        let chests: [PlaceChest; 0] = [];
        let view = walking_view(&state, &game, &map, &chests);
        let asked = TouchAsked::new();
        let say = field_touch_game(&view, &asked);
        assert_eq!(say.layout, TouchLayout::Talk);
        assert!(say.spots & spot_bit(TouchSpot::Next) != 0);
        assert!(say.spots & spot_bit(TouchSpot::Move) != 0);

        state.dialogue.choice = CHOICE_OPEN;
        state.dialogue.first_line = 1;
        state.dialogue.last_line = 2;
        state.dialogue.hand_line = 1;
        let view = walking_view(&state, &game, &map, &chests);
        let say = field_touch_game(&view, &asked);
        assert_eq!(say.target_count, 2);
        assert_eq!(say.chosen, 0);
        assert_eq!(say.targets[0].x, 16);
        assert_eq!(say.targets[0].y, 30);
        assert_eq!(say.targets[0].wide, 224);
        assert_eq!(say.targets[0].high, 16);
        assert_eq!(say.targets[1].y, 46);
    }

    #[test]
    fn walking_reports_deeds_prompts_chests_and_code_console() {
        let (state, mut game, mut map) = walking_base();
        map.layers[LAYER_1].column_mask = 0x3F;
        map.layers[LAYER_1].row_mask = 0x3F;
        let chests: [PlaceChest; 0] = [];
        let view = walking_view(&state, &game, &map, &chests);
        let asked = TouchAsked::new();
        let say = field_touch_game(&view, &asked);
        assert_eq!(say.layout, TouchLayout::Walk);
        assert!(say.eight_ways);
        assert!(say.spots & spot_bit(TouchSpot::Dash) != 0);
        assert!(say.spots & spot_bit(TouchSpot::Hand) == 0);

        // A shut chest directly ahead: the prompt is placed and slid.
        let chest = PlaceChest {
            column: 2,
            row: 2,
            holds: 0,
            end: 0,
            what: 0,
            number: 1,
        };
        map.chests[2][2] = 0;
        let chests = [chest];
        let view = walking_view(&state, &game, &map, &chests);
        let say = field_touch_game(&view, &asked);
        assert_eq!(say.deed, TouchDeed::Open);
        assert!(say.spots & spot_bit(TouchSpot::Hand) != 0);
        assert!(say.prompt_shown);
        assert_eq!(say.prompt.x, 40 + 2);
        assert_eq!(say.prompt.y, 48 - 3);
        assert!(say.prompt.hangs);

        // The opened chest no longer prompts; a story deed does.
        game.story[story_byte::CHESTS + usize::from(chest.number / 8)] |= 1 << (chest.number % 8);
        let mut asked = TouchAsked::new();
        asked.touch_script_asks(0, crate::field::event_conditions::SCRIPT_ASKS_CONFIRM);
        let view = walking_view(&state, &game, &map, &chests);
        let say = field_touch_game(&view, &asked);
        assert_eq!(say.deed, TouchDeed::Enter);
        assert_eq!(say.prompt.x, 66);
        assert_eq!(say.prompt.y, 77);
        assert!(say.prompt.hangs);

        // The console asks for the code when its power is on and the partner
        // is one of the two consoles.
        let (mut state, mut game, mut map) = walking_base();
        map.chests = [[NO_CHEST; 64]; 64];
        game.arrival.place = 0x0D8;
        game.story[0x0EC] = 0x40;
        game.story[PROGRESS] = 0x49;
        state.field_party.talk = 8;
        let chests: [PlaceChest; 0] = [];
        let view = walking_view(&state, &game, &map, &chests);
        let asked = TouchAsked::new();
        let say = field_touch_game(&view, &asked);
        assert!(say.spots & spot_bit(TouchSpot::Code) != 0);
        assert!(say.spots & spot_bit(TouchSpot::Party) != 0);
    }

    #[test]
    fn fading_or_uncontrolled_places_may_pass_at_watch() {
        let (mut state, game, map) = walking_base();
        state.field_screen.brightness = 4;
        let chests: [PlaceChest; 0] = [];
        let view = walking_view(&state, &game, &map, &chests);
        let say = field_touch_game(&view, &TouchAsked::new());
        assert_eq!(say.layout, TouchLayout::Watch);
        assert!(say.may_pass);
    }
}
