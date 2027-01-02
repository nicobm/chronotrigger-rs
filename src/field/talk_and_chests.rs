//! `talk_and_chests.c`: the button for talking and searching: who stands before
//! the leader, and what lies in the chest there.

use crate::battle::item_and_money_services::{battle_add_item, battle_add_money};
use crate::data::tables::field::{ChestHolds, PlaceChest};
use crate::field::map_layers_load::{map_chest_taken, map_take_chest};
use crate::field::object_ahead::{object_column, object_row};
use crate::field::{
    map_inside, party_object, FieldMap, FieldState, FACE_DOWN, FACE_LEFT, FACE_UP, FOR_THE_BUTTON,
    NO_CHEST, NO_OBJECT, STEP_DOT,
};
use crate::input::pads::{Buttons, WORK_CONFIRM};
use crate::system::game::Game;

const CHEST_ITEM: u8 = ChestHolds::Item as u8;
const CHEST_MONEY: u8 = ChestHolds::Money as u8;

/// The field's own texts about chests.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum ChestText {
    Item = 0,
    Money = 1,
    Empty = 2,
}

/// What the talk and chest code asks of the event runner and dialogue window.
pub trait FieldTalkHost {
    fn field_dialogue_start(
        &mut self,
        state: &mut FieldState,
        text: u8,
        own_text: bool,
        place: u8,
    );
    fn event_talk_to_object(&mut self, state: &mut FieldState, object: u8);
}

/// `FieldTalkPartner`: finds the object the leader faces and is close enough to
/// talk to.
#[must_use]
pub fn field_talk_partner(state: &FieldState) -> u8 {
    const REACH: u16 = 28 * STEP_DOT as u16;
    let Some(leader_index) = party_object(state, 0) else {
        return NO_OBJECT;
    };
    let Some(leader) = state.field_objects.get(leader_index) else {
        return NO_OBJECT;
    };
    let count = usize::from(state.object_count).min(crate::field::FIELD_OBJECTS);
    for number in (1..count).rev() {
        let Some(object) = state.field_objects.get(number) else {
            continue;
        };
        if !object.on_screen || object.out_of_play {
            continue;
        }
        let mut candidate = true;
        let mut carry = true;
        if object.object_type != crate::field::OBJECT_BARE {
            candidate = number != leader_index;
            carry = number >= leader_index;
        }
        if !candidate {
            continue;
        }
        let near = match leader.facing {
            FACE_UP => {
                let away = distance(object.y, leader.y, carry);
                away & 0x8000 != 0
                    && !away < REACH
                    && close_aside(object.x, leader.x)
            }
            FACE_DOWN => {
                let away = distance(object.y, leader.y, carry);
                away & 0x8000 == 0
                    && away < REACH
                    && close_aside(object.x, leader.x)
            }
            FACE_LEFT => {
                let away = distance(object.x, leader.x, carry);
                away & 0x8000 != 0
                    && !away < REACH
                    && close_aside(object.y, leader.y)
            }
            _ => {
                let away = distance(object.x, leader.x, carry);
                away & 0x8000 == 0
                    && away < REACH
                    && close_aside(object.y, leader.y)
            }
        };
        if near {
            return number as u8;
        }
    }
    NO_OBJECT
}

fn distance(position: u16, kept: u16, carry: bool) -> u16 {
    (u32::from(position) + u32::from(!kept) + u32::from(carry)) as u16
}

fn close_aside(position: u16, kept: u16) -> bool {
    let away = distance(position, kept, false);
    let away = if away & 0x8000 != 0 { !away } else { away };
    away < 12 * STEP_DOT as u16
}

fn chest_at<'a>(
    field_map: &FieldMap,
    chests: &'a [PlaceChest],
    column: i32,
    row: i32,
) -> Option<&'a PlaceChest> {
    let tile = map_inside(field_map, column, row);
    let number = *field_map
        .chests
        .get(usize::from(tile.row))
        .and_then(|line| line.get(usize::from(tile.column)))?;
    if number == NO_CHEST {
        return None;
    }
    let chest = chests.get(usize::from(number))?;
    if i32::from(chest.column) != column || i32::from(chest.row) != row {
        return None;
    }
    Some(chest)
}

/// `FieldChestAhead`: looks for a chest on the tile before the leader, and
/// upwards, if there is none, on the one behind that too.
#[must_use]
pub fn field_chest_ahead<'a>(
    state: &FieldState,
    field_map: &FieldMap,
    chests: &'a [PlaceChest],
) -> Option<&'a PlaceChest> {
    let leader = party_object(state, 0).and_then(|index| state.field_objects.get(index))?;
    let column = i32::from(object_column(leader));
    let row = i32::from(object_row(leader));
    match leader.facing {
        FACE_UP => chest_at(field_map, chests, column, row - 1)
            .or_else(|| chest_at(field_map, chests, column, row - 2)),
        FACE_DOWN => chest_at(field_map, chests, column, row + 1),
        FACE_LEFT => chest_at(field_map, chests, column - 1, row),
        _ => chest_at(field_map, chests, column + 1, row),
    }
}

fn show_chest_text(
    state: &mut FieldState,
    text: ChestText,
    host: &mut dyn FieldTalkHost,
) {
    host.field_dialogue_start(state, text as u8, true, crate::field::DIALOGUE_BY_GAME);
    state.dialogue.speaker = state.field_party.members[0];
}

fn search_chest(
    state: &mut FieldState,
    game: &mut Game,
    field_map: &FieldMap,
    chests: &[PlaceChest],
    host: &mut dyn FieldTalkHost,
) {
    if state.dialogue.step != 0 {
        return;
    }
    let Some(chest) = field_chest_ahead(state, field_map, chests).copied() else {
        return;
    };
    if map_chest_taken(game, chest.number) {
        show_chest_text(state, ChestText::Empty, host);
        return;
    }
    map_take_chest(game, chest.number);
    state.field_doors.chest = map_inside(
        field_map,
        i32::from(chest.column),
        i32::from(chest.row),
    );
    state.field_requests.chest = true;
    if chest.holds == CHEST_MONEY {
        let _ = battle_add_money(game, u32::from(chest.what));
        state.dialogue.writer.inserts[0] = u32::from(chest.what);
        show_chest_text(state, ChestText::Money, host);
    } else if chest.holds == CHEST_ITEM {
        let _ = battle_add_item(game, chest.what as u8);
        state.dialogue.writer.item = chest.what as u8;
        show_chest_text(state, ChestText::Item, host);
    }
}

/// `FieldCheckTalkButton`: looks at the button for talking: lets a waiting text
/// go on, starts the talk function of who the leader faces, and opens the
/// chest before the leader.
#[allow(clippy::too_many_arguments)]
pub fn field_check_talk_button(
    state: &mut FieldState,
    game: &mut Game,
    field_map: &FieldMap,
    chests: &[PlaceChest],
    pressed: Buttons,
    host: &mut dyn FieldTalkHost,
) {
    if pressed & WORK_CONFIRM == 0 {
        return;
    }
    if state.dialogue.wait == FOR_THE_BUTTON {
        state.dialogue.wait = 0;
        return;
    }
    if !state.field_party.player_control || party_object(state, 0).is_none() {
        return;
    }
    if state.field_party.talk == NO_OBJECT {
        state.field_party.talk = field_talk_partner(state);
    }
    if state.field_party.talk != NO_OBJECT {
        let talk = state.field_party.talk;
        host.event_talk_to_object(state, talk);
    }
    search_chest(state, game, field_map, chests, host);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::field::{FieldMap, FieldObject, FieldState, MapLayer, NO_CHEST};
    use crate::input::pads::WORK_CONFIRM;
    use crate::system::game::Game;

    struct Host {
        texts: Vec<(u8, bool, u8)>,
        talked: Vec<u8>,
    }
    impl FieldTalkHost for Host {
        fn field_dialogue_start(
            &mut self,
            _state: &mut FieldState,
            text: u8,
            own_text: bool,
            place: u8,
        ) {
            self.texts.push((text, own_text, place));
        }
        fn event_talk_to_object(&mut self, _state: &mut FieldState, object: u8) {
            self.talked.push(object);
        }
    }

    fn map() -> FieldMap {
        FieldMap {
            layers: [MapLayer {
                column_mask: 63,
                row_mask: 63,
                ..MapLayer::default()
            }; 3],
            chests: [[NO_CHEST; 64]; 64],
            ..FieldMap::default()
        }
    }

    #[test]
    fn talk_partner_chest_search_and_talk_button_work() {
        let mut state = FieldState {
            object_count: 2,
            ..FieldState::default()
        };
        state.field_party.members = [0, NO_OBJECT, NO_OBJECT];
        state.field_party.player_control = true;
        state.field_objects[0] = FieldObject {
            x: 0x0200,
            y: 0x0200,
            facing: crate::field::FACE_RIGHT,
            ..FieldObject::default()
        };
        state.field_objects[1] = FieldObject {
            x: 0x0210,
            y: 0x0200,
            on_screen: true,
            ..FieldObject::default()
        };
        assert_eq!(field_talk_partner(&state), 1);
        state.field_objects[1].out_of_play = true;
        assert_eq!(field_talk_partner(&state), NO_OBJECT);
        state.field_objects[1].out_of_play = false;
        state.field_objects[1].x = 0x0200 + 0x300;
        assert_eq!(field_talk_partner(&state), NO_OBJECT);
        state.field_objects[0].x = 0x0300;
        state.field_objects[0].y = 0x0400;
        state.field_objects[0].facing = crate::field::FACE_RIGHT;
        state.field_objects[1].x = 0x0310;
        state.field_objects[1].y = 0x0400;
        state.field_objects[1].on_screen = true;
        state.field_objects[1].out_of_play = false;
        let mut field_map = map();
        let chest = PlaceChest {
            column: 4,
            row: 4,
            holds: CHEST_ITEM,
            end: 0,
            what: 5,
            number: 7,
        };
        field_map.chests[4][4] = 0;
        let mut game = Game::default();
        let mut host = Host {
            texts: Vec::new(),
            talked: Vec::new(),
        };
        let chests = [chest];
        assert_eq!(
            field_chest_ahead(&state, &field_map, &chests).map(|c| c.number),
            Some(7)
        );
        field_check_talk_button(
            &mut state,
            &mut game,
            &field_map,
            &chests,
            WORK_CONFIRM,
            &mut host,
        );
        assert_eq!(host.talked, vec![1]);
        assert!(state.field_requests.chest);
        assert_eq!(game.bag_items[0], 5);
        assert_eq!(state.dialogue.writer.item, 5);
        assert_eq!(host.texts[0], (ChestText::Item as u8, true, 0));
        assert_eq!(state.dialogue.speaker, 0);
        assert_eq!(state.field_doors.chest.column, 4);
        state.dialogue.step = 0;
        state.field_requests.chest = false;
        host.texts.clear();
        field_check_talk_button(
            &mut state,
            &mut game,
            &field_map,
            &chests,
            WORK_CONFIRM,
            &mut host,
        );
        assert!(!state.field_requests.chest);
        assert_eq!(host.texts[0].0, ChestText::Empty as u8);
        state.dialogue.step = 0;
        state.field_objects[0].x = 0x0300;
        state.field_objects[0].y = 0x0400;
        state.field_objects[0].facing = crate::field::FACE_RIGHT;
        let money_chest = PlaceChest {
            column: 4,
            row: 4,
            holds: CHEST_MONEY,
            end: 0,
            what: 123,
            number: 8,
        };
        field_map.chests[4][4] = 0;
        host.texts.clear();
        field_check_talk_button(
            &mut state,
            &mut game,
            &field_map,
            &[money_chest],
            WORK_CONFIRM,
            &mut host,
        );
        assert_eq!(game.money, 123);
        assert_eq!(state.dialogue.writer.inserts[0], 123);
        assert_eq!(host.texts[0].0, ChestText::Money as u8);
        state.dialogue.wait = FOR_THE_BUTTON;
        host.talked.clear();
        field_check_talk_button(
            &mut state,
            &mut game,
            &field_map,
            &[],
            WORK_CONFIRM,
            &mut host,
        );
        assert_eq!(state.dialogue.wait, 0);
        assert!(host.talked.is_empty());
        host.talked.clear();
        state.dialogue.wait = 0;
        field_check_talk_button(
            &mut state,
            &mut game,
            &field_map,
            &[],
            0,
            &mut host,
        );
        assert!(host.talked.is_empty());
        state.field_party.members = [NO_OBJECT, NO_OBJECT, NO_OBJECT];
        assert_eq!(field_talk_partner(&state), NO_OBJECT);
    }

    #[test]
    fn talk_reach_carry_aside_and_bare_rules_match_the_original() {
        let mut state = FieldState {
            object_count: 3,
            ..FieldState::default()
        };
        // Leader is object 2; object 1 has the carry clear, so 0x1C0 away
        // is 0x1BF after the extra subtraction and is in reach.
        state.field_party.members = [2, NO_OBJECT, NO_OBJECT];
        state.field_objects[2] = FieldObject {
            x: 0x0200,
            y: 0x0200,
            facing: crate::field::FACE_RIGHT,
            ..FieldObject::default()
        };
        state.field_objects[1] = FieldObject {
            x: 0x0200 + 0x1C0,
            y: 0x0200,
            on_screen: true,
            object_type: crate::field::OBJECT_PERSON,
            ..FieldObject::default()
        };
        assert_eq!(field_talk_partner(&state), 1);
        // The same position with the leader first has carry set and fails.
        state.field_party.members = [0, NO_OBJECT, NO_OBJECT];
        state.field_objects[0] = state.field_objects[2].clone();
        assert_eq!(field_talk_partner(&state), NO_OBJECT);
        // Side 0xC0 is allowed on the positive side, but -0xC0 is not.
        state.field_objects[0].x = 0x1000;
        state.field_objects[0].y = 0x1000;
        state.field_objects[1].x = 0x1100;
        state.field_objects[1].y = 0x1000 + 0xC0;
        assert_eq!(field_talk_partner(&state), 1);
        state.field_objects[1].y = 0x1000u16.wrapping_sub(0xC0);
        assert_eq!(field_talk_partner(&state), NO_OBJECT);
        // A no-sprite (bare) candidate skips the leader exclusion and keeps
        // the carry set, so a bare one on the same spot can be the partner,
        // while a lower-numbered person on the same spot has carry clear.
        state.field_party.members = [2, NO_OBJECT, NO_OBJECT];
        state.field_objects[2].x = 0x1000;
        state.field_objects[2].y = 0x1000;
        state.field_objects[1].x = 0x1000;
        state.field_objects[1].y = 0x1000;
        state.field_objects[1].object_type = crate::field::OBJECT_PERSON;
        assert_eq!(field_talk_partner(&state), NO_OBJECT);
        state.field_objects[1].object_type = crate::field::OBJECT_BARE;
        assert_eq!(field_talk_partner(&state), 1);
    }
}
