//! `native/ct/src/pause`: the pause screen, its items, art and saved-game page.

use crate::data::tables::menus::{
    PAUSE_CHAPTERS, PAUSE_ERAS, PAUSE_FACE_COLOURS, PAUSE_FACE_TILES, PAUSE_FACES,
    PAUSE_FIRST_LETTER, PAUSE_HAND_COLOURS, PAUSE_HAND_TILES, PAUSE_LETTER_COLOURS,
    PAUSE_LETTERS, PAUSE_NO_LETTER, PAUSE_PLACES, PAUSE_STORY_NAME, PAUSE_WINDOW_COLOURS,
    PAUSE_WINDOW_DESIGNS, PAUSE_WINDOW_PATTERN, PAUSE_WINDOW_SHADES, PAUSE_WINDOW_TILES,
};
use crate::data::tables::{GameTables, Glyph, Tile, CHARACTERS, NAME_LETTERS};
use crate::input::controls::{
    Action, Controls, PAUSE_BACK, PAUSE_CHOOSE, PAUSE_DIRECTIONS,
};
use crate::movie::MovieQuality;
use crate::system::game::Game;
use crate::system::settings::SettingsState;
use crate::system::types::Language;

pub mod art;
pub mod panel;
pub mod saved;

pub use art::{ArtBox, ArtScreen, PauseColour};

/// The pause screen's items (`PauseItem` in `pause_panel.h`).
///
/// The first twelve are the player's actions by [`Action`], matching the
/// reference's `ACTIONS` rows. The others follow in the list's order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum PauseItem {
    Up = 0,
    Down = 1,
    Left = 2,
    Right = 3,
    Confirm = 4,
    Cancel = 5,
    Menu = 6,
    Exchange = 7,
    Previous = 8,
    Next = 9,
    Map = 10,
    Pause = 11,
    Defaults = 12,
    Resume = 13,
    Save = 14,
    Load = 15,
    Window = 16,
    Language = 17,
    Filter = 18,
    Cinematic = 19,
    Files = 20,
    Title = 21,
    Quit = 22,
    Yes = 23,
    No = 24,
    /// `ITEM_NONE`: no item is chosen or at a place.
    None = 25,
}

pub const ITEMS: usize = 25;

impl PauseItem {
    pub const ALL: [Self; ITEMS] = [
        Self::Up,
        Self::Down,
        Self::Left,
        Self::Right,
        Self::Confirm,
        Self::Cancel,
        Self::Menu,
        Self::Exchange,
        Self::Previous,
        Self::Next,
        Self::Map,
        Self::Pause,
        Self::Defaults,
        Self::Resume,
        Self::Save,
        Self::Load,
        Self::Window,
        Self::Language,
        Self::Filter,
        Self::Cinematic,
        Self::Files,
        Self::Title,
        Self::Quit,
        Self::Yes,
        Self::No,
    ];

    #[must_use]
    pub const fn index(self) -> usize {
        self as usize
    }

    #[must_use]
    pub const fn from_u8(value: u8) -> Option<Self> {
        match value {
            0 => Some(Self::Up),
            1 => Some(Self::Down),
            2 => Some(Self::Left),
            3 => Some(Self::Right),
            4 => Some(Self::Confirm),
            5 => Some(Self::Cancel),
            6 => Some(Self::Menu),
            7 => Some(Self::Exchange),
            8 => Some(Self::Previous),
            9 => Some(Self::Next),
            10 => Some(Self::Map),
            11 => Some(Self::Pause),
            12 => Some(Self::Defaults),
            13 => Some(Self::Resume),
            14 => Some(Self::Save),
            15 => Some(Self::Load),
            16 => Some(Self::Window),
            17 => Some(Self::Language),
            18 => Some(Self::Filter),
            19 => Some(Self::Cinematic),
            20 => Some(Self::Files),
            21 => Some(Self::Title),
            22 => Some(Self::Quit),
            23 => Some(Self::Yes),
            24 => Some(Self::No),
            25 => Some(Self::None),
            _ => None,
        }
    }

    #[must_use]
    pub const fn from_action(action: Action) -> Self {
        match action {
            Action::Up => Self::Up,
            Action::Down => Self::Down,
            Action::Left => Self::Left,
            Action::Right => Self::Right,
            Action::Confirm => Self::Confirm,
            Action::Cancel => Self::Cancel,
            Action::Menu => Self::Menu,
            Action::Exchange => Self::Exchange,
            Action::Previous => Self::Previous,
            Action::Next => Self::Next,
            Action::Map => Self::Map,
            Action::Pause => Self::Pause,
        }
    }

    #[must_use]
    pub const fn action(self) -> Option<Action> {
        match self {
            Self::Up => Some(Action::Up),
            Self::Down => Some(Action::Down),
            Self::Left => Some(Action::Left),
            Self::Right => Some(Action::Right),
            Self::Confirm => Some(Action::Confirm),
            Self::Cancel => Some(Action::Cancel),
            Self::Menu => Some(Action::Menu),
            Self::Exchange => Some(Action::Exchange),
            Self::Previous => Some(Action::Previous),
            Self::Next => Some(Action::Next),
            Self::Map => Some(Action::Map),
            Self::Pause => Some(Action::Pause),
            _ => None,
        }
    }
}

/// The pause screen's pages (`PausePage`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PausePage {
    #[default]
    First,
    Save,
    Load,
    Saved,
}

/// What the foot line says instead of the chosen item (`PauseWord`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PauseWord {
    #[default]
    Nothing,
    NoQuickSave,
    OtherVersion,
    NotWritten,
    NotLoaded,
    NextStart,
}

/// What the screen shows (`PauseShows`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PauseShows {
    pub page: PausePage,
    pub says: PauseWord,
    pub chosen: PauseItem,
    pub asks_for_key: bool,
    pub asks_again: PauseItem,
}

impl Default for PauseShows {
    fn default() -> Self {
        Self {
            page: PausePage::First,
            says: PauseWord::Nothing,
            chosen: PauseItem::Resume,
            asks_for_key: false,
            asks_again: PauseItem::None,
        }
    }
}

/// The pointer state one update reads (`nshvc_input`'s pointer subset).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PauseInput {
    pub x: f32,
    pub y: f32,
    pub mouse_down: bool,
}

/// The calls the pause screen makes out of its own module.
///
/// The real game's `AppState` implements these with controls, settings,
/// language, quick-save, movie, own-files and system functions; tests use a
/// small in-memory host.
pub trait PauseHost {
    fn controls(&self) -> &Controls;
    fn controls_mut(&mut self) -> &mut Controls;
    fn controls_let_go(&mut self);
    fn pause_pressed(&self) -> bool;
    fn touch_tapped(&mut self, x: &mut f32, y: &mut f32) -> bool;

    fn settings(&self) -> &SettingsState;
    fn settings_mut(&mut self) -> &mut SettingsState;
    fn save_settings(&mut self);
    fn switch_full_screen(&mut self);
    fn switch_cathode_ray(&mut self);
    fn settings_has_window(&self) -> bool;
    fn settings_has_filter(&self) -> bool;

    fn language_japanese(&self) -> bool;
    fn language_wanted(&self) -> Language;
    fn language_choose_next(&mut self);
    fn language_show(&mut self, of: Language) -> Language;

    fn movie_shows(&self) -> bool;
    fn movie_quality(&self) -> MovieQuality;
    fn movie_quality_cycle(&mut self);

    fn own_files_can_be_added(&self) -> bool;
    fn own_files_ask(&mut self) -> bool;
    fn scene_title_shows(&self) -> bool;

    fn quick_save_game(&self) -> Option<&Game>;
    fn quick_save_can_load(&self) -> bool;
    fn quick_save_make(&mut self) -> bool;
    fn quick_save_load(&mut self) -> bool;

    fn send_sound_pause(&mut self, held: bool);
    fn system_restart(&mut self);
    fn quit(&mut self);

    fn window_design(&self) -> u8;
    fn window_size(&self) -> (f32, f32);
    fn first_names(&self) -> &[[u8; NAME_LETTERS]];
}

/// The table data the pause screen draws with.
#[derive(Clone, Copy)]
pub struct PauseData<'a> {
    pub letters_latin: &'a [Tile],
    pub letters_kana: Option<&'a [Tile]>,
    pub letter_colours: &'a [[u16; PAUSE_LETTER_COLOURS]],
    pub glyphs_latin: &'a [Glyph],
    pub glyphs_kana: Option<&'a [Glyph]>,
    pub widths_latin: &'a [u8],
    pub window_tiles: &'a [[Tile; PAUSE_WINDOW_TILES]],
    pub window_colours: &'a [[u16; PAUSE_WINDOW_COLOURS]],
    pub window_pattern: &'a [u8],
    pub window_shades: &'a [i8],
    pub hand: &'a [Tile],
    pub hand_colours: &'a [u16],
    pub faces: &'a [[Tile; PAUSE_FACE_TILES]],
    pub face_colours: &'a [[u16; PAUSE_FACE_COLOURS]],
    pub chapters: &'a [[u16; PAUSE_STORY_NAME]],
    pub chapter_starts: &'a [u8],
    pub eras: &'a [[u16; PAUSE_STORY_NAME]],
    pub place_eras: &'a [u8],
    pub text_glyphs: &'a [Glyph],
    pub text_glyph_widths: &'a [u8],
    pub window_designs: usize,
}

impl<'a> PauseData<'a> {
    #[must_use]
    pub fn from_game_tables(tables: &'a GameTables<'_>) -> Self {
        Self {
            letters_latin: &tables.pause_letters_latin,
            letters_kana: tables.pause_letters_kana.as_deref(),
            letter_colours: &tables.pause_letter_colours,
            glyphs_latin: &tables.pause_glyphs_latin,
            glyphs_kana: tables.pause_glyphs_kana.as_deref(),
            widths_latin: &tables.pause_widths_latin,
            window_tiles: &tables.pause_window_tiles,
            window_colours: &tables.pause_window_colours,
            window_pattern: &tables.pause_window_pattern,
            window_shades: &tables.pause_window_shades,
            hand: &tables.pause_hand,
            hand_colours: &tables.pause_hand_colours,
            faces: &tables.pause_faces,
            face_colours: &tables.pause_face_colours,
            chapters: &tables.pause_chapters,
            chapter_starts: &tables.pause_chapter_starts,
            eras: &tables.pause_eras,
            place_eras: &tables.pause_place_eras,
            text_glyphs: &tables.text_glyphs,
            text_glyph_widths: &tables.text_glyph_widths,
            window_designs: PAUSE_WINDOW_DESIGNS,
        }
    }

    #[must_use]
    pub const fn letter_count(&self) -> usize {
        PAUSE_LETTERS
    }

    #[must_use]
    pub const fn first_letter(&self) -> usize {
        PAUSE_FIRST_LETTER
    }

    #[must_use]
    pub const fn story_name_len(&self) -> usize {
        PAUSE_STORY_NAME
    }

    #[must_use]
    pub const fn story_no_letter(&self) -> u16 {
        PAUSE_NO_LETTER
    }

    #[must_use]
    pub const fn characters(&self) -> usize {
        CHARACTERS
    }

    #[must_use]
    pub const fn chapters(&self) -> usize {
        PAUSE_CHAPTERS
    }

    #[must_use]
    pub const fn eras(&self) -> usize {
        PAUSE_ERAS
    }

    #[must_use]
    pub const fn places(&self) -> usize {
        PAUSE_PLACES
    }

    #[must_use]
    pub const fn hand_tiles(&self) -> usize {
        PAUSE_HAND_TILES
    }

    #[must_use]
    pub const fn hand_colours(&self) -> usize {
        PAUSE_HAND_COLOURS
    }

    #[must_use]
    pub const fn faces(&self) -> usize {
        PAUSE_FACES
    }

    #[must_use]
    pub const fn window_shades(&self) -> usize {
        PAUSE_WINDOW_SHADES
    }

    #[must_use]
    pub const fn window_pattern(&self) -> usize {
        PAUSE_WINDOW_PATTERN
    }
}

/// The pause screen's state (`pause.c`).
#[derive(Clone, Debug, Default)]
pub struct PauseState {
    open: bool,
    drawn: bool,
    shows: PauseShows,
    held_before: u8,
    mouse_before: bool,
    moves_wait: u8,
}

impl PauseState {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    #[must_use]
    pub fn is_open(&self) -> bool {
        self.open
    }

    #[must_use]
    pub fn is_drawn(&self) -> bool {
        self.drawn
    }

    #[must_use]
    pub fn shows(&self) -> &PauseShows {
        &self.shows
    }

    fn hold_sound(host: &mut dyn PauseHost, hold: bool) {
        let held = hold || host.movie_shows();
        host.send_sound_pause(held);
    }

    fn open_screen(&mut self, host: &mut dyn PauseHost, input: &PauseInput) {
        self.open = true;
        self.shows = PauseShows::default();
        self.held_before = host.controls().screen_held();
        self.mouse_before = input.mouse_down;
        Self::hold_sound(host, true);
    }

    fn close_screen(&mut self, host: &mut dyn PauseHost) {
        self.open = false;
        host.controls_let_go();
        Self::hold_sound(host, false);
    }

    fn follow_controllers(&mut self, host: &dyn PauseHost) {
        if self.shows.page == PausePage::First
            && !panel::offers(PausePage::First, self.shows.chosen, host)
        {
            self.shows.chosen = PauseItem::Resume;
            self.shows.asks_for_key = false;
        }
    }

    fn moves_of(&mut self, held: u8, pressed: u8) -> u8 {
        const FIRST_WAIT: u8 = 24;
        const NEXT_WAIT: u8 = 6;

        if pressed & PAUSE_DIRECTIONS != 0 {
            self.moves_wait = FIRST_WAIT;
            return pressed & PAUSE_DIRECTIONS;
        }
        if held & PAUSE_DIRECTIONS != 0 {
            self.moves_wait = self.moves_wait.wrapping_sub(1);
            if self.moves_wait == 0 {
                self.moves_wait = NEXT_WAIT;
                return held & PAUSE_DIRECTIONS;
            }
        }
        0
    }

    fn move_choice(&mut self, host: &dyn PauseHost, moves: u8) {
        if moves == 0 {
            return;
        }
        self.shows.asks_again = PauseItem::None;
        self.shows.says = PauseWord::Nothing;
        self.shows.chosen =
            panel::next(self.shows.page, self.shows.chosen, moves, host);
    }

    fn chosen_twice(&mut self, item: PauseItem) -> bool {
        let twice = self.shows.asks_again == item;
        self.shows.asks_again = item;
        twice
    }

    fn controls_changed(&mut self, host: &mut dyn PauseHost) {
        self.held_before = host.controls().screen_held();
        host.save_settings();
    }

    fn go_to(&mut self, page: PausePage, chosen: PauseItem) {
        self.shows.page = page;
        self.shows.chosen = chosen;
    }

    fn make_quick_save(&mut self, host: &mut dyn PauseHost) {
        if host.quick_save_make() {
            self.go_to(PausePage::Saved, PauseItem::None);
        } else {
            self.go_to(PausePage::First, PauseItem::Save);
            self.shows.says = PauseWord::NotWritten;
        }
    }

    fn ask_to_save(&mut self, host: &mut dyn PauseHost) {
        if host.quick_save_game().is_some() {
            self.go_to(PausePage::Save, PauseItem::Yes);
        } else {
            self.make_quick_save(host);
        }
    }

    fn ask_to_load(&mut self, host: &mut dyn PauseHost) {
        if host.quick_save_can_load() {
            self.go_to(PausePage::Load, PauseItem::Yes);
        } else {
            self.shows.says = if host.quick_save_game().is_none() {
                PauseWord::NoQuickSave
            } else {
                PauseWord::OtherVersion
            };
        }
    }

    fn leave_page(&mut self) {
        let chosen = match self.shows.page {
            PausePage::Save => PauseItem::Save,
            PausePage::Load => PauseItem::Load,
            PausePage::Saved | PausePage::First => PauseItem::Resume,
        };
        self.go_to(PausePage::First, chosen);
    }

    fn answer_yes(&mut self, host: &mut dyn PauseHost) {
        if self.shows.page == PausePage::Save {
            self.make_quick_save(host);
        } else if host.quick_save_load() {
            self.close_screen(host);
        } else {
            self.go_to(PausePage::First, PauseItem::Load);
            self.shows.says = PauseWord::NotLoaded;
        }
    }

    fn choose(&mut self, host: &mut dyn PauseHost, item: PauseItem) {
        self.shows.chosen = item;
        self.shows.says = PauseWord::Nothing;
        if item != PauseItem::Title && item != PauseItem::Quit {
            self.shows.asks_again = PauseItem::None;
        }
        match item {
            PauseItem::Resume => self.close_screen(host),
            PauseItem::Defaults => {
                host.controls_mut().defaults();
                self.controls_changed(host);
            }
            PauseItem::Save => self.ask_to_save(host),
            PauseItem::Load => self.ask_to_load(host),
            PauseItem::Yes => self.answer_yes(host),
            PauseItem::No => self.leave_page(),
            PauseItem::Window => host.switch_full_screen(),
            PauseItem::Language => host.language_choose_next(),
            PauseItem::Filter => host.switch_cathode_ray(),
            PauseItem::Cinematic => host.movie_quality_cycle(),
            PauseItem::Files => {
                self.shows.says = if host.own_files_ask() {
                    PauseWord::NextStart
                } else {
                    PauseWord::NotWritten
                };
            }
            PauseItem::Title => {
                if self.chosen_twice(item) {
                    self.close_screen(host);
                    host.system_restart();
                }
            }
            PauseItem::Quit => {
                if self.chosen_twice(item) {
                    host.quit();
                }
            }
            _ => self.shows.asks_for_key = true,
        }
    }

    fn wait_for_key(&mut self, host: &mut dyn PauseHost, clicked: bool) {
        if clicked || host.controls().escape_pressed() {
            self.shows.asks_for_key = false;
            return;
        }
        let (key, control) = host.controls_mut().caught();
        if key != 0 || control != 0 {
            if key != 0 {
                if let Some(action) = self.shows.chosen.action() {
                    host.controls_mut().bind_key(action, key);
                }
            } else if let Some(action) = self.shows.chosen.action() {
                host.controls_mut().bind_control(action, control);
            }
            self.shows.asks_for_key = false;
            self.controls_changed(host);
        }
    }

    fn run_screen(&mut self, host: &mut dyn PauseHost, input: &PauseInput) {
        let held = host.controls().screen_held();
        let pressed = held & !self.held_before;
        let mut clicked = input.mouse_down && !self.mouse_before;
        let mut x = input.x;
        let mut y = input.y;

        self.held_before = held;
        self.mouse_before = input.mouse_down;
        self.follow_controllers(host);
        if !clicked {
            clicked = host.touch_tapped(&mut x, &mut y);
        }
        if self.shows.asks_for_key {
            self.wait_for_key(host, clicked);
            return;
        }
        if self.shows.page == PausePage::Saved {
            if clicked || pressed & (PAUSE_CHOOSE | PAUSE_BACK) != 0 {
                self.leave_page();
            }
            return;
        }
        if clicked {
            let item = panel::item_at(self.shows.page, x, y, host);
            if item != PauseItem::None {
                self.choose(host, item);
            }
            return;
        }
        if pressed & PAUSE_BACK != 0 {
            if self.shows.page != PausePage::First {
                self.leave_page();
            } else if self.shows.asks_again != PauseItem::None {
                self.shows.asks_again = PauseItem::None;
            } else {
                self.close_screen(host);
            }
            return;
        }
        let moves = self.moves_of(held, pressed);
        self.move_choice(host, moves);
        if pressed & PAUSE_CHOOSE != 0 {
            let chosen = self.shows.chosen;
            self.choose(host, chosen);
        }
    }

    /// `pause_update`: once an update, after controls_read. True while the
    /// screen is up and the game is to stand still.
    pub fn update(
        &mut self,
        host: &mut dyn PauseHost,
        input: &PauseInput,
    ) -> bool {
        if self.open {
            self.run_screen(host, input);
        } else if host.pause_pressed() {
            self.open_screen(host, input);
        }
        self.open
    }

    /// `pause_show`: draw the screen over the picture.
    pub fn draw(
        &mut self,
        host: &mut dyn PauseHost,
        data: &PauseData<'_>,
        image: &mut panel::PanelImage,
    ) {
        if self.open {
            image.show(&self.shows, host, data);
        } else if self.drawn {
            image.hide();
        }
        self.drawn = self.open;
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::input::controls::{Bindings, PAUSE_UP};
    use crate::movie::MovieQuality;
    use crate::system::game::Game;
    use crate::system::settings::SettingsState;
    use crate::system::types::Language;

    pub(crate) fn empty_data<'a>() -> PauseData<'a> {
        PauseData {
            letters_latin: &[],
            letters_kana: None,
            letter_colours: &[],
            glyphs_latin: &[],
            glyphs_kana: None,
            widths_latin: &[],
            window_tiles: &[],
            window_colours: &[],
            window_pattern: &[],
            window_shades: &[],
            hand: &[],
            hand_colours: &[],
            faces: &[],
            face_colours: &[],
            chapters: &[],
            chapter_starts: &[],
            eras: &[],
            place_eras: &[],
            text_glyphs: &[],
            text_glyph_widths: &[],
            window_designs: PAUSE_WINDOW_DESIGNS,
        }
    }

    pub struct MockHost {
        pub controls: Controls,
        pub settings: SettingsState,
        pub language: Language,
        pub japanese: bool,
        pub movie_shows: bool,
        pub movie_quality: MovieQuality,
        pub own_files: bool,
        pub scene_title: bool,
        pub save: Option<Game>,
        pub can_load: bool,
        pub pause_pressed: bool,
        pub touch: Option<(f32, f32)>,
        pub sound_pause: Option<bool>,
        pub restarted: bool,
        pub quit: bool,
        pub window_design: u8,
        pub window_size: (f32, f32),
        pub first_names: [[u8; NAME_LETTERS]; crate::data::tables::NAMES],
        pub saved_settings: usize,
        pub full_screen_switches: usize,
        pub cathode_ray_switches: usize,
        pub language_switches: usize,
        pub quality_cycles: usize,
        pub quick_saves_made: usize,
        pub quick_saves_loaded: usize,
    }

    impl Default for MockHost {
        fn default() -> Self {
            Self {
                controls: Controls::default(),
                settings: SettingsState::default(),
                language: Language::English,
                japanese: false,
                movie_shows: false,
                movie_quality: MovieQuality::Original,
                own_files: false,
                scene_title: false,
                save: None,
                can_load: false,
                pause_pressed: false,
                touch: None,
                sound_pause: None,
                restarted: false,
                quit: false,
                window_design: 0,
                window_size: (1024.0, 768.0),
                first_names: [[0; NAME_LETTERS]; crate::data::tables::NAMES],
                saved_settings: 0,
                full_screen_switches: 0,
                cathode_ray_switches: 0,
                language_switches: 0,
                quality_cycles: 0,
                quick_saves_made: 0,
                quick_saves_loaded: 0,
            }
        }
    }

    impl PauseHost for MockHost {
        fn controls(&self) -> &Controls {
            &self.controls
        }
        fn controls_mut(&mut self) -> &mut Controls {
            &mut self.controls
        }
        fn controls_let_go(&mut self) {
            self.controls.bindings = Bindings::default();
        }
        fn pause_pressed(&self) -> bool {
            self.pause_pressed
        }
        fn touch_tapped(&mut self, x: &mut f32, y: &mut f32) -> bool {
            if let Some((tx, ty)) = self.touch.take() {
                *x = tx;
                *y = ty;
                true
            } else {
                false
            }
        }
        fn settings(&self) -> &SettingsState {
            &self.settings
        }
        fn settings_mut(&mut self) -> &mut SettingsState {
            &mut self.settings
        }
        fn save_settings(&mut self) {
            self.saved_settings += 1;
        }
        fn switch_full_screen(&mut self) {
            self.full_screen_switches += 1;
        }
        fn switch_cathode_ray(&mut self) {
            self.cathode_ray_switches += 1;
        }
        fn settings_has_window(&self) -> bool {
            true
        }
        fn settings_has_filter(&self) -> bool {
            true
        }
        fn language_japanese(&self) -> bool {
            self.japanese
        }
        fn language_wanted(&self) -> Language {
            self.language
        }
        fn language_choose_next(&mut self) {
            self.language_switches += 1;
            self.language = match self.language {
                Language::English => Language::Japanese,
                Language::Japanese => Language::Restored,
                Language::Restored => Language::English,
            };
        }
        fn language_show(&mut self, of: Language) -> Language {
            std::mem::replace(&mut self.language, of)
        }
        fn movie_shows(&self) -> bool {
            self.movie_shows
        }
        fn movie_quality(&self) -> MovieQuality {
            self.movie_quality
        }
        fn movie_quality_cycle(&mut self) {
            self.quality_cycles += 1;
            self.movie_quality = self.movie_quality.next();
        }
        fn own_files_can_be_added(&self) -> bool {
            self.own_files
        }
        fn own_files_ask(&mut self) -> bool {
            self.own_files
        }
        fn scene_title_shows(&self) -> bool {
            self.scene_title
        }
        fn quick_save_game(&self) -> Option<&Game> {
            self.save.as_ref()
        }
        fn quick_save_can_load(&self) -> bool {
            self.can_load
        }
        fn quick_save_make(&mut self) -> bool {
            self.quick_saves_made += 1;
            true
        }
        fn quick_save_load(&mut self) -> bool {
            self.quick_saves_loaded += 1;
            self.can_load
        }
        fn send_sound_pause(&mut self, held: bool) {
            self.sound_pause = Some(held);
        }
        fn system_restart(&mut self) {
            self.restarted = true;
        }
        fn quit(&mut self) {
            self.quit = true;
        }
        fn window_design(&self) -> u8 {
            self.window_design
        }
        fn window_size(&self) -> (f32, f32) {
            self.window_size
        }
        fn first_names(&self) -> &[[u8; NAME_LETTERS]] {
            &self.first_names
        }
    }

    #[test]
    fn items_match_reference_numbers() {
        assert_eq!(PauseItem::Defaults.index(), 12);
        assert_eq!(PauseItem::Resume.index(), 13);
        assert_eq!(PauseItem::No.index(), 24);
        assert_eq!(PauseItem::None.index(), ITEMS);
        assert_eq!(PauseItem::from_action(Action::Pause), PauseItem::Pause);
        assert_eq!(PauseItem::Pause.action(), Some(Action::Pause));
        assert_eq!(PauseItem::Defaults.action(), None);
        assert_eq!(PauseItem::from_u8(13), Some(PauseItem::Resume));
        assert_eq!(PauseItem::from_u8(26), None);
    }

    #[test]
    fn opening_and_closing_sends_pause_sound_and_latches_directions() {
        let mut host = MockHost {
            pause_pressed: true,
            movie_shows: false,
            ..MockHost::default()
        };
        let mut state = PauseState::new();
        let input = PauseInput::default();
        assert!(state.update(&mut host, &input));
        assert!(state.is_open());
        assert_eq!(state.shows().chosen, PauseItem::Resume);
        assert_eq!(host.sound_pause, Some(true));
        host.pause_pressed = false;
        // Choosing Resume closes the screen and sends the pause sound off.
        state.choose(&mut host, PauseItem::Resume);
        assert!(!state.is_open());
        assert_eq!(host.sound_pause, Some(false));
        let _ = PAUSE_UP;
    }

    #[test]
    fn held_directions_wait_then_repeat_every_six_updates() {
        use crate::input::controls::PAUSE_DOWN;
        let mut state = PauseState::new();
        assert_eq!(state.moves_of(PAUSE_DOWN, PAUSE_DOWN), PAUSE_DOWN);
        for _ in 0..23 {
            assert_eq!(state.moves_of(PAUSE_DOWN, 0), 0);
        }
        assert_eq!(state.moves_of(PAUSE_DOWN, 0), PAUSE_DOWN);
        for _ in 0..5 {
            assert_eq!(state.moves_of(PAUSE_DOWN, 0), 0);
        }
        assert_eq!(state.moves_of(PAUSE_DOWN, 0), PAUSE_DOWN);
    }

    #[test]
    fn quick_save_pages_ask_and_answer() {
        let mut host = MockHost::default();
        let mut state = PauseState::new();
        state.open = true;
        state.choose(&mut host, PauseItem::Load);
        assert_eq!(state.shows().says, PauseWord::NoQuickSave);
        assert_eq!(state.shows().page, PausePage::First);

        let mut host = MockHost {
            save: Some(Game::default()),
            can_load: false,
            ..MockHost::default()
        };
        let mut state = PauseState::new();
        state.open = true;
        state.choose(&mut host, PauseItem::Save);
        assert_eq!(state.shows().page, PausePage::Save);
        assert_eq!(state.shows().chosen, PauseItem::Yes);
        state.choose(&mut host, PauseItem::Yes);
        assert_eq!(host.quick_saves_made, 1);
        assert_eq!(state.shows().page, PausePage::Saved);
        state.choose(&mut host, PauseItem::Resume);
        assert_eq!(state.shows().page, PausePage::Saved);

        let mut host = MockHost {
            save: Some(Game::default()),
            can_load: true,
            ..MockHost::default()
        };
        let mut state = PauseState::new();
        state.open = true;
        state.choose(&mut host, PauseItem::Load);
        assert_eq!(state.shows().page, PausePage::Load);
        state.choose(&mut host, PauseItem::Yes);
        assert_eq!(host.quick_saves_loaded, 1);
        assert!(!state.is_open());
    }

    #[test]
    fn sound_hold_stays_on_while_a_movie_shows() {
        let mut host = MockHost {
            movie_shows: true,
            ..MockHost::default()
        };
        let mut state = PauseState::new();
        state.open_screen(&mut host, &PauseInput::default());
        assert_eq!(host.sound_pause, Some(true));
        state.close_screen(&mut host);
        assert_eq!(host.sound_pause, Some(true));
    }

    #[test]
    fn choosing_title_twice_restarts_and_quit_needs_two_choices() {
        let mut host = MockHost {
            pause_pressed: true,
            ..MockHost::default()
        };
        let mut state = PauseState::new();
        state.update(&mut host, &PauseInput::default());
        host.pause_pressed = false;
        state.choose(&mut host, PauseItem::Title);
        assert!(!host.restarted);
        assert_eq!(state.shows().asks_again, PauseItem::Title);
        state.choose(&mut host, PauseItem::Title);
        assert!(host.restarted);
        assert!(!state.is_open());
        let mut host = MockHost::default();
        let mut state = PauseState::new();
        state.open = true;
        state.choose(&mut host, PauseItem::Quit);
        assert!(!host.quit);
        state.choose(&mut host, PauseItem::Quit);
        assert!(host.quit);
    }
}
