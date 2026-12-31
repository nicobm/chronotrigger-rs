//! `script_places.c`: the animation scripts' commands that put somebody
//! somewhere at once, mark a place for later, and tie sprites and the points
//! of the screen's effects to somebody.

use crate::btlgfx::figures::{EFFECT_SPRITES, FIGHTERS, LEADER_NONE, LEADER_SPRITE};
use crate::btlgfx::script_context::ScriptContext;
use crate::btlgfx::script_points::script_place_in_picture;
use crate::btlgfx::scripts::ScriptState;
use crate::btlgfx::ways::Point;

fn operand(command: &[u8], at: usize) -> u8 {
    command.get(at).copied().unwrap_or(0)
}

pub fn put(context: &mut ScriptContext<'_>, part: usize, place: Point) {
    let mut list = [0u8; FIGHTERS];
    let count = context.script.script_movers(part, &mut list);
    for &number in list.iter().take(count) {
        if let Some(mover) = context.ways.movers.get_mut(usize::from(number)) {
            mover.x = place.x;
            mover.y = place.y;
        }
    }
}

/// `BattleGfxScriptPutAt`: puts a figure at the place that the two operands
/// give.
pub fn battle_gfx_script_put_at(
    context: &mut ScriptContext<'_>,
    part: usize,
    command: &[u8],
) -> u8 {
    let place = script_place_in_picture(
        i32::from(operand(command, 1)),
        i32::from(operand(command, 2)),
        context.bounds,
    );
    put(context, part, place);
    3
}

/// `BattleGfxScriptPutAtMark`: the same at the marked place.
pub fn battle_gfx_script_put_at_mark(
    context: &mut ScriptContext<'_>,
    part: usize,
    _command: &[u8],
) -> u8 {
    let place = Point {
        x: context.script.script.mark_x,
        y: context.script.script.mark_y,
    };
    put(context, part, place);
    1
}

/// `BattleGfxScriptPutAtPoint`: puts a figure at a numbered point.
pub fn battle_gfx_script_put_at_point(
    context: &mut ScriptContext<'_>,
    part: usize,
    command: &[u8],
) -> u8 {
    let mover = context.script.script_mover(part);
    let point = context.script_point(usize::from(operand(command, 1)), mover);
    put(context, part, point);
    2
}

/// `BattleGfxScriptFollow`: a sprite stays with somebody and goes where they
/// go.
pub fn battle_gfx_script_follow(
    context: &mut ScriptContext<'_>,
    part: usize,
    command: &[u8],
) -> u8 {
    const FIRST_SPRITE_NAMED: u8 = 9;
    let named = operand(command, 1);
    if ScriptState::part_is_sprite(part) {
        let leader = if named < FIRST_SPRITE_NAMED {
            context.script.script_actor(usize::from(named))
        } else {
            LEADER_SPRITE
                .wrapping_add((named - FIRST_SPRITE_NAMED) % EFFECT_SPRITES as u8)
        };
        if let Some(sprite) = context
            .figures
            .effect_sprites
            .get_mut(ScriptState::part_sprite(part))
        {
            sprite.leader = leader;
        }
    }
    context.script.script.run_on = true;
    2
}

/// `BattleGfxScriptFollowNobody`: a sprite stays with nobody any more.
pub fn battle_gfx_script_follow_nobody(
    context: &mut ScriptContext<'_>,
    _part: usize,
    command: &[u8],
) -> u8 {
    let sprite_number = usize::from(operand(command, 1)) % EFFECT_SPRITES;
    if let Some(sprite) = context.figures.effect_sprites.get_mut(sprite_number) {
        sprite.leader = LEADER_NONE;
    }
    context.script.script.run_on = true;
    2
}

fn mark(context: &mut ScriptContext<'_>, place: Point) {
    context.script.script.mark_x = place.x;
    context.script.script.mark_y = place.y;
}

/// `BattleGfxScriptMarkPoint`: marks a point named by its number.
pub fn battle_gfx_script_mark_point(
    context: &mut ScriptContext<'_>,
    part: usize,
    command: &[u8],
) -> u8 {
    let mover = context.script.script_mover(part);
    let place = context.script_point(usize::from(operand(command, 1)), mover);
    mark(context, place);
    2
}

/// `BattleGfxScriptMarkBeside`: marks a place some way from a point.
pub fn battle_gfx_script_mark_beside(
    context: &mut ScriptContext<'_>,
    part: usize,
    command: &[u8],
) -> u8 {
    let mover = context.script.script_mover(part);
    let mut place = context.script_point(usize::from(operand(command, 1)), mover);
    place.x = (i32::from(place.x) + i32::from(operand(command, 2) as i8)) as i16;
    place.y = (i32::from(place.y) + i32::from(operand(command, 3) as i8)) as i16;
    mark(context, place);
    context.script.script.run_on = true;
    4
}

/// `BattleGfxScriptMarkHere`: marks where the part's figure or sprite is.
pub fn battle_gfx_script_mark_here(
    context: &mut ScriptContext<'_>,
    part: usize,
    _command: &[u8],
) -> u8 {
    let mover = context.script.script_mover(part);
    let place = context
        .ways
        .movers
        .get(mover)
        .map_or(Point::default(), |own| Point {
            x: own.x,
            y: own.y,
        });
    mark(context, place);
    1
}

/// `BattleGfxScriptEffectPoint`: puts a point the screen's effects go by
/// where a numbered point is.
pub fn battle_gfx_script_effect_point(
    context: &mut ScriptContext<'_>,
    part: usize,
    command: &[u8],
) -> u8 {
    const FIRST_FOUR: u8 = 0x3D;
    const LAST_TWO: u8 = 0x45;
    let command_byte = operand(command, 0);
    let point = if command_byte < LAST_TWO {
        command_byte.wrapping_sub(FIRST_FOUR)
    } else {
        command_byte.wrapping_sub(LAST_TWO).wrapping_add(4)
    };
    let mover = context.script.script_mover(part);
    let place = context.script_point(usize::from(operand(command, 1)), mover);
    if let Some(slot) = context
        .script
        .action_show
        .points
        .get_mut(usize::from(point))
    {
        *slot = place;
        context.script.script.run_on = true;
    }
    2
}

/// `BattleGfxScriptTieEffectPoint`: ties one of the effect points to a
/// numbered point.
pub fn battle_gfx_script_tie_effect_point(
    context: &mut ScriptContext<'_>,
    _part: usize,
    command: &[u8],
) -> u8 {
    const FIRST_FOUR: u8 = 0x81;
    const LAST_TWO: u8 = 0x47;
    let command_byte = operand(command, 0);
    let point = if command_byte >= FIRST_FOUR {
        command_byte.wrapping_sub(FIRST_FOUR)
    } else {
        command_byte.wrapping_sub(LAST_TWO).wrapping_add(4)
    };
    if let Some(slot) = context
        .script
        .action_show
        .point_ties
        .get_mut(usize::from(point))
    {
        *slot = operand(command, 1).wrapping_add(1);
    }
    2
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::btlgfx::figures::{FIGHTER_NONE, FigureMotionState, FigurePicture};
    use crate::btlgfx::screen::BattleBounds;
    use crate::btlgfx::scripts::{ActionShow, PART_ACTOR, PART_SPRITES};
    use crate::btlgfx::ways::{Mover, WaysData, WaysState};
    use crate::data::tables::field::QUARTER_STEPS;

    #[test]
    fn places_and_marks_are_set_and_tied() {
        let mut script = ScriptState {
            action_show: ActionShow {
                actor: 0,
                helpers: [1, 2],
                targets: [3, 4, FIGHTER_NONE, 0, 0, 0, 0, 0, 0, 0, 0, 0],
                ..ActionShow::default()
            },
            ..ScriptState::default()
        };
        let mut ways = WaysState::default();
        ways.movers[0] = Mover {
            x: 100,
            y: 80,
            ..Mover::default()
        };
        let mut figures = FigureMotionState::default();
        let pictures = [FigurePicture::default(); FIGHTERS];
        let bounds = BattleBounds {
            first_column: -32,
            last_column: 287,
            ..BattleBounds::default()
        };
        let fine = vec![0u8; 1024];
        let quarter = vec![[0u8; QUARTER_STEPS]; QUARTER_STEPS];
        let facing = vec![0u8; 256];
        let data = WaysData {
            fine_sine_table: &fine,
            quarter_directions: &quarter,
            facing_of_angle: &facing,
        };
        let mut context = ScriptContext {
            script: &mut script,
            ways: &mut ways,
            figures: &mut figures,
            pictures: &pictures,
            bounds,
            data: &data,
            action_scripts: &[],
        };
        assert_eq!(battle_gfx_script_put_at(&mut context, PART_ACTOR, &[0, 2, 40]), 3);
        assert_eq!((context.ways.movers[0].x, context.ways.movers[0].y), (-30, 40));
        assert_eq!(battle_gfx_script_mark_here(&mut context, PART_ACTOR, &[0]), 1);
        assert_eq!(
            (context.script.script.mark_x, context.script.script.mark_y),
            (-30, 40)
        );
        assert_eq!(
            battle_gfx_script_mark_beside(&mut context, PART_ACTOR, &[0, 0, 10, 0xF0]),
            4
        );
        assert_eq!(
            (context.script.script.mark_x, context.script.script.mark_y),
            (-20, 24)
        );
        assert!(context.script.script.run_on);
        assert_eq!(
            battle_gfx_script_put_at_mark(&mut context, PART_ACTOR, &[0]),
            1
        );
        assert_eq!((context.ways.movers[0].x, context.ways.movers[0].y), (-20, 24));
        context.script.script.run_on = false;
        assert_eq!(
            battle_gfx_script_follow(&mut context, PART_SPRITES + 1, &[0, 10]),
            2
        );
        assert_eq!(context.figures.effect_sprites[1].leader, 0x41);
        assert_eq!(
            battle_gfx_script_follow(&mut context, PART_SPRITES + 1, &[0, 4]),
            2
        );
        assert_eq!(context.figures.effect_sprites[1].leader, 4);
        assert_eq!(
            battle_gfx_script_follow_nobody(&mut context, 0, &[0, 9]),
            2
        );
        assert_eq!(context.figures.effect_sprites[1].leader, LEADER_NONE);
        assert_eq!(
            battle_gfx_script_effect_point(&mut context, PART_ACTOR, &[0x3E, 0]),
            2
        );
        assert_eq!(context.script.action_show.points[1].x, -20);
        assert_eq!(
            battle_gfx_script_tie_effect_point(&mut context, PART_ACTOR, &[0x47, 4]),
            2
        );
        assert_eq!(context.script.action_show.point_ties[4], 5);
        assert_eq!(
            battle_gfx_script_tie_effect_point(&mut context, PART_ACTOR, &[0x82, 6]),
            2
        );
        assert_eq!(context.script.action_show.point_ties[1], 7);
    }
}
