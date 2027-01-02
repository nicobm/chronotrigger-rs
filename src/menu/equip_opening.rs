//! `equip_opening.c`: how the parts of the equipment screen open and close:
//! windows that glide in and out, with their shading.

use crate::data::tables::menus::LineRun;
use crate::menu::equip_choice::{menu_equip_hand_places, menu_equip_mark_place, menu_equip_preview_list};
use crate::menu::equip_drawing::{
    menu_draw_member_window, menu_draw_members, menu_mark_member, menu_show_member_values,
    EquipHost, EquipTables, MEMBERS_IN_SIGHT,
};
use crate::menu::menu_open::menu_count_low_hit_points;
use crate::menu::picture_transfers::menu_shift_columns;
use crate::menu::text_codes::MenuTextState;
use crate::menu::tile_blocks::menu_fill_box;
use crate::menu::{
    menu_at, menu_show, MenuPart, MenuState, SCROLL_SHIFTS_FIRST,
    SCROLL_SHIFTS_SECOND, SCROLL_SHIFTS_THIRD, SCROLL_TOP, SHIFTS_FIRST, SHIFTS_SECOND,
};
use crate::system::flow::{flow_done, flow_wait, Flow, FlowChain};
use crate::system::game::Game;
use crate::video::lines::Cell;
use crate::video::picture::{Picture, SHOW_1, SHOW_2};

const WINDOW_COLUMN: usize = 2;
const WINDOW_COLUMNS: u8 = 12;
const SCREEN_WINDOW_COLUMNS: u8 = 28;
const CHOICE_LINES: usize = 6;
const LINES_GLIDING: u8 = 0x65;
const WINDOW_IN_PLACE: i16 = 255;
const GLIDE_STEP: i16 = 6;
const GLIDE_FRAMES: u8 = 24;
const FRAMES_A_ROW: u8 = 8;
const ROW_LINES: u8 = (GLIDE_STEP * FRAMES_A_ROW as i16) as u8;
const MARGIN_LINES: u8 = 16;
const WINDOWS_LINES: u8 = 192;
const HELP_RUN: usize = 3;
const BEFORE_HELP_RUN: usize = 2;
const LIST_STEP: i16 = 4;
const HELP_LINES_SEEN: u8 = 32;

fn shift_windows(state: &mut MenuState, row: usize, scroll: i16) {
    menu_shift_columns(
        state,
        row,
        false,
        WINDOW_COLUMN as u8,
        WINDOW_COLUMNS,
        SHOW_1 | SHOW_2,
        scroll,
    );
}

#[derive(Clone, Copy, Debug, Default)]
struct ListGlide {
    list: i16,
    help: i16,
}

/// `MenuEquipListStep`: one step of the list's window gliding in or out, and
/// with it the lines in which the help's window is seen.
fn menu_equip_list_step(state: &mut MenuState, glide: &mut ListGlide, by: i16) {
    glide.list = glide.list.wrapping_add(by);
    glide.help = glide.help.wrapping_add(by);
    shift_windows(state, SHIFTS_FIRST, glide.list);
    menu_shift_columns(
        state,
        SHIFTS_SECOND,
        false,
        WINDOW_COLUMN as u8,
        SCREEN_WINDOW_COLUMNS,
        SHOW_2,
        glide.help,
    );
    if let Some(run) = state.slide_table.run.get_mut(BEFORE_HELP_RUN) {
        run.lines = run.lines.wrapping_sub(by as u8);
    }
    if let Some(run) = state.slide_table.run.get_mut(HELP_RUN) {
        run.lines = run.lines.wrapping_add(by as u8);
        run.each = false;
        run.value[1] = 0;
        run.value[2] = 0;
        run.value[3] = 0;
    }
    if let Some(line) = state.lines.get_mut(CHOICE_LINES) {
        line.runs = state.slide_table;
    }
    state.lines_on = LINES_GLIDING;
    state.second_hand.scroll_bar_off = true;
}

/// `MenuEquipListIn`: lets the window with the list of things glide up, and
/// the help's window in from below.
pub fn menu_equip_list_in(
    chain: &mut FlowChain,
    state: &mut MenuState,
    text: &mut MenuTextState,
    host: &mut dyn EquipHost,
) -> Flow {
    const BEGIN: u16 = 0;
    const GLIDING: u16 = 1;
    const HELP_AWAY: i16 = 0x2F;
    const LINES_BEFORE: u8 = 112;
    let (mut at, mut glide) = chain.enter::<ListGlide>();
    if at == BEGIN {
        host.menu_commands_run(
            state,
            text,
            crate::data::tables::enums::MenuList::EquipListGlides as usize,
        );
        menu_show(state, MenuPart::Layer2Screen, false);
        menu_show(state, MenuPart::Layer1Lower, false);
        glide = ListGlide {
            list: WINDOW_IN_PLACE,
            help: HELP_AWAY,
        };
        if let Some(run) = state.slide_table.run.get_mut(BEFORE_HELP_RUN) {
            run.lines = LINES_BEFORE;
        }
        if let Some(run) = state.slide_table.run.get_mut(HELP_RUN) {
            *run = LineRun {
                lines: 0,
                each: false,
                value: [SCROLL_SHIFTS_SECOND as i16, 0, 0, 0],
            };
        }
        at = GLIDING;
    }
    menu_equip_list_step(state, &mut glide, LIST_STEP);
    let flow = if state
        .slide_table
        .run
        .get(HELP_RUN)
        .map_or(0, |run| run.lines)
        < HELP_LINES_SEEN
    {
        flow_wait()
    } else {
        flow_done()
    };
    chain.leave(at, glide, flow)
}

/// `MenuEquipListOut`: lets the window with the list of things glide out, the
/// way it came in.
fn menu_equip_list_out(
    chain: &mut FlowChain,
    state: &mut MenuState,
    text: &mut MenuTextState,
    host: &mut dyn EquipHost,
) -> Flow {
    const BEGIN: u16 = 0;
    const GLIDING: u16 = 1;
    const LIST_OPEN: i16 = 0x11F;
    const HELP_OPEN: i16 = 0x4F;
    let (mut at, mut glide) = chain.enter::<ListGlide>();
    if at == BEGIN {
        host.menu_commands_run(
            state,
            text,
            crate::data::tables::enums::MenuList::EquipPlacesAgain as usize,
        );
        menu_show(state, MenuPart::Layer1Text, false);
        menu_show(state, MenuPart::Layer2Screen, false);
        glide = ListGlide {
            list: LIST_OPEN,
            help: HELP_OPEN,
        };
        at = GLIDING;
    }
    menu_equip_list_step(state, &mut glide, -LIST_STEP);
    let flow = if state.slide_table.run.get(HELP_RUN).map_or(0, |run| run.lines) != 0 {
        flow_wait()
    } else {
        flow_done()
    };
    chain.leave(at, glide, flow)
}

/// `MenuEquipCloseList`: closes the list of things and goes back to the four
/// places.
#[allow(clippy::too_many_arguments)]
pub fn menu_equip_close_list(
    chain: &mut FlowChain,
    state: &mut MenuState,
    text: &mut MenuTextState,
    game: &mut Game,
    picture: &mut Picture,
    tables: &EquipTables<'_>,
    host: &mut dyn EquipHost,
) -> Flow {
    const BEGIN: u16 = 0;
    const GLIDING: u16 = 1;
    const LINES_OPEN: u8 = 0x45;
    let (mut at, keep) = chain.enter::<()>();
    let flow = loop {
        match at {
            BEGIN => {
                menu_show_member_values(state, text, game, picture, tables, host);
                menu_count_low_hit_points(game, text);
                let at_member = menu_at(0, 0, 0);
                menu_draw_member_window(state, text, at_member, host);
                menu_equip_mark_place(state, text);
                at = GLIDING;
            }
            GLIDING => {
                if menu_equip_list_out(chain, state, text, host) == Flow::Waits {
                    break flow_wait();
                }
                menu_equip_preview_list(state, text, game, tables, host);
                menu_equip_hand_places(state, text, false);
                menu_shift_columns(
                    state,
                    SHIFTS_FIRST,
                    false,
                    WINDOW_COLUMN as u8,
                    WINDOW_COLUMNS,
                    SHOW_2,
                    WINDOW_IN_PLACE,
                );
                if let Some(line) = state.lines.get_mut(CHOICE_LINES) {
                    line.runs = state.slide_table_before;
                }
                state.lines_on = LINES_OPEN;
                break flow_done();
            }
            _ => break flow_done(),
        }
    };
    chain.leave(at, keep, flow)
}

fn add_strip(state: &mut MenuState, lines: i32, shifts: i16) {
    if lines == 0 {
        return;
    }
    let Some(line) = state.lines.get_mut(CHOICE_LINES) else {
        return;
    };
    let at = usize::from(line.runs.count);
    if at < line.runs.run.len() {
        line.runs.run[at] = LineRun {
            lines: lines as u8,
            each: false,
            value: [shifts, 0, 0, 0],
        };
        line.runs.count = line.runs.count.wrapping_add(1);
    }
}

fn begin_strips(state: &mut MenuState) {
    if let Some(line) = state.lines.get_mut(CHOICE_LINES) {
        line.runs.count = 0;
    }
    add_strip(state, i32::from(MARGIN_LINES), SCROLL_TOP);
}

#[derive(Clone, Copy, Debug, Default)]
struct MemberGlide {
    places: i16,
    member: i16,
    member_step: u8,
    change: u8,
    frames: u8,
    member_lines: u8,
    gap_lines: u8,
    places_lines: u8,
}

/// `MenuEquipUpStep`: one frame of the chosen window gliding up, with the
/// places' windows coming from below.
fn menu_equip_up_step(state: &mut MenuState, glide: &mut MemberGlide) {
    const ALL_LINES: i32 = WINDOWS_LINES as i32 + MARGIN_LINES as i32;
    const MOST_PLACES_LINES: i32 = WINDOWS_LINES as i32 - ROW_LINES as i32;
    let mut gap_closes = false;
    glide.places = glide.places.wrapping_add(GLIDE_STEP);
    glide.member = glide.member.wrapping_add(i16::from(glide.member_step));
    shift_windows(state, SHIFTS_FIRST, glide.places);
    shift_windows(state, SHIFTS_SECOND, glide.member);
    if i32::from(glide.places_lines) < MOST_PLACES_LINES {
        glide.places_lines = glide.places_lines.wrapping_add(GLIDE_STEP as u8);
        gap_closes = glide.gap_lines != 0;
    }
    if gap_closes {
        glide.gap_lines = glide.gap_lines.wrapping_sub(GLIDE_STEP as u8);
    } else {
        glide.member_lines = glide.member_lines.wrapping_sub(GLIDE_STEP as u8);
    }
    begin_strips(state);
    add_strip(
        state,
        i32::from(glide.member_lines),
        SCROLL_SHIFTS_SECOND as i16,
    );
    add_strip(state, i32::from(glide.gap_lines), SCROLL_SHIFTS_THIRD as i16);
    add_strip(
        state,
        i32::from(glide.places_lines),
        SCROLL_SHIFTS_FIRST as i16,
    );
    let rest = ALL_LINES
        - i32::from(glide.member_lines)
        - i32::from(glide.gap_lines)
        - i32::from(glide.places_lines);
    add_strip(state, rest, SCROLL_SHIFTS_THIRD as i16);
}

/// `MenuEquipMemberUp`: lets the chosen character's window glide up to the
/// first place while the others leave.
pub fn menu_equip_member_up(
    chain: &mut FlowChain,
    state: &mut MenuState,
    text: &mut MenuTextState,
    host: &mut dyn EquipHost,
) -> Flow {
    const BEGIN: u16 = 0;
    const GLIDING: u16 = 1;
    const PLACES_AWAY: i16 =
        WINDOW_IN_PLACE - GLIDE_FRAMES as i16 * GLIDE_STEP;
    let (mut at, mut glide) = chain.enter::<MemberGlide>();
    if at == BEGIN {
        host.menu_commands_run(
            state,
            text,
            crate::data::tables::enums::MenuList::EquipOneMember as usize,
        );
        menu_show(state, MenuPart::Layer1Lower, false);
        menu_show(state, MenuPart::Layer2Lower, false);
        glide = MemberGlide {
            places: PLACES_AWAY,
            member: SCROLL_TOP,
            change: FRAMES_A_ROW
                .wrapping_mul(MEMBERS_IN_SIGHT.wrapping_sub(state.member_cursor)),
            member_lines: WINDOWS_LINES.wrapping_sub(ROW_LINES),
            gap_lines: ROW_LINES,
            ..MemberGlide::default()
        };
        shift_windows(state, SHIFTS_FIRST, glide.places);
        state.second_hand.scroll_bar_off = true;
        at = GLIDING;
        return chain.leave(at, glide, flow_wait());
    }
    state.cursor.cursor_hidden = true;
    menu_equip_up_step(state, &mut glide);
    state.lines_on = LINES_GLIDING;
    glide.frames = glide.frames.wrapping_add(1);
    if glide.frames >= glide.change {
        glide.member_step = GLIDE_STEP as u8;
    }
    let flow = if glide.frames < GLIDE_FRAMES {
        flow_wait()
    } else {
        flow_done()
    };
    chain.leave(at, glide, flow)
}

/// `MenuEquipDownStep`: one frame of the character's window gliding back, and
/// the places' windows with it.
fn menu_equip_down_step(state: &mut MenuState, glide: &mut MemberGlide) {
    glide.places = glide.places.wrapping_sub(GLIDE_STEP);
    glide.member = glide
        .member
        .wrapping_sub(i16::from(glide.member_step));
    glide.member_lines = glide.member_lines.wrapping_add(GLIDE_STEP as u8);
    shift_windows(state, SHIFTS_FIRST, glide.places);
    shift_windows(state, SHIFTS_SECOND, glide.member);
}

fn down_strips(state: &mut MenuState, glide: &MemberGlide) {
    begin_strips(state);
    add_strip(
        state,
        i32::from(glide.member_lines),
        SCROLL_SHIFTS_SECOND as i16,
    );
    add_strip(
        state,
        i32::from(WINDOWS_LINES) - i32::from(glide.member_lines),
        SCROLL_SHIFTS_FIRST as i16,
    );
    add_strip(state, i32::from(MARGIN_LINES), SCROLL_SHIFTS_THIRD as i16);
}

/// `MenuEquipMemberDown`: lets the character's window glide back to its row
/// while the others come again.
pub fn menu_equip_member_down(
    chain: &mut FlowChain,
    state: &mut MenuState,
    text: &mut MenuTextState,
    game: &Game,
    host: &mut dyn EquipHost,
) -> Flow {
    const BEGIN: u16 = 0;
    const GLIDING: u16 = 1;
    const NAME_ROW_OF_PLACES: usize = 9;
    const LINE_ROWS: u8 = 2;
    let (mut at, mut glide) = chain.enter::<MemberGlide>();
    if at == BEGIN {
        host.menu_commands_run(
            state,
            text,
            crate::data::tables::enums::MenuList::EquipMembers as usize,
        );
        let at_box = menu_at(0, WINDOW_COLUMN, NAME_ROW_OF_PLACES);
        menu_fill_box(state, at_box, WINDOW_COLUMNS, LINE_ROWS, Cell::default());
        menu_draw_members(state, text, game, host);
        menu_mark_member(state, text);
        crate::menu::picture_transfers::menu_shifts_off(state, SHIFTS_SECOND, false);
        menu_show(state, MenuPart::Layer1Lower, text.jp);
        menu_show(state, MenuPart::Layer1Text, text.jp);
        glide = MemberGlide {
            places: WINDOW_IN_PLACE,
            member: i16::from(ROW_LINES)
                .wrapping_mul(i16::from(state.member_cursor))
                .wrapping_add(SCROLL_TOP),
            member_step: if state.member_cursor != 0 {
                GLIDE_STEP as u8
            } else {
                0
            },
            change: FRAMES_A_ROW.wrapping_mul(state.member_cursor),
            member_lines: ROW_LINES,
            ..MemberGlide::default()
        };
        shift_windows(state, SHIFTS_FIRST, glide.places);
        shift_windows(state, SHIFTS_SECOND, glide.member);
        down_strips(state, &glide);
        state.second_hand.scroll_bar_off = true;
        state.lines_on = LINES_GLIDING;
        at = GLIDING;
        return chain.leave(at, glide, flow_wait());
    }
    state.cursor.cursor_hidden = true;
    menu_equip_down_step(state, &mut glide);
    down_strips(state, &glide);
    state.lines_on = LINES_GLIDING;
    glide.frames = glide.frames.wrapping_add(1);
    if glide.frames >= glide.change {
        glide.member_step = 0;
    }
    let flow = if glide.frames < GLIDE_FRAMES {
        flow_wait()
    } else {
        flow_done()
    };
    chain.leave(at, glide, flow)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::menu::text_codes::MenuTextState;
    use crate::menu::MenuState;
    use crate::video::picture::{Picture, VideoResources};

    struct Host;
    impl EquipHost for Host {
        fn menu_commands_run(&mut self, _state: &mut MenuState, _text: &mut MenuTextState, _list: usize) {}
        fn menu_read_buttons(&mut self, _state: &mut MenuState) {}
        fn menu_cursor_sound(&mut self, _state: &mut MenuState) {}
        fn menu_sound_one(&mut self, _state: &mut MenuState) {}
        fn menu_sound_play(&mut self, _state: &mut MenuState, _effect: u8) {}
        fn menu_back_to_main(&mut self, _state: &mut MenuState, _text: &mut MenuTextState, _game: &mut Game, _picture: &mut Picture) {}
        fn menu_task_stop(&mut self, _slots: u16) {}
        fn menu_start_scroll_bar(&mut self, _state: &mut MenuState) {}
        fn menu_help_show(&mut self, _state: &mut MenuState, _text: &mut MenuTextState, _game: &Game, _resources: &mut VideoResources, _item: u8) {}
        fn menu_show_face(&mut self, _state: &mut MenuState, _picture: &mut Picture, _at: u16, _character: u8, _palette: u8) {}
    }

    #[test]
    fn list_glides_in_and_member_glides_up_and_down() {
        let mut resources = VideoResources::new();
        let mut state = MenuState::new(&mut resources);
        let mut host = Host;
        let mut text = MenuTextState::default();
        let mut chain = FlowChain::new();
        let mut flow = Flow::Waits;
        for _ in 0..20 {
            flow = menu_equip_list_in(&mut chain, &mut state, &mut text, &mut host);
            if flow == Flow::Done {
                break;
            }
        }
        assert_eq!(flow, Flow::Done);
        assert_eq!(state.lines_on, LINES_GLIDING);
        state.member_cursor = 1;
        let mut chain = FlowChain::new();
        let mut flow = Flow::Waits;
        for _ in 0..30 {
            flow = menu_equip_member_up(&mut chain, &mut state, &mut text, &mut host);
            if flow == Flow::Done {
                break;
            }
        }
        assert_eq!(flow, Flow::Done);
        let game = Game::default();
        let mut chain = FlowChain::new();
        let mut flow = Flow::Waits;
        for _ in 0..30 {
            flow = menu_equip_member_down(&mut chain, &mut state, &mut text, &game, &mut host);
            if flow == Flow::Done {
                break;
            }
        }
        assert_eq!(flow, Flow::Done);
    }
}
