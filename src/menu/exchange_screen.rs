//! `exchange_screen.c`: the screen for changing the party that the game opens
//! outside the menu: its steps, the song it plays, and the moving pattern
//! behind it.

use crate::video::picture::VideoResources;
use crate::menu::order_drawing::menu_order_draw;
use crate::menu::order_moves::menu_order_move_hand;
use crate::menu::order_screen::{
    menu_order_find_place, menu_order_take, OrderHost, ORDER_FIXED, SCREEN_MAIN,
};
use crate::menu::order_drawing::menu_order_open;
use crate::menu::pictures_made::menu_exchange_waves;
use crate::menu::picture_fade::menu_fade_out;
use crate::menu::text_codes::MenuTextState;
use crate::menu::{
    MenuState, SLOT_FADE, SLOT_NUMBERS, SLOT_TEXT, TASK_EXCHANGE_PATTERN, TASK_EXCHANGE_SONG,
};
use crate::sound::{
    SOUND_FULL, SOUND_SONG_KEEP, SOUND_SONG_SECOND_PART, SOUND_SONG_VOLUME,
};
use crate::system::flow::{flow_done, flow_wait, Flow, FlowChain};
use crate::system::game::{story_byte, Game};
use crate::video::picture::Picture;

const EXCHANGE_SONG: u8 = 0x3E;
const SONG_TURNED_DOWN: u8 = 1;
const SONG_STAYS: u8 = 0x40;
const SONG_FLAGS: u8 = 0x10;
const SCREEN_LEAVE: u8 = 15;
const SONG_PLAYS_ON: u8 = 0;
const SONG_FADES: u8 = 1;
const SONG_CHANGED: u8 = 2;

/// The exchange screen's song state.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MenuExchangeState {
    pub song_state: u8,
    pub song_before: u8,
}

impl Default for MenuExchangeState {
    fn default() -> Self {
        Self {
            song_state: SONG_PLAYS_ON,
            song_before: 0,
        }
    }
}

/// What the exchange screen asks of the sound, task and order modules.
pub trait ExchangeHost: OrderHost {
    fn menu_song_volume(&mut self, state: &mut MenuState, steps: u8, volume: u8);
    fn menu_task_start(&mut self, state: &mut MenuState, slot: u8, task: u8);
    fn menu_tasks_stop(&mut self, state: &mut MenuState, slots: u16);
    fn menu_fade_in(&mut self, state: &mut MenuState);
    fn sound_fade_left(&self) -> u8;
    fn sound_request(
        &mut self,
        state: &mut MenuState,
        command: u8,
        value_1: u8,
        value_2: u8,
        value_3: u8,
    );
    fn field_song_volume(&self) -> u8;
}

/// `MenuSongVolume`: has the song go to another volume, in so many of the
/// sound program's steps.
fn menu_song_volume(state: &mut MenuState, host: &mut dyn ExchangeHost, steps: u8, volume: u8) {
    host.menu_song_volume(state, steps, volume);
    let _ = SOUND_SONG_VOLUME;
}

/// `MenuExchangeSongStart`: turns the song that is playing down and has the
/// screen's own song played after it, unless the story forbids it or that
/// song is on already.
pub fn menu_exchange_song_start(
    state: &mut MenuState,
    text: &MenuTextState,
    game: &Game,
    host: &mut dyn ExchangeHost,
) {
    const STEPS: u8 = 8;
    if state.exchange.song_state == SONG_PLAYS_ON {
        state.exchange.song_before = if text.not_on_world_map {
            game.song
        } else {
            game.travel.song
        };
        if game.story[story_byte::SONG_FLAGS] & SONG_STAYS != 0
            || state.exchange.song_before == EXCHANGE_SONG
        {
            return;
        }
        menu_song_volume(state, host, STEPS, SONG_TURNED_DOWN);
        state.exchange.song_state = SONG_FADES;
    }
    if state.exchange.song_state == SONG_FADES {
        host.menu_task_start(state, SLOT_NUMBERS, TASK_EXCHANGE_SONG);
    }
}

/// `MenuExchangeSongTask`: task: plays the screen's own song as soon as the
/// old one has faded, which is kept as it stands.
pub fn menu_exchange_song_task(
    state: &mut MenuState,
    host: &mut dyn ExchangeHost,
) -> Flow {
    if host.sound_fade_left() != 0 {
        return flow_wait();
    }
    host.sound_request(state, SOUND_SONG_KEEP, EXCHANGE_SONG, 0, 0);
    menu_song_volume(state, host, 1, SOUND_FULL);
    state.exchange.song_state = SONG_CHANGED;
    flow_done()
}

/// `MenuExchangeSongBack`: lets the screen go dark and gives the game its song
/// back, if it was changed.
fn menu_exchange_song_back(
    chain: &mut FlowChain,
    state: &mut MenuState,
    picture: &mut Picture,
    host: &mut dyn ExchangeHost,
) -> Flow {
    const BEGIN: u16 = 0;
    const DARKER: u16 = 1;
    const SILENT: u16 = 2;
    const STEPS_DOWN: u8 = 8;
    const STEPS_UP: u8 = 16;
    let (mut at, keep) = chain.enter::<()>();
    if at == BEGIN {
        host.menu_tasks_stop(
            state,
            (1u16 << SLOT_FADE) | (1u16 << SLOT_NUMBERS),
        );
        if state.exchange.song_state != SONG_PLAYS_ON {
            menu_song_volume(state, host, STEPS_DOWN, SONG_TURNED_DOWN);
        }
        at = DARKER;
    }
    if at == DARKER {
        if menu_fade_out(chain, picture) == Flow::Waits {
            return chain.leave(at, keep, flow_wait());
        }
        at = SILENT;
    }
    if at == SILENT {
        if state.exchange.song_state == SONG_PLAYS_ON {
            return chain.leave(at, keep, flow_done());
        }
        if host.sound_fade_left() != 0 {
            return chain.leave(at, keep, flow_wait());
        }
        let before = state.exchange.song_before;
        host.sound_request(state, SOUND_SONG_SECOND_PART, before, 0, 0);
        let volume = host.field_song_volume();
        menu_song_volume(state, host, STEPS_UP, volume);
        state.exchange.song_state = SONG_PLAYS_ON;
    }
    chain.leave(at, keep, flow_done())
}

/// `MenuExchangeOpen`, `MenuExchangePatternLoad`, `MenuExchangePatternStart`:
/// step 0 of the screen for changing the party.
#[allow(clippy::too_many_arguments)]
pub fn menu_exchange_open(
    state: &mut MenuState,
    text: &mut MenuTextState,
    game: &Game,
    picture: &mut Picture,
    resources: &mut VideoResources,
    choice_colours: &[u16],
    second_letter_colours: &[u16],
    exchange_colours: &[u16],
    host: &mut dyn ExchangeHost,
) -> Flow {
    text.active_members_only = text.member_row != 0;
    state.order.order_list_scroll = 0;
    menu_exchange_song_start(state, text, game, host);
    menu_order_draw(
        state,
        text,
        game,
        picture,
        resources,
        host,
        choice_colours,
        second_letter_colours,
    );
    menu_order_find_place(state, text, 0);
    menu_order_open(state, text, game, picture, host);
    crate::menu::pictures_made::menu_exchange_background(
        state,
        picture,
        exchange_colours,
        text.jp,
    );
    host.menu_task_start(state, SLOT_TEXT, TASK_EXCHANGE_PATTERN);
    host.menu_fade_in(state);
    let _ = SONG_FLAGS;
    flow_done()
}

/// `MenuExchangePatternTask`: task: moves the pattern behind the screen for
/// as long as the screen is open.
pub fn menu_exchange_pattern_task(state: &mut MenuState) -> Flow {
    menu_exchange_waves(state);
    flow_wait()
}

/// `MenuExchangeStep`: step 1 of the screen for changing the party: choosing
/// the member to move, or giving the song back and leaving.
pub fn menu_exchange_step(
    chain: &mut FlowChain,
    state: &mut MenuState,
    text: &mut MenuTextState,
    game: &Game,
    picture: &mut Picture,
    host: &mut dyn ExchangeHost,
) -> Flow {
    const ASK: u16 = 0;
    const MOVE: u16 = 1;
    const LEAVE: u16 = 2;
    let (mut at, keep) = chain.enter::<()>();
    if at == ASK {
        host.menu_read_buttons(state);
        if state.cursor.menu_buttons & crate::menu::MENU_CONFIRM != 0 {
            if state.order.order_place & ORDER_FIXED == 0 {
                menu_order_take(state, text, picture, host);
            }
            return chain.leave(at, keep, flow_done());
        }
        at = if state.cursor.menu_buttons & crate::menu::MENU_CANCEL != 0 {
            LEAVE
        } else {
            MOVE
        };
    }
    if at == MOVE {
        if menu_order_move_hand(chain, state, text, game, host) == Flow::Waits {
            return chain.leave(at, keep, flow_wait());
        }
        return chain.leave(at, keep, flow_done());
    }
    if at == LEAVE {
        if menu_exchange_song_back(chain, state, picture, host) == Flow::Waits {
            return chain.leave(at, keep, flow_wait());
        }
        state.menu_screen = SCREEN_LEAVE;
        state.menu_step = 0;
    }
    chain.leave(at, keep, flow_done())
}

const _: () = {
    let _ = (SCREEN_MAIN, SONG_CHANGED, SOUND_SONG_SECOND_PART);
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::menu::text_codes::MenuTextState;
    use crate::menu::MenuState;
    use crate::video::picture::VideoResources;

    struct Host {
        volumes: Vec<(u8, u8)>,
        fade_left: u8,
    }
    impl OrderHost for Host {
        fn menu_commands_run(&mut self, _state: &mut MenuState, _text: &mut MenuTextState, _list: usize) {}
        fn menu_read_buttons(&mut self, _state: &mut MenuState) {}
        fn menu_cursor_sound(&mut self, _state: &mut MenuState) {}
        fn menu_sound_one(&mut self, _state: &mut MenuState) {}
        fn menu_back_to_main(&mut self, _state: &mut MenuState, _text: &mut MenuTextState, _game: &mut Game, _picture: &mut Picture) {}
        fn menu_task_stop(&mut self, _slots: u16) {}
        fn menu_start_order_hand(&mut self, _state: &mut MenuState, _picture: &Picture) {}
        fn menu_list_members(&mut self, _game: &Game, _text: &mut MenuTextState) {}
        fn menu_draw_member_window(&mut self, _state: &mut MenuState, _text: &mut MenuTextState, _at: u16) {}
        fn menu_figure_load(&mut self, _state: &mut MenuState, _picture: &mut Picture, _game: &Game, _slot: u8) {}
        fn menu_figure_light(&mut self, _state: &mut MenuState, _text: &MenuTextState, _game: &Game, _picture: &mut Picture, _slot: u8, _dark: bool) {}
        fn menu_figure_colours(&mut self, _state: &mut MenuState, _text: &MenuTextState, _game: &Game, _picture: &mut Picture) {}
        fn menu_figures_clear(&mut self, _state: &mut MenuState) {}
        fn menu_figures_task_start(&mut self, _state: &mut MenuState) {}
        fn menu_start_scroll_bar(&mut self, _state: &mut MenuState) {}
        fn menu_write_question(&mut self, _state: &mut MenuState, _text: &MenuTextState, _game: &Game, _resources: &mut VideoResources) {}
    }
    impl ExchangeHost for Host {
        fn menu_song_volume(&mut self, _state: &mut MenuState, steps: u8, volume: u8) {
            self.volumes.push((steps, volume));
        }
        fn menu_task_start(&mut self, _state: &mut MenuState, _slot: u8, _task: u8) {}
        fn menu_tasks_stop(&mut self, _state: &mut MenuState, _slots: u16) {}
        fn menu_fade_in(&mut self, _state: &mut MenuState) {}
        fn sound_fade_left(&self) -> u8 {
            self.fade_left
        }
        fn sound_request(
            &mut self,
            _state: &mut MenuState,
            _command: u8,
            _value_1: u8,
            _value_2: u8,
            _value_3: u8,
        ) {
        }
        fn field_song_volume(&self) -> u8 {
            0x7F
        }
    }

    #[test]
    fn exchange_song_starts_fades_and_returns() {
        let mut resources = VideoResources::new();
        let mut state = MenuState::new(&mut resources);
        let text = MenuTextState::default();
        let game = Game::default();
        let mut host = Host {
            volumes: Vec::new(),
            fade_left: 0,
        };
        menu_exchange_song_start(&mut state, &text, &game, &mut host);
        assert_eq!(state.exchange.song_state, SONG_FADES);
        assert_eq!(host.volumes, vec![(8, 1)]);
        let flow = menu_exchange_song_task(&mut state, &mut host);
        assert_eq!(flow, Flow::Done);
        assert_eq!(state.exchange.song_state, SONG_CHANGED);
        let mut chain = FlowChain::new();
        let mut picture = Picture::new();
        picture.brightness = 0;
        let flow = menu_exchange_song_back(&mut chain, &mut state, &mut picture, &mut host);
        assert_eq!(flow, Flow::Waits);
        let flow = menu_exchange_song_back(&mut chain, &mut state, &mut picture, &mut host);
        assert_eq!(flow, Flow::Done);
        assert_eq!(state.exchange.song_state, SONG_PLAYS_ON);
    }
}
