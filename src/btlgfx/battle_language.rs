//! `battle_language.c`: the battle's windows put into the other language
//! while the battle goes on.

use crate::btlgfx::battle_state::STAGE_WHOLE;
use crate::btlgfx::figures::FigureMotionState;
use crate::btlgfx::menus::{HELP_NONE, LEVEL_COMMANDS, MenusState, WINDOW_DRAW_AGAIN};
use crate::btlgfx::screen::BattleScreen;
use crate::btlgfx::scripts::ScriptState;

/// What putting the battle's windows into the other language asks of the
/// display.
pub trait BattleLanguageHost {
    fn language_change(&mut self);
    fn load_letters(&mut self);
    fn clear_message(&mut self);
    fn clear_windows(&mut self);
    fn make_names(&mut self);
    fn list_techniques(&mut self);
    fn draw_menu(&mut self);
}

/// The state that the battle's language check reads and changes.
pub struct BattleLanguageContext<'a> {
    pub screen: &'a mut BattleScreen,
    pub menus: &'a mut MenusState,
    pub figures: &'a FigureMotionState,
    pub script: &'a ScriptState,
    pub language_may_change: bool,
    pub host: &'a mut dyn BattleLanguageHost,
}

/// The panel is there, no list is open, nobody is being aimed at, and no
/// text is shown that would stay in the one language.
fn windows_rest(context: &BattleLanguageContext<'_>) -> bool {
    let said = context.screen.band_shown
        && (context.menus.message_band.speech_shown
            || context.menus.message_band.subject == HELP_NONE);
    context.screen.stage == STAGE_WHOLE
        && context.screen.windows_steps == 0
        && !context.script.action_show.playing
        && !context.figures.battle_over
        && context.menus.battle_menu.level == LEVEL_COMMANDS
        && !context.menus.battle_menu.put_aside
        && !context.menus.battle_targets.picking
        && !said
}

/// `BattleGfxLanguage`: redraws the battle's windows in the other language
/// when nothing open stands in the way.
pub fn battle_gfx_language(context: &mut BattleLanguageContext<'_>) {
    if !windows_rest(context) || !context.language_may_change {
        return;
    }
    context.host.language_change();
    context.screen.band_shown = false;
    context.menus.message_band.timed = false;
    context.menus.message_band.subject = HELP_NONE;
    context.host.load_letters();
    context.host.clear_message();
    context.host.clear_windows();
    context.host.make_names();
    context.host.list_techniques();
    context.menus.battle_menu.drawn = WINDOW_DRAW_AGAIN;
    context.host.draw_menu();
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::rc::Rc;

    #[derive(Default)]
    struct Host {
        calls: Vec<&'static str>,
    }

    struct SharedHost(Rc<RefCell<Host>>);

    impl BattleLanguageHost for SharedHost {
        fn language_change(&mut self) {
            self.0.borrow_mut().calls.push("change");
        }
        fn load_letters(&mut self) {
            self.0.borrow_mut().calls.push("letters");
        }
        fn clear_message(&mut self) {
            self.0.borrow_mut().calls.push("message");
        }
        fn clear_windows(&mut self) {
            self.0.borrow_mut().calls.push("windows");
        }
        fn make_names(&mut self) {
            self.0.borrow_mut().calls.push("names");
        }
        fn list_techniques(&mut self) {
            self.0.borrow_mut().calls.push("techniques");
        }
        fn draw_menu(&mut self) {
            self.0.borrow_mut().calls.push("draw");
        }
    }

    #[test]
    fn language_changes_only_when_windows_are_resting() {
        let mut screen = BattleScreen {
            stage: STAGE_WHOLE,
            ..BattleScreen::default()
        };
        let mut menus = MenusState::default();
        menus.battle_menu.level = LEVEL_COMMANDS;
        let figures = FigureMotionState::default();
        let script = ScriptState::default();
        let shared = Rc::new(RefCell::new(Host::default()));
        let mut host = SharedHost(Rc::clone(&shared));
        let mut context = BattleLanguageContext {
            screen: &mut screen,
            menus: &mut menus,
            figures: &figures,
            script: &script,
            language_may_change: true,
            host: &mut host,
        };
        battle_gfx_language(&mut context);
        assert_eq!(
            shared.borrow().calls,
            vec![
                "change", "letters", "message", "windows", "names", "techniques",
                "draw"
            ]
        );
        assert_eq!(
            context.menus.battle_menu.drawn,
            WINDOW_DRAW_AGAIN
        );
        shared.borrow_mut().calls.clear();
        context.menus.battle_targets.picking = true;
        battle_gfx_language(&mut context);
        assert!(shared.borrow().calls.is_empty());
        context.menus.battle_targets.picking = false;
        context.language_may_change = false;
        battle_gfx_language(&mut context);
        assert!(shared.borrow().calls.is_empty());
    }
}
