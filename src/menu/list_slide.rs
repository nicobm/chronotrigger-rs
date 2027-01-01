//! `list_slide.c`: a list that slides up or down by a row: the runs of
//! lines that show it on the way.

use crate::data::tables::menus::{LineRun, RunList, LINE_RUNS};
use crate::menu::{MenuState, PRESSED_DOWN};
use crate::system::flow::{flow_done, flow_wait, Flow, FlowChain};

const ROW_LINES: usize = 12;
const ROW_DOTS: i32 = 16;
const ROW_GAP: i32 = 4;
const SPEED: i16 = 3;
const FRAMES: u8 = 4;
const HELD_WAIT: u8 = 5;

/// `ListSlide`: the rows of a list that are sliding.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ListSlide {
    pub lines: u8,
    pub first_run: u8,
    pub rows: u8,
    pub first_entry: u8,
    pub distance: i16,
    pub step: i16,
    pub frames: u8,
}

/// `MenuListSlideStart`: gets a list ready to slide by a row, up or down as
/// the pad was pressed.
pub fn menu_list_slide_start(
    state: &mut MenuState,
    pressed_directions: u8,
    button_repeat_wait: &mut u8,
) {
    let slide = state.list_slide;
    let lines_index = usize::from(slide.lines);
    let now = state
        .lines
        .get(lines_index)
        .map_or_else(RunList::default, |line| line.runs);
    state.slide_table_before = now;
    let rows = usize::from(slide.rows);
    let first_run = usize::from(slide.first_run);
    let mut kept = [LineRun::default(); LINE_RUNS];
    for row in 0..rows {
        if let Some(source) = now.run.get(first_run.saturating_add(row)) {
            kept[1 + row] = *source;
        }
    }
    if rows > 0 && rows + 1 < LINE_RUNS {
        let first_value = i32::from(kept[1].value[0])
            + rows as i32 * ROW_DOTS
            + ROW_LINES as i32;
        kept[0] = LineRun {
            lines: ROW_LINES as u8,
            each: false,
            value: [first_value as i16, 0, 0, 0],
        };
        let last_value = i32::from(kept[rows].value[0]) + ROW_GAP;
        kept[rows + 1] = LineRun {
            lines: ROW_LINES as u8,
            each: false,
            value: [last_value as i16, 0, 0, 0],
        };
    }
    state.slide_rows_kept = kept;
    let down = pressed_directions & PRESSED_DOWN != 0;
    let slide = &mut state.list_slide;
    slide.first_entry = u8::from(down);
    slide.distance = 0;
    slide.step = if down { SPEED } else { -SPEED };
    slide.frames = FRAMES;
    if *button_repeat_wait == HELD_WAIT {
        *button_repeat_wait = button_repeat_wait.wrapping_sub(1);
    }
}

/// `MenuListSlideShow`: shows a sliding list at its present distance.
pub fn menu_list_slide_show(state: &mut MenuState) {
    let slide = state.list_slide;
    let lines_index = usize::from(slide.lines);
    let before = state.slide_table_before;
    let kept = state.slide_rows_kept;
    let mut to = state
        .lines
        .get(lines_index)
        .map_or_else(RunList::default, |line| line.runs);
    let mut entry = usize::from(slide.first_entry);
    let mut at = usize::from(slide.first_run);
    let distance_i32 = i32::from(slide.distance);
    let mut lines_first = if slide.distance < 0 {
        (-distance_i32) as usize
    } else {
        (ROW_LINES as i32 - distance_i32) as usize
    };
    if lines_first == 0 {
        entry += 1;
        lines_first = ROW_LINES;
    }
    let rows = usize::from(slide.rows);
    let mut n = 0usize;
    while n <= rows && entry + n <= rows + 1 && at < LINE_RUNS {
        let Some(mut run) = kept.get(entry + n).copied() else {
            break;
        };
        run.value[0] = run.value[0].wrapping_add(slide.distance);
        run.lines = if n == 0 {
            lines_first as u8
        } else if n == rows {
            (ROW_LINES as i32 - lines_first as i32) as u8
        } else {
            ROW_LINES as u8
        };
        if run.lines != 0 {
            if let Some(slot) = to.run.get_mut(at) {
                *slot = run;
            }
            at += 1;
        }
        n += 1;
    }
    let start = usize::from(slide.first_run) + rows;
    for n in start..usize::from(before.count) {
        if at >= LINE_RUNS {
            break;
        }
        if let Some(run) = before.run.get(n).copied() {
            if let Some(slot) = to.run.get_mut(at) {
                *slot = run;
            }
            at += 1;
        }
    }
    to.count = at as u8;
    if let Some(line) = state.lines.get_mut(lines_index) {
        line.runs = to;
    }
}

/// `MenuListSlideEnd`: the runs are again as they were before the slide.
pub fn menu_list_slide_end(state: &mut MenuState) {
    let lines_index = usize::from(state.list_slide.lines);
    let before = state.slide_table_before;
    if let Some(line) = state.lines.get_mut(lines_index) {
        line.runs = before;
    }
}

/// `MenuListSlide`: all of it, from the start to the end: three lines a
/// frame, and the fourth time it is at rest and done.
pub fn menu_list_slide(
    chain: &mut FlowChain,
    state: &mut MenuState,
    pressed_directions: u8,
    button_repeat_wait: &mut u8,
    repeat_afresh: bool,
) -> Flow {
    const BEGIN: u16 = 0;
    const SLIDING: u16 = 1;
    let (mut at, keep) = chain.enter::<()>();
    let flow = loop {
        match at {
            BEGIN => {
                menu_list_slide_start(state, pressed_directions, button_repeat_wait);
                if repeat_afresh {
                    state.list_slide.frames = 1;
                }
                at = SLIDING;
            }
            SLIDING => {
                state.list_slide.frames = state.list_slide.frames.wrapping_sub(1);
                if state.list_slide.frames != 0 {
                    state.list_slide.distance = state
                        .list_slide
                        .distance
                        .wrapping_add(state.list_slide.step);
                    menu_list_slide_show(state);
                    break flow_wait();
                }
                menu_list_slide_end(state);
                break flow_done();
            }
            _ => break flow_done(),
        }
    };
    chain.leave(at, keep, flow)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::tables::menus::LineRun;
    use crate::menu::{PRESSED_UP, ROW_STAYS};
    use crate::video::picture::VideoResources;

    #[test]
    fn slide_start_show_end_and_flow_move_runs() {
        let mut resources = VideoResources::new();
        let mut state = MenuState::new(&mut resources);
        state.list_slide = ListSlide {
            lines: 1,
            first_run: 0,
            rows: 3,
            ..ListSlide::default()
        };
        for (n, run) in state.lines[1].runs.run.iter_mut().enumerate().take(3) {
            *run = LineRun {
                lines: 12,
                each: false,
                value: [n as i16 * 4, 0, 0, 0],
            };
        }
        state.lines[1].runs.count = 3;
        let mut wait = 5u8;
        menu_list_slide_start(&mut state, PRESSED_DOWN, &mut wait);
        assert_eq!(wait, 4);
        assert_eq!(state.list_slide.step, 3);
        assert_eq!(state.list_slide.frames, 4);
        assert_eq!(state.slide_rows_kept[0].value[0], 3 * 16 + 12);
        assert_eq!(state.slide_rows_kept[4].value[0], 8 + 4);
        state.list_slide.distance = 3;
        menu_list_slide_show(&mut state);
        assert_eq!(state.lines[1].runs.run[0].value[0], 3);
        assert_eq!(state.lines[1].runs.run[0].lines, 9);
        assert_eq!(state.lines[1].runs.run[3].lines, 3);
        menu_list_slide_end(&mut state);
        assert_eq!(state.lines[1].runs.run[0].value[0], 0);
        assert_eq!(state.lines[1].runs.count, 3);

        let mut chain = FlowChain::new();
        state.lines[1].runs = RunList::default();
        state.lines[1].runs.run[0] = LineRun { lines: 12, each: false, value: [0; 4] };
        state.lines[1].runs.run[1] = LineRun { lines: 12, each: false, value: [12; 4] };
        state.lines[1].runs.count = 2;
        assert_eq!(
            menu_list_slide(&mut chain, &mut state, PRESSED_UP, &mut wait, true),
            Flow::Done
        );
        assert_eq!(state.lines[1].runs.count, 2);
        assert_eq!(
            menu_list_slide(&mut chain, &mut state, PRESSED_UP, &mut wait, false),
            Flow::Waits
        );
        assert_eq!(state.list_slide.distance, -3);
        assert_eq!(state.list_slide.frames, 3);
        let mut guard = 0;
        while menu_list_slide(&mut chain, &mut state, PRESSED_UP, &mut wait, false) == Flow::Waits
        {
            guard += 1;
            if guard > 10 {
                break;
            }
        }
        assert_eq!(state.lines[1].runs.count, 2);
        let _ = ROW_STAYS;
    }
}
