//! `scene_colours.c`: the scenes' colours and their runs.

use crate::data::tables::scenes::{FLIGHT_DAY_COLOURS, FUTURE_GOAL_COLOURS};
use crate::scene::numbers::scene_step_to;
use crate::scene::{
    COLOUR_FADES, ColourFade, ColourFadeKind, ColourFadeParts, ColourGoal, SHADES, SceneState,
};
use crate::video::picture::Picture;

/// `SceneCopyColours`: the colours of the scene become those shown.
pub fn copy_colours(screen: &[u16; 256], shown: &mut [u16; 256]) {
    *shown = *screen;
}

/// `SceneSendColours`: gives the picture all 256 colours.
pub fn send_colours(shown: &[u16; 256], picture: &mut Picture) {
    picture.colours = *shown;
}

/// `SceneSetLetterColors`: the three colours of the sprite letters and a
/// black background.
pub fn set_letter_colors(screen: &mut [u16; 256]) {
    const LETTERS_COLOUR: usize = 241;
    if let Some(slots) = screen.get_mut(LETTERS_COLOUR..LETTERS_COLOUR + 3) {
        slots[0] = 0x77BD;
        slots[1] = 0x4631;
        slots[2] = 0x1CE7;
    }
    if let Some(slot) = screen.get_mut(0) {
        *slot = 0;
    }
}

fn part_at(fade: &ColourFade, part: u32) -> u32 {
    let level = u32::from(fade.level);
    if fade.kind == ColourFadeKind::Dark {
        (part * level) >> 8
    } else {
        part + (((31 - part) * level) >> 8)
    }
}

fn show_run(fade: &ColourFade, screen: &[u16; 256], shown: &mut [u16; 256]) {
    for i in 0..usize::from(fade.count) {
        let at = (usize::from(fade.first) + i) & 0xFF;
        let Some(&colour) = screen.get(at) else {
            continue;
        };
        let colour = u32::from(colour);
        let red = part_at(fade, colour & 31);
        let green = part_at(fade, (colour >> 5) & 31);
        let blue = if fade.parts == ColourFadeParts::RedGreen {
            (colour >> 10) & 31
        } else {
            part_at(fade, (colour >> 10) & 31)
        };
        if let Some(slot) = shown.get_mut(at) {
            *slot = (red | (green << 5) | (blue << 10)) as u16;
        }
    }
}

fn step_run(fade: &mut ColourFade, screen: &[u16; 256], shown: &mut [u16; 256]) {
    let level = i32::from(fade.level)
        + if fade.level < fade.end {
            i32::from(fade.step)
        } else {
            -i32::from(fade.step)
        };
    let up = fade.level < fade.end;
    let plain = if fade.kind == ColourFadeKind::Dark {
        level > 0xFF
    } else {
        level < 0
    };
    let over = if up {
        level >= i32::from(fade.end)
    } else {
        level < i32::from(fade.end)
    };
    fade.level = if over { fade.end } else { level as u8 };
    if plain {
        for i in 0..usize::from(fade.count) {
            let at = (usize::from(fade.first) + i) & 0xFF;
            if let (Some(&source), Some(slot)) = (screen.get(at), shown.get_mut(at)) {
                *slot = source;
            }
        }
    } else {
        show_run(fade, screen, shown);
    }
    if over {
        fade.kind = ColourFadeKind::None;
    }
}

impl SceneState {
    /// `SceneNoColourFades`: no colour run is in effect.
    pub fn no_colour_fades(&mut self) {
        self.colour_fades = [ColourFade::default(); COLOUR_FADES];
        self.change_steps_left = 0;
    }

    /// `SceneRunSoundSystem`: one step of the self-fading colour runs.
    pub fn run_sound_system(&mut self, screen: &[u16; 256], shown: &mut [u16; 256]) {
        for fade in &mut self.colour_fades {
            fade.clock = fade.clock.wrapping_add(1);
            if fade.clock == fade.frames {
                fade.clock = 0;
                if fade.kind != ColourFadeKind::None {
                    step_run(fade, screen, shown);
                }
            }
        }
    }

    /// `SceneColoursChange`: toward another palette, 32 steps.
    pub fn colours_change(&mut self, goal: ColourGoal) {
        self.colours_change_to(goal as u8);
    }

    /// `SceneColoursChange` for a goal number beyond the named first
    /// `GOAL_LAND` (the later land colour sets).
    pub fn colours_change_to(&mut self, goal: u8) {
        self.change_goal = goal;
        self.change_steps_left = SHADES;
        self.change_mask = 0x0F;
    }

    /// `SceneColoursChangeSlowly`: the same at half the speed.
    pub fn colours_change_slowly(&mut self, goal: ColourGoal) {
        self.colours_change(goal);
        self.change_mask = 0x1F;
    }

    /// `SceneColoursApproach`: one shade nearer along the active change.
    pub fn colours_approach(
        &mut self,
        shown: &mut [u16; 256],
        future_goals: &[[u16; FUTURE_GOAL_COLOURS]],
        day_colours: &[[u16; FLIGHT_DAY_COLOURS]],
    ) {
        const PARTS: u32 = 3;
        const PART_BITS: u32 = 5;
        const PLANET_FIRST: usize = 32;
        const PLANET_END: usize = 224;
        const LAND_END: usize = 112;
        let land = self.change_goal >= ColourGoal::Land as u8;
        let goal: &[u16] = if land {
            let Some(goal) = day_colours
                .get(usize::from(self.change_goal - ColourGoal::Land as u8))
            else {
                return;
            };
            &goal[..]
        } else {
            let Some(goal) = future_goals.get(usize::from(self.change_goal)) else {
                return;
            };
            &goal[..]
        };
        if (self.frame & u16::from(self.change_mask)) != 0 || self.change_steps_left == 0 {
            return;
        }
        self.change_steps_left -= 1;
        let first = if land { 0 } else { PLANET_FIRST };
        let end = if land { LAND_END } else { PLANET_END };
        for at in first..end {
            let Some(&goal_colour) = goal.get(at) else {
                continue;
            };
            let Some(&current) = shown.get(at) else {
                continue;
            };
            let mut colour = 0u32;
            for part in 0..PARTS {
                let shift = part * PART_BITS;
                let mut shade = ((u32::from(current) >> shift) & 31) as i16;
                let goal_shade = ((u32::from(goal_colour) >> shift) & 31) as i16;
                scene_step_to(&mut shade, goal_shade);
                colour |= (shade as u32) << shift;
            }
            if let Some(slot) = shown.get_mut(at) {
                *slot = colour as u16;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scene::{ColourFadeParts, ColourGoal};

    #[test]
    fn copy_and_send_colours_move_all_256_entries() {
        let mut screen = [0u16; 256];
        screen[3] = 0x1234;
        let mut shown = [0u16; 256];
        copy_colours(&screen, &mut shown);
        assert_eq!(shown[3], 0x1234);
        let mut picture = Picture::new();
        send_colours(&shown, &mut picture);
        assert_eq!(picture.colours[3], 0x1234);
        set_letter_colors(&mut screen);
        assert_eq!(screen[241], 0x77BD);
        assert_eq!(screen[0], 0);
    }

    #[test]
    fn dark_fade_and_red_green_leave_blue() {
        let mut scene = SceneState::default();
        let mut screen = [0u16; 256];
        screen[1] = 0x7FFF;
        let mut shown = [0x7FFFu16; 256];
        scene.colour_fades[0] = ColourFade {
            kind: ColourFadeKind::Dark,
            first: 1,
            count: 1,
            step: 128,
            clock: 0,
            frames: 1,
            parts: ColourFadeParts::All,
            level: 0,
            end: 255,
        };
        scene.run_sound_system(&screen, &mut shown);
        assert_eq!(shown[1], 0x3DEF);
        assert_ne!(shown[1], screen[1]);
        let mut fade = ColourFade {
            kind: ColourFadeKind::Dark,
            first: 1,
            count: 1,
            step: 128,
            clock: 0,
            frames: 1,
            parts: ColourFadeParts::RedGreen,
            level: 0,
            end: 255,
        };
        let mut out = [0u16; 256];
        step_run(&mut fade, &screen, &mut out);
        assert_eq!(out[1] >> 10, (screen[1] >> 10) & 31);
    }

    #[test]
    fn colours_approach_moves_one_shade_at_a_time() {
        let mut scene = SceneState {
            change_goal: ColourGoal::FutureDark as u8,
            change_steps_left: 32,
            change_mask: 0x0F,
            frame: 0,
            ..SceneState::default()
        };
        let mut shown = [0u16; 256];
        let mut future_goals = [[0u16; FUTURE_GOAL_COLOURS]; 2];
        future_goals[0][32] = 0x001F;
        let day = [[0u16; FLIGHT_DAY_COLOURS]; 3];
        scene.colours_approach(&mut shown, &future_goals, &day);
        assert_eq!(shown[32], 0x0001);
        assert_eq!(scene.change_steps_left, 31);
        scene.frame = 1;
        scene.colours_approach(&mut shown, &future_goals, &day);
        assert_eq!(shown[32], 0x0001);
    }
}
