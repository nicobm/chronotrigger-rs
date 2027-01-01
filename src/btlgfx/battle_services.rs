//! `battle_services.c`: what the battle's rules ask of the display, by the
//! names of `btlgfx.h`, where it takes more than one part of the display.

use crate::system::flow::{Flow, FlowChain, flow_done, flow_wait};

/// What the services call in the parts of the display that do the work.
pub trait BattleServicesHost {
    fn start_records(&mut self);
    fn draw_panel(&mut self);
    fn show_panel_text(&mut self);
    fn find_all_boxes(&mut self);
    fn start_sprites(&mut self);
    fn draw_all_fighters(&mut self);
    fn screen_live(&mut self);
    fn open_windows(&mut self);
    fn windows_stand_still(&mut self) -> bool;
    fn party_ready_pose(&mut self) -> Flow;
    fn clear_fallen(&mut self) -> Flow;
}

/// `BattleGfxStart`: sets up the whole display of a battle and brings it up.
pub fn battle_gfx_start(host: &mut dyn BattleServicesHost, flow: &mut FlowChain) -> Flow {
    const SET_UP: u16 = 0;
    const WINDOWS_OPEN: u16 = 1;
    const PARTY_READY: u16 = 2;
    let (mut at, keep) = flow.enter::<()>();
    let result = loop {
        match at {
            SET_UP => {
                host.start_records();
                host.draw_panel();
                host.show_panel_text();
                host.find_all_boxes();
                host.start_sprites();
                host.draw_all_fighters();
                host.screen_live();
                host.open_windows();
                at = WINDOWS_OPEN;
                break flow_wait();
            }
            WINDOWS_OPEN => {
                if !host.windows_stand_still() {
                    break Flow::Waits;
                }
                at = PARTY_READY;
            }
            PARTY_READY => {
                if host.party_ready_pose() == Flow::Waits {
                    break Flow::Waits;
                }
                break flow_done();
            }
            _ => break flow_done(),
        }
    };
    flow.leave(at, keep, result)
}

/// `BattleGfxClearFallen`: the enemies that the rules have found beaten
/// vanish from the field.
pub fn battle_gfx_clear_fallen(host: &mut dyn BattleServicesHost) -> Flow {
    host.clear_fallen()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::rc::Rc;

    #[derive(Default)]
    struct Host {
        calls: Vec<&'static str>,
        windows_ready: bool,
        party_waits: usize,
    }

    struct SharedHost(Rc<RefCell<Host>>);

    impl BattleServicesHost for SharedHost {
        fn start_records(&mut self) {
            self.0.borrow_mut().calls.push("records");
        }
        fn draw_panel(&mut self) {
            self.0.borrow_mut().calls.push("panel");
        }
        fn show_panel_text(&mut self) {
            self.0.borrow_mut().calls.push("text");
        }
        fn find_all_boxes(&mut self) {
            self.0.borrow_mut().calls.push("boxes");
        }
        fn start_sprites(&mut self) {
            self.0.borrow_mut().calls.push("sprites");
        }
        fn draw_all_fighters(&mut self) {
            self.0.borrow_mut().calls.push("fighters");
        }
        fn screen_live(&mut self) {
            self.0.borrow_mut().calls.push("live");
        }
        fn open_windows(&mut self) {
            self.0.borrow_mut().calls.push("open");
        }
        fn windows_stand_still(&mut self) -> bool {
            self.0.borrow().windows_ready
        }
        fn party_ready_pose(&mut self) -> Flow {
            let mut host = self.0.borrow_mut();
            if host.party_waits > 0 {
                host.party_waits -= 1;
                Flow::Waits
            } else {
                Flow::Done
            }
        }
        fn clear_fallen(&mut self) -> Flow {
            Flow::Done
        }
    }

    #[test]
    fn start_flow_waits_for_windows_and_ready_pose() {
        let shared = Rc::new(RefCell::new(Host {
            party_waits: 1,
            ..Host::default()
        }));
        let mut host = SharedHost(Rc::clone(&shared));
        let mut flow = FlowChain::new();
        assert_eq!(battle_gfx_start(&mut host, &mut flow), Flow::Waits);
        assert_eq!(shared.borrow().calls.len(), 8);
        shared.borrow_mut().windows_ready = true;
        assert_eq!(battle_gfx_start(&mut host, &mut flow), Flow::Waits);
        assert_eq!(battle_gfx_start(&mut host, &mut flow), Flow::Done);
        assert_eq!(battle_gfx_clear_fallen(&mut host), Flow::Done);
    }
}
