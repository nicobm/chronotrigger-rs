//! `scene_fades.c`: tasks that take the scene's light up or down.

use crate::data::tables::enums::SceneRoutine;
use crate::scene::{SceneHost, SceneState};
use crate::sound::{SOUND_SONG_VOLUME, SOUND_STOP_ALL};

const FULL_LIGHT: u8 = 15;

impl SceneState {
    fn step_due(&mut self) -> bool {
        self.fade_left = self.fade_left.wrapping_sub(1);
        if self.fade_left != 0 {
            return false;
        }
        self.fade_left = self.fade_frames;
        true
    }

    fn darker(&mut self) -> bool {
        if !self.step_due() {
            return false;
        }
        if self.light != 0 {
            self.light -= 1;
        }
        self.light == 0
    }

    /// `SceneFadeIn`: brings the light up from black to full.
    pub fn fade_in(&mut self) {
        if self.step_due() {
            if self.light < FULL_LIGHT {
                self.light += 1;
            }
            if self.light == FULL_LIGHT {
                self.end_task();
            }
        }
    }

    /// `SceneFadeOut`: takes the light down to black.
    pub fn fade_out(&mut self) {
        if self.darker() {
            self.end_task();
        }
    }

    /// `SceneFadeOutWithSound`: the last fade of a scene, picture and music
    /// together.
    pub fn fade_out_with_sound(&mut self, host: &mut dyn SceneHost) {
        host.sound_request(SOUND_SONG_VOLUME, 0x40, 0, 0);
        self.replace_task(Some(SceneRoutine::FadeOutSilence));
    }

    /// `SceneFadeOutSilence`: takes the light down, stops the music and ends
    /// the scene.
    pub fn fade_out_silence(&mut self, host: &mut dyn SceneHost) {
        if self.darker() {
            host.sound_request(SOUND_STOP_ALL, 0, 0, 0);
            self.over = true;
            self.end_task();
        }
    }

    /// `SceneFadeOutAndEnd`: takes the light down and ends the scene; music
    /// goes on.
    pub fn fade_out_and_end(&mut self) {
        if self.darker() {
            self.over = true;
            self.end_task();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::tables::enums::SceneRoutine;

    struct Host {
        requests: Vec<(u8, u8, u8, u8)>,
    }

    impl SceneHost for Host {
        fn run_routine(&mut self, _scene: &mut crate::scene::SceneState, _routine: SceneRoutine) {}
        fn wipe_start(&mut self, _covers: bool) {}
        fn sound_song_mark(&self) -> u16 {
            0
        }
        fn sound_request(&mut self, command: u8, v1: u8, v2: u8, v3: u8) {
            self.requests.push((command, v1, v2, v3));
        }
        fn sound_send_direct(&mut self, _c: u8, _v1: u8, _v2: u8, _v3: u8) {}
        fn system_restart(&mut self) {}
    }

    #[test]
    fn fade_in_steps_to_fifteen_and_ends_the_task() {
        let mut scene = SceneState {
            fade_frames: 1,
            fade_left: 1,
            light: 14,
            tasks: crate::scene::SceneTasks {
                frame: [Some(SceneRoutine::FadeIn); crate::scene::FRAME_TASKS],
                ..crate::scene::SceneTasks::default()
            },
            ..SceneState::default()
        };
        scene.fade_in();
        assert_eq!(scene.light, 15);
        assert_eq!(scene.tasks.frame[0], None);
    }

    #[test]
    fn fade_out_silence_stops_music_and_ends_the_scene() {
        let mut scene = SceneState {
            fade_frames: 1,
            fade_left: 1,
            light: 1,
            tasks: crate::scene::SceneTasks {
                frame: [Some(SceneRoutine::FadeOutSilence); crate::scene::FRAME_TASKS],
                ..crate::scene::SceneTasks::default()
            },
            ..SceneState::default()
        };
        let mut host = Host {
            requests: Vec::new(),
        };
        scene.fade_out_silence(&mut host);
        assert_eq!(scene.light, 0);
        assert!(scene.over);
        assert_eq!(scene.tasks.frame[0], None);
        assert_eq!(host.requests, vec![(SOUND_STOP_ALL, 0, 0, 0)]);
        let mut scene = SceneState {
            fade_frames: 1,
            fade_left: 1,
            light: 0,
            tasks: crate::scene::SceneTasks {
                frame: [Some(SceneRoutine::FadeOutSilence); crate::scene::FRAME_TASKS],
                ..crate::scene::SceneTasks::default()
            },
            ..SceneState::default()
        };
        scene.fade_out_with_sound(&mut host);
        assert_eq!(scene.tasks.frame[0], Some(SceneRoutine::FadeOutSilence));
        assert_eq!(host.requests.last(), Some(&(SOUND_SONG_VOLUME, 0x40, 0, 0)));
    }
}
