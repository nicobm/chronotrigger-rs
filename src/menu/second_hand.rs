//! `second_hand.c`: tasks that keep a second hand, a hand at each character
//! or the arrows of a long list on the screen beside what the screens do.

use crate::menu::pad_cursor::menu_sprite_show;
use crate::menu::{
    MenuState, MenuTaskStartHost, GOES_UP, LOOK_HFLIP, LOOK_IN_FRONT, LOOK_VFLIP,
    MENU_HANDS, SLOT_BAR, SLOT_SECOND_HAND, SPRITE_ARROWS, SPRITE_SECOND_HAND,
    SPRITE_TILE_ARROW, SPRITE_TILE_HAND, TASK_ALL_HANDS, TASK_BAG_HAND, TASK_ORDER_HAND,
    TASK_SCROLL_BAR, TASK_SHOP_HAND, BAG_ROWS_IN_SIGHT,
};
use crate::system::flow::{flow_wait, Flow};
use crate::video::picture::Picture;

const BLINK_FRAMES: u8 = 3;
const PARTY: usize = 3;
const SCREEN_LINES: i32 = 224;
const MENU_SPRITES: usize = 80 + 9 * 24;

/// The second hands and the scroll bar's state.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SecondHandState {
    pub second_hand_row: u8,
    pub second_hand_scroll: u8,
    pub second_hand_list_scroll: u8,
    pub second_hand_speed: u8,
    pub second_hand_shift: i16,
    pub scroll_bar_column: u8,
    pub scroll_bar_line: u8,
    pub scroll_bar_end: u8,
    pub scroll_bar_position: u8,
    pub scroll_bar_step: u16,
    pub scroll_bar_off: bool,
    pub hand_clocks: [u8; PARTY],
    pub hands_hidden: u8,
    pub second_hand_mirrored: bool,
    pub scroll_bar_clock: u8,
    pub scroll_bar_seen: bool,
}

impl Default for SecondHandState {
    fn default() -> Self {
        Self {
            second_hand_row: 0,
            second_hand_scroll: 0,
            second_hand_list_scroll: 0,
            second_hand_speed: 3,
            second_hand_shift: 0,
            scroll_bar_column: 0,
            scroll_bar_line: 0,
            scroll_bar_end: 0,
            scroll_bar_position: 0,
            scroll_bar_step: 0,
            scroll_bar_off: false,
            hand_clocks: [0; PARTY],
            hands_hidden: 0,
            second_hand_mirrored: false,
            scroll_bar_clock: 0,
            scroll_bar_seen: false,
        }
    }
}

/// A picture 2 dots to the right of a place of the table, and a line higher.
fn mark_at(
    state: &MenuState,
    picture: &mut Picture,
    sprite: u8,
    place: u8,
    lines_down: i32,
    tile: u16,
    look: u8,
) {
    let at = state
        .hand_places
        .get(usize::from(place) % MENU_HANDS)
        .copied()
        .unwrap_or_default();
    menu_sprite_show(
        picture,
        usize::from(sprite),
        i32::from(at.x) + 2,
        i32::from(at.y) - 1 + lines_down,
        tile,
        look,
    );
}

fn hand_at(
    state: &MenuState,
    picture: &mut Picture,
    sprite: u8,
    place: u8,
    lines_down: i32,
    look: u8,
) {
    mark_at(state, picture, sprite, place, lines_down, SPRITE_TILE_HAND, look);
}

/// `MenuHandPlace_a16`: the word of a place with two added to it. The
/// original adds 2 to the whole word, so the carry from the column can move
/// the line down, and the line is not moved up by one as `MenuHandPlace` does.
fn hand_at_wide(
    state: &MenuState,
    picture: &mut Picture,
    sprite: u8,
    place: u8,
    look: u8,
) {
    let at = state
        .hand_places
        .get(usize::from(place) % MENU_HANDS)
        .copied()
        .unwrap_or_default();
    let word = u16::from_le_bytes([at.x, at.y]).wrapping_add(2);
    menu_sprite_show(
        picture,
        usize::from(sprite),
        i32::from(word as u8),
        i32::from((word >> 8) as u8),
        SPRITE_TILE_HAND,
        look,
    );
}

fn second_look(state: &MenuState) -> u8 {
    LOOK_IN_FRONT
        | if state.second_hand.second_hand_mirrored {
            LOOK_HFLIP
        } else {
            0
        }
}

/// A count of frames runs down; when it is over the hand appears or
/// disappears, and it begins again.
fn count_down(state: &mut MenuState, hand: usize, frames: u8) {
    if let Some(clock) = state.second_hand.hand_clocks.get_mut(hand) {
        if *clock == 0 {
            state.second_hand.hands_hidden ^= 1 << hand;
            *clock = frames;
        } else {
            *clock = clock.wrapping_sub(1);
        }
    }
}

/// `MenuBlinkCount`, `MenuBlink`, `MenuBlinkAtSpeed`: counts for the blinking
/// of the second hand and says whether it is seen now.
fn menu_blink_count(state: &mut MenuState, frames: u8) -> bool {
    count_down(state, 0, frames);
    state.second_hand.hands_hidden & 1 == 0
}

/// `MenuStartBagHand`: leaves a blinking hand at the first of two things that
/// are to change places in the bag.
pub fn menu_start_bag_hand(state: &mut MenuState, host: &mut dyn MenuTaskStartHost) {
    state.second_hand.second_hand_shift = 0;
    host.menu_task_start(SLOT_SECOND_HAND, TASK_BAG_HAND);
}

/// `MenuBagHandTask`, `MenuDrawBagHand`: the task that keeps the hand at the
/// first thing, wherever the list has taken its row, as long as that is on
/// the screen.
pub fn menu_bag_hand_task(
    state: &mut MenuState,
    picture: &mut Picture,
    bag_scroll: u8,
    places_a_row: u8,
) -> Flow {
    let row = (i32::from(state.second_hand.second_hand_scroll) - i32::from(bag_scroll))
        * i32::from(places_a_row)
        + i32::from(state.second_hand.second_hand_row);
    if menu_blink_count(state, BLINK_FRAMES)
        && row >= 0
        && row < i32::from(BAG_ROWS_IN_SIGHT) * i32::from(places_a_row)
    {
        hand_at(
            state,
            picture,
            SPRITE_SECOND_HAND,
            row as u8,
            i32::from(state.second_hand.second_hand_shift),
            0,
        );
    }
    flow_wait()
}

/// `MenuStartOrderHand`: leaves a blinking hand at the first of two
/// characters who are to change places. It is turned as the hand was.
pub fn menu_start_order_hand(
    state: &mut MenuState,
    picture: &Picture,
    host: &mut dyn MenuTaskStartHost,
) {
    state.second_hand.second_hand_mirrored = picture
        .sprites
        .get(usize::from(SPRITE_HAND_INDEX))
        .is_some_and(|sprite| sprite.hflip);
    host.menu_task_start(SLOT_SECOND_HAND, TASK_ORDER_HAND);
}

const SPRITE_HAND_INDEX: u8 = 28;

/// `MenuOrderHandTask`: the task that keeps the hand at the first character.
/// The active ones stand still; the others move with their list, and when
/// that has taken the row off the screen there is no hand.
pub fn menu_order_hand_task(
    state: &mut MenuState,
    picture: &mut Picture,
    order_list_scroll: u8,
) -> Flow {
    const ROW_LINES: i32 = 48;
    const HAND_LINES: i32 = 16;
    if menu_blink_count(state, BLINK_FRAMES) {
        let mut moved = 0i32;
        if state.second_hand.second_hand_row >= PARTY as u8 {
            moved = (i32::from(state.second_hand.second_hand_list_scroll)
                - i32::from(order_list_scroll))
                * ROW_LINES;
            let top = i32::from(
                state
                    .hand_places
                    .get(usize::from(state.second_hand.second_hand_row) % MENU_HANDS)
                    .map_or(0, |place| place.y),
            ) + moved;
            if top <= -HAND_LINES || top >= SCREEN_LINES {
                return flow_wait();
            }
            moved += i32::from(state.second_hand.second_hand_shift);
        }
        hand_at(
            state,
            picture,
            SPRITE_SECOND_HAND,
            state.second_hand.second_hand_row,
            moved,
            second_look(state),
        );
    }
    flow_wait()
}

/// `MenuStartShopHand`: leaves a blinking mark at the shop's choice.
pub fn menu_start_shop_hand(state: &mut MenuState, host: &mut dyn MenuTaskStartHost) {
    state.second_hand.second_hand_speed = BLINK_FRAMES;
    host.menu_task_start(SLOT_SECOND_HAND, TASK_SHOP_HAND);
}

/// `MenuShopHandTask`, `MenuDrawShopHand`: the task that keeps the mark at
/// the shop's choice: an arrow that points down, where the hand would be.
pub fn menu_shop_hand_task(state: &mut MenuState, picture: &mut Picture) -> Flow {
    let speed = state.second_hand.second_hand_speed;
    if menu_blink_count(state, speed) {
        mark_at(
            state,
            picture,
            SPRITE_SECOND_HAND,
            state.second_hand.second_hand_row,
            0,
            SPRITE_TILE_ARROW,
            LOOK_IN_FRONT | LOOK_VFLIP,
        );
    }
    flow_wait()
}

/// `MenuStartAllHands`: shows a hand at every active character, for something
/// that works on the whole party. They blink one after the other.
pub fn menu_start_all_hands(state: &mut MenuState, host: &mut dyn MenuTaskStartHost) {
    const FIRST_CLOCKS: [u8; PARTY] = [3, 1, 2];
    state.second_hand.hand_clocks = FIRST_CLOCKS;
    state.second_hand.hands_hidden = 1 << 1;
    host.menu_task_start(SLOT_SECOND_HAND, TASK_ALL_HANDS);
}

/// `MenuAllHandsTask`, `MenuDrawAllHands`: the task that keeps a hand at every
/// active character, from second_hand_row on, and none elsewhere.
pub fn menu_all_hands_task(
    state: &mut MenuState,
    picture: &mut Picture,
    party_count: u8,
) -> Flow {
    state.cursor.cursor_hidden = true;
    for hand in 0..PARTY {
        count_down(state, hand, BLINK_FRAMES);
        if hand < usize::from(party_count) && (state.second_hand.hands_hidden >> hand) & 1 == 0 {
            hand_at_wide(
                state,
                picture,
                SPRITE_SECOND_HAND + hand as u8,
                state.second_hand.second_hand_row.wrapping_add(hand as u8),
                LOOK_IN_FRONT,
            );
        }
    }
    flow_wait()
}

/// `MenuStartScrollBar`: starts the arrows that show how far a long list has
/// gone.
pub fn menu_start_scroll_bar(state: &mut MenuState, host: &mut dyn MenuTaskStartHost) {
    state.second_hand.scroll_bar_off = false;
    host.menu_task_start(SLOT_BAR, TASK_SCROLL_BAR);
}

/// The two lines of the scroll arrows, from `place_arrows` in the original.
/// The sum of the high product and the first line carries into the low
/// product, and that carry runs on into the lower arrow's eight lines.
fn menu_place_arrows(state: &MenuState) -> (u8, u8, bool) {
    let position = state.second_hand.scroll_bar_position;
    let step = state.second_hand.scroll_bar_step;
    let fraction = (step & 0xFF) as u8;
    let lines = (step >> 8) as u8;
    let high = ((u16::from(position) * u16::from(fraction)) >> 8) as u8;
    let low = ((u16::from(position) * u16::from(lines)) & 0xFF) as u8;
    let line = state.second_hand.scroll_bar_line;

    let (sum, carry) = high.overflowing_add(line);
    let with_carry = u16::from(sum) + u16::from(low) + u16::from(carry);
    let upper = with_carry as u8;
    let carry_after = with_carry > 0xFF;
    let lower = upper
        .wrapping_add(8)
        .wrapping_add(u8::from(carry_after));
    (upper, lower, state.second_hand.scroll_bar_end != 0)
}

/// `MenuScrollBarTask`: the task that shows with two blinking arrows how far
/// a list has gone and which way it goes on.
pub fn menu_scroll_bar_task(state: &mut MenuState, picture: &mut Picture) -> Flow {
    const BLINK: u8 = 8;
    if state.second_hand.scroll_bar_clock == 0 {
        state.second_hand.scroll_bar_clock = BLINK;
        state.second_hand.scroll_bar_seen = !state.second_hand.scroll_bar_seen;
    }
    state.second_hand.scroll_bar_clock = state.second_hand.scroll_bar_clock.wrapping_sub(1);
    let (upper, lower, can_place) = menu_place_arrows(state);
    let looks = state.second_hand.scroll_bar_seen
        && !state.second_hand.scroll_bar_off
        && can_place;
    if looks && state.second_hand.scroll_bar_position != 0 {
        menu_sprite_show(
            picture,
            usize::from(SPRITE_ARROWS),
            i32::from(state.second_hand.scroll_bar_column),
            i32::from(upper),
            SPRITE_TILE_ARROW,
            LOOK_IN_FRONT,
        );
    }
    if looks && state.second_hand.scroll_bar_position < state.second_hand.scroll_bar_end {
        menu_sprite_show(
            picture,
            usize::from(SPRITE_ARROWS) + 1,
            i32::from(state.second_hand.scroll_bar_column),
            i32::from(lower),
            SPRITE_TILE_ARROW,
            LOOK_IN_FRONT | LOOK_VFLIP,
        );
    }
    flow_wait()
}

const _: () = {
    let _ = (MENU_SPRITES, GOES_UP);
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::tables::menus::HandPlace;
    use crate::menu::SPRITE_HAND;
    use crate::video::picture::VideoResources;

    struct Host {
        tasks: Vec<(u8, u8)>,
    }
    impl MenuTaskStartHost for Host {
        fn menu_task_start(&mut self, slot: u8, task: u8) {
            self.tasks.push((slot, task));
        }
    }

    #[test]
    fn second_hand_tasks_blink_and_place_marks() {
        let mut resources = VideoResources::new();
        let mut state = MenuState::new(&mut resources);
        let mut picture = Picture::new();
        state.hand_places[2] = HandPlace {
            x: 10,
            y: 20,
            ..HandPlace::default()
        };
        let mut host = Host { tasks: Vec::new() };
        menu_start_bag_hand(&mut state, &mut host);
        assert_eq!(host.tasks, vec![(SLOT_SECOND_HAND, TASK_BAG_HAND)]);
        state.second_hand.second_hand_scroll = 1;
        state.second_hand.second_hand_row = 2;
        state.second_hand.hand_clocks[0] = 1;
        state.second_hand.hands_hidden = 0;
        menu_bag_hand_task(&mut state, &mut picture, 1, 1);
        assert_eq!(picture.sprites[usize::from(SPRITE_SECOND_HAND)].x, 12);
        assert_eq!(picture.sprites[usize::from(SPRITE_SECOND_HAND)].y, 19);
        menu_start_shop_hand(&mut state, &mut host);
        state.second_hand.hand_clocks[0] = 1;
        state.second_hand.hands_hidden = 0;
        menu_shop_hand_task(&mut state, &mut picture);
        assert_eq!(picture.sprites[usize::from(SPRITE_SECOND_HAND)].tile, SPRITE_TILE_ARROW);
        assert!(picture.sprites[usize::from(SPRITE_SECOND_HAND)].vflip);

        menu_start_all_hands(&mut state, &mut host);
        assert_eq!(state.second_hand.hand_clocks, [3, 1, 2]);
        assert_eq!(state.second_hand.hands_hidden, 1 << 1);
        state.second_hand.second_hand_row = 0;
        state.hand_places[0] = HandPlace {
            x: 30,
            y: 40,
            ..HandPlace::default()
        };
        menu_all_hands_task(&mut state, &mut picture, 3);
        assert!(state.cursor.cursor_hidden);
        assert_eq!(state.second_hand.hands_hidden, 2);
        assert!(picture.sprites[usize::from(SPRITE_SECOND_HAND)].shown);
        assert!(!picture.sprites[usize::from(SPRITE_SECOND_HAND) + 1].shown);
        assert_eq!(picture.sprites[usize::from(SPRITE_SECOND_HAND)].x, 32);
        assert_eq!(picture.sprites[usize::from(SPRITE_SECOND_HAND)].y, 40);

        picture.sprites[usize::from(SPRITE_HAND)].hflip = true;
        menu_start_order_hand(&mut state, &picture, &mut host);
        assert!(state.second_hand.second_hand_mirrored);
        state.second_hand.second_hand_row = 4;
        state.second_hand.second_hand_list_scroll = 2;
        state.second_hand.hands_hidden = 0;
        menu_order_hand_task(&mut state, &mut picture, 0);
        assert!(picture.sprites[usize::from(SPRITE_SECOND_HAND)].hflip);

        menu_start_scroll_bar(&mut state, &mut host);
        state.second_hand.scroll_bar_column = 5;
        state.second_hand.scroll_bar_line = 10;
        state.second_hand.scroll_bar_end = 4;
        state.second_hand.scroll_bar_position = 2;
        state.second_hand.scroll_bar_step = 16;
        state.second_hand.scroll_bar_clock = 0;
        state.second_hand.scroll_bar_seen = false;
        menu_scroll_bar_task(&mut state, &mut picture);
        assert!(picture.sprites[usize::from(SPRITE_ARROWS)].shown);
        assert!(picture.sprites[usize::from(SPRITE_ARROWS) + 1].shown);
        assert_eq!(host.tasks.len(), 5);

        // The original carries the overflow of the upper sum down into the
        // lower arrow, so the lower arrow is one line further than +8.
        state.second_hand.scroll_bar_column = 7;
        state.second_hand.scroll_bar_line = 20;
        state.second_hand.scroll_bar_end = 100;
        state.second_hand.scroll_bar_position = 60;
        state.second_hand.scroll_bar_step = 0x0400;
        state.second_hand.scroll_bar_clock = 5;
        state.second_hand.scroll_bar_seen = true;
        state.second_hand.scroll_bar_off = false;
        menu_scroll_bar_task(&mut state, &mut picture);
        assert_eq!(picture.sprites[usize::from(SPRITE_ARROWS)].y, 4);
        assert_eq!(picture.sprites[usize::from(SPRITE_ARROWS) + 1].y, 13);

        // With no last position the original draws no arrows at all.
        picture.sprites[usize::from(SPRITE_ARROWS)].shown = false;
        picture.sprites[usize::from(SPRITE_ARROWS) + 1].shown = false;
        state.second_hand.scroll_bar_end = 0;
        state.second_hand.scroll_bar_clock = 5;
        state.second_hand.scroll_bar_seen = true;
        menu_scroll_bar_task(&mut state, &mut picture);
        assert!(!picture.sprites[usize::from(SPRITE_ARROWS)].shown);
        assert!(!picture.sprites[usize::from(SPRITE_ARROWS) + 1].shown);
    }
}
