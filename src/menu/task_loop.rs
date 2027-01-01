//! `task_loop.c`: the menus' tasks: eight of them take turns within a frame,
//! each a chain of routines of its own.

use crate::menu::{
    MenuState, SLOT_HAND, SLOT_MAIN, TASK_MAIN, TASK_NONE, TASK_SPRITES,
};
use crate::system::flow::{flow_done, flow_wait, Flow, FlowChain};

pub const MENU_SLOTS: usize = 8;

/// What a slot's task routine asks of the screens and tasks that are not
/// ported into this module.
pub trait TaskLoopHost {
    fn run_task(&mut self, state: &mut MenuState, chain: &mut FlowChain, task: u8) -> Flow;
    fn run_screen_step(
        &mut self,
        state: &mut MenuState,
        chain: &mut FlowChain,
        screen: u8,
        step: u8,
    ) -> Flow;
}

/// A task host that owns the menu task slots, so a task may start or stop
/// another slot (or its own) while it runs.
pub trait OwnedTaskLoopHost: TaskLoopHost {
    fn tasks_mut(&mut self) -> &mut MenuTasksState;
}

#[derive(Clone, Debug)]
pub struct TaskSlot {
    pub task: u8,
    pub begins: bool,
    pub held: bool,
    pub chain: FlowChain,
}

impl Default for TaskSlot {
    fn default() -> Self {
        Self {
            task: TASK_NONE,
            begins: false,
            held: false,
            chain: FlowChain::new(),
        }
    }
}

#[derive(Clone, Debug)]
pub struct MenuTasksState {
    pub slots: Vec<TaskSlot>,
}

impl Default for MenuTasksState {
    fn default() -> Self {
        Self {
            slots: (0..MENU_SLOTS).map(|_| TaskSlot::default()).collect(),
        }
    }
}

/// `MenuTaskStart`: starts a task in a slot, in place of the one that was
/// there.
pub fn menu_task_start(tasks: &mut MenuTasksState, slot: u8, task: u8) {
    if let Some(slot) = tasks.slots.get_mut(usize::from(slot)) {
        slot.task = task;
        slot.begins = true;
        slot.held = false;
    }
}

/// `MenuTasksStop`: stops several tasks.
pub fn menu_tasks_stop(tasks: &mut MenuTasksState, which: u8) {
    for slot in 0..MENU_SLOTS {
        if which & (1 << slot) != 0
            && let Some(slot) = tasks.slots.get_mut(slot)
        {
            slot.task = TASK_NONE;
        }
    }
}

#[must_use]
pub fn menu_task_runs(tasks: &MenuTasksState, slot: u8) -> bool {
    tasks
        .slots
        .get(usize::from(slot))
        .is_some_and(|slot| slot.task != TASK_NONE)
}

pub fn menu_task_hold(tasks: &mut MenuTasksState, slot: u8, held: bool) {
    if let Some(slot) = tasks.slots.get_mut(usize::from(slot)) {
        slot.held = held;
    }
}

#[derive(Clone, Copy, Debug, Default)]
struct PauseKeep {
    left: u8,
}

/// `MenuTaskPauseFrames`: the running task waits for some frames.
pub fn menu_task_pause_frames(chain: &mut FlowChain, frames: u8) -> Flow {
    const BEGIN: u16 = 0;
    const WAITING: u16 = 1;
    let (mut at, mut keep) = chain.enter::<PauseKeep>();
    let flow = if at == BEGIN {
        keep.left = if frames != 0 { frames } else { 1 };
        at = WAITING;
        if keep.left != 0 {
            keep.left -= 1;
            flow_wait()
        } else {
            flow_done()
        }
    } else if at == WAITING {
        if keep.left != 0 {
            keep.left -= 1;
            flow_wait()
        } else {
            flow_done()
        }
    } else {
        flow_done()
    };
    chain.leave(at, keep, flow)
}

/// `MenuTaskTry`, `MenuTaskRun`, `MenuTaskEnd`, `MenuTaskStop`: gives a slot's
/// task its turn.
fn menu_task_turn(
    state: &mut MenuState,
    tasks: &mut MenuTasksState,
    slot: usize,
    host: &mut dyn TaskLoopHost,
) {
    let Some(task_slot) = tasks.slots.get_mut(slot) else {
        return;
    };
    let task = task_slot.task;
    if task == TASK_NONE || task_slot.held {
        return;
    }
    if task_slot.begins {
        task_slot.begins = false;
        task_slot.chain.restart();
    }
    let result = host.run_task(state, &mut task_slot.chain, task);
    if result == Flow::Waits {
        if !task_slot.begins {
            task_slot.task = task;
        }
    } else if !task_slot.begins {
        task_slot.task = TASK_NONE;
    }
}

/// `MenuTasksNextFrame`, `MenuTaskNextSlot`: gives all tasks their turns of a
/// frame, from the first slot to the last.
pub fn menu_tasks_turn(
    state: &mut MenuState,
    tasks: &mut MenuTasksState,
    host: &mut dyn TaskLoopHost,
) {
    for slot in 0..MENU_SLOTS {
        menu_task_turn(state, tasks, slot, host);
    }
}

/// `MenuTasksTurn` for a host owning the task slots. The running slot's chain
/// is moved out for the duration of its turn so callbacks can change any slot
/// through the same host without aliasing.
pub fn menu_tasks_turn_owned(state: &mut MenuState, host: &mut dyn OwnedTaskLoopHost) {
    for slot_index in 0..MENU_SLOTS {
        let Some(slot) = host.tasks_mut().slots.get(slot_index) else {
            continue;
        };
        let task = slot.task;
        if task == TASK_NONE || slot.held {
            continue;
        }
        if slot.begins
            && let Some(slot) = host.tasks_mut().slots.get_mut(slot_index)
        {
            slot.begins = false;
            slot.chain.restart();
        }
        let mut chain = {
            let Some(slot) = host.tasks_mut().slots.get_mut(slot_index) else {
                continue;
            };
            std::mem::replace(&mut slot.chain, FlowChain::new())
        };
        let result = host.run_task(state, &mut chain, task);
        let Some(slot) = host.tasks_mut().slots.get_mut(slot_index) else {
            continue;
        };
        slot.chain = chain;
        if result == Flow::Waits {
            if !slot.begins {
                slot.task = task;
            }
        } else if !slot.begins && slot.task == task {
            slot.task = TASK_NONE;
        }
    }
}

/// `MenuTasksBegin`: sets the menus' tasks going: the main task, and the
/// hand's.
pub fn menu_tasks_begin(state: &mut MenuState, tasks: &mut MenuTasksState) {
    menu_tasks_stop(tasks, 0xFF);
    state.menu_step = 0;
    menu_task_start(tasks, SLOT_MAIN, TASK_MAIN);
    menu_task_start(tasks, SLOT_HAND, TASK_SPRITES);
}

#[derive(Clone, Copy, Debug, Default)]
struct MainKeep {
    screen: u8,
    step: u8,
}

/// `MenuMainTask`, `MenuMainTaskPause`: the main task: runs the present step
/// of the present screen, once a frame.
pub fn menu_main_task(
    chain: &mut FlowChain,
    state: &mut MenuState,
    host: &mut dyn TaskLoopHost,
) -> Flow {
    const NEXT_STEP: u16 = 0;
    const IN_STEP: u16 = 1;
    let (mut at, mut keep) = chain.enter::<MainKeep>();
    if at == NEXT_STEP {
        keep.screen = state.menu_screen;
        keep.step = state.menu_step;
        at = IN_STEP;
    }
    if host.run_screen_step(state, chain, keep.screen, keep.step) == Flow::Waits {
        return chain.leave(at, keep, flow_wait());
    }
    at = NEXT_STEP;
    chain.leave(at, keep, flow_wait())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::menu::MenuState;
    use crate::video::picture::VideoResources;

    struct Host {
        tasks: Vec<u8>,
        screens: Vec<(u8, u8)>,
        task_result: Flow,
    }
    impl TaskLoopHost for Host {
        fn run_task(&mut self, _state: &mut MenuState, _chain: &mut FlowChain, task: u8) -> Flow {
            self.tasks.push(task);
            self.task_result
        }
        fn run_screen_step(
            &mut self,
            _state: &mut MenuState,
            _chain: &mut FlowChain,
            screen: u8,
            step: u8,
        ) -> Flow {
            self.screens.push((screen, step));
            self.task_result
        }
    }

    #[test]
    fn tasks_start_hold_stop_pause_and_main_step() {
        let mut resources = VideoResources::new();
        let mut state = MenuState::new(&mut resources);
        let mut tasks = MenuTasksState::default();
        menu_tasks_begin(&mut state, &mut tasks);
        assert!(menu_task_runs(&tasks, SLOT_MAIN));
        assert!(menu_task_runs(&tasks, SLOT_HAND));
        let mut host = Host {
            tasks: Vec::new(),
            screens: Vec::new(),
            task_result: Flow::Waits,
        };
        menu_task_hold(&mut tasks, SLOT_HAND, true);
        menu_tasks_turn(&mut state, &mut tasks, &mut host);
        assert_eq!(host.tasks, vec![TASK_MAIN]);
        menu_task_hold(&mut tasks, SLOT_HAND, false);
        menu_tasks_turn(&mut state, &mut tasks, &mut host);
        assert_eq!(host.tasks.len(), 3);
        menu_tasks_stop(&mut tasks, 0xFF);
        assert!(!menu_task_runs(&tasks, SLOT_MAIN));

        let mut chain = FlowChain::new();
        assert_eq!(menu_task_pause_frames(&mut chain, 2), Flow::Waits);
        assert_eq!(menu_task_pause_frames(&mut chain, 2), Flow::Waits);
        assert_eq!(menu_task_pause_frames(&mut chain, 2), Flow::Done);

        state.menu_screen = 3;
        state.menu_step = 2;
        host.task_result = Flow::Waits;
        let mut main_chain = FlowChain::new();
        assert_eq!(menu_main_task(&mut main_chain, &mut state, &mut host), Flow::Waits);
        assert_eq!(&host.screens[..], &[(3, 2)]);
        host.task_result = Flow::Done;
        assert_eq!(menu_main_task(&mut main_chain, &mut state, &mut host), Flow::Waits);
        assert_eq!(&host.screens[..], &[(3, 2), (3, 2)]);
        let _ = (flow_done, flow_wait);
    }
}
