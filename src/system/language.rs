//! `native/ct/src/system/language.c`: the game's language and its names.

use crate::data::{self, DataError};
use crate::system::frame::FrameWorkId;
use crate::system::game::{Game, NAMES, NAME_LETTERS};
use crate::system::settings::SettingsState;
use crate::system::types::{Language, LanguageState};

/// What the language update/change asks of the frame's owner and the
/// screens that show text.
pub trait LanguageHost {
    fn movie_shows(&self) -> bool;
    fn scene_title_shows(&self) -> bool;
    fn frame_work(&self) -> Option<FrameWorkId>;
    fn system_restart(&mut self);
    fn menu_forget_cursors(&mut self);
    fn battle_forget_cursors(&mut self);
    fn field_language_changed(&mut self);
    fn world_language_changed(&mut self);
    fn battle_language(&mut self);
}

fn next_language(of: Language) -> Language {
    match of {
        Language::Restored => Language::English,
        Language::English => Language::Japanese,
        Language::Japanese => Language::Restored,
    }
}

/// The language the player has chosen, or English when the restored script's
/// data is missing (`language_wanted`).
#[must_use]
pub fn language_wanted(settings: &SettingsState) -> Language {
    let chosen = settings.language();
    if data::data_has(chosen) {
        chosen
    } else {
        Language::English
    }
}

/// `set_language`: installs the current game language and selects its data.
pub fn set_language(state: &mut LanguageState, of: Language) {
    state.now = of;
    state.japanese = of == Language::Japanese;
    data::data_language(of);
}

/// `language_start`: after data is loaded, selects the wanted language.
pub fn language_start(
    state: &mut LanguageState,
    settings: &SettingsState,
) -> Result<(), DataError> {
    let data = data::expect_data()?;
    let wanted = language_wanted(settings);
    set_language(state, wanted);
    if state.now != settings.language() {
        eprintln!("game.dat has no restored script: the game is in English");
    }
    let _ = data;
    Ok(())
}

/// `language_choose_next`: cycles restored -> English -> Japanese, skipping
/// languages without data.
pub fn language_choose_next(settings: &mut SettingsState, bindings: &crate::input::Bindings) {
    let chosen = next_language(language_wanted(settings));
    let chosen = if data::data_has(chosen) {
        chosen
    } else {
        next_language(chosen)
    };
    settings.choose_language(chosen, bindings);
}

#[must_use]
pub fn language_waits(state: &LanguageState, settings: &SettingsState) -> bool {
    state.now != language_wanted(settings)
}

/// The same, for a program that changes at once: only in a real game frame.
#[must_use]
pub fn language_may_change(
    state: &LanguageState,
    settings: &SettingsState,
    own_frame: bool,
) -> bool {
    own_frame && language_waits(state, settings)
}

/// `language_show`: changes the language temporarily and gives back the one
/// before, to be restored by the caller.
pub fn language_show(state: &mut LanguageState, of: Language) -> Language {
    let before = state.now;
    if of != before {
        set_language(state, of);
    }
    before
}

pub fn is_unset(name: &[u8; NAME_LETTERS]) -> bool {
    name.first().copied().unwrap_or(0) == 0
}

/// `language_names_begin`: a new game gets the first names in the current
/// language.
pub fn language_names_begin(
    state: &LanguageState,
    game: &mut Game,
    first_names: &[[u8; NAME_LETTERS]; NAMES],
) {
    for (slot, first) in game.names.iter_mut().zip(first_names) {
        *slot = *first;
    }
    game.other_names = [[0; NAME_LETTERS]; NAMES];
    game.names_japanese = state.japanese;
}

fn exchange_names(
    now: &mut [u8; NAME_LETTERS],
    other: &mut [u8; NAME_LETTERS],
    own: &[u8; NAME_LETTERS],
) {
    let before = *now;
    *now = if is_unset(other) { *own } else { *other };
    *other = before;
}

/// `language_names_fit`: converts the names in use to the present language.
pub fn language_names_fit(
    state: &LanguageState,
    game: &mut Game,
    first_names: &[[u8; NAME_LETTERS]; NAMES],
) {
    if game.names_japanese == state.japanese {
        return;
    }
    for index in 0..NAMES {
        let present = !is_unset(&game.names[index]);
        if present {
            let (now, other) = {
                let (names_a, names_b) = (&mut game.names, &mut game.other_names);
                (names_a, names_b)
            };
            let own = first_names.get(index).copied().unwrap_or([0; NAME_LETTERS]);
            exchange_names(&mut now[index], &mut other[index], &own);
        }
    }
    game.names_japanese = state.japanese;
}

/// `language_name_given`: the player has entered this name.
pub fn language_name_given(game: &mut Game, number: usize) {
    if let Some(name) = game.other_names.get_mut(number) {
        *name = [0; NAME_LETTERS];
    }
}

/// `language_change`: installs the chosen language, converts the names and
/// forgets the cursor places that were measured in the other language.
pub fn language_change(
    state: &mut LanguageState,
    settings: &SettingsState,
    game: &mut Game,
    first_names: &[[u8; NAME_LETTERS]; NAMES],
    host: &mut dyn LanguageHost,
) {
    let _ = language_show(state, language_wanted(settings));
    language_names_fit(state, game, first_names);
    host.menu_forget_cursors();
    host.battle_forget_cursors();
}

/// `language_update`: checks the chosen language once in a real game frame
/// and tells the screen that owns the frame.
pub fn language_update(
    state: &mut LanguageState,
    settings: &SettingsState,
    game: &mut Game,
    first_names: &[[u8; NAME_LETTERS]; NAMES],
    own_frame: &mut bool,
    host: &mut dyn LanguageHost,
) {
    *own_frame = true;
    if !language_waits(state, settings) || host.movie_shows() {
        return;
    }
    if host.scene_title_shows() {
        language_change(state, settings, game, first_names, host);
        host.system_restart();
    } else {
        match host.frame_work() {
            Some(FrameWorkId::Field) => {
                language_change(state, settings, game, first_names, host);
                host.field_language_changed();
            }
            Some(FrameWorkId::World) => {
                language_change(state, settings, game, first_names, host);
                host.world_language_changed();
            }
            Some(FrameWorkId::BattleGfx) => host.battle_language(),
            _ => {}
        }
    }
}

/// `language_update_ends`: no game frame is under way any more.
pub fn language_update_ends(own_frame: &mut bool) {
    *own_frame = false;
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names() -> [[u8; NAME_LETTERS]; NAMES] {
        let mut out = [[0u8; NAME_LETTERS]; NAMES];
        out[0] = *b"Crono\0";
        out[1] = *b"Marle\0";
        out
    }

    #[test]
    fn names_swap_between_languages_and_keep_other() {
        let first = names();
        let mut state = LanguageState::default();
        let mut game = Game::default();
        language_names_begin(&state, &mut game, &first);
        assert_eq!(&game.names[0], b"Crono\0");
        game.names[0] = *b"Krono\0";
        state.japanese = true;
        language_names_fit(&state, &mut game, &first);
        assert_eq!(&game.names[0], b"Crono\0");
        assert_eq!(&game.other_names[0], b"Krono\0");
        state.japanese = false;
        language_names_fit(&state, &mut game, &first);
        assert_eq!(&game.names[0], b"Krono\0");
        assert_eq!(&game.other_names[0], b"Crono\0");
    }

    #[test]
    fn given_name_clears_the_other_language_version() {
        let mut game = Game::default();
        game.other_names[0] = *b"Krono\0";
        language_name_given(&mut game, 0);
        assert!(is_unset(&game.other_names[0]));
    }

    #[test]
    fn next_language_order_matches_language_c() {
        assert_eq!(next_language(Language::Restored), Language::English);
        assert_eq!(next_language(Language::English), Language::Japanese);
        assert_eq!(next_language(Language::Japanese), Language::Restored);
    }

    #[derive(Default)]
    struct Host {
        movie: bool,
        title: bool,
        frame_work: Option<FrameWorkId>,
        calls: Vec<&'static str>,
    }

    impl LanguageHost for Host {
        fn movie_shows(&self) -> bool {
            self.movie
        }
        fn scene_title_shows(&self) -> bool {
            self.title
        }
        fn frame_work(&self) -> Option<FrameWorkId> {
            self.frame_work
        }
        fn system_restart(&mut self) {
            self.calls.push("restart");
        }
        fn menu_forget_cursors(&mut self) {
            self.calls.push("menu-cursors");
        }
        fn battle_forget_cursors(&mut self) {
            self.calls.push("battle-cursors");
        }
        fn field_language_changed(&mut self) {
            self.calls.push("field");
        }
        fn world_language_changed(&mut self) {
            self.calls.push("world");
        }
        fn battle_language(&mut self) {
            self.calls.push("battle");
        }
    }

    #[test]
    fn update_dispatches_by_frame_owner_and_ends_own_frame() {
        let settings = SettingsState::default();
        let mut state = LanguageState {
            now: Language::Japanese,
            japanese: true,
        };
        let mut game = Game::default();
        let first = names();
        let mut own = false;
        let mut host = Host {
            frame_work: Some(FrameWorkId::BattleGfx),
            ..Host::default()
        };
        language_update(&mut state, &settings, &mut game, &first, &mut own, &mut host);
        assert!(own);
        assert_eq!(host.calls, vec!["battle"]);
        assert_eq!(state.now, Language::Japanese);
        language_update_ends(&mut own);
        assert!(!own);

        host.calls.clear();
        host.frame_work = Some(FrameWorkId::Field);
        state.now = Language::Japanese;
        own = false;
        language_update(&mut state, &settings, &mut game, &first, &mut own, &mut host);
        assert_eq!(
            host.calls,
            vec!["menu-cursors", "battle-cursors", "field"]
        );

        host.calls.clear();
        host.title = true;
        state.now = Language::Japanese;
        language_update(&mut state, &settings, &mut game, &first, &mut own, &mut host);
        assert_eq!(
            host.calls,
            vec!["menu-cursors", "battle-cursors", "restart"]
        );

        host.calls.clear();
        host.title = false;
        host.movie = true;
        state.now = Language::Japanese;
        language_update(&mut state, &settings, &mut game, &first, &mut own, &mut host);
        assert!(host.calls.is_empty());
    }
}
