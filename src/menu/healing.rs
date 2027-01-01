//! `healing.c`: healing in the menus: giving hit points and magic points back,
//! and the numbers that jump up over the figures of those who got some.

use crate::menu::text_codes::MenuTextState;
use crate::menu::{
    menu_colours, MenuState, SPRITE_TILE_DIGITS, SPRITES_NUMBERS, SLOT_NUMBERS, TASK_NUMBERS,
};
use crate::system::flow::{flow_done, flow_wait, Flow, FlowChain};
use crate::system::game::{Game, CHARACTERS};
use crate::video::picture::{Picture, Sprite};

const PARTY: usize = 3;
const NUMBER_HP: usize = 0;
const NUMBER_MP: usize = 1;
const NUMBER_KINDS: usize = 2;
const NUMBER_FIRST_COLOUR: usize = 128 + 4;
const NUMBER_COLOURS: usize = 4;
const NO_NUMBER: i16 = -1;
const MOST_SHOWN: u32 = 999;
const MP_HEIGHTS: usize = 42;
const HEIGHTS_END: u8 = 255;
const SOUNDS: [u8; NUMBER_KINDS] = [6, 7];

/// `Healing`: what is given back and how much.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Healing {
    pub hp: bool,
    pub mp: bool,
    pub for_all: bool,
    pub everything: bool,
    pub always_the_same: bool,
    pub strength: u8,
    pub times: u8,
}

/// The healing screen's and the jumping numbers' state.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MenuHealState {
    pub healing: Healing,
    pub target_row: u8,
    pub target_first_row: u8,
    pub target_has_points: bool,
    pub target_can_use: bool,
    pub numbers_shown: [[i16; PARTY]; NUMBER_KINDS],
}

impl Default for MenuHealState {
    fn default() -> Self {
        Self {
            healing: Healing::default(),
            target_row: 0,
            target_first_row: 0,
            target_has_points: false,
            target_can_use: false,
            numbers_shown: [[NO_NUMBER; PARTY]; NUMBER_KINDS],
        }
    }
}

/// What healing and its numbers ask of the task and sound loops.
pub trait HealingHost {
    fn menu_task_start(&mut self, slot: u8, task: u8);
    fn menu_task_runs(&self, slot: u8) -> bool;
    fn menu_sound_lower_voices(&mut self, state: &mut MenuState, effect: u8);
}

/// `MenuHealAmounts`: works out how much each of the three gets back, for
/// both kinds: so many times the strength, with a little chance more.
fn menu_heal_amounts(
    heal: &Healing,
    menu_frame_count: u8,
    random_numbers: &[u8],
    amounts: &mut [[u16; PARTY]; NUMBER_KINDS],
) {
    const AMOUNTS: usize = NUMBER_KINDS * PARTY;
    const RANDOM_NUMBERS: usize = 256;
    for n in 0..AMOUNTS {
        let mut amount = u32::from(heal.strength) * u32::from(heal.times);
        if !heal.always_the_same {
            let at = (i32::from(menu_frame_count) + AMOUNTS as i32 - 1 - n as i32)
                .rem_euclid(RANDOM_NUMBERS as i32) as usize;
            let chance = random_numbers
                .get(at % random_numbers.len().max(1))
                .copied()
                .unwrap_or(0);
            amount += u32::from(chance) * (u32::from(heal.strength) + 1) / RANDOM_NUMBERS as u32;
        }
        amounts[n / PARTY][n % PARTY] = amount as u16;
    }
}

fn give_back(points: &mut u16, most: u16, mut amount: u16, everything: bool) -> u16 {
    if everything {
        amount = most;
    }
    if u32::from(amount) > MOST_SHOWN {
        amount = MOST_SHOWN as u16;
    }
    let sum = u32::from(*points) + u32::from(amount);
    *points = if sum < u32::from(most) { sum as u16 } else { most };
    amount
}

fn no_numbers(state: &mut MenuState) {
    for row in 0..PARTY {
        state.heal.numbers_shown[NUMBER_HP][row] = NO_NUMBER;
        state.heal.numbers_shown[NUMBER_MP][row] = NO_NUMBER;
    }
}

/// `MenuHeal`: gives hit points, magic points or both back to the chosen
/// character or to the whole party.
pub fn menu_heal(
    state: &mut MenuState,
    text: &MenuTextState,
    game: &mut Game,
    menu_frame_count: u8,
    random_numbers: &[u8],
) {
    no_numbers(state);
    let healing = state.heal.healing;
    let mut amounts = [[0u16; PARTY]; NUMBER_KINDS];
    menu_heal_amounts(&healing, menu_frame_count, random_numbers, &mut amounts);
    for row in 0..PARTY.min(usize::from(text.party_count)) {
        let character = usize::from(
            text.member_list
                .get(row)
                .copied()
                .unwrap_or(0)
                % CHARACTERS as u8,
        );
        let Some(of) = game.characters.get_mut(character) else {
            continue;
        };
        if !healing.for_all && row != usize::from(state.heal.target_row) {
            continue;
        }
        if healing.hp {
            state.heal.numbers_shown[NUMBER_HP][row] = give_back(
                &mut of.hp,
                of.hp_most_with_gear,
                amounts[NUMBER_HP][row],
                healing.everything,
            ) as i16;
        }
        if healing.mp {
            state.heal.numbers_shown[NUMBER_MP][row] = give_back(
                &mut of.mp,
                of.mp_most,
                amounts[NUMBER_MP][row],
                healing.everything,
            ) as i16;
        }
    }
}

/// `MenuShowNumbers`: lets numbers_shown jump up over the figures, and waits
/// until they have gone.
pub fn menu_show_numbers(chain: &mut FlowChain, host: &mut dyn HealingHost) -> Flow {
    const BEGIN: u16 = 0;
    const SHOWING: u16 = 1;
    let (mut at, keep) = chain.enter::<()>();
    let flow = match at {
        BEGIN => {
            host.menu_task_start(SLOT_NUMBERS, TASK_NUMBERS);
            at = SHOWING;
            flow_wait()
        }
        SHOWING => {
            if host.menu_task_runs(SLOT_NUMBERS) {
                flow_wait()
            } else {
                flow_done()
            }
        }
        _ => flow_done(),
    };
    chain.leave(at, keep, flow)
}

/// `MenuHealAndShow`: heals and lets the numbers jump up over the figures.
#[allow(clippy::too_many_arguments)]
pub fn menu_heal_and_show(
    chain: &mut FlowChain,
    state: &mut MenuState,
    text: &MenuTextState,
    game: &mut Game,
    menu_frame_count: u8,
    random_numbers: &[u8],
    picture: &mut Picture,
    number_colours: &[u16],
    host: &mut dyn HealingHost,
) -> Flow {
    const BEGIN: u16 = 0;
    const SHOWING: u16 = 1;
    let (mut at, keep) = chain.enter::<()>();
    let flow = match at {
        BEGIN => {
            menu_heal(state, text, game, menu_frame_count, random_numbers);
            menu_colours(
                picture,
                NUMBER_FIRST_COLOUR,
                number_colours.get(..NUMBER_COLOURS).unwrap_or(&[]),
            );
            at = SHOWING;
            if menu_show_numbers(chain, host) == Flow::Waits {
                Flow::Waits
            } else {
                Flow::Done
            }
        }
        SHOWING => {
            if menu_show_numbers(chain, host) == Flow::Waits {
                Flow::Waits
            } else {
                Flow::Done
            }
        }
        _ => flow_done(),
    };
    chain.leave(at, keep, flow)
}

/// `MenuShowRise`: a 1 jumps up over the figure of the one in target_row, for
/// a figure that was raised by one for good.
pub fn menu_show_rise(
    chain: &mut FlowChain,
    state: &mut MenuState,
    picture: &mut Picture,
    letter_colours: &[u16],
    host: &mut dyn HealingHost,
) -> Flow {
    const BEGIN: u16 = 0;
    const SHOWING: u16 = 1;
    let (mut at, keep) = chain.enter::<()>();
    let flow = match at {
        BEGIN => {
            no_numbers(state);
            let row = usize::from(state.heal.target_row) % PARTY;
            state.heal.numbers_shown[NUMBER_HP][row] = 1;
            menu_colours(
                picture,
                NUMBER_FIRST_COLOUR,
                letter_colours.get(..NUMBER_COLOURS).unwrap_or(&[]),
            );
            at = SHOWING;
            if menu_show_numbers(chain, host) == Flow::Waits {
                Flow::Waits
            } else {
                Flow::Done
            }
        }
        SHOWING => {
            if menu_show_numbers(chain, host) == Flow::Waits {
                Flow::Waits
            } else {
                Flow::Done
            }
        }
        _ => flow_done(),
    };
    chain.leave(at, keep, flow)
}

/// `MenuDrawNumber`: draws one number over a figure, so many dots above it
/// and in the middle of it.
fn menu_draw_number(
    picture: &mut Picture,
    mut sprite: usize,
    mut number: u32,
    x: i16,
    y: i16,
    height: u8,
) -> usize {
    const TEN: u32 = 10;
    const DIGIT_DOTS: i32 = 8;
    const IN_FRONT: u8 = 3;
    let mut digits = 1usize;
    let mut rest = number / TEN;
    while rest != 0 {
        digits += 1;
        rest /= TEN;
    }
    let mut n = digits;
    while n != 0 {
        n -= 1;
        let tile = SPRITE_TILE_DIGITS + (number % TEN) as u16;
        let px = i32::from(x) + (n as i32 * DIGIT_DOTS) - (digits as i32 * DIGIT_DOTS / 2);
        let py = i32::from(y) - i32::from(height);
        if let Some(slot) = picture.sprites.get_mut(sprite) {
            *slot = Sprite {
                x: px as i16,
                y: py as i16,
                tile,
                priority: IN_FRONT,
                shown: true,
                ..Sprite::default()
            };
        }
        sprite += 1;
        number /= TEN;
    }
    sprite
}

fn any_number(state: &MenuState, kind: usize) -> bool {
    (0..PARTY).any(|row| state.heal.numbers_shown[kind][row] != NO_NUMBER)
}

fn height_in_frame(kind: usize, frame: u8, number_heights: &[u8]) -> u8 {
    let at = if kind == NUMBER_MP { MP_HEIGHTS } else { 0 } + usize::from(frame);
    let height = number_heights.get(at).copied().unwrap_or(HEIGHTS_END);
    if height != HEIGHTS_END { height } else { 0 }
}

#[derive(Clone, Copy, Debug, Default)]
struct NumbersKeep {
    kind: u8,
    frame: u8,
}

/// `MenuNumbersTask`, `MenuJumpNumbers`: the task that lets the numbers jump
/// up and stand for a while: first the hit points, then the magic points,
/// each with a sound of its own.
pub fn menu_numbers_task(
    chain: &mut FlowChain,
    state: &mut MenuState,
    text: &MenuTextState,
    picture: &mut Picture,
    number_heights: &[u8],
    host: &mut dyn HealingHost,
) -> Flow {
    let (at, mut keep) = chain.enter::<NumbersKeep>();
    let flow = if usize::from(keep.kind) >= NUMBER_KINDS {
        flow_done()
    } else {
        while usize::from(keep.kind) < NUMBER_KINDS
            && (!any_number(state, usize::from(keep.kind))
                || height_in_frame(
                    usize::from(keep.kind),
                    keep.frame,
                    number_heights,
                ) == 0)
        {
            keep.kind = keep.kind.saturating_add(1);
            keep.frame = 0;
        }
        if usize::from(keep.kind) == NUMBER_KINDS {
            flow_done()
        } else {
            let kind = usize::from(keep.kind);
            if keep.frame == 0 {
                host.menu_sound_lower_voices(state, SOUNDS[kind]);
            }
            let height = height_in_frame(kind, keep.frame, number_heights);
            let mut sprite = usize::from(SPRITES_NUMBERS);
            for row in 0..PARTY.min(usize::from(text.party_count)) {
                let number = state.heal.numbers_shown[kind][row];
                if number != NO_NUMBER {
                    let figure_index = usize::from(
                        text.member_list
                            .get(row)
                            .copied()
                            .unwrap_or(0)
                            % CHARACTERS as u8,
                    );
                    let figure = state
                        .figures
                        .get(figure_index)
                        .copied()
                        .unwrap_or_default();
                    sprite = menu_draw_number(
                        picture,
                        sprite,
                        number as u32,
                        figure.x,
                        figure.y,
                        height,
                    );
                }
            }
            keep.frame = keep.frame.wrapping_add(1);
            flow_wait()
        }
    };
    chain.leave(at, keep, flow)
}

const _: () = {
    let _ = (NUMBER_COLOURS, NUMBER_FIRST_COLOUR);
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::menu::text_codes::MenuTextState;
    use crate::menu::{SPRITE_TILE_DIGITS, SPRITES_NUMBERS};
    use crate::video::picture::VideoResources;

    struct Host {
        started: Vec<(u8, u8)>,
        runs: bool,
        sounds: Vec<u8>,
    }
    impl HealingHost for Host {
        fn menu_task_start(&mut self, slot: u8, task: u8) {
            self.started.push((slot, task));
        }
        fn menu_task_runs(&self, _slot: u8) -> bool {
            self.runs
        }
        fn menu_sound_lower_voices(&mut self, _state: &mut MenuState, effect: u8) {
            self.sounds.push(effect);
        }
    }

    #[test]
    fn heal_amounts_points_numbers_and_tasks_work() {
        let mut resources = VideoResources::new();
        let mut state = MenuState::new(&mut resources);
        let mut game = Game::default();
        let text = MenuTextState {
            party_count: 1,
            member_list: [0; crate::system::game::MARCHERS + 1],
            ..MenuTextState::default()
        };
        game.characters[0].hp = 10;
        game.characters[0].hp_most_with_gear = 100;
        game.characters[0].mp = 3;
        game.characters[0].mp_most = 20;
        state.heal.healing = Healing {
            hp: true,
            mp: true,
            for_all: true,
            everything: false,
            always_the_same: true,
            strength: 5,
            times: 2,
        };
        state.figures[0].x = 40;
        state.figures[0].y = 60;
        let random = vec![128u8; 256];
        menu_heal(&mut state, &text, &mut game, 0, &random);
        assert_eq!(game.characters[0].hp, 20);
        assert_eq!(game.characters[0].mp, 13);
        assert_eq!(state.heal.numbers_shown[0][0], 10);
        assert_eq!(state.heal.numbers_shown[1][0], 10);

        let mut picture = Picture::new();
        let mut chain = FlowChain::new();
        let mut host = Host {
            started: Vec::new(),
            runs: true,
            sounds: Vec::new(),
        };
        let flow = menu_heal_and_show(
            &mut chain,
            &mut state,
            &text,
            &mut game,
            0,
            &random,
            &mut picture,
            &[1, 2, 3, 4],
            &mut host,
        );
        assert_eq!(flow, Flow::Waits);
        assert_eq!(host.started, vec![(SLOT_NUMBERS, TASK_NUMBERS)]);
        assert_eq!(picture.colours[NUMBER_FIRST_COLOUR], 1);

        state.heal.numbers_shown = [[NO_NUMBER; PARTY]; NUMBER_KINDS];
        state.heal.numbers_shown[NUMBER_HP][0] = 12;
        state.heal.numbers_shown[NUMBER_MP][0] = 3;
        let heights = vec![10u8; 84];
        let mut numbers_chain = FlowChain::new();
        let flow = menu_numbers_task(
            &mut numbers_chain,
            &mut state,
            &text,
            &mut picture,
            &heights,
            &mut host,
        );
        assert_eq!(flow, Flow::Waits);
        assert_eq!(host.sounds, vec![6]);
        assert_eq!(
            picture.sprites[usize::from(SPRITES_NUMBERS)].tile,
            SPRITE_TILE_DIGITS + 2
        );
        assert_eq!(
            picture.sprites[usize::from(SPRITES_NUMBERS) + 1].tile,
            SPRITE_TILE_DIGITS + 1
        );
        let _ = (NUMBER_COLOURS, NO_NUMBER);
    }
}
