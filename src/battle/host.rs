//! The display and surrounding-loop calls the battle rules make.

use crate::battle::state::BattleState;
use crate::system::flow::Flow;
use crate::system::game::{BattleRequest, Game};

/// What the battle rules ask of the battle display and the outer loop.
pub trait BattleHost {
    fn battle_gfx_ask_places(&mut self, state: &mut BattleState);
    fn battle_gfx_find_group(&mut self, state: &mut BattleState);
    fn battle_gfx_act(&mut self, state: &mut BattleState, game: &Game) -> Flow;
    fn battle_gfx_clear_fallen(
        &mut self,
        state: &mut BattleState,
        request: &BattleRequest,
    ) -> Flow;
    fn battle_enter_points(&mut self, state: &mut BattleState);
    fn battle_gfx_may_not_choose(&mut self, state: &mut BattleState, member: u8);
    fn battle_gfx_message(
        &mut self,
        _state: &mut BattleState,
        _game: &Game,
        _number: u8,
    ) -> Flow {
        Flow::Done
    }
    fn battle_gfx_enemy_speech(
        &mut self,
        _state: &mut BattleState,
        _game: &Game,
        _line: u8,
    ) -> Flow {
        Flow::Done
    }
    fn battle_gfx_start(
        &mut self,
        _state: &mut BattleState,
        _game: &Game,
        _request: &BattleRequest,
    ) -> Flow {
        Flow::Done
    }
    fn battle_gfx_frame(&mut self, _state: &mut BattleState, _game: &mut Game) -> Flow {
        Flow::Done
    }
    fn battle_gfx_won(
        &mut self,
        _state: &mut BattleState,
        _request: &BattleRequest,
        _game: &Game,
    ) -> Flow {
        Flow::Done
    }
    fn battle_gfx_lost(
        &mut self,
        _state: &mut BattleState,
        _request: &BattleRequest,
        _game: &Game,
    ) -> Flow {
        Flow::Done
    }
    fn battle_gfx_leave(
        &mut self,
        _state: &mut BattleState,
        _game: &mut Game,
        _request: &mut BattleRequest,
    ) {
    }
    fn battle_gfx_may_choose(&mut self, _state: &mut BattleState, _member: u8) {}
}
