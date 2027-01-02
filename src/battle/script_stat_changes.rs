//! `script_stat_changes.c`: actions of the enemies' scripts that change the enemy's own figures.

use crate::btlgfx::figures::FIRST_ENEMY;
use crate::battle::host::BattleHost;
use crate::battle::state::{BattleState, SCRIPT_GOES_ON, fighter_field};
use crate::data::tables::items::{SCRIPT_CHANGES, ScriptAction};
use crate::system::flow::{Flow, FlowChain, flow_done, flow_wait};

const CHANGE_SET: u8 = 0;
const CHANGE_ADD: u8 = 1;
const CHANGE_TAKE: u8 = 2;

impl BattleState {
    /// `BattleChangeStat`.
    pub fn battle_change_stat(&mut self, action: &ScriptAction) {
        let actor = usize::from(self.turn_actor);
        for change in action
            .changes
            .iter()
            .take(usize::from(action.change_count).min(SCRIPT_CHANGES))
            .copied()
        {
            let Some(fighter) = self.fighters.fighters.get_mut(actor) else {
                continue;
            };
            let Some(figure) = fighter_field(fighter, change.field) else {
                continue;
            };
            match change.way {
                CHANGE_SET => *figure = change.value,
                CHANGE_ADD => *figure = figure.saturating_add(change.value),
                CHANGE_TAKE => *figure = figure.saturating_sub(change.value),
                _ => {}
            }
        }
    }

    /// `BattleScriptChangeOwnStats`.
    pub fn battle_script_change_own_stats(
        &mut self,
        action: &ScriptAction,
        chain: &mut FlowChain,
        host: &mut dyn BattleHost,
        game: &crate::system::game::Game,
    ) -> Flow {
        const CHANGES: u16 = 0;
        const SPEAKS: u16 = 1;
        let (mut at, keep) = chain.enter::<()>();
        if at == CHANGES {
            self.battle_change_stat(action);
            self.script_next_step = SCRIPT_GOES_ON;
            at = SPEAKS;
        }
        let flow = if action.line != 0
            && host.battle_gfx_enemy_speech(self, game, action.line) == Flow::Waits
        {
            flow_wait()
        } else {
            flow_done()
        };
        chain.leave(at, keep, flow)
    }
}

const _: () = {
    let _ = FIRST_ENEMY;
};

#[cfg(test)]
#[allow(clippy::field_reassign_with_default)]
mod tests {
    use super::*;
    use crate::battle::state::{BattleState, FIELD_POWER};
    use crate::data::tables::items::ScriptChange;
    use crate::system::flow::Flow;

    struct Host {
        waits: bool,
    }

    impl BattleHost for Host {
        fn battle_gfx_ask_places(&mut self, _state: &mut BattleState) {}
        fn battle_gfx_find_group(&mut self, _state: &mut BattleState) {}
        fn battle_gfx_act(&mut self, _state: &mut BattleState, _game: &crate::system::game::Game) -> Flow {
            Flow::Done
        }
        fn battle_gfx_clear_fallen(&mut self, _state: &mut BattleState, _request: &crate::system::game::BattleRequest) -> Flow {
            Flow::Done
        }
        fn battle_enter_points(&mut self, _state: &mut BattleState) {}
        fn battle_gfx_may_not_choose(&mut self, _state: &mut BattleState, _member: u8) {}
        fn battle_gfx_enemy_speech(&mut self, _state: &mut BattleState, _game: &crate::system::game::Game, _line: u8) -> Flow {
            if self.waits { Flow::Waits } else { Flow::Done }
        }
    }

    #[test]
    fn script_changes_clamp_figures_and_speak_once() {
        let mut state = BattleState::default();
        state.turn_actor = 4;
        state.fighters.fighters[4].now.power = 250;
        let mut action = ScriptAction {
            change_count: 2,
            line: 3,
            ..ScriptAction::default()
        };
        action.changes[0] = ScriptChange {
            field: FIELD_POWER,
            way: CHANGE_ADD,
            value: 20,
        };
        action.changes[1] = ScriptChange {
            field: FIELD_POWER,
            way: 2,
            value: 200,
        };
        state.battle_change_stat(&action);
        assert_eq!(state.fighters.fighters[4].now.power, 55);
        let mut host = Host { waits: true };
        let mut chain = FlowChain::new();
        assert_eq!(state.battle_script_change_own_stats(&action, &mut chain, &mut host, &crate::system::game::Game::default()), Flow::Waits);
        assert_eq!(state.script_next_step, SCRIPT_GOES_ON);
        host.waits = false;
        assert_eq!(state.battle_script_change_own_stats(&action, &mut chain, &mut host, &crate::system::game::Game::default()), Flow::Done);
    }
}
