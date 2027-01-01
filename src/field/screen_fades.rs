//! `screen_fades.c`: the whole picture's brightness fade and tint fade.

use crate::field::{FieldScreen, ScreenFade};

fn step_is_due(fade: &mut ScreenFade) -> bool {
    if fade.left != 0 {
        fade.left = fade.left.wrapping_sub(1);
        return false;
    }
    fade.left = fade.frames;
    true
}

/// `FieldFadeBrightness`: moves the picture's brightness a step toward its
/// goal. The fade is over when it is there, or at 0.
pub fn field_fade_brightness(screen: &mut FieldScreen, fade: &mut ScreenFade) {
    if screen.brightness != fade.goal {
        if !step_is_due(fade) {
            return;
        }
        if screen.brightness < fade.goal {
            screen.brightness = screen.brightness.wrapping_add(1);
            return;
        }
        screen.brightness = screen.brightness.wrapping_sub(1);
        if screen.brightness != 0 {
            return;
        }
    }
    fade.goes_on = false;
}

/// `FieldFadeColour`: moves the tint's strength a step toward its goal.
pub fn field_fade_colour(screen: &mut FieldScreen, fade: &mut ScreenFade) {
    if screen.tint.strength == fade.goal {
        fade.goes_on = false;
        return;
    }
    if step_is_due(fade) {
        if screen.tint.strength < fade.goal {
            screen.tint.strength = screen.tint.strength.wrapping_add(1);
        } else {
            screen.tint.strength = screen.tint.strength.wrapping_sub(1);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn brightness_and_tint_fades_step_toward_goals_and_stop() {
        let mut screen = FieldScreen {
            brightness: 2,
            ..FieldScreen::default()
        };
        let mut fade = ScreenFade {
            goes_on: true,
            goal: 4,
            frames: 1,
            left: 0,
        };
        field_fade_brightness(&mut screen, &mut fade);
        assert_eq!(screen.brightness, 3);
        assert_eq!(fade.left, 1);
        field_fade_brightness(&mut screen, &mut fade);
        assert_eq!(screen.brightness, 3);
        assert_eq!(fade.left, 0);
        field_fade_brightness(&mut screen, &mut fade);
        assert_eq!(screen.brightness, 4);
        field_fade_brightness(&mut screen, &mut fade);
        assert!(!fade.goes_on);
        screen.brightness = 1;
        fade.goal = 0;
        fade.left = 0;
        field_fade_brightness(&mut screen, &mut fade);
        assert_eq!(screen.brightness, 0);
        assert!(!fade.goes_on);

        screen.tint.strength = 0;
        let mut tint = ScreenFade {
            goes_on: true,
            goal: 2,
            frames: 0,
            left: 0,
        };
        field_fade_colour(&mut screen, &mut tint);
        assert_eq!(screen.tint.strength, 1);
        field_fade_colour(&mut screen, &mut tint);
        assert_eq!(screen.tint.strength, 2);
        field_fade_colour(&mut screen, &mut tint);
        assert!(!tint.goes_on);
    }
}
