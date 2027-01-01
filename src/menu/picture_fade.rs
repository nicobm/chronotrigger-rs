//! `picture_fade.c`: the menus' picture comes up out of the dark and goes
//! back into it.

use crate::menu::{MenuTaskStartHost, SLOT_FADE, TASK_FADE_IN};
use crate::system::flow::{flow_done, flow_wait, Flow, FlowChain};
use crate::video::picture::Picture;

const BRIGHTEST: u8 = 15;
const FADE_STEP: u8 = 2;

/// `MenuStartFadeIn`: has a screen come up out of the dark while its steps
/// already run.
pub fn menu_start_fade_in(host: &mut dyn MenuTaskStartHost) {
    host.menu_task_start(SLOT_FADE, TASK_FADE_IN);
}

/// `MenuFadeInTask`: the task that makes the picture brighter, two steps a
/// frame, until it is full.
pub fn menu_fade_in_task(chain: &mut FlowChain, picture: &mut Picture) -> Flow {
    const STILL_DARK: u16 = 0;
    const BRIGHTER: u16 = 1;
    let (mut at, keep) = chain.enter::<()>();
    let flow = match at {
        STILL_DARK => {
            at = BRIGHTER;
            flow_wait()
        }
        BRIGHTER => {
            picture.brightness = picture.brightness.saturating_add(FADE_STEP);
            if picture.brightness < BRIGHTEST {
                flow_wait()
            } else {
                picture.brightness = BRIGHTEST;
                flow_done()
            }
        }
        _ => flow_done(),
    };
    chain.leave(at, keep, flow)
}

/// `MenuFadeOut`: lets the picture go dark, two steps a frame; the last one
/// is seen for a frame.
pub fn menu_fade_out(chain: &mut FlowChain, picture: &mut Picture) -> Flow {
    const DARKER: u16 = 0;
    const DARK: u16 = 1;
    let (mut at, keep) = chain.enter::<()>();
    let flow = match at {
        DARKER => {
            if picture.brightness > FADE_STEP {
                picture.brightness -= FADE_STEP;
                flow_wait()
            } else {
                picture.brightness = 0;
                at = DARK;
                flow_wait()
            }
        }
        DARK => flow_done(),
        _ => flow_done(),
    };
    chain.leave(at, keep, flow)
}


#[cfg(test)]
mod tests {
    use super::*;

    struct Host {
        started: Option<(u8, u8)>,
    }
    impl MenuTaskStartHost for Host {
        fn menu_task_start(&mut self, slot: u8, task: u8) {
            self.started = Some((slot, task));
        }
    }

    #[test]
    fn fade_in_and_out_step_two_brightness_a_frame() {
        let mut host = Host { started: None };
        menu_start_fade_in(&mut host);
        assert_eq!(host.started, Some((SLOT_FADE, TASK_FADE_IN)));
        let mut picture = Picture::new();
        picture.brightness = 0;
        let mut chain = FlowChain::new();
        assert_eq!(menu_fade_in_task(&mut chain, &mut picture), Flow::Waits);
        assert_eq!(picture.brightness, 0);
        for _ in 0..7 {
            assert_eq!(menu_fade_in_task(&mut chain, &mut picture), Flow::Waits);
        }
        assert_eq!(picture.brightness, 14);
        assert_eq!(menu_fade_in_task(&mut chain, &mut picture), Flow::Done);
        assert_eq!(picture.brightness, 15);

        let mut chain = FlowChain::new();
        picture.brightness = 15;
        for _ in 0..6 {
            assert_eq!(menu_fade_out(&mut chain, &mut picture), Flow::Waits);
        }
        assert_eq!(picture.brightness, 3);
        assert_eq!(menu_fade_out(&mut chain, &mut picture), Flow::Waits);
        assert_eq!(picture.brightness, 1);
        assert_eq!(menu_fade_out(&mut chain, &mut picture), Flow::Waits);
        assert_eq!(picture.brightness, 0);
        assert_eq!(menu_fade_out(&mut chain, &mut picture), Flow::Done);
    }
}
