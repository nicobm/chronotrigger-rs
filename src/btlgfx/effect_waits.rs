//! `effect_waits.c`: frames that pass while the battle's menus go on, and the
//! sounds that effects ask for. The sound requests are ported; the two wait
//! flows wait for the battle menus module.

use crate::btlgfx::screen::EffectState;
use crate::sound::{SOUND_EFFECT, sound_request};
use crate::system::flow::{Flow, FlowChain, flow_done, flow_wait};

/// Where battle sounds are requested; the game routes it to the sound stack.
pub trait SoundHost {
    fn request(&mut self, command: u8, value_1: u8, value_2: u8, value_3: u8);
}

/// What waiting a battle frame asks of the menu's turn.
pub trait MenuStepHost {
    fn menu_step(&mut self);
}

/// The default sound host, sending requests to the global sound stack.
#[derive(Clone, Copy, Debug, Default)]
pub struct GlobalSound;

impl SoundHost for GlobalSound {
    fn request(&mut self, command: u8, value_1: u8, value_2: u8, value_3: u8) {
        sound_request(command, value_1, value_2, value_3);
    }
}

/// `BattleGfxPlaySound`: plays a sound of the battle's at a place between the
/// speakers.
pub fn battle_gfx_play_sound(host: &mut dyn SoundHost, sound: u8, place: u8) {
    host.request(SOUND_EFFECT, sound, place, 0);
}

/// `BattleGfxPlayAskedSound`: plays the sound that an effect has asked for,
/// if there is one.
pub fn battle_gfx_play_asked_sound(host: &mut dyn SoundHost, effect: &mut EffectState) {
    if !effect.sound_waits {
        return;
    }
    effect.sound_waits = false;
    battle_gfx_play_sound(host, effect.sound, effect.sound_place);
}

/// `BattleGfxWaitFrameWithMenus`: lets a frame pass and then gives the
/// menus their turn, if it is time for it.
pub fn battle_gfx_wait_frame_with_menus(host: &mut dyn MenuStepHost, flow: &mut FlowChain) -> Flow {
    const WAIT: u16 = 0;
    const MENUS: u16 = 1;
    let (mut at, keep) = flow.enter::<()>();
    let result = match at {
        WAIT => {
            at = MENUS;
            flow_wait()
        }
        MENUS => {
            host.menu_step();
            flow_done()
        }
        _ => flow_done(),
    };
    flow.leave(at, keep, result)
}

#[derive(Clone, Copy, Default)]
struct WaitFrames {
    left: u16,
}

/// `BattleGfxWaitFrames`: lets a number of frames pass while the menus go
/// on.
pub fn battle_gfx_wait_frames(
    host: &mut dyn MenuStepHost,
    flow: &mut FlowChain,
    frames: u16,
) -> Flow {
    const START: u16 = 0;
    const WAITING: u16 = 1;
    const NONE_IS: u16 = 256;
    let (mut at, mut keep) = flow.enter::<WaitFrames>();
    let result = loop {
        match at {
            START => {
                keep.left = if frames == 0 { NONE_IS } else { frames };
                at = WAITING;
            }
            WAITING => {
                let mut waiting = false;
                while keep.left != 0 {
                    if battle_gfx_wait_frame_with_menus(host, flow) == Flow::Waits {
                        waiting = true;
                        break;
                    }
                    keep.left = keep.left.saturating_sub(1);
                }
                if waiting {
                    break Flow::Waits;
                }
                break flow_done();
            }
            _ => break flow_done(),
        }
    };
    flow.leave(at, keep, result)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct Recorder {
        requests: Vec<(u8, u8, u8, u8)>,
    }

    impl SoundHost for Recorder {
        fn request(&mut self, command: u8, value_1: u8, value_2: u8, value_3: u8) {
            self.requests.push((command, value_1, value_2, value_3));
        }
    }

    #[derive(Default)]
    struct Menus {
        steps: usize,
    }

    impl MenuStepHost for Menus {
        fn menu_step(&mut self) {
            self.steps += 1;
        }
    }

    #[test]
    fn battle_sounds_request_the_effect_line_and_clear_waits() {
        let mut recorder = Recorder::default();
        battle_gfx_play_sound(&mut recorder, 7, 0x80);
        assert_eq!(recorder.requests, vec![(SOUND_EFFECT, 7, 0x80, 0)]);
        let mut effect = EffectState::default();
        battle_gfx_play_asked_sound(&mut recorder, &mut effect);
        assert_eq!(recorder.requests.len(), 1);
        effect.sound_waits = true;
        effect.sound = 9;
        effect.sound_place = 0x40;
        battle_gfx_play_asked_sound(&mut recorder, &mut effect);
        assert!(!effect.sound_waits);
        assert_eq!(recorder.requests[1], (SOUND_EFFECT, 9, 0x40, 0));
    }

    #[test]
    fn wait_frames_nest_and_step_the_menus() {
        let mut chain = FlowChain::new();
        let mut menus = Menus::default();
        assert_eq!(battle_gfx_wait_frames(&mut menus, &mut chain, 2), Flow::Waits);
        assert_eq!(menus.steps, 0);
        assert_eq!(battle_gfx_wait_frames(&mut menus, &mut chain, 2), Flow::Waits);
        assert_eq!(menus.steps, 1);
        assert_eq!(battle_gfx_wait_frames(&mut menus, &mut chain, 2), Flow::Done);
        assert_eq!(menus.steps, 2);
    }
}
