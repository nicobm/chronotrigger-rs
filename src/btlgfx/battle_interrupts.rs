//! `battle_interrupts.c`: the frame of a battle: the buttons, all that goes
//! on by itself, and then the picture of it.

use crate::btlgfx::battle_state::STAGE_LEAVING;
use crate::btlgfx::screen::BattleScreen;

/// What a battle frame asks of the rest of the display and the game.
pub trait BattleInterruptsHost {
    fn read_pad(&mut self);
    fn play_time_goes_on(&mut self);
    fn frame_by_kind(&mut self);
    fn message_time_step(&mut self);
    fn move_tiles(&mut self);
    fn own_colours(&mut self);
    fn show_screen(&mut self);
}

/// `BattleGfxFrameWork`: a frame of the battle, before the rules and the
/// menus have their turn.
pub fn battle_gfx_frame_work(
    screen: &mut BattleScreen,
    host: &mut dyn BattleInterruptsHost,
) {
    host.read_pad();
    host.play_time_goes_on();
    host.frame_by_kind();
    screen.frames = screen.frames.wrapping_add(1);
    host.message_time_step();
    if screen.stage == STAGE_LEAVING || !screen.frames.is_multiple_of(2) {
        host.move_tiles();
    }
    host.own_colours();
    host.show_screen();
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
        fn read_pad(&mut self) {
            self.0.borrow_mut().calls.push("pad");
        }
        fn play_time_goes_on(&mut self) {
            self.0.borrow_mut().calls.push("time");
        }
        fn frame_by_kind(&mut self) {
            self.0.borrow_mut().calls.push("kind");
        }
        fn message_time_step(&mut self) {
            self.0.borrow_mut().calls.push("message");
        }
        fn move_tiles(&mut self) {
            self.0.borrow_mut().calls.push("tiles");
        }
        fn own_colours(&mut self) {
            self.0.borrow_mut().calls.push("colours");
        }
        fn show_screen(&mut self) {
            self.0.borrow_mut().calls.push("screen");
        }
    }

    #[test]
    fn frame_work_orders_steps_and_moves_tiles_on_odd_frames() {
        let mut screen = BattleScreen::default();
        let shared = Rc::new(RefCell::new(Host::default()));
        let mut host = SharedHost(Rc::clone(&shared));
        battle_gfx_frame_work(&mut screen, &mut host);
        assert_eq!(screen.frames, 1);
        assert_eq!(
            shared.borrow().calls,
            vec!["pad", "time", "kind", "message", "tiles", "colours", "screen"]
        );
        shared.borrow_mut().calls.clear();
        battle_gfx_frame_work(&mut screen, &mut host);
        assert_eq!(screen.frames, 2);
        assert!(!shared.borrow().calls.contains(&"tiles"));
        screen.stage = STAGE_LEAVING;
        shared.borrow_mut().calls.clear();
        battle_gfx_frame_work(&mut screen, &mut host);
        assert!(shared.borrow().calls.contains(&"tiles"));
    }
}
