//! `scene_script.c`: the scripts of a scene's two objects.

use crate::data::tables::enums::SceneRoutine;
use crate::data::tables::scenes::{
    SceneCommand, SceneCommandKind, SceneNumber, SceneScreen, SceneScript,
};
use crate::scene::{SceneHost, SceneObject, SceneState};
use crate::video::picture::{
    GROUND_REPEATS, LAYER_SPRITES, Picture, WINDOW_WIN2, WINDOW_WIN2_INVERT,
};

fn loop_object(object: &mut SceneObject, command: &SceneCommand) {
    let index = usize::from(command.word);
    let Some(turn) = object.turns.get_mut(index) else {
        return;
    };
    if *turn != 0 && i32::from(*turn) >= i32::from(command.value) {
        *turn = 0;
    } else {
        *turn = turn.wrapping_add(1);
        object.at = command.to;
    }
}

fn put(scene: &mut SceneState, host: &mut dyn SceneHost, number: SceneNumber, value: i16) {
    match number {
        SceneNumber::Wipe => host.wipe_start(value == 1),
        SceneNumber::Scene => {
            scene.number = (scene.number & 0xFF00) | (value as u8 as u16);
        }
        SceneNumber::Music => scene.music = value as u8,
        SceneNumber::Light => scene.light = value as u8,
        SceneNumber::FadeFrames => {
            scene.fade_frames = value as u8;
            scene.fade_left = value as u8;
        }
        SceneNumber::CanPause => scene.can_pause = value != 0,
        SceneNumber::NoRestart => scene.no_restart = value != 0,
        other => scene.own_number(other, value),
    }
}

fn screen(picture: &mut Picture, setting: SceneScreen, value: u8) {
    const SPRITES_CUT_BY_SECOND: u8 = 0x0C;
    match setting {
        SceneScreen::PlaneGoesOn => {
            picture.mode7.outside = 0;
            picture.ground.outside = GROUND_REPEATS;
        }
        SceneScreen::SpriteWindows => {
            if let Some(slot) = picture.window_use.get_mut(LAYER_SPRITES) {
                *slot = if value == SPRITES_CUT_BY_SECOND {
                    WINDOW_WIN2 | WINDOW_WIN2_INVERT
                } else {
                    0
                };
            }
        }
        SceneScreen::WindowLeft => {
            if let Some(window) = picture.window.first_mut() {
                window.left = i32::from(value);
            }
        }
        SceneScreen::WindowRight => {
            if let Some(window) = picture.window.first_mut() {
                window.right = i32::from(value);
            }
        }
        SceneScreen::Shown => picture.main = value,
        SceneScreen::Sub => picture.sub = value,
        SceneScreen::Cut => picture.window_main = value,
        SceneScreen::Maths => {
            picture.math_layers = value & 0x3F;
            picture.math_half = value & 0x40 != 0;
            picture.math_subtract = value >> 7 != 0;
        }
        SceneScreen::TwoPriorities => picture.mode7.two_priorities = value & 0x40 != 0,
    }
}

impl SceneState {
    /// `SceneScriptRun`: reads and runs the script's commands until one ends
    /// the frame.
    pub fn script_run(
        &mut self,
        number: usize,
        scripts: &[SceneCommand],
        picture: &mut Picture,
        host: &mut dyn SceneHost,
        without_sound: bool,
    ) {
        loop {
            let Some(at) = self.objects.get(number).map(|object| object.at) else {
                return;
            };
            let Some(command) = scripts.get(usize::from(at)).copied() else {
                return;
            };
            if let Some(object) = self.objects.get_mut(number) {
                object.at = object.at.wrapping_add(1);
            }
            let Some(kind) = SceneCommandKind::from_u8(command.does) else {
                continue;
            };
            match kind {
                SceneCommandKind::Set => {
                    if let Some(object) = self.objects.get_mut(number)
                        && let Some(slot) = object.of.words.get_mut(usize::from(command.word))
                    {
                        *slot = command.value;
                    }
                }
                SceneCommandKind::Add => {
                    if let Some(object) = self.objects.get_mut(number)
                        && let Some(slot) = object.of.words.get_mut(usize::from(command.word))
                    {
                        *slot = slot.wrapping_add(command.value);
                    }
                }
                SceneCommandKind::SetFrom => {
                    if let Some(object) = self.objects.get_mut(number) {
                        let value = object
                            .of
                            .words
                            .get(usize::from(command.value as u16))
                            .copied()
                            .unwrap_or(0);
                        if let Some(slot) = object.of.words.get_mut(usize::from(command.word)) {
                            *slot = value;
                        }
                    }
                }
                SceneCommandKind::AddFrom => {
                    if let Some(object) = self.objects.get_mut(number) {
                        let value = object
                            .of
                            .words
                            .get(usize::from(command.value as u16))
                            .copied()
                            .unwrap_or(0);
                        if let Some(slot) = object.of.words.get_mut(usize::from(command.word)) {
                            *slot = slot.wrapping_add(value);
                        }
                    }
                }
                SceneCommandKind::Loop => {
                    if let Some(object) = self.objects.get_mut(number) {
                        loop_object(object, &command);
                    }
                }
                SceneCommandKind::LoopFrames => {
                    if let Some(object) = self.objects.get_mut(number) {
                        loop_object(object, &command);
                    }
                    return;
                }
                SceneCommandKind::Run => {
                    if let Some(routine) = SceneRoutine::from_u8(command.value as u8) {
                        host.run_routine(self, routine);
                    }
                }
                SceneCommandKind::FrameTask => {
                    if let Some(routine) = SceneRoutine::from_u8(command.value as u8) {
                        self.add_frame_task(routine);
                    }
                }
                SceneCommandKind::NoFrameTask => {
                    if let Some(routine) = SceneRoutine::from_u8(command.value as u8) {
                        self.remove_frame_task(routine);
                    }
                }
                SceneCommandKind::BlankTask => {
                    if let Some(routine) = SceneRoutine::from_u8(command.value as u8) {
                        self.add_blank_task(routine);
                    }
                }
                SceneCommandKind::NoBlankTask => {
                    if let Some(routine) = SceneRoutine::from_u8(command.value as u8) {
                        self.remove_blank_task(routine);
                    }
                }
                SceneCommandKind::Put => {
                    if let Some(number) = SceneNumber::from_u8(command.word) {
                        put(self, host, number, command.value);
                    }
                }
                SceneCommandKind::OtherWord => {
                    let object = usize::from(command.word >> 4);
                    let word = usize::from(command.word & 0x0F);
                    if let Some(object) = self.objects.get_mut(object)
                        && let Some(slot) = object.of.words.get_mut(word)
                    {
                        *slot = command.value;
                    }
                }
                SceneCommandKind::OtherScript => {
                    if let Some(object) = self.objects.get_mut(usize::from(command.word)) {
                        object.at = command.to;
                    }
                }
                SceneCommandKind::Screen => {
                    if let Some(setting) = SceneScreen::from_u8(command.word) {
                        screen(picture, setting, command.value as u8);
                    }
                }
                SceneCommandKind::Call => {
                    if let Some(object) = self.objects.get_mut(number) {
                        object.back = object.at;
                        object.at = command.to;
                    }
                }
                SceneCommandKind::Return => {
                    if let Some(object) = self.objects.get_mut(number) {
                        object.at = object.back;
                    }
                }
                SceneCommandKind::WaitMark => {
                    if i32::from(host.sound_song_mark()) < i32::from(command.value) {
                        if let Some(object) = self.objects.get_mut(number) {
                            object.at = object.at.wrapping_sub(1);
                        }
                        return;
                    }
                }
                SceneCommandKind::Sound => {
                    if !without_sound {
                        host.sound_request(
                            command.word,
                            command.value as u8,
                            (command.value >> 8) as u8,
                            command.to as u8,
                        );
                    }
                }
                SceneCommandKind::FrameEnds => return,
                SceneCommandKind::GoOnNextFrame => {
                    if let Some(object) = self.objects.get_mut(number) {
                        object.at = command.to;
                    }
                    return;
                }
                SceneCommandKind::GoOn => {
                    if let Some(object) = self.objects.get_mut(number) {
                        object.at = command.to;
                    }
                }
                SceneCommandKind::SceneEnds => {
                    if let Some(object) = self.objects.get_mut(number) {
                        object.at = object.at.wrapping_sub(1);
                    }
                    self.over = true;
                    return;
                }
            }
        }
    }

    /// `SceneObjectA`: a frame task that runs the first object's script.
    pub fn object_a(
        &mut self,
        scripts: &[SceneCommand],
        picture: &mut Picture,
        host: &mut dyn SceneHost,
        without_sound: bool,
    ) {
        self.script_run(0, scripts, picture, host, without_sound);
    }

    /// `SceneObjectB`: a frame task that runs the second object's script.
    pub fn object_b(
        &mut self,
        scripts: &[SceneCommand],
        picture: &mut Picture,
        host: &mut dyn SceneHost,
        without_sound: bool,
    ) {
        self.script_run(1, scripts, picture, host, without_sound);
    }
}

/// `SceneScript` values used by `SceneScriptStart` callers.
pub fn script_index(script: SceneScript) -> usize {
    script.index()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::tables::scenes::SceneCommand;
    use crate::scene::SceneState;

    #[derive(Default)]
    struct Host {
        routines: Vec<SceneRoutine>,
        wipes: Vec<bool>,
        marks: u16,
        requests: Vec<(u8, u8, u8, u8)>,
    }

    impl SceneHost for Host {
        fn run_routine(
            &mut self,
            _scene: &mut SceneState,
            routine: SceneRoutine,
        ) {
            self.routines.push(routine);
        }
        fn wipe_start(&mut self, covers: bool) {
            self.wipes.push(covers);
        }
        fn sound_song_mark(&self) -> u16 {
            self.marks
        }
        fn sound_request(&mut self, command: u8, v1: u8, v2: u8, v3: u8) {
            self.requests.push((command, v1, v2, v3));
        }
        fn sound_send_direct(&mut self, _c: u8, _v1: u8, _v2: u8, _v3: u8) {}
        fn system_restart(&mut self) {}
    }

    fn command(does: u8, word: u8, value: i16, to: u16) -> SceneCommand {
        SceneCommand {
            does,
            word,
            value,
            to,
        }
    }

    #[test]
    fn script_sets_adds_and_runs_routines() {
        let mut scene = SceneState::default();
        scene.script_start(0, SceneScript::Title, &[0u16; 38]);
        let mut picture = Picture::new();
        let mut host = Host::default();
        let scripts = [
            command(0, 2, 10, 0),
            command(1, 2, -3, 0),
            command(2, 3, 2, 0),
            command(3, 3, 2, 0),
            command(6, 0, 2, 0),
            command(19, 0, 0, 0),
            command(0, 2, 99, 0),
        ];
        scene.script_run(0, &scripts, &mut picture, &mut host, false);
        assert_eq!(scene.objects[0].of.words[2], 7);
        assert_eq!(scene.objects[0].of.words[3], 14);
        assert_eq!(host.routines, vec![SceneRoutine::FadeIn]);
        assert_eq!(scene.objects[0].at, 6);
    }

    #[test]
    fn loops_and_calls_wait_for_marks_and_end_the_scene() {
        let mut scene = SceneState::default();
        let mut picture = Picture::new();
        let mut host = Host::default();
        let scripts = [
            command(0, 0, 5, 0),   // 0: set word 0 = 5
            command(15, 0, 0, 4),  // 1: call 4, back = 2
            command(19, 0, 0, 0),  // 2: frame ends
            command(21, 0, 0, 0),  // 3: go on
            command(1, 0, 1, 0),   // 4: add 1 to word 0
            command(16, 0, 0, 0),  // 5: return
        ];
        scene.objects[0].at = 0;
        scene.script_run(0, &scripts, &mut picture, &mut host, false);
        assert_eq!(scene.objects[0].of.words[0], 6);
        assert_eq!(scene.objects[0].back, 2);
        assert_eq!(scene.objects[0].at, 3);

        let scripts = [
            command(17, 0, 5, 0), // wait for mark 5
            command(19, 0, 0, 0),
            command(22, 0, 0, 0), // scene ends
        ];
        scene.objects[0].at = 0;
        scene.script_run(0, &scripts, &mut picture, &mut host, false);
        assert_eq!(scene.objects[0].at, 0);
        host.marks = 5;
        scene.script_run(0, &scripts, &mut picture, &mut host, false);
        assert_eq!(scene.objects[0].at, 2);
        scene.script_run(0, &scripts, &mut picture, &mut host, false);
        assert!(scene.over);
        assert_eq!(scene.objects[0].at, 2);
    }

    #[test]
    fn screen_and_sound_commands_reach_picture_and_host() {
        let mut scene = SceneState::default();
        let mut picture = Picture::new();
        let mut host = Host::default();
        let scripts = [
            command(14, 1, 0x0C, 0),
            command(14, 7, 0xC0 | 0x3F, 0),
            command(18, 0x10, 0x0102, 3),
            command(19, 0, 0, 0),
        ];
        scene.script_run(0, &scripts, &mut picture, &mut host, false);
        assert_eq!(
            picture.window_use[LAYER_SPRITES],
            WINDOW_WIN2 | WINDOW_WIN2_INVERT
        );
        assert_eq!(picture.math_layers, 0x3F);
        assert!(picture.math_half);
        assert!(picture.math_subtract);
        assert_eq!(host.requests, vec![(0x10, 0x02, 0x01, 3)]);
    }
}
