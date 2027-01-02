//! `walk_paths.c`: walking round what is in the way: the search for a way
//! over the field's squares, and the commands that send a fighter along it,
//! a hop of eight steps from square to square.

use crate::btlgfx::figures::{
    FIGHTERS, FIGHTER_NONE, FigureMotionState, FigurePicture, MEMBERS,
};
use crate::btlgfx::fighter_boxes::{
    BoxesState, FIELD_SQUARES, square_of,
};
use crate::btlgfx::fighter_questions::battle_gfx_is_within;
use crate::btlgfx::numbers::{battle_gfx_angle_between, battle_gfx_facing_of};
use crate::btlgfx::screen::BattleBounds;
use crate::btlgfx::script_points::{
    ScriptPointContext, battle_gfx_script_point,
};
use crate::btlgfx::scripts::{PART_ACTOR, PART_TARGETS, ScriptState};
use crate::btlgfx::ways::{
    Facing, FACING_NONE, Point, WaysData, WaysState, mover_place,
};
use crate::data::tables::battle_gfx::{HOP_STEPS, PathLook, PathTurn};

const SQUARE_FREE: u8 = 0x00;
const SQUARE_ON_PATH: u8 = 0xE0;
const SQUARE_GOAL: u8 = 0xFF;
const WAY_RIGHT: usize = 3;
const WAYS: usize = 4;
const NEXT_SQUARES: [i32; WAYS] = [-16, 16, -1, 1];

/// The per-fighter maps that the path search leaves behind.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WalkPathsState {
    pub path_maps: [[u8; FIELD_SQUARES]; FIGHTERS],
}

impl Default for WalkPathsState {
    fn default() -> Self {
        Self {
            path_maps: [[0; FIELD_SQUARES]; FIGHTERS],
        }
    }
}

/// The state that the path-finding and walk-round commands read and change.
pub struct WalkPathsContext<'a> {
    pub script: &'a mut ScriptState,
    pub pictures: &'a mut [FigurePicture; FIGHTERS],
    pub figures: &'a FigureMotionState,
    pub ways: &'a mut WaysState,
    pub boxes: &'a mut BoxesState,
    pub paths: &'a mut WalkPathsState,
    pub data: &'a WaysData<'a>,
    pub path_looks: &'a [PathLook],
    pub path_turns: &'a [PathTurn],
    pub strikes_from_near: &'a [u8],
    pub bounds: BattleBounds,
    pub setup: u8,
}

fn operand(command: &[u8], at: usize) -> u8 {
    command.get(at).copied().unwrap_or(0)
}

fn wrapped_square(square: i32, distance: i32) -> usize {
    (square as u8).wrapping_add(distance as u8) as usize
}

fn look_at(map: &[u8; FIELD_SQUARES], square: i32, distance: i32) -> u8 {
    // The original stepped over the field's edges to the other side:
    // squares are bytes and a step is an 8-bit addition.
    map.get(wrapped_square(square, distance))
        .copied()
        .unwrap_or(SQUARE_FREE)
}

fn is_on_path(there: u8) -> bool {
    there & SQUARE_ON_PATH == SQUARE_ON_PATH
}

/// `BattleGfxFindPath`: finds the shortest way over free squares from one
/// place to another.
pub fn battle_gfx_find_path(
    from: Point,
    to: Point,
    map: &mut [u8; FIELD_SQUARES],
    taken_squares: &[u8; FIELD_SQUARES],
) -> bool {
    const STEPS_MOST: u8 = 31;
    const START_MARK: u8 = 0x20;
    const UP: u8 = 0xF0;
    const DOWN: u8 = 0x10;
    const LEFT: u8 = 0xFF;
    const RIGHT: u8 = 0x01;
    map.copy_from_slice(taken_squares);
    let start = square_of(from);
    map[usize::from(start)] = START_MARK;
    let mut goal = square_of(to);
    if goal == start {
        goal = goal.wrapping_sub(0x10);
    }
    map[usize::from(goal)] = SQUARE_GOAL;
    let mut reached = [0u8; FIELD_SQUARES];
    let mut next = [0u8; FIELD_SQUARES];
    reached[0] = start;
    let mut step: u8 = 1;
    let mut found = false;
    loop {
        let mut next_count = 0usize;
        let mut at = 0usize;
        loop {
            let square = reached[at];
            // A zero ends the list: the square in the upper left corner
            // could never be reached.
            if square == 0 {
                break;
            }
            for delta in [UP, DOWN, LEFT, RIGHT] {
                let there_square = square.wrapping_add(delta);
                let there = map[usize::from(there_square)];
                if there == SQUARE_FREE {
                    map[usize::from(there_square)] = step;
                    if let Some(slot) = next.get_mut(next_count) {
                        *slot = there_square;
                    }
                    next_count += 1;
                } else if there == SQUARE_GOAL {
                    found = true;
                }
            }
            at += 1;
            if at >= FIELD_SQUARES {
                break;
            }
        }
        if found {
            break;
        }
        if let Some(slot) = next.get_mut(next_count) {
            *slot = 0;
        }
        let mut copy_at = 0usize;
        loop {
            let square = next[copy_at];
            reached[copy_at] = square;
            if square == 0 {
                break;
            }
            copy_at += 1;
            if copy_at >= FIELD_SQUARES {
                reached[FIELD_SQUARES - 1] = 0;
                break;
            }
        }
        step = step.wrapping_add(1);
        if step == STEPS_MOST {
            return false;
        }
    }
    map[usize::from(start)] = SQUARE_FREE;
    let mut value = step.wrapping_sub(1);
    let mut square = goal;
    loop {
        let mut chosen = square;
        let mut there = 0u8;
        for (i, delta) in [UP, DOWN, LEFT, RIGHT].iter().enumerate() {
            let at = wrapped_square(i32::from(square), i32::from(*delta as i8));
            there = map[at];
            chosen = at as u8;
            if i < 3 && there == value {
                break;
            }
        }
        map[usize::from(chosen)] = there | SQUARE_ON_PATH;
        square = chosen;
        if value == 0 {
            break;
        }
        value -= 1;
    }
    true
}

fn script_goal(context: &WalkPathsContext<'_>, part: usize, number: u8) -> Point {
    let mut list = [0u8; FIGHTERS];
    let mover = if context.script.script_movers(part, &mut list) != 0 {
        usize::from(list[0])
    } else {
        PART_ACTOR
    };
    let point_context = ScriptPointContext {
        script: &*context.script,
        pictures: &*context.pictures,
        figures: context.figures,
        ways: &*context.ways,
        bounds: context.bounds,
        data: context.data,
    };
    battle_gfx_script_point(&point_context, usize::from(number), mover)
}

/// `BattleGfxAimAttacker`: turns the attacker to the target and finds out
/// whether he can walk up to it.
pub fn battle_gfx_aim_attacker(context: &mut WalkPathsContext<'_>) {
    const CLOSE: u32 = 40;
    let actor = usize::from(context.script.action_show.actor);
    let target = usize::from(
        context
            .script
            .action_show
            .targets
            .first()
            .copied()
            .unwrap_or(FIGHTER_NONE),
    );
    context.script.action_show.attack_reach = 0;
    if actor >= MEMBERS || target >= FIGHTERS {
        return;
    }
    let Some(from) = context.ways.figure_mover(actor).map(mover_place) else {
        return;
    };
    let Some(to) = context.ways.figure_mover(target).map(mover_place) else {
        return;
    };
    let angle = battle_gfx_angle_between(from, to, context.data.quarter_directions);
    let facing = battle_gfx_facing_of(angle, context.data.facing_of_angle).unwrap_or_default();
    if let Some(mover) = context.ways.figure_mover_mut(actor) {
        mover.facing = facing;
    }
    let character = context
        .figures
        .member_figures
        .get(actor)
        .map_or(0, |member| member.character);
    let near_strikes = context
        .strikes_from_near
        .get(usize::from(character))
        .copied()
        .unwrap_or(0)
        != 0;
    if near_strikes || battle_gfx_is_within(context.boxes, actor, target, CLOSE) {
        let mut map = [0u8; FIELD_SQUARES];
        if battle_gfx_find_path(from, to, &mut map, &context.boxes.taken_squares) {
            context.script.action_show.attack_reach = 1;
        }
    }
}

fn next_way(map: &[u8; FIELD_SQUARES], square: i32, way_back: u8) -> usize {
    for (way, &distance) in NEXT_SQUARES.iter().enumerate().take(WAY_RIGHT) {
        if way as u8 != way_back && is_on_path(look_at(map, square, distance)) {
            return way;
        }
    }
    WAY_RIGHT
}

fn next_hop(context: &mut WalkPathsContext<'_>, number: usize) -> bool {
    const HOPS_A_WAY: u8 = 8;
    const STRAIGHT: u8 = 0;
    const TO_SIDE: u8 = 1;
    const TO_OTHER_SIDE: u8 = 2;
    const ROUND_CORNER: u8 = 2;
    let Some(picture) = context.pictures.get(number).copied() else {
        return false;
    };
    let map = context
        .paths
        .path_maps
        .get(number)
        .copied()
        .unwrap_or([0; FIELD_SQUARES]);
    let square = i32::from(picture.path_square);
    let way = next_way(&map, square, picture.path_way_back);
    let look = context
        .path_looks
        .get(way)
        .copied()
        .unwrap_or_default();
    let mut distance = NEXT_SQUARES[way];
    let mut hop = STRAIGHT;
    let ahead = look_at(&map, square, i32::from(look.ahead));
    let side = look_at(&map, square, i32::from(look.side));
    if look_at(&map, square, distance) == SQUARE_GOAL || ahead == SQUARE_GOAL {
        return false;
    }
    if !is_on_path(ahead) {
        let to_side = is_on_path(side);
        let corner = if to_side {
            look.corner_side
        } else {
            look.corner_other_side
        };
        if side == SQUARE_GOAL
            || (!to_side
                && look_at(&map, square, i32::from(look.other_side)) == SQUARE_GOAL)
        {
            return false;
        }
        distance = if to_side {
            i32::from(look.side)
        } else {
            i32::from(look.other_side)
        };
        hop = if to_side { TO_SIDE } else { TO_OTHER_SIDE };
        if look_at(&map, square, i32::from(corner)) & SQUARE_ON_PATH != 0 {
            hop += ROUND_CORNER;
        }
    }
    let next = wrapped_square(square, distance);
    hop += way as u8 * HOPS_A_WAY;
    let turn = context
        .path_turns
        .get(usize::from(hop))
        .copied()
        .unwrap_or_default();
    if let Some(slot) = context.pictures.get_mut(number) {
        slot.path_turn = hop;
        slot.path_way_back = turn.way_back;
        slot.path_square = next as u8;
        slot.path_countdown = (HOP_STEPS as i8) - 1;
    }
    let facing = Facing::from_u8(turn.facing).unwrap_or_default();
    if let Some(mover) = context.ways.figure_mover_mut(number) {
        mover.facing = facing;
    }
    true
}

fn start_path(context: &mut WalkPathsContext<'_>, number: usize, goal: Point) -> bool {
    let Some(from) = context.ways.figure_mover(number).map(mover_place) else {
        return false;
    };
    if let Some(picture) = context.pictures.get_mut(number) {
        picture.path_place = from;
        picture.path_begun = picture.path_begun.wrapping_add(1);
    }
    let taken = context.boxes.taken_squares;
    let Some(map) = context.paths.path_maps.get_mut(number) else {
        return false;
    };
    // The original ignored whether a way was found: it still marked the
    // fighter as on a path, and he then wandered off to the right.
    let _ = battle_gfx_find_path(from, goal, map, &taken);
    if let Some(picture) = context.pictures.get_mut(number) {
        picture.path_square = square_of(from);
        picture.path_turn = 0;
        picture.path_way_back = FACING_NONE;
        picture.path_countdown = -1;
        picture.path_on = true;
    }
    true
}

fn battle_gfx_script_walk_round(
    context: &mut WalkPathsContext<'_>,
    part: usize,
    goal: Point,
    length: u8,
) -> u8 {
    if part >= crate::btlgfx::scripts::PART_SPRITES
        || part == PART_TARGETS
    {
        // For all targets together and for sprites the command did nothing
        // and went on by the length kept from an earlier walk.
        return context
            .script
            .script
            .parts
            .get(part)
            .map_or(0, |own| own.walk_length);
    }
    let mut list = [0u8; FIGHTERS];
    let count = context.script.script_figures(part, &mut list);
    let mut begins = true;
    for &number in list.iter().take(count) {
        if context
            .pictures
            .get(usize::from(number))
            .is_some_and(|picture| picture.path_on)
        {
            begins = false;
        }
    }
    if begins
        && let Some(own) = context.script.script.parts.get_mut(part)
    {
        own.walk_length = length;
    }
    let mut walking = false;
    for &number in list.iter().take(count) {
        let figure = usize::from(number);
        if begins {
            walking |= start_path(context, figure, goal);
            continue;
        }
        let countdown = context
            .pictures
            .get(figure)
            .map_or(0, |picture| picture.path_countdown);
        let on = context
            .pictures
            .get(figure)
            .is_some_and(|picture| picture.path_on);
        if on && countdown < 0 {
            let hop = next_hop(context, figure);
            if let Some(picture) = context.pictures.get_mut(figure) {
                picture.path_on = hop;
            }
        }
        if context
            .pictures
            .get(figure)
            .is_some_and(|picture| picture.path_on)
        {
            walking = true;
        }
    }
    if walking { 0 } else { length }
}

/// `BattleGfxScriptWalkRoundTo`: walks to the place given by two operands,
/// round what is in the way.
pub fn battle_gfx_script_walk_round_to(
    context: &mut WalkPathsContext<'_>,
    part: usize,
    command: &[u8],
) -> u8 {
    let goal = Point {
        x: i16::from(operand(command, 1)),
        y: i16::from(operand(command, 2)),
    };
    battle_gfx_script_walk_round(context, part, goal, 3)
}

/// `BattleGfxScriptWalkRoundToMark`: the same to the marked point.
pub fn battle_gfx_script_walk_round_to_mark(
    context: &mut WalkPathsContext<'_>,
    part: usize,
    _command: &[u8],
) -> u8 {
    let goal = Point {
        x: context.script.script.mark_x,
        y: context.script.script.mark_y,
    };
    battle_gfx_script_walk_round(context, part, goal, 1)
}

/// `BattleGfxScriptWalkRoundToPoint`: the same to a numbered point.
pub fn battle_gfx_script_walk_round_to_point(
    context: &mut WalkPathsContext<'_>,
    part: usize,
    command: &[u8],
) -> u8 {
    let number = operand(command, 1);
    let goal = script_goal(context, part, number);
    battle_gfx_script_walk_round(context, part, goal, 2)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::btlgfx::figures::FigureMotionState;
    use crate::btlgfx::scripts::ActionShow;
    use crate::data::tables::battle_gfx::HOPS;
    use crate::data::tables::field::QUARTER_STEPS;

    type Fixture = (
        ScriptState,
        [FigurePicture; FIGHTERS],
        FigureMotionState,
        WaysState,
        BoxesState,
        WalkPathsState,
        Vec<[u8; QUARTER_STEPS]>,
        Vec<u8>,
        Vec<PathTurn>,
        Vec<PathLook>,
        Vec<u8>,
    );

    fn fixture() -> Fixture {
        let mut script = ScriptState {
            action_show: ActionShow {
                actor: 0,
                targets: [3, FIGHTER_NONE, FIGHTER_NONE, FIGHTER_NONE, FIGHTER_NONE, FIGHTER_NONE,
                    FIGHTER_NONE, FIGHTER_NONE, FIGHTER_NONE, FIGHTER_NONE, FIGHTER_NONE,
                    FIGHTER_NONE],
                ..ActionShow::default()
            },
            ..ScriptState::default()
        };
        script.script.mark_x = 60;
        script.script.mark_y = 20;
        let pictures = [FigurePicture::default(); FIGHTERS];
        let mut figures = FigureMotionState::default();
        figures.member_figures[0].character = 1;
        let mut ways = WaysState::default();
        ways.movers[0] = crate::btlgfx::ways::Mover {
            x: 20,
            y: 20,
            ..Default::default()
        };
        ways.movers[3] = crate::btlgfx::ways::Mover {
            x: 60,
            y: 20,
            ..Default::default()
        };
        let mut boxes = BoxesState::default();
        boxes.box_places[0] = Point { x: 20, y: 20 };
        boxes.box_places[3] = Point { x: 60, y: 20 };
        let mut quarter = vec![[0u8; QUARTER_STEPS]; QUARTER_STEPS];
        for line in quarter.iter_mut() {
            for slot in line.iter_mut() {
                *slot = 0;
            }
        }
        let facing = vec![0u8; 256];
        let path_turns = vec![
            PathTurn {
                way_back: 0xFF,
                facing: 3
            };
            HOPS
        ];
        let path_looks = vec![PathLook::default(); 4];
        let strikes = vec![0u8; 7];
        (
            script,
            pictures,
            figures,
            ways,
            boxes,
            WalkPathsState::default(),
            quarter,
            facing,
            path_turns,
            path_looks,
            strikes,
        )
    }

    #[test]
    fn path_search_and_walk_round_work() {
        let (
            mut script,
            mut pictures,
            figures,
            mut ways,
            mut boxes,
            mut paths,
            quarter,
            facing,
            path_turns,
            path_looks,
            strikes,
        ) = fixture();
        let data = WaysData {
            fine_sine_table: &[],
            quarter_directions: &quarter,
            facing_of_angle: &facing,
        };
        let bounds = BattleBounds {
            first_column: 0,
            last_column: 255,
            first_line: 0,
            last_line: 223,
        };
        let mut context = WalkPathsContext {
            script: &mut script,
            pictures: &mut pictures,
            figures: &figures,
            ways: &mut ways,
            boxes: &mut boxes,
            paths: &mut paths,
            data: &data,
            path_looks: &path_looks,
            path_turns: &path_turns,
            strikes_from_near: &strikes,
            bounds,
            setup: 0,
        };
        battle_gfx_aim_attacker(&mut context);
        assert_eq!(context.script.action_show.attack_reach, 1);
        assert_eq!(context.ways.movers[0].facing, Facing::Up);

        assert_eq!(
            battle_gfx_script_walk_round_to_point(&mut context, 0, &[0, 3]),
            0
        );
        assert!(context.pictures[0].path_on);
        assert_eq!(context.pictures[0].path_square, square_of(Point { x: 20, y: 20 }));
        let hop = next_hop(&mut context, 0);
        assert!(hop || !context.pictures[0].path_on);
        assert_eq!(
            battle_gfx_script_walk_round_to_mark(&mut context, 0, &[0]),
            0
        );
        let mut map = [0u8; FIELD_SQUARES];
        let found = battle_gfx_find_path(
            Point { x: 20, y: 20 },
            Point { x: 60, y: 20 },
            &mut map,
            &context.boxes.taken_squares,
        );
        assert!(found);
        assert_eq!(map[square_of(Point { x: 20, y: 20 }) as usize] & 0xE0, 0xE0);
        assert_eq!(map[square_of(Point { x: 60, y: 20 }) as usize], 0xFF);
    }
}
