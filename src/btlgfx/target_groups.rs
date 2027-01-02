//! `target_groups.c`: finding whom an attack, a technique or an item can go
//! to, by its reach: a list of those who can be chosen, and those of them
//! whom the hands point at.

use crate::btlgfx::battle_state::{
    AYLA, FROG, MAGUS, ROBO, ROW_FALLEN, STATE_FALLEN, FightersState,
};
use crate::btlgfx::effect_waits::SoundHost;
use crate::btlgfx::figures::{
    FIGHTERS, FIGHTER_NONE, FIRST_ENEMY, MEMBERS, FigureMotionState,
};
use crate::btlgfx::menus::{
    BattleTargets, LEVEL_COMMANDS, MenusState, WINDOW_DRAW_AGAIN,
};
use crate::btlgfx::target_shapes::{
    AREA_CIRCLE, AREA_LINE, AREA_ROW, AREA_TRIANGLE, SearchArea,
    TargetShapesContext, battle_gfx_find_in_circle, battle_gfx_find_in_line,
    battle_gfx_find_in_row, battle_gfx_find_in_triangle,
};
use crate::btlgfx::ways::{WaysData, WaysState};
use crate::data::tables::battle_gfx::WindowFrameCells;
use crate::input::{BUTTON_DOWN, BUTTON_LEFT, BUTTON_RIGHT, BUTTON_UP};
use crate::sound::{SOUND_EFFECT_LOWER, SOUND_MIDDLE};

const HALF_WIDTH_OF_LINE: u8 = 2;
const NEAR_ENEMY: u8 = 9;
const NEAR_MEMBER: u8 = 16;
const FAR_ROUND: u8 = 25;
const TAKES_ONE: bool = false;
const TAKES_ALL: bool = true;

/// The state and host that the target-group commands read and change.
pub struct TargetGroupsContext<'a> {
    pub figures: &'a FigureMotionState,
    pub ways: &'a WaysState,
    pub data: &'a WaysData<'a>,
    pub menus: &'a mut MenusState,
    pub fighters: &'a mut FightersState,
    pub search_area: &'a mut SearchArea,
    pub window_frames: &'a [WindowFrameCells],
    pub sound: &'a mut dyn SoundHost,
}

fn is_enemy(fighter: u8) -> bool {
    fighter >= FIRST_ENEMY as u8 && fighter < FIGHTERS as u8
}

/// `BattleGfxCloseListGap`: if the first place is empty, moves the others up.
pub fn battle_gfx_close_list_gap(list: &mut [u8; FIGHTERS + 1]) {
    if list[0] == FIGHTER_NONE {
        list.copy_within(1..FIGHTERS + 1, 0);
        list[FIGHTERS] = FIGHTER_NONE;
    }
}

/// `BattleGfxPutMiddleFirst`: puts the fighter an area was laid by at the
/// front if he is of the side looked for.
pub fn battle_gfx_put_middle_first(
    list: &mut [u8; FIGHTERS + 1],
    fighter: u8,
    search_area: &SearchArea,
) {
    if is_enemy(fighter) != search_area.of_members {
        list[0] = fighter;
    }
    battle_gfx_close_list_gap(list);
}

/// `BattleGfxEmptyTargets`: empties both target lists.
pub fn battle_gfx_empty_targets(targets: &mut BattleTargets) {
    targets.found = [FIGHTER_NONE; FIGHTERS + 1];
    targets.shown = [FIGHTER_NONE; FIGHTERS + 1];
}

fn battle_gfx_take_all_targets(targets: &mut BattleTargets) {
    targets.whole_group = true;
    targets.shown = targets.found;
}

fn targets_found(targets: &BattleTargets) -> usize {
    let mut count = 0;
    while count < targets.found.len() && targets.found[count] != FIGHTER_NONE {
        count += 1;
    }
    count
}

fn battle_gfx_list_fighters(
    context: &mut TargetGroupsContext<'_>,
    first: usize,
    end: usize,
    taken_all: bool,
) {
    const REACH_EVEN_IF_OUT: u8 = 4;
    let mut targets = context.menus.battle_targets;
    let even_if_out = (targets.kind & 0x7F) == REACH_EVEN_IF_OUT;
    let mut found = 1;
    for n in first..end {
        let present = context.figures.present.get(n).copied().unwrap_or(false);
        let hiding = context
            .figures
            .hiding
            .get(n)
            .copied()
            .unwrap_or_default();
        let is_out = context.figures.is_out.get(n).copied().unwrap_or(false);
        let sits_out = n < MEMBERS
            && context
                .fighters
                .member_sits_out
                .get(n)
                .copied()
                .unwrap_or(false);
        if !present
            || hiding == crate::btlgfx::figures::FigureHiding::KeptBack
            || (is_out && !even_if_out)
            || sits_out
        {
            continue;
        }
        if n == usize::from(targets.member) {
            targets.found[0] = n as u8;
        } else if let Some(slot) = targets.found.get_mut(found) {
            *slot = n as u8;
            found += 1;
        }
    }
    battle_gfx_close_list_gap(&mut targets.found);
    if taken_all {
        battle_gfx_take_all_targets(&mut targets);
    } else if usize::from(targets.hand) < FIGHTERS {
        targets.shown[0] = targets
            .found
            .get(usize::from(targets.hand))
            .copied()
            .unwrap_or(FIGHTER_NONE);
    }
    context.menus.battle_targets = targets;
}

fn battle_gfx_target_one_member(context: &mut TargetGroupsContext<'_>) {
    context.menus.battle_targets.one_only = true;
    battle_gfx_list_fighters(context, 0, MEMBERS, TAKES_ONE);
}

fn battle_gfx_target_party(context: &mut TargetGroupsContext<'_>) {
    battle_gfx_list_fighters(context, 0, MEMBERS, TAKES_ALL);
}

fn battle_gfx_target_one_enemy(context: &mut TargetGroupsContext<'_>) {
    context.menus.battle_targets.one_only = true;
    battle_gfx_list_fighters(context, FIRST_ENEMY, FIGHTERS, TAKES_ONE);
}

fn battle_gfx_target_enemies(context: &mut TargetGroupsContext<'_>) {
    battle_gfx_list_fighters(context, FIRST_ENEMY, FIGHTERS, TAKES_ALL);
}

fn battle_gfx_target_everyone(context: &mut TargetGroupsContext<'_>) {
    battle_gfx_list_fighters(context, 0, FIGHTERS, TAKES_ALL);
}

fn battle_gfx_target_self(context: &mut TargetGroupsContext<'_>) {
    let member = context.menus.battle_targets.member;
    context.menus.battle_targets.found[0] = member;
    context.menus.battle_targets.shown[0] = member;
}

fn battle_gfx_target_fallen(context: &mut TargetGroupsContext<'_>) {
    let mut targets = context.menus.battle_targets;
    targets.one_only = true;
    let mut found = 0;
    for member in 0..MEMBERS {
        if context.figures.present.get(member).copied().unwrap_or(false)
            && !context
                .fighters
                .member_sits_out
                .get(member)
                .copied()
                .unwrap_or(false)
            && context
                .fighters
                .fighters
                .get(member)
                .is_some_and(|fighter| fighter.states[ROW_FALLEN] & STATE_FALLEN != 0)
            && let Some(slot) = targets.found.get_mut(found)
        {
            *slot = member as u8;
            found += 1;
        }
    }
    if usize::from(targets.hand) < FIGHTERS {
        targets.shown[0] = targets
            .found
            .get(usize::from(targets.hand))
            .copied()
            .unwrap_or(FIGHTER_NONE);
    }
    context.menus.battle_targets = targets;
}

fn battle_gfx_target_character(context: &mut TargetGroupsContext<'_>, character: u8) {
    let mut targets = context.menus.battle_targets;
    targets.one_only = true;
    for member in (0..MEMBERS).rev() {
        if context.figures.present.get(member).copied().unwrap_or(false)
            && !context
                .fighters
                .member_sits_out
                .get(member)
                .copied()
                .unwrap_or(false)
            && context
                .figures
                .member_figures
                .get(member)
                .is_some_and(|member_figure| member_figure.character == character)
        {
            targets.found[0] = member as u8;
            targets.shown[0] = member as u8;
            break;
        }
    }
    context.menus.battle_targets = targets;
}

fn place_of_character(context: &TargetGroupsContext<'_>, character: u8) -> u8 {
    for member in 0..MEMBERS {
        if context.figures.present.get(member).copied().unwrap_or(false)
            && context
                .figures
                .member_figures
                .get(member)
                .is_some_and(|member_figure| member_figure.character == character)
        {
            return member as u8;
        }
    }
    FIGHTER_NONE
}

fn choose_enemy_mode(context: &mut TargetGroupsContext<'_>, back_goes_forward: bool) -> u8 {
    let forward = BUTTON_RIGHT | BUTTON_UP;
    let back = BUTTON_LEFT | BUTTON_DOWN;
    battle_gfx_target_one_enemy(context);
    let count = {
        let targets = &mut context.menus.battle_targets;
        targets.one_only = false;
        targets.shown[0] = FIGHTER_NONE;
        targets_found(targets)
    };
    if count == 0 {
        return FIGHTER_NONE;
    }
    if usize::from(context.menus.battle_targets.hand) >= count {
        context.menus.battle_targets.hand = 0;
    }
    let presses = context.menus.battle_buttons.presses;
    if presses & forward != 0 {
        context
            .sound
            .request(SOUND_EFFECT_LOWER, 0, SOUND_MIDDLE, 0);
        context.menus.battle_targets.hand =
            ((usize::from(context.menus.battle_targets.hand) + 1) % count) as u8;
    } else if presses & back != 0 {
        context
            .sound
            .request(SOUND_EFFECT_LOWER, 0, SOUND_MIDDLE, 0);
        let hand = usize::from(context.menus.battle_targets.hand);
        context.menus.battle_targets.hand = if back_goes_forward {
            ((hand + 1) % count) as u8
        } else {
            ((hand + count - 1) % count) as u8
        };
    }
    let hand = usize::from(context.menus.battle_targets.hand);
    context
        .menus
        .battle_targets
        .found
        .get(hand)
        .copied()
        .unwrap_or(FIGHTER_NONE)
}

fn choose_enemy(context: &mut TargetGroupsContext<'_>) -> u8 {
    choose_enemy_mode(context, false)
}

/// `BattleGfxChooseFarEnemy`: a line or band moved the hand on for
/// every direction, never back in the original.
fn choose_far_enemy(context: &mut TargetGroupsContext<'_>) -> u8 {
    choose_enemy_mode(context, true)
}

fn take_area(context: &mut TargetGroupsContext<'_>, area: SearchArea) {
    *context.search_area = area;
    battle_gfx_empty_targets(&mut context.menus.battle_targets);
    let mut list = context.menus.battle_targets.found;
    {
        let shape_context = TargetShapesContext {
            figures: context.figures,
            ways: context.ways,
            data: context.data,
            search_area: &area,
            member_sits_out: &context.fighters.member_sits_out,
        };
        match area.shape {
            AREA_LINE => {
                let _ = battle_gfx_find_in_line(&shape_context, &mut list);
            }
            AREA_CIRCLE => {
                let _ = battle_gfx_find_in_circle(&shape_context, &mut list);
            }
            AREA_TRIANGLE => {
                let _ = battle_gfx_find_in_triangle(&shape_context, &mut list);
            }
            AREA_ROW => {
                let _ = battle_gfx_find_in_row(&shape_context, &mut list);
            }
            _ => {}
        }
    }
    context.menus.battle_targets.found = list;
    battle_gfx_take_all_targets(&mut context.menus.battle_targets);
}

fn target_line(context: &mut TargetGroupsContext<'_>, member: u8, ends: bool) {
    let enemy = choose_far_enemy(context);
    take_area(
        context,
        SearchArea {
            shape: AREA_LINE,
            of_members: false,
            fighters: [member, enemy],
            size: HALF_WIDTH_OF_LINE,
            ends_at_second: ends,
        },
    );
}

fn target_around(context: &mut TargetGroupsContext<'_>, middle: u8, size: u8) {
    take_area(
        context,
        SearchArea {
            shape: AREA_CIRCLE,
            of_members: false,
            fighters: [middle, 0],
            size,
            ends_at_second: false,
        },
    );
}

fn battle_gfx_target_row(context: &mut TargetGroupsContext<'_>) {
    let enemy = choose_enemy(context);
    take_area(
        context,
        SearchArea {
            shape: AREA_ROW,
            of_members: false,
            fighters: [enemy, 0],
            size: 0,
            ends_at_second: false,
        },
    );
}

fn battle_gfx_target_triangle(context: &mut TargetGroupsContext<'_>) {
    take_area(
        context,
        SearchArea {
            shape: AREA_TRIANGLE,
            ..SearchArea::default()
        },
    );
}

fn find_by_reach(context: &mut TargetGroupsContext<'_>, reach: u8) {
    match reach {
        0x01 | 0x04 => battle_gfx_target_party(context),
        0x02 => battle_gfx_target_self(context),
        0x03 => battle_gfx_target_fallen(context),
        0x05 => battle_gfx_target_character(context, AYLA),
        0x06 => battle_gfx_target_character(context, FROG),
        0x07 => battle_gfx_target_one_enemy(context),
        0x08 | 0x0A => battle_gfx_target_enemies(context),
        0x09 => battle_gfx_target_everyone(context),
        0x0B => {
            let member = context.menus.battle_targets.member;
            target_line(context, member, false);
        }
        0x0C => {
            let member = context.menus.battle_targets.member;
            target_line(context, member, true);
        }
        0x0D => {
            let robo = place_of_character(context, ROBO);
            target_line(context, robo, false);
        }
        0x0F => battle_gfx_target_row(context),
        0x11 => {
            let member = context.menus.battle_targets.member;
            target_around(context, member, NEAR_MEMBER);
        }
        0x12 => {
            let enemy = choose_enemy(context);
            target_around(context, enemy, NEAR_ENEMY);
        }
        0x13 => {
            let robo = place_of_character(context, ROBO);
            target_around(context, robo, NEAR_MEMBER);
        }
        0x14 => {
            let robo = place_of_character(context, ROBO);
            target_around(context, robo, FAR_ROUND);
        }
        0x18 => battle_gfx_target_triangle(context),
        0x1A => {
            let enemy = choose_enemy(context);
            target_around(context, enemy, FAR_ROUND);
        }
        0x1B => {
            let magus = place_of_character(context, MAGUS);
            target_around(context, magus, FAR_ROUND);
        }
        _ => battle_gfx_target_one_member(context),
    }
}

fn put_menu_aside(context: &mut TargetGroupsContext<'_>) {
    if !context.menus.battle_targets.shows_panel || context.menus.battle_menu.put_aside {
        return;
    }
    context.menus.battle_menu.level_kept = context.menus.battle_menu.level;
    context.menus.battle_menu.put_aside = true;
    context.menus.battle_menu.level = LEVEL_COMMANDS;
    context.menus.battle_menu.drawn = WINDOW_DRAW_AGAIN;
    context.menus.battle_menu.panel_held = true;
    context.menus.clear_window_layer(context.window_frames);
}

/// `BattleGfxFindTargets`: finds the targets for what a member picked.
pub fn battle_gfx_find_targets(
    context: &mut TargetGroupsContext<'_>,
    member: u8,
    reach: u8,
) {
    const SHOWS_PANEL: u8 = 0x80;
    context.menus.battle_targets.member = member;
    context.menus.battle_targets.kind = reach;
    context.menus.battle_targets.shows_panel = reach & SHOWS_PANEL != 0;
    context.menus.battle_targets.whole_group = false;
    context.menus.battle_targets.one_only = false;
    battle_gfx_empty_targets(&mut context.menus.battle_targets);
    put_menu_aside(context);
    find_by_reach(context, reach & !SHOWS_PANEL);
    context.menus.battle_targets.nobody =
        context.menus.battle_targets.shown[0] == FIGHTER_NONE;
}

/// `BattleGfxFindGroup`: finds who stands in `search_area` for the rules,
/// into `area_found`.
pub fn battle_gfx_find_group(context: &mut TargetGroupsContext<'_>) {
    let mut list = [FIGHTER_NONE; FIGHTERS + 1];
    let area = *context.search_area;
    let shape_context = TargetShapesContext {
        figures: context.figures,
        ways: context.ways,
        data: context.data,
        search_area: &area,
        member_sits_out: &context.fighters.member_sits_out,
    };
    match area.shape {
        AREA_LINE => {
            let _ = battle_gfx_find_in_line(&shape_context, &mut list);
        }
        AREA_CIRCLE => {
            let _ = battle_gfx_find_in_circle(&shape_context, &mut list);
        }
        AREA_TRIANGLE => {
            let _ = battle_gfx_find_in_triangle(&shape_context, &mut list);
        }
        AREA_ROW => {
            let _ = battle_gfx_find_in_row(&shape_context, &mut list);
        }
        _ => {}
    }
    context.fighters.area_found = list;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::btlgfx::figures::FigureMotionState;
    use crate::btlgfx::ways::{Mover, WaysData};
    use crate::data::tables::battle_gfx::WindowFrameCells;
    use crate::data::tables::field::QUARTER_STEPS;

    #[derive(Default)]
    struct Recorder {
        requests: Vec<(u8, u8, u8, u8)>,
    }

    impl SoundHost for Recorder {
        fn request(&mut self, command: u8, value_1: u8, value_2: u8, value_3: u8) {
            self.requests.push((command, value_1, value_2, value_3));
        }
    }

    #[test]
    fn target_lists_areas_and_groups_work() {
        let mut figures = FigureMotionState {
            present: [true; FIGHTERS],
            ..FigureMotionState::default()
        };
        figures.member_figures[0].character = 0;
        let mut ways = WaysState::default();
        for (n, mover) in ways.movers.iter_mut().enumerate().take(FIGHTERS) {
            *mover = Mover {
                x: (n as i16) * 20 + 20,
                y: 100,
                ..Mover::default()
            };
        }
        let mut quarter = vec![[0u8; QUARTER_STEPS]; QUARTER_STEPS];
        for line in quarter.iter_mut() {
            for slot in line.iter_mut() {
                *slot = 0;
            }
        }
        let fine = vec![0u8; 1024];
        let facing = vec![0u8; 256];
        let data = WaysData {
            fine_sine_table: &fine,
            quarter_directions: &quarter,
            facing_of_angle: &facing,
        };
        let mut menus = MenusState::default();
        let mut fighters = FightersState::default();
        let mut search_area = SearchArea::default();
        let frames: Vec<WindowFrameCells> = Vec::new();
        let mut recorder = Recorder::default();
        let mut context = TargetGroupsContext {
            figures: &figures,
            ways: &ways,
            data: &data,
            menus: &mut menus,
            fighters: &mut fighters,
            search_area: &mut search_area,
            window_frames: &frames,
            sound: &mut recorder,
        };
        battle_gfx_find_targets(&mut context, 0, 0x01);
        assert!(context.menus.battle_targets.whole_group);
        assert_eq!(context.menus.battle_targets.shown[0], 0);
        assert_eq!(context.menus.battle_targets.shown[1], 1);
        assert_eq!(context.menus.battle_targets.shown[2], 2);
        battle_gfx_find_targets(&mut context, 0, 0x07);
        assert_eq!(context.menus.battle_targets.found[0], 3);
        assert!(!context.menus.battle_targets.whole_group);
        context.menus.battle_buttons.held = BUTTON_RIGHT;
        context.menus.battle_buttons.presses = BUTTON_RIGHT;
        battle_gfx_find_targets(&mut context, 0, 0x12);
        assert_eq!(context.menus.battle_targets.found[0], 4);
        assert!(!context.menus.battle_targets.nobody);
        *context.search_area = SearchArea {
            shape: AREA_CIRCLE,
            of_members: false,
            fighters: [0, 0],
            size: 100,
            ends_at_second: false,
        };
        battle_gfx_find_group(&mut context);
        assert_eq!(context.fighters.area_found[0], 3);
        assert_eq!(context.fighters.area_found[1], 4);
        // A line's hand goes on for either direction in the original.
        context.menus.battle_targets.hand = 0;
        context.menus.battle_buttons.presses = BUTTON_LEFT;
        battle_gfx_find_targets(&mut context, 0, 0x0B);
        assert_eq!(context.search_area.fighters[1], 4);
        context.menus.battle_buttons.presses = 0;
        let mut list = [FIGHTER_NONE; FIGHTERS + 1];
        list[0] = FIGHTER_NONE;
        list[1] = 5;
        battle_gfx_close_list_gap(&mut list);
        assert_eq!(list[0], 5);
    }
}
