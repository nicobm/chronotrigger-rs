//! `scene_tasks.c`: the scenes' frame and vertical-blank task lists.

use crate::data::tables::enums::SceneRoutine;
use crate::scene::{BLANK_TASKS, FRAME_TASKS, SceneHost, SceneState};

fn put_in(list: &mut [Option<SceneRoutine>], task: SceneRoutine) {
    for slot in list.iter_mut() {
        if slot.is_none() {
            *slot = Some(task);
            return;
        }
    }
}

fn take_out(list: &mut [Option<SceneRoutine>], task: SceneRoutine) {
    for slot in list.iter_mut() {
        if *slot == Some(task) {
            *slot = None;
            return;
        }
    }
}

impl SceneState {
    /// `SceneAddFrameTask`: adds a routine to the frame list.
    pub fn add_frame_task(&mut self, task: SceneRoutine) {
        put_in(&mut self.tasks.frame, task);
    }

    /// `SceneRemoveFrameTask`: removes a routine from the frame list.
    pub fn remove_frame_task(&mut self, task: SceneRoutine) {
        take_out(&mut self.tasks.frame, task);
    }

    /// `SceneAddBlankTask`: adds a routine to the vertical-blank list.
    pub fn add_blank_task(&mut self, task: SceneRoutine) {
        put_in(&mut self.tasks.blank, task);
    }

    /// `SceneRemoveBlankTask`: removes a routine from the blank list.
    pub fn remove_blank_task(&mut self, task: SceneRoutine) {
        take_out(&mut self.tasks.blank, task);
    }

    /// `SceneFrameTasks`: these routines are the frame's, and no others.
    pub fn frame_tasks(&mut self, tasks: &[SceneRoutine]) {
        self.tasks.frame = [None; FRAME_TASKS];
        for (slot, task) in self.tasks.frame.iter_mut().zip(tasks) {
            if *task != SceneRoutine::None {
                *slot = Some(*task);
            }
        }
    }

    /// `SceneNoTasks`: both lists empty.
    pub fn no_tasks(&mut self) {
        self.tasks.frame = [None; FRAME_TASKS];
        self.tasks.blank = [None; BLANK_TASKS];
    }

    /// `SceneReplaceTask`: the running task leaves its place to another.
    pub fn replace_task(&mut self, task: Option<SceneRoutine>) {
        let running = self.tasks.running;
        let blank = self.tasks.blank_runs;
        let list = if blank {
            self.tasks.blank.get_mut(running)
        } else {
            self.tasks.frame.get_mut(running)
        };
        if let Some(slot) = list {
            *slot = task.filter(|task| *task != SceneRoutine::None);
        }
    }

    /// `SceneEndTask`: the running task is done for good.
    pub fn end_task(&mut self) {
        self.replace_task(None);
    }

    /// `SceneRunFrameTasks`: runs the frame's tasks, one after another.
    pub fn run_frame_tasks(&mut self, host: &mut dyn SceneHost) {
        let now = self.tasks.frame;
        self.tasks.blank_runs = false;
        for running in 0..FRAME_TASKS {
            self.tasks.running = running;
            if let Some(task) = now.get(running).copied().flatten() {
                host.run_routine(self, task);
            }
        }
    }

    /// `SceneRunBlankTasks`: runs the blank's tasks from the living list.
    pub fn run_blank_tasks(&mut self, host: &mut dyn SceneHost) {
        self.tasks.blank_runs = true;
        for running in 0..BLANK_TASKS {
            self.tasks.running = running;
            let task = self.tasks.blank.get(running).copied().flatten();
            if let Some(task) = task {
                host.run_routine(self, task);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Host {
        ran: Vec<SceneRoutine>,
    }

    impl SceneHost for Host {
        fn run_routine(
            &mut self,
            _scene: &mut crate::scene::SceneState,
            routine: SceneRoutine,
        ) {
            self.ran.push(routine);
        }
        fn wipe_start(&mut self, _covers: bool) {}
        fn sound_song_mark(&self) -> u16 {
            0
        }
        fn sound_request(&mut self, _command: u8, _value_1: u8, _value_2: u8, _value_3: u8) {}
        fn sound_send_direct(&mut self, _command: u8, _value_1: u8, _value_2: u8, _value_3: u8) {}
        fn system_restart(&mut self) {}
    }

    #[test]
    fn add_remove_and_frame_tasks_preserve_order() {
        let mut scene = SceneState::default();
        scene.add_frame_task(SceneRoutine::FadeIn);
        scene.add_frame_task(SceneRoutine::ObjectA);
        scene.add_frame_task(SceneRoutine::FadeIn);
        assert_eq!(scene.tasks.frame[0], Some(SceneRoutine::FadeIn));
        assert_eq!(scene.tasks.frame[1], Some(SceneRoutine::ObjectA));
        assert_eq!(scene.tasks.frame[2], Some(SceneRoutine::FadeIn));
        scene.remove_frame_task(SceneRoutine::FadeIn);
        assert_eq!(scene.tasks.frame[0], None);
        assert_eq!(scene.tasks.frame[1], Some(SceneRoutine::ObjectA));
        assert_eq!(scene.tasks.frame[2], Some(SceneRoutine::FadeIn));
        scene.frame_tasks(&[SceneRoutine::ObjectB, SceneRoutine::None, SceneRoutine::FadeOut]);
        assert_eq!(
            &scene.tasks.frame[..4],
            &[
                Some(SceneRoutine::ObjectB),
                None,
                Some(SceneRoutine::FadeOut),
                None
            ]
        );
        let mut host = Host { ran: Vec::new() };
        scene.run_frame_tasks(&mut host);
        assert_eq!(host.ran, vec![SceneRoutine::ObjectB, SceneRoutine::FadeOut]);
        scene.no_tasks();
        assert!(scene.tasks.frame.iter().all(Option::is_none));
    }

    #[test]
    fn blank_tasks_run_from_the_live_list_and_replace_the_running_one() {
        let mut scene = SceneState::default();
        scene.add_blank_task(SceneRoutine::SendSprites);
        scene.add_blank_task(SceneRoutine::SendColours);
        scene.tasks.running = 1;
        scene.tasks.blank_runs = true;
        scene.replace_task(Some(SceneRoutine::SendColours));
        assert_eq!(scene.tasks.blank[0], Some(SceneRoutine::SendSprites));
        assert_eq!(scene.tasks.blank[1], Some(SceneRoutine::SendColours));
        scene.end_task();
        assert_eq!(scene.tasks.blank[1], None);
        let mut host = Host { ran: Vec::new() };
        scene.run_blank_tasks(&mut host);
        assert_eq!(host.ran, vec![SceneRoutine::SendSprites]);
    }
}
