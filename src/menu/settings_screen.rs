//! `settings_screen.c`: the settings screen: drawing and leaving it, and what
//! the pad does on it from step to step.

use crate::video::picture::VideoResources;
use crate::data::tables::menus::HandPlace;
use crate::menu::button_setting::{menu_buttons_show, menu_buttons_step, menu_buttons_write};
use crate::menu::pad_cursor::{menu_cursor_show, menu_hide_sprites};
use crate::menu::picture_transfers::{menu_build_window_shading, menu_shift_columns};
use crate::menu::settings_choices::{
    menu_settings_explain, menu_settings_line, menu_settings_mark, menu_settings_mark_gauge,
    menu_settings_mark_numbers,
};
use crate::menu::text_codes::MenuTextState;
use crate::menu::tile_blocks::menu_fill_box;
use crate::menu::{
    menu_at, menu_colours, menu_show, MenuPart, MenuState, MENU_CANCEL, MENU_CONFIRM,
    PRESSED_LEFT, SCROLL_TOP, SHIFTS_SETTINGS,
};
use crate::system::flow::{flow_done, Flow};
use crate::system::game::Game;
use crate::video::lines::Cell;
use crate::video::picture::{Picture, SHOW_1};

pub const PLACE_SOUND: u8 = 0;
pub const PLACE_BATTLE_MODE: u8 = 1;
pub const PLACE_MENU_CURSOR: u8 = 2;
pub const PLACE_COMMAND_CURSOR: u8 = 3;
pub const PLACE_LIST_CURSORS: u8 = 4;
pub const PLACE_SPEEDS: u8 = 5;
pub const PLACE_WINDOW_COLOUR: u8 = 6;
pub const PLACE_GAUGE: u8 = 7;
pub const PLACE_OWN_BUTTONS: u8 = 8;
pub const PLACE_HELP_WINDOW: u8 = 9;
pub const PLACE_BATTLE_SPEED: u8 = 10;
pub const PLACE_MESSAGE_SPEED: u8 = 11;
pub const PLACE_FIRST_GAUGE: u8 = 12;
pub const PLACE_LAST_GAUGE: u8 = 14;
pub const PLACE_FIRST_BUTTON: u8 = 15;
pub const PLACE_LAST_BUTTON: u8 = 20;
pub const SETTINGS_PLACES: usize = 21;
pub const SETTINGS_STEP_LINES: u8 = 1;
pub const SETTINGS_STEP_BUTTONS: u8 = 2;
pub const SETTINGS_STEP_GAUGE: u8 = 3;
pub const LIST_SETTINGS_TEXTS: usize = 42;
pub const LIST_SETTINGS_WINDOWS: usize = 43;
pub const LIST_SETTINGS_CHOOSE: usize = 44;

/// The settings screen's state.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MenuSettingsState {
    pub settings_line: u8,
    pub gauge_chosen: bool,
    pub speed_chosen: bool,
    pub colour_chosen: bool,
    pub new_layout: [u8; crate::menu::button_setting::PAD_ACTIONS],
    pub all_places: [HandPlace; SETTINGS_PLACES],
    pub buttons_drawn: bool,
}

impl Default for MenuSettingsState {
    fn default() -> Self {
        Self {
            settings_line: 0,
            gauge_chosen: false,
            speed_chosen: false,
            colour_chosen: false,
            new_layout: [0; crate::menu::button_setting::PAD_ACTIONS],
            all_places: [HandPlace::default(); SETTINGS_PLACES],
            buttons_drawn: false,
        }
    }
}

/// The colours the settings screen loads.
pub struct SettingsColours<'a> {
    pub low: &'a [u16],
    pub second_letter: &'a [u16],
    pub pictures: &'a [u16],
}

/// What the settings screen asks of the menu commands, text and sound.
pub trait SettingsHost {
    fn menu_commands_run(&mut self, state: &mut MenuState, text: &mut MenuTextState, list: usize);
    fn menu_read_buttons(&mut self, state: &mut MenuState);
    fn menu_cursor_sound(&mut self, state: &mut MenuState);
    fn menu_back_to_main(&mut self, state: &mut MenuState, text: &mut MenuTextState, game: &mut Game, picture: &mut Picture);
    fn menu_setting_text_show(&mut self, state: &mut MenuState, text: &mut MenuTextState);
    fn menu_settings_load_window(&mut self, state: &mut MenuState, text: &MenuTextState, game: &Game, resources: &mut VideoResources, picture: &mut Picture);
    fn menu_sound_mono(&mut self, state: &mut MenuState, mono: bool);
}

/// `MenuSettingsHand`: the hand has the places from the one to the other; all
/// others lead nowhere.
pub fn menu_settings_hand(state: &mut MenuState, first: u8, last: u8) {
    for n in 0..SETTINGS_PLACES {
        let mut place = state.settings.all_places[n];
        if n < usize::from(first) || n > usize::from(last) {
            let at = n as u8;
            place.up = at;
            place.down = at;
            place.left = at;
            place.right = at;
        }
        if let Some(slot) = state.hand_places.get_mut(n) {
            *slot = place;
        }
    }
}

fn pass_over_buttons(state: &mut MenuState) {
    let own = usize::from(PLACE_OWN_BUTTONS);
    let own_at = PLACE_OWN_BUTTONS;
    if let Some(place) = state.settings.all_places.get_mut(own) {
        place.up = own_at;
        place.down = own_at;
        place.left = own_at;
        place.right = own_at;
    }
    if let Some(place) = state.settings.all_places.get_mut(usize::from(PLACE_GAUGE)) {
        place.down = PLACE_HELP_WINDOW;
    }
    if let Some(place) = state.settings.all_places.get_mut(usize::from(PLACE_HELP_WINDOW)) {
        place.up = PLACE_GAUGE;
    }
    if let Some(place) = state.settings.all_places.get_mut(usize::from(PLACE_COMMAND_CURSOR)) {
        place.left = PLACE_COMMAND_CURSOR;
        place.right = PLACE_COMMAND_CURSOR;
    }
}

fn leave_buttons_out(state: &mut MenuState) {
    menu_fill_box(state, menu_at(0, 9, 15), 2, 2, Cell::default());
    menu_fill_box(state, menu_at(0, 15, 12), 14, 13, Cell::default());
}

/// `MenuSettingsDraw`: draws the settings screen when it is chosen in the
/// menu's list.
#[allow(clippy::too_many_arguments)]
pub fn menu_settings_draw(
    state: &mut MenuState,
    text: &mut MenuTextState,
    game: &Game,
    picture: &mut Picture,
    host: &mut dyn SettingsHost,
    can_change: bool,
    colours: &SettingsColours<'_>,
) {
    const LINES_CLOSED: u8 = 0x1C;
    const FIRST_COLUMN: u8 = 3;
    const COLUMNS: u8 = 12;
    const LAST_COLUMNS: u8 = 2;
    const LAST_SCROLL: i16 = -5;
    const LETTERS: usize = 24;
    const LOW: usize = 48;
    const PICTURES: usize = 80;
    const FEW_COLOURS: usize = 4;
    const PICTURE_COLOURS: usize = 24;
    state.settings.buttons_drawn = can_change;
    state.settings.gauge_chosen = false;
    state.settings.speed_chosen = false;
    state.settings.colour_chosen = false;
    host.menu_commands_run(state, text, LIST_SETTINGS_TEXTS);
    menu_shift_columns(
        state,
        SHIFTS_SETTINGS,
        false,
        FIRST_COLUMN,
        COLUMNS,
        SHOW_1,
        SCROLL_TOP,
    );
    menu_shift_columns(
        state,
        SHIFTS_SETTINGS,
        false,
        FIRST_COLUMN + COLUMNS,
        LAST_COLUMNS,
        SHOW_1,
        LAST_SCROLL,
    );
    menu_show(state, MenuPart::Layer3Settings, text.jp);
    host.menu_commands_run(state, text, LIST_SETTINGS_WINDOWS);
    if !state.settings.buttons_drawn {
        leave_buttons_out(state);
    }
    menu_settings_mark(state, game, can_change, text.jp);
    menu_settings_mark_numbers(state, game);
    menu_settings_mark_gauge(state, game, text.jp);
    menu_buttons_write(state, text, game, state.settings.buttons_drawn);
    menu_colours(picture, LOW, colours.low.get(..FEW_COLOURS).unwrap_or(&[]));
    menu_colours(
        picture,
        LOW + FEW_COLOURS,
        colours.low.get(..FEW_COLOURS).unwrap_or(&[]),
    );
    if !text.jp {
        menu_colours(
            picture,
            LETTERS,
            colours.second_letter.get(..FEW_COLOURS).unwrap_or(&[]),
        );
    }
    menu_colours(
        picture,
        PICTURES,
        colours.pictures.get(..PICTURE_COLOURS).unwrap_or(&[]),
    );
    menu_build_window_shading(state);
    state.lines_on = LINES_CLOSED;
    menu_hide_sprites(picture);
    menu_show(state, MenuPart::Layer1Text, text.jp);
    menu_show(state, MenuPart::Layer2Screen, text.jp);
}

/// `MenuSettingsClose`: takes the picture of the setting under the hand away
/// when the menu's list gets the hand again.
pub fn menu_settings_close(state: &mut MenuState, text: &MenuTextState) {
    const LINES_CLOSED: u8 = 0x1C;
    state.lines_on = LINES_CLOSED;
    menu_fill_box(state, menu_at(0, 3, 25), 2, 2, Cell::default());
    menu_show(state, MenuPart::Layer1Text, text.jp);
}

fn menu_settings_open(
    state: &mut MenuState,
    text: &mut MenuTextState,
    picture: &mut Picture,
    host: &mut dyn SettingsHost,
) {
    const LINES_OPEN: u8 = 0x5D;
    const NO_TEXT: u8 = 0xFF;
    if state.settings.settings_line > PLACE_HELP_WINDOW {
        state.settings.settings_line = PLACE_SPEEDS;
    } else if state.settings.settings_line == PLACE_OWN_BUTTONS
        && !state.settings.buttons_drawn
    {
        state.settings.settings_line = PLACE_COMMAND_CURSOR;
    }
    state.cursor.menu_cursor = state.settings.settings_line;
    state.cursor.menu_cursor_high = state.settings.settings_line;
    state.cursor.cursor_before = state.settings.settings_line;
    host.menu_commands_run(state, text, LIST_SETTINGS_CHOOSE);
    for n in 0..SETTINGS_PLACES {
        if let Some(place) = state.hand_places.get(n).copied() {
            state.settings.all_places[n] = place;
        }
    }
    if !state.settings.buttons_drawn {
        pass_over_buttons(state);
    }
    menu_settings_hand(state, PLACE_SOUND, PLACE_HELP_WINDOW);
    text.help_text_shown = NO_TEXT;
    state.lines_on = LINES_OPEN;
    menu_show(state, MenuPart::Layer1Text, text.jp);
    menu_show(state, MenuPart::Layer2Screen, text.jp);
    menu_cursor_show(state, picture);
}

#[allow(clippy::too_many_arguments)]
fn drawn_anew(
    state: &mut MenuState,
    text: &mut MenuTextState,
    game: &Game,
    picture: &mut Picture,
    host: &mut dyn SettingsHost,
    can_change: bool,
    colours: &SettingsColours<'_>,
) -> bool {
    if state.settings.buttons_drawn == can_change {
        return false;
    }
    menu_settings_draw(state, text, game, picture, host, can_change, colours);
    menu_settings_open(state, &mut MenuTextState::default(), picture, host);
    state.menu_step = SETTINGS_STEP_LINES;
    true
}

/// `MenuSettingsStart`: first step of the settings screen: it gets the hand.
#[allow(clippy::too_many_arguments)]
pub fn menu_settings_start(
    state: &mut MenuState,
    text: &mut MenuTextState,
    game: &Game,
    picture: &mut Picture,
    host: &mut dyn SettingsHost,
    can_change: bool,
    colours: &SettingsColours<'_>,
) -> Flow {
    host.menu_cursor_sound(state);
    if !drawn_anew(state, text, game, picture, host, can_change, colours) {
        state.menu_step = SETTINGS_STEP_LINES;
        menu_settings_open(state, text, picture, host);
    }
    flow_done()
}

/// `MenuSettingsStep`: second step of the settings screen: the hand goes over
/// the settings and changes them.
#[allow(clippy::too_many_arguments)]
pub fn menu_settings_step(
    state: &mut MenuState,
    text: &mut MenuTextState,
    game: &mut Game,
    picture: &mut Picture,
    resources: &mut VideoResources,
    host: &mut dyn SettingsHost,
    can_change: bool,
    colours: &SettingsColours<'_>,
) -> Flow {
    if drawn_anew(state, text, game, picture, host, can_change, colours) {
        return flow_done();
    }
    host.menu_read_buttons(state);
    if state.cursor.menu_buttons & MENU_CANCEL != 0
        && !state.settings.speed_chosen
        && !state.settings.colour_chosen
    {
        host.menu_back_to_main(state, text, game, picture);
        return flow_done();
    }
    menu_settings_line(state, text, game, picture, resources, host, can_change);
    if state.cursor.cursor_before != state.cursor.menu_cursor {
        host.menu_cursor_sound(state);
    }
    flow_done()
}

/// `MenuSettingsButtonsStep`: third step of the settings screen: the player's
/// own buttons are given to the commands.
#[allow(clippy::too_many_arguments)]
pub fn menu_settings_buttons_step(
    state: &mut MenuState,
    text: &mut MenuTextState,
    game: &mut Game,
    picture: &mut Picture,
    host: &mut dyn SettingsHost,
    can_change: bool,
    colours: &SettingsColours<'_>,
) -> Flow {
    if drawn_anew(state, text, game, picture, host, can_change, colours) {
        return flow_done();
    }
    host.menu_read_buttons(state);
    if state.cursor.pressed_directions & PRESSED_LEFT != 0 {
        game.settings.own_layout = state.settings.new_layout;
    } else if state.cursor.menu_buttons & MENU_CANCEL == 0 {
        let mut layout = state.settings.new_layout;
        menu_buttons_step(
            state,
            text,
            game,
            &mut layout,
            can_change,
            host,
        );
        state.settings.new_layout = layout;
        return flow_done();
    }
    host.menu_cursor_sound(state);
    state.cursor.menu_cursor = state.settings.settings_line;
    state.menu_step = SETTINGS_STEP_LINES;
    menu_settings_hand(state, PLACE_SOUND, PLACE_HELP_WINDOW);
    menu_buttons_show(state, text, game, can_change);
    menu_show(state, MenuPart::Layer1Text, text.jp);
    flow_done()
}

/// `MenuSettingsGaugeStep`: fourth step of the settings screen: choosing how
/// the battle gauge looks.
#[allow(clippy::too_many_arguments)]
pub fn menu_settings_gauge_step(
    state: &mut MenuState,
    text: &mut MenuTextState,
    game: &mut Game,
    picture: &mut Picture,
    host: &mut dyn SettingsHost,
    can_change: bool,
    colours: &SettingsColours<'_>,
) -> Flow {
    if drawn_anew(state, text, game, picture, host, can_change, colours) {
        return flow_done();
    }
    host.menu_read_buttons(state);
    if state.cursor.menu_buttons & (MENU_CONFIRM | MENU_CANCEL) != 0 {
        state.settings.gauge_chosen = false;
        state.cursor.menu_cursor = state.settings.settings_line;
        state.menu_step = SETTINGS_STEP_LINES;
        menu_settings_hand(state, PLACE_SOUND, PLACE_HELP_WINDOW);
        host.menu_cursor_sound(state);
    } else if state.cursor.menu_cursor != state.cursor.cursor_before {
        game.settings.gauge_form = state
            .cursor
            .menu_cursor
            .wrapping_sub(PLACE_FIRST_GAUGE);
        menu_settings_explain(state, text, game, host);
        menu_settings_mark_gauge(state, game, text.jp);
        menu_show(state, MenuPart::Layer1Text, text.jp);
        host.menu_cursor_sound(state);
    }
    flow_done()
}


#[cfg(test)]
mod tests {
    use super::*;
    use crate::menu::text_codes::MenuTextState;
    use crate::menu::MenuState;
    use crate::video::picture::VideoResources;

    struct Host {
        commands: Vec<usize>,
        texts: usize,
        backs: usize,
    }
    impl SettingsHost for Host {
        fn menu_commands_run(&mut self, _state: &mut MenuState, _text: &mut MenuTextState, list: usize) {
            self.commands.push(list);
        }
        fn menu_read_buttons(&mut self, state: &mut MenuState) {
            state.cursor.menu_buttons = MENU_CANCEL;
        }
        fn menu_cursor_sound(&mut self, _state: &mut MenuState) {}
        fn menu_back_to_main(&mut self, _state: &mut MenuState, _text: &mut MenuTextState, _game: &mut Game, _picture: &mut Picture) {
            self.backs += 1;
        }
        fn menu_setting_text_show(&mut self, _state: &mut MenuState, _text: &mut MenuTextState) {
            self.texts += 1;
        }
        fn menu_settings_load_window(&mut self, _state: &mut MenuState, _text: &MenuTextState, _game: &Game, _resources: &mut VideoResources, _picture: &mut Picture) {}
        fn menu_sound_mono(&mut self, _state: &mut MenuState, _mono: bool) {}
    }

    #[test]
    fn settings_draw_open_step_and_close_work() {
        let mut resources = VideoResources::new();
        let mut state = MenuState::new(&mut resources);
        let mut picture = Picture::new();
        let mut game = Game::default();
        let mut text = MenuTextState::default();
        let colours = SettingsColours {
            low: &[1; 4],
            second_letter: &[2; 4],
            pictures: &[3; 24],
        };
        let mut host = Host {
            commands: Vec::new(),
            texts: 0,
            backs: 0,
        };
        menu_settings_draw(&mut state, &mut text, &game, &mut picture, &mut host, true, &colours);
        assert_eq!(state.lines_on, 0x1C);
        assert!(host.commands.contains(&LIST_SETTINGS_TEXTS));
        assert_eq!(picture.colours[48], 1);
        assert_eq!(picture.colours[80], 3);
        let mut host = Host {
            commands: Vec::new(),
            texts: 0,
            backs: 0,
        };
        let flow = menu_settings_start(&mut state, &mut text, &game, &mut picture, &mut host, true, &colours);
        assert_eq!(flow, Flow::Done);
        assert_eq!(state.menu_step, SETTINGS_STEP_LINES);
        menu_settings_close(&mut state, &text);
        let flow = menu_settings_step(&mut state, &mut text, &mut game, &mut picture, &mut VideoResources::new(), &mut host, true, &colours);
        assert_eq!(flow, Flow::Done);
        assert_eq!(host.backs, 1);
        let _ = Host { commands: Vec::new(), texts: 0, backs: 0 };
    }
}
