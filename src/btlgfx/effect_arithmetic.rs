//! `effect_arithmetic.c`: sines, cosines and turning a point in space for
//! the battle's whole-screen effects.

use crate::btlgfx::numbers::{shape_cosine, shape_sine};
use crate::btlgfx::ways::{HALF_TURN, QUARTER_TURN};

/// `SpacePoint`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SpacePoint {
    pub x: f32,
    pub y: f32,
    pub depth: f32,
}

/// `BattleGfxEffectSineTimes`: the battle sine table times a signed size.
#[must_use]
pub fn battle_gfx_effect_sine_times(battle_sines: &[u8], angle: u8, size: u8) -> i8 {
    let table = i32::from(battle_sines.get(usize::from(angle)).copied().unwrap_or(0));
    let signed = size as i8;
    let plain = (table * i32::from(signed.unsigned_abs())) >> 8;
    let negative = (angle >= HALF_TURN) != (signed < 0);
    (if negative { -plain } else { plain }) as i8
}

/// `BattleGfxEffectCosineTimes`: a quarter turn on.
#[must_use]
pub fn battle_gfx_effect_cosine_times(battle_sines: &[u8], angle: u8, size: u8) -> i8 {
    battle_gfx_effect_sine_times(battle_sines, angle.wrapping_add(QUARTER_TURN), size)
}

/// `BattleGfxTurnPoint`: turns a point about the three axes.
#[must_use]
pub fn battle_gfx_turn_point(point: SpacePoint, turns: [u8; 3]) -> SpacePoint {
    let sine = shape_sine(turns[1]);
    let cosine = shape_cosine(turns[1]);
    let turned = SpacePoint {
        x: cosine * point.x + sine * point.depth,
        y: point.y,
        depth: cosine * point.depth - sine * point.x,
    };
    let before = turned;
    let sine = shape_sine(turns[0]);
    let cosine = shape_cosine(turns[0]);
    let turned = SpacePoint {
        x: before.x,
        y: cosine * before.y - sine * before.depth,
        depth: cosine * before.depth + sine * before.y,
    };
    let before = turned;
    let sine = shape_sine(turns[2]);
    let cosine = shape_cosine(turns[2]);
    SpacePoint {
        x: cosine * before.x - sine * before.y,
        y: cosine * before.y + sine * before.x,
        depth: before.depth,
    }
}

/// `BattleGfxHalfSine`: half a sine times a distance.
#[must_use]
pub fn battle_gfx_half_sine(angle: u8, distance: f32) -> f32 {
    shape_sine(angle) * distance / 2.0
}

/// `BattleGfxSqueezedSine`: half a sine made smaller by another angle's
/// absolute sine.
#[must_use]
pub fn battle_gfx_squeezed_sine(angle: u8, distance: f32, squeeze: u8) -> f32 {
    battle_gfx_half_sine(angle, distance) * shape_sine(squeeze).abs()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn table_sines_and_cosines_respect_signs() {
        let mut sines = vec![0u8; 256];
        sines[16] = 16;
        sines[128 + 16] = 16;
        sines[80] = 32;
        assert_eq!(battle_gfx_effect_sine_times(&sines, 0, 255), 0);
        assert_eq!(battle_gfx_effect_sine_times(&sines, 16, 128), -8);
        assert_eq!(battle_gfx_effect_sine_times(&sines, 128 + 16, 128), 8);
        assert_eq!(battle_gfx_effect_sine_times(&sines, 16, 64), 4);
        assert_eq!(battle_gfx_effect_sine_times(&sines, 128 + 16, 64), -4);
        assert_eq!(battle_gfx_effect_cosine_times(&sines, 16, 64), 8);
    }

    #[test]
    fn turning_and_half_sines_move_points() {
        let point = SpacePoint {
            x: 1.0,
            y: 2.0,
            depth: 3.0,
        };
        let same = battle_gfx_turn_point(point, [0, 0, 0]);
        assert!((same.x - 1.0).abs() < 1e-5);
        assert!((same.y - 2.0).abs() < 1e-5);
        assert!((same.depth - 3.0).abs() < 1e-5);
        let turned = battle_gfx_turn_point(point, [64, 0, 0]);
        assert!((turned.y + 3.0).abs() < 1e-4);
        assert!((turned.depth - 2.0).abs() < 1e-4);
        assert!((battle_gfx_half_sine(64, 10.0) - 5.0).abs() < 1e-4);
        assert!(
            (battle_gfx_squeezed_sine(64, 10.0, 0)
                - battle_gfx_half_sine(64, 10.0) * 0.0)
                .abs()
                < 1e-6
        );
        assert!((battle_gfx_squeezed_sine(64, 10.0, 64) - 5.0).abs() < 1e-4);
    }
}
