//! `battle_interrupts.c`: the frame of a battle: the buttons, all that goes
//! on by itself, and then the picture of it.

use crate::btlgfx::battle_state::STAGE_LEAVING;
use crate::runtime::battle::BattleGfxState;

/// What a battle frame asks of the rest of the display and the game.
pub trait BattleInterruptsHost {
    fn read_pad(&mut self, gfx: &mut BattleGfxState);
    fn play_time_goes_on(&mut self, game: &mut crate::system::game::Game);
    fn frame_by_kind(
        &mut self,
        gfx: &mut BattleGfxState,
        battle: &mut crate::battle::state::BattleState,
        request: &crate::system::game::BattleRequest,
    );
    fn message_time_step(
        &mut self,
        gfx: &mut BattleGfxState,
        battle: &mut crate::battle::state::BattleState,
        game: &crate::system::game::Game,
    );
    fn move_tiles(&mut self, gfx: &mut BattleGfxState);
    fn own_colours(
        &mut self,
        gfx: &mut BattleGfxState,
        battle: &mut crate::battle::state::BattleState,
        request: &crate::system::game::BattleRequest,
    );
    fn show_screen(
        &mut self,
        gfx: &mut BattleGfxState,
        battle: &mut crate::battle::state::BattleState,
        request: &crate::system::game::BattleRequest,
    );
}

/// `BattleGfxFrameWork`: a frame of the battle, before the rules and the
/// menus have their turn.
pub fn battle_gfx_frame_work(
    gfx: &mut BattleGfxState,
    battle: &mut crate::battle::state::BattleState,
    game: &mut crate::system::game::Game,
    request: &crate::system::game::BattleRequest,
    host: &mut dyn BattleInterruptsHost,
) {
    host.read_pad(gfx);
    host.play_time_goes_on(game);
    host.frame_by_kind(gfx, battle, request);
    gfx.screen.frames = gfx.screen.frames.wrapping_add(1);
    host.message_time_step(gfx, battle, game);
    if gfx.screen.stage == STAGE_LEAVING || !gfx.screen.frames.is_multiple_of(2) {
        host.move_tiles(gfx);
    }
    host.own_colours(gfx, battle, request);
    host.show_screen(gfx, battle, request);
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

    impl BattleInterruptsHost for SharedHost {
        fn read_pad(&mut self, _gfx: &mut BattleGfxState) {
            self.0.borrow_mut().calls.push("pad");
        }
        fn play_time_goes_on(&mut self, _game: &mut crate::system::game::Game) {
            self.0.borrow_mut().calls.push("time");
        }
        fn frame_by_kind(&mut self, _gfx: &mut BattleGfxState, _battle: &mut crate::battle::state::BattleState, _request: &crate::system::game::BattleRequest) {
            self.0.borrow_mut().calls.push("kind");
        }
        fn message_time_step(&mut self, _gfx: &mut BattleGfxState, _battle: &mut crate::battle::state::BattleState, _game: &crate::system::game::Game) {
            self.0.borrow_mut().calls.push("message");
        }
        fn move_tiles(&mut self, _gfx: &mut BattleGfxState) {
            self.0.borrow_mut().calls.push("tiles");
        }
        fn own_colours(&mut self, _gfx: &mut BattleGfxState, _battle: &mut crate::battle::state::BattleState, _request: &crate::system::game::BattleRequest) {
            self.0.borrow_mut().calls.push("colours");
        }
        fn show_screen(&mut self, _gfx: &mut BattleGfxState, _battle: &mut crate::battle::state::BattleState, _request: &crate::system::game::BattleRequest) {
            self.0.borrow_mut().calls.push("screen");
        }
    }

    #[test]
    fn frame_work_orders_steps_and_moves_tiles_on_odd_frames() {
        let mut resources = crate::video::picture::VideoResources::new();
        let mut gfx = BattleGfxState::new(&mut resources);
        let mut game = crate::system::game::Game::default();
        let mut battle = crate::battle::state::BattleState::default();
        let request = crate::system::game::BattleRequest::default();
        let shared = Rc::new(RefCell::new(Host::default()));
        let mut host = SharedHost(Rc::clone(&shared));
        battle_gfx_frame_work(&mut gfx, &mut battle, &mut game, &request, &mut host);
        assert_eq!(gfx.screen.frames, 1);
        assert_eq!(
            shared.borrow().calls,
            vec!["pad", "time", "kind", "message", "tiles", "colours", "screen"]
        );
        shared.borrow_mut().calls.clear();
        battle_gfx_frame_work(&mut gfx, &mut battle, &mut game, &request, &mut host);
        assert_eq!(gfx.screen.frames, 2);
        assert!(!shared.borrow().calls.contains(&"tiles"));
        gfx.screen.stage = STAGE_LEAVING;
        shared.borrow_mut().calls.clear();
        battle_gfx_frame_work(&mut gfx, &mut battle, &mut game, &request, &mut host);
        assert!(shared.borrow().calls.contains(&"tiles"));
    }
}
