//! `scene_numbers.c`: the scenes' arithmetic.

use crate::data::tables::scenes::{HALF_TURN, QUARTER_TURN, TURN};

/// `SceneSine`: the sine of an angle, times 255.
#[must_use]
pub fn scene_sine(sines: &[u8], angle: i32) -> i16 {
    let at = (angle as u32) & (TURN as u32 - 1);
    let size = i16::from(sines.get(at as usize).copied().unwrap_or(0));
    if (at as usize) < HALF_TURN {
        -size
    } else {
        size
    }
}

/// `SceneCosine`: the cosine of an angle, times 255.
#[must_use]
pub fn scene_cosine(sines: &[u8], angle: i32) -> i16 {
    scene_sine(sines, angle.wrapping_add(QUARTER_TURN as i32))
}

/// `SceneDivide`: a quotient without sign; by 0, the largest 16-bit value.
#[must_use]
pub fn scene_divide(number: u32, by: u32) -> u32 {
    number.checked_div(by).unwrap_or(0xFFFF)
}

/// `SceneSquareRoot`: largest n with n * (n + 1) not above the number.
#[must_use]
pub fn scene_square_root(number: u32) -> u16 {
    let mut root = 0u32;
    while let Some(next) = root.checked_add(1) {
        let Some(step) = next
            .checked_mul(next)
            .and_then(|square| square.checked_add(next))
        else {
            break;
        };
        if step <= number {
            root = next;
        } else {
            break;
        }
    }
    root.min(u32::from(u16::MAX)) as u16
}

/// `SceneStepTo`: a number a step nearer to another; true when it is there.
pub fn scene_step_to(number: &mut i16, goal: i16) -> bool {
    if *number != goal {
        *number = number.wrapping_add(if *number < goal { 1 } else { -1 });
    }
    *number == goal
}

#[cfg(test)]
mod tests {
    use super::*;

    fn table() -> Vec<u8> {
        (0..TURN).map(|n| (n % 256) as u8).collect()
    }

    #[test]
    fn sine_and_cosine_follow_the_sign_half() {
        let sines = table();
        assert_eq!(scene_sine(&sines, 0), 0);
        assert_eq!(scene_sine(&sines, 1), -1);
        assert_eq!(scene_sine(&sines, HALF_TURN as i32 + 1), 1);
        assert_eq!(scene_cosine(&sines, 0), -scene_sine(&sines, QUARTER_TURN as i32));
    }

    #[test]
    fn divide_and_root_edge_cases_match_the_original() {
        assert_eq!(scene_divide(10, 0), 0xFFFF);
        assert_eq!(scene_divide(10, 3), 3);
        assert_eq!(scene_square_root(0), 0);
        assert_eq!(scene_square_root(1), 0);
        assert_eq!(scene_square_root(2), 1);
        assert_eq!(scene_square_root(6), 2);
        assert_eq!(scene_square_root(7), 2);
        assert_eq!(scene_square_root(12), 3);
        assert_eq!(scene_square_root(u32::MAX), 65535);
    }

    #[test]
    fn step_to_moves_one_and_reports_arrival() {
        let mut value = -1i16;
        assert!(!scene_step_to(&mut value, 1));
        assert_eq!(value, 0);
        assert!(scene_step_to(&mut value, 0));
        assert_eq!(value, 0);
        let mut value = 3i16;
        assert!(!scene_step_to(&mut value, -1));
        assert_eq!(value, 2);
    }
}
