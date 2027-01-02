//! `native/ct/src/field/field_touch.c`: what a place says of itself to the
//! controls on a touch screen.

use crate::data::tables::field::PlaceChest;
use crate::field::event_movies::WAY_NONE;
use crate::field::talk_and_chests::{field_chest_ahead, field_talk_partner};
use crate::field::{
    event_byte, event_function, party_object, FieldMap, FieldState, FACE_DOWN, LAYER_1,
    NO_OBJECT, OBJECT_BARE, TILE_DOTS, CHOICE_OPEN, DIALOGUE_BOTTOM, DIALOGUE_NONE,
    DIALOGUE_WAITS, FOR_THE_BUTTON,
};
use crate::input::touch_asked::TouchAskedState;
use crate::input::touch_game::{
    spot_bit, touch_line_target, TouchDeed, TouchGame, TouchLayout, TouchPrompt, TouchSpot,
    TOUCH_TARGETS,
};
use crate::system::game::Game;

const FULL_BRIGHTNESS: u8 = 15;
const PARTY_CAN_BE_CHANGED: u8 = 0x49;
const STORY_PROGRESS: usize = 0x000;
const STORY_POWER: usize = 0x0EC;
const POWER_IS_ON: u8 = 0x40;
const CONSOLES_PLACE: u16 = 0x0D8;
const CONSOLE_1: u8 = 8;
const CONSOLE_2: u8 = 9;

/// The state a field touch description reads.
pub struct FieldTouchEnv<'a> {
    pub state: &'a FieldState,
    pub game: &'a Game,
    pub field_map: &'a FieldMap,
    pub slide_x: i16,
    pub slide_y: i16,
    pub chests: &'a [PlaceChest],
    pub asked: &'a TouchAskedState,
}

fn say_dialogue(say: &mut TouchGame, state: &FieldState) {
    const ANSWER_X: i16 = 16;
    const ANSWER_WIDTH: i16 = 224;
    const LINE_HEIGHT: i16 = 16;
    const TOP_WINDOW_Y: i16 = 14;
    const BOTTOM_WINDOW_Y: i16 = 137;
    let dialogue = &state.dialogue;
    let y = (if dialogue.place == DIALOGUE_BOTTOM {
        BOTTOM_WINDOW_Y
    } else {
        TOP_WINDOW_Y
    }) + i16::from(dialogue.first_line) * LINE_HEIGHT;

    say.layout = TouchLayout::Talk;
    if dialogue.is_open() {
        say.spots |= spot_bit(TouchSpot::Move);
    }
    if dialogue.choice == CHOICE_OPEN {
        say.target_count = dialogue.last_line.wrapping_sub(dialogue.first_line).wrapping_add(1);
        say.chosen = dialogue.hand_line.wrapping_sub(dialogue.first_line);
        for n in 0..usize::from(say.target_count).min(TOUCH_TARGETS) {
            say.targets[n] = touch_line_target(
                ANSWER_X,
                y,
                ANSWER_WIDTH,
                LINE_HEIGHT,
                n as i32,
            );
        }
    } else if dialogue.step == DIALOGUE_WAITS && dialogue.wait == FOR_THE_BUTTON {
        say.spots |= spot_bit(TouchSpot::Next);
    }
}

fn prompt_at(
    env: &FieldTouchEnv<'_>,
    say: &mut TouchGame,
    x: i32,
    foot: i32,
    height: i32,
) {
    let facing = party_object(env.state, 0)
        .and_then(|index| env.state.field_objects.get(index))
        .map_or(FACE_DOWN, |object| object.facing);
    let hangs = facing == FACE_DOWN;
    say.prompt = TouchPrompt {
        x: (x + i32::from(env.slide_x)) as i16,
        y: ((if hangs { foot } else { foot - height }) + i32::from(env.slide_y)) as i16,
        hangs,
    };
    say.prompt_shown = true;
}

fn who_answers<'a>(env: &'a FieldTouchEnv<'a>) -> Option<&'a crate::field::FieldObject> {
    let number = if env.state.field_party.talk != NO_OBJECT {
        env.state.field_party.talk
    } else {
        field_talk_partner(env.state)
    };
    if number == NO_OBJECT {
        return None;
    }
    let object = env.state.field_objects.get(usize::from(number))?;
    if object.functions_off
        || object.out_of_play
        || object.script_off
        || event_byte(env.state, event_function(env.state, number, 1)) == 0
    {
        return None;
    }
    Some(object)
}

fn say_deed(env: &FieldTouchEnv<'_>, say: &mut TouchGame) {
    const FIGURE_HEIGHT: i32 = 34;
    const SPOT_HEIGHT: i32 = 18;
    let script_deed = env.asked.script_deed();
    let object = who_answers(env);
    let chest = field_chest_ahead(env.state, env.field_map, env.chests);
    let chest_open = chest.filter(|chest| {
        !crate::field::map_layers_load::map_chest_taken(env.game, chest.number)
    });

    if script_deed != TouchDeed::None {
        say.deed = script_deed;
        if let Some(leader) = party_object(env.state, 0)
            .and_then(|index| env.state.field_objects.get(index))
        {
            prompt_at(
                env,
                say,
                i32::from(leader.screen_x),
                i32::from(leader.screen_y),
                FIGURE_HEIGHT,
            );
        }
    } else if let Some(chest) = chest_open {
        say.deed = TouchDeed::Open;
        let layer = env.field_map.layers[LAYER_1];
        prompt_at(
            env,
            say,
            i32::from(chest.column) * TILE_DOTS + TILE_DOTS / 2 - layer.x,
            (i32::from(chest.row) + 1) * TILE_DOTS - layer.y,
            SPOT_HEIGHT,
        );
    } else if let Some(object) = object {
        let somebody = object.object_type < OBJECT_BARE && object.drawing_state > 0;
        say.deed = if somebody {
            TouchDeed::Talk
        } else {
            TouchDeed::Look
        };
        prompt_at(
            env,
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

fn console_wants_code(env: &FieldTouchEnv<'_>) -> bool {
    if env.game.arrival.place != CONSOLES_PLACE
        || env.game.story.get(STORY_POWER).copied().unwrap_or(0) & POWER_IS_ON == 0
    {
        return false;
    }
    let partner = if env.state.field_party.talk != NO_OBJECT {
        env.state.field_party.talk
    } else {
        field_talk_partner(env.state)
    };
    partner == CONSOLE_1 || partner == CONSOLE_2
}

/// `FieldTouchGame`: what the field says the touch controls can do now.
#[must_use]
pub fn field_touch_game(env: &FieldTouchEnv<'_>) -> TouchGame {
    let leader = env.game.march.first().copied().unwrap_or(0) & 7;
    let mut say = TouchGame {
        layout: TouchLayout::Watch,
        leader,
        spots: env.asked.asked_spots(),
        ..TouchGame::default()
    };

    if env.state.dialogue.step != DIALOGUE_NONE {
        say_dialogue(&mut say, env.state);
        return say;
    }
    let leader_there = party_object(env.state, 0)
        .and_then(|index| env.state.field_objects.get(index))
        .is_some();
    if env.state.field_leaves.way != WAY_NONE
        || env.state.field_screen.brightness < FULL_BRIGHTNESS
        || !leader_there
        || !env.state.field_party.player_control
    {
        say.may_pass = true;
        return say;
    }
    say.layout = TouchLayout::Walk;
    say.eight_ways = true;
    say.spots |= spot_bit(TouchSpot::Dash);
    if !env.state.menu_forbidden {
        say.spots |= spot_bit(TouchSpot::Menu);
        if env
            .game
            .story
            .get(STORY_PROGRESS)
            .copied()
            .unwrap_or(0)
            >= PARTY_CAN_BE_CHANGED
        {
            say.spots |= spot_bit(TouchSpot::Party);
        }
    }
    say_deed(env, &mut say);
    if console_wants_code(env) {
        say.spots |= spot_bit(TouchSpot::Code);
    }
    say
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::field::event_conditions::{SCRIPT_ASKS_CONFIRM, SCRIPT_ASKS_TO_SAVE};
    use crate::field::{FieldObject, FieldParty};
    use crate::input::touch_game::TouchLayout;

    fn env<'a>(
        state: &'a FieldState,
        game: &'a Game,
        map: &'a FieldMap,
        asked: &'a TouchAskedState,
    ) -> FieldTouchEnv<'a> {
        FieldTouchEnv {
            state,
            game,
            field_map: map,
            slide_x: 0,
            slide_y: 0,
            chests: &[],
            asked,
        }
    }

    fn walking_state() -> FieldState {
        let mut state = FieldState {
            field_party: FieldParty {
                members: [0, NO_OBJECT, NO_OBJECT],
                player_control: true,
                ..FieldParty::default()
            },
            ..FieldState::default()
        };
        state.field_screen.brightness = FULL_BRIGHTNESS;
        state.field_objects[0] = FieldObject {
            screen_x: 120,
            screen_y: 100,
            facing: FACE_DOWN,
            ..FieldObject::default()
        };
        state
    }

    #[test]
    fn dark_or_uncontrolled_field_may_pass_and_walk_offers_menu_features() {
        let mut state = walking_state();
        let game = Game::default();
        let map = FieldMap::default();
        let asked = TouchAskedState::default();
        let watch = field_touch_game(&env(&state, &game, &map, &asked));
        assert_eq!(watch.layout, TouchLayout::Walk);
        assert!(watch.eight_ways);
        assert!(watch.spots & spot_bit(TouchSpot::Dash) != 0);
        assert!(watch.spots & spot_bit(TouchSpot::Menu) != 0);
        assert!(watch.spots & spot_bit(TouchSpot::Party) == 0);

        state.field_party.player_control = false;
        let watch = field_touch_game(&env(&state, &game, &map, &asked));
        assert_eq!(watch.layout, TouchLayout::Watch);
        assert!(watch.may_pass);
    }

    #[test]
    fn dialogue_offers_move_next_and_answer_targets() {
        let mut state = walking_state();
        let game = Game::default();
        let map = FieldMap::default();
        let asked = TouchAskedState::default();
        state.dialogue.step = DIALOGUE_WAITS;
        state.dialogue.wait = FOR_THE_BUTTON;
        state.dialogue.place = DIALOGUE_BOTTOM;
        state.dialogue.first_line = 1;
        let talk = field_touch_game(&env(&state, &game, &map, &asked));
        assert_eq!(talk.layout, TouchLayout::Talk);
        assert!(talk.spots & spot_bit(TouchSpot::Move) != 0);
        assert!(talk.spots & spot_bit(TouchSpot::Next) != 0);

        state.dialogue.choice = CHOICE_OPEN;
        state.dialogue.last_line = 3;
        state.dialogue.hand_line = 2;
        let choice = field_touch_game(&env(&state, &game, &map, &asked));
        assert_eq!(choice.target_count, 3);
        assert_eq!(choice.chosen, 1);
        assert_eq!(choice.targets[0], touch_line_target(16, 153, 224, 16, 0));
        assert_eq!(choice.targets[1].y, 169);
    }

    #[test]
    fn script_asked_deed_and_party_story_flag_show_controls() {
        let state = walking_state();
        let mut game = Game::default();
        game.story[STORY_PROGRESS] = PARTY_CAN_BE_CHANGED;
        let map = FieldMap::default();
        let mut asked = TouchAskedState::default();
        let walk = field_touch_game(&env(&state, &game, &map, &asked));
        assert!(walk.spots & spot_bit(TouchSpot::Party) != 0);
        assert!(walk.spots & spot_bit(TouchSpot::Hand) == 0);

        asked.script_asks(0, SCRIPT_ASKS_TO_SAVE);
        let save = field_touch_game(&env(&state, &game, &map, &asked));
        assert_eq!(save.deed, TouchDeed::Save);
        assert!(save.prompt_shown);
        assert!(save.spots & spot_bit(TouchSpot::Hand) != 0);
        assert_eq!(save.prompt.x, 120);
        assert_eq!(save.prompt.y, 100);

        asked.script_asks(0, SCRIPT_ASKS_CONFIRM);
        let enter = field_touch_game(&env(&state, &game, &map, &asked));
        assert_eq!(enter.deed, TouchDeed::Enter);
    }
}
