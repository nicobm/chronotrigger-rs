//! `system/main.c`: the game's entry frame, restart and run-ahead loop.
//!
//! The engine's platform driver calls the init, update, draw and audio-mix
//! hooks below. They keep the order of the reference while the subsystems are
//! reached through [`SystemMainHost`], the same boundary the other modules use
//! for their surrounding loops.

use crate::platform::input::Input;
use crate::system::frame::SystemState;

/// Whether the build runs the game ahead of the picture (`STATE_RUNS_AHEAD`).
/// The Wayland/software presentation path currently updates once per frame,
/// so this is off until the run-ahead snapshots are wired into the driver.
pub const STATE_RUNS_AHEAD: bool = false;

/// The game-side and platform calls that one frame of `system/main.c` makes.
pub trait SystemMainHost {
    fn state_start(&mut self);
    fn settings_start(&mut self);
    fn language_start(&mut self);
    fn sound_state_start(&mut self);
    fn movie_quality_start(&mut self);
    fn quick_save_start(&mut self);
    fn picture_reset(&mut self);

    fn flow_restart(&mut self);
    fn movie_off(&mut self);
    fn scene_title_shows_reset(&mut self);
    fn system_random_frame(&mut self);
    fn frame_work_run(&mut self);
    fn flow_run(&mut self);
    fn picture_send(&mut self);
    fn run_ahead_set(&mut self, frames: u32);

    fn view_follow_window(&mut self) -> bool;
    fn controls_read(&mut self, input: &Input);
    fn settings_update(&mut self);
    fn pause_update(&mut self, input: &Input) -> bool;
    fn pads_read(&mut self);
    fn language_update(&mut self);
    fn language_update_ends(&mut self);
    fn movie_follow(&mut self);
    fn state_update_ends(&mut self);
    fn pause_is_up(&self) -> bool;

    fn movie_shows(&self) -> bool;
    fn picture_black_off(&mut self);
    fn movie_draw(&mut self);
    fn picture_draw(&mut self);
    fn touch_shows(&self) -> bool;
    fn touch_draw(&mut self, shows: bool);
    fn pause_draw(&mut self);

    fn sound_mix(&mut self, lr: &mut [f32], fine_frames: u32);
    fn movie_mix(&mut self, lr: &mut [f32], fine_frames: u32);
}

/// `init`: starts each subsystem once in the reference order.
pub fn system_init(host: &mut dyn SystemMainHost) {
    host.state_start();
    host.settings_start();
    host.language_start();
    host.sound_state_start();
    host.movie_quality_start();
    host.quick_save_start();
    host.picture_reset();
}

/// `run_frame`: one frame of the game, including the restart reset.
pub fn system_run_frame(system: &mut SystemState, host: &mut dyn SystemMainHost) {
    if system.take_restart() {
        system.clear_frame_work();
        host.flow_restart();
        host.movie_off();
        host.scene_title_shows_reset();
        host.picture_reset();
    }
    host.system_random_frame();
    if system.frame_work_now().is_some() {
        host.frame_work_run();
    }
    host.flow_run();
    host.picture_send();
}

/// `run_ahead_by`: how far ahead of the game its picture is, at the least so
/// many frames.
pub fn system_run_ahead_by(
    system: &SystemState,
    host: &mut dyn SystemMainHost,
    least: u8,
) {
    let late = system.frame_work_now().map_or(0, |work| work.frames_late());
    let frames = if STATE_RUNS_AHEAD {
        u32::from(late.max(least))
    } else {
        0
    };
    host.run_ahead_set(frames);
}

/// `update`: one real update of the game before drawing.
pub fn system_update(system: &mut SystemState, host: &mut dyn SystemMainHost, input: &Input) {
    let other_view = host.view_follow_window();
    host.controls_read(input);
    host.settings_update();
    if !host.pause_update(input) {
        system.set_turned(false);
        host.pads_read();
        host.language_update();
        system_run_frame(system, host);
        host.language_update_ends();
        host.movie_follow();
        system_run_ahead_by(system, host, 0);
    } else if other_view || system.turned() {
        system.set_turned(true);
        system_run_ahead_by(system, host, 1);
    }
    host.state_update_ends();
}

/// `run_ahead`: an update run ahead for the picture. Under the pause screen
/// the held input is not read for the game.
pub fn system_run_ahead(
    system: &mut SystemState,
    host: &mut dyn SystemMainHost,
    input: &Input,
) {
    if !host.pause_is_up() {
        host.controls_read(input);
        host.pads_read();
    }
    system_run_frame(system, host);
}

/// `draw`: the picture of the current frame, movie or game picture, with the
/// pause screen over it.
pub fn system_draw(host: &mut dyn SystemMainHost, _between: f32) {
    if host.movie_shows() {
        host.picture_black_off();
        host.movie_draw();
    } else {
        host.picture_draw();
    }
    host.touch_draw(host.touch_shows() && !host.pause_is_up());
    host.pause_draw();
}

/// `mix`: the audio thread adds the sound program and the movie sound.
pub fn system_mix(host: &mut dyn SystemMainHost, lr: &mut [f32], fine_frames: u32) {
    host.sound_mix(lr, fine_frames);
    host.movie_mix(lr, fine_frames);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::platform::input::Input;

    #[derive(Default)]
    struct Host {
        calls: Vec<&'static str>,
        pause_returns: bool,
        pause_up: bool,
        movie: bool,
        touch: bool,
        other_view: bool,
        ahead: u32,
    }

    impl SystemMainHost for Host {
        fn state_start(&mut self) {
            self.calls.push("state_start");
        }
        fn settings_start(&mut self) {
            self.calls.push("settings_start");
        }
        fn language_start(&mut self) {
            self.calls.push("language_start");
        }
        fn sound_state_start(&mut self) {
            self.calls.push("sound_state_start");
        }
        fn movie_quality_start(&mut self) {
            self.calls.push("movie_quality_start");
        }
        fn quick_save_start(&mut self) {
            self.calls.push("quick_save_start");
        }
        fn picture_reset(&mut self) {
            self.calls.push("picture_reset");
        }
        fn flow_restart(&mut self) {
            self.calls.push("flow_restart");
        }
        fn movie_off(&mut self) {
            self.calls.push("movie_off");
        }
        fn scene_title_shows_reset(&mut self) {
            self.calls.push("title_reset");
        }
        fn system_random_frame(&mut self) {
            self.calls.push("random");
        }
        fn frame_work_run(&mut self) {
            self.calls.push("frame_work");
        }
        fn flow_run(&mut self) {
            self.calls.push("flow");
        }
        fn picture_send(&mut self) {
            self.calls.push("picture_send");
        }
        fn run_ahead_set(&mut self, frames: u32) {
            self.ahead = frames;
            self.calls.push("ahead");
        }
        fn view_follow_window(&mut self) -> bool {
            self.calls.push("view");
            self.other_view
        }
        fn controls_read(&mut self, _input: &Input) {
            self.calls.push("controls");
        }
        fn settings_update(&mut self) {
            self.calls.push("settings");
        }
        fn pause_update(&mut self, _input: &Input) -> bool {
            self.calls.push("pause_update");
            self.pause_returns
        }
        fn pads_read(&mut self) {
            self.calls.push("pads");
        }
        fn language_update(&mut self) {
            self.calls.push("language");
        }
        fn language_update_ends(&mut self) {
            self.calls.push("language_ends");
        }
        fn movie_follow(&mut self) {
            self.calls.push("movie_follow");
        }
        fn state_update_ends(&mut self) {
            self.calls.push("state_ends");
        }
        fn pause_is_up(&self) -> bool {
            self.pause_up
        }
        fn movie_shows(&self) -> bool {
            self.movie
        }
        fn picture_black_off(&mut self) {
            self.calls.push("black");
        }
        fn movie_draw(&mut self) {
            self.calls.push("movie_draw");
        }
        fn picture_draw(&mut self) {
            self.calls.push("picture_draw");
        }
        fn touch_shows(&self) -> bool {
            self.touch
        }
        fn touch_draw(&mut self, shows: bool) {
            self.calls.push(if shows { "touch_on" } else { "touch_off" });
        }
        fn pause_draw(&mut self) {
            self.calls.push("pause_draw");
        }
        fn sound_mix(&mut self, _lr: &mut [f32], _fine_frames: u32) {
            self.calls.push("sound_mix");
        }
        fn movie_mix(&mut self, _lr: &mut [f32], _fine_frames: u32) {
            self.calls.push("movie_mix");
        }
    }

    #[test]
    fn init_and_restart_frame_follow_the_reference_order() {
        let mut host = Host::default();
        system_init(&mut host);
        assert_eq!(
            host.calls,
            vec![
                "state_start",
                "settings_start",
                "language_start",
                "sound_state_start",
                "movie_quality_start",
                "quick_save_start",
                "picture_reset",
            ]
        );
        host.calls.clear();
        let mut system = SystemState::default();
        system.set_frame_work(Some(crate::system::frame::FrameWorkId::Field));
        system.restart_game();
        system_run_frame(&mut system, &mut host);
        assert_eq!(
            host.calls,
            vec![
                "flow_restart",
                "movie_off",
                "title_reset",
                "picture_reset",
                "random",
                "flow",
                "picture_send",
            ]
        );
        assert_eq!(system.frame_work_now(), None);
        host.calls.clear();
        system.set_frame_work(Some(crate::system::frame::FrameWorkId::Field));
        system_run_frame(&mut system, &mut host);
        assert_eq!(host.calls, vec!["random", "frame_work", "flow", "picture_send"]);
    }

    #[test]
    fn update_pause_and_turned_view_run_ahead_are_ordered() {
        let mut host = Host::default();
        let input = Input::default();
        let mut system = SystemState::default();
        system.set_frame_work(Some(crate::system::frame::FrameWorkId::Field));
        system_update(&mut system, &mut host, &input);
        assert_eq!(
            host.calls,
            vec![
                "view",
                "controls",
                "settings",
                "pause_update",
                "pads",
                "language",
                "random",
                "frame_work",
                "flow",
                "picture_send",
                "language_ends",
                "movie_follow",
                "ahead",
                "state_ends",
            ]
        );
        assert_eq!(host.ahead, 0);

        host.calls.clear();
        host.pause_returns = true;
        host.other_view = true;
        system_update(&mut system, &mut host, &input);
        assert_eq!(
            host.calls,
            vec!["view", "controls", "settings", "pause_update", "ahead", "state_ends"]
        );
        assert!(system.turned());

        host.calls.clear();
        host.other_view = false;
        host.pause_returns = false;
        host.pause_up = true;
        system_run_ahead(&mut system, &mut host, &input);
        assert_eq!(
            host.calls,
            vec!["random", "frame_work", "flow", "picture_send"]
        );
        host.calls.clear();
        host.pause_up = false;
        system_run_ahead(&mut system, &mut host, &input);
        assert_eq!(
            host.calls,
            vec![
                "controls",
                "pads",
                "random",
                "frame_work",
                "flow",
                "picture_send",
            ]
        );
    }

    #[test]
    fn draw_and_mix_pick_the_visible_source() {
        let mut host = Host {
            movie: true,
            touch: true,
            ..Host::default()
        };
        system_draw(&mut host, 0.5);
        assert_eq!(host.calls, vec!["black", "movie_draw", "touch_on", "pause_draw"]);
        host.calls.clear();
        host.movie = false;
        system_draw(&mut host, 0.0);
        assert_eq!(host.calls, vec!["picture_draw", "touch_on", "pause_draw"]);
        host.calls.clear();
        let mut lr = [0.0f32; 4];
        system_mix(&mut host, &mut lr, 2);
        assert_eq!(host.calls, vec!["sound_mix", "movie_mix"]);
    }
}
