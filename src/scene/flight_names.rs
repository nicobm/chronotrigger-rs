//! `flight_names.c`: the names shown over the ending flight and their
//! colour fades.

use crate::data::tables::scenes::SceneCoreTables;
use crate::scene::{
    ColourFade, ColourFadeKind, ColourFadeParts, FLIGHT_LETTERS_TILE, SceneState,
};

const FULL_LIGHT: u8 = 15;
const NAMES_PALETTE: u8 = 7;

fn fade_names(scene: &mut SceneState, in_: bool) {
    scene.colour_fades[0] = ColourFade {
        kind: ColourFadeKind::Dark,
        first: 0xF0,
        count: 4,
        step: 8,
        clock: 0,
        frames: 1,
        parts: ColourFadeParts::All,
        level: if in_ { 0 } else { 0xFF },
        end: if in_ { 0xFF } else { 0 },
    };
}

impl SceneState {
    /// `SceneNamesSetPlace`: where the next names begin.
    pub fn names_set_place(&mut self) {
        self.flight.names_column = self.flight.names_place_column;
        self.flight.names_line = self.flight.names_place_line;
    }

    /// `SceneNamesStep`: shows the names one after the other.
    pub fn names_step(&mut self, flight_names: &[u8], tables: &SceneCoreTables) {
        const FADES_BEFORE_END: u16 = 0x20;
        if self.flight.names_to_come == 0 {
            return;
        }
        if !self.flight.names_show {
            self.flight.names_frames_left = self.flight.names_frames_left.wrapping_sub(1);
            if self.flight.names_frames_left == 0 {
                self.flight.names_frames_left = self.flight.names_time;
                self.flight.names_show = true;
                fade_names(self, true);
            }
            return;
        }
        let start = usize::from(self.flight.names_at).min(flight_names.len());
        let mut column = self.flight.names_column;
        let mut line = self.flight.names_line;
        let used = self.text_draw(
            &flight_names[start..],
            &mut column,
            &mut line,
            FLIGHT_LETTERS_TILE,
            NAMES_PALETTE,
            tables,
        );
        self.flight.names_column = column;
        self.flight.names_line = line;
        if self.light != FULL_LIGHT {
            return;
        }
        self.flight.names_frames_left = self.flight.names_frames_left.wrapping_sub(1);
        if self.flight.names_frames_left == 0 {
            self.flight.names_to_come = self.flight.names_to_come.saturating_sub(1);
            self.flight.names_show = false;
            self.flight.names_frames_left = self.flight.names_pause;
            self.flight.names_at = self.flight.names_at.saturating_add(used as u16);
            if usize::from(self.flight.names_at) >= flight_names.len() {
                self.end_task();
            }
        } else if self.flight.names_frames_left == FADES_BEFORE_END {
            fade_names(self, false);
        }
    }

    /// `SceneFlightFadeText`: the last words come up out of the dark.
    pub fn flight_fade_text(&mut self) {
        self.colour_fades[0] = ColourFade {
            kind: ColourFadeKind::Dark,
            first: 0xE1,
            count: 15,
            step: 1,
            clock: 0,
            frames: 1,
            parts: ColourFadeParts::All,
            level: 0,
            end: 0xFF,
        };
    }

    /// `SceneRollFadePicture`: the last words over the stars come out of white.
    pub fn roll_fade_picture(&mut self) {
        self.colour_fades[0] = ColourFade {
            kind: ColourFadeKind::Light,
            first: 0x11,
            count: 15,
            step: 1,
            clock: 0,
            frames: 1,
            parts: ColourFadeParts::All,
            level: 0xE0,
            end: 0,
        };
    }

    /// `SceneFlightFadeGround`: first half of the ground's colours out of dark.
    pub fn flight_fade_ground(&mut self) {
        self.colour_fades[1] = ColourFade {
            kind: ColourFadeKind::Dark,
            first: 1,
            count: 0x40,
            step: 1,
            clock: 0,
            frames: 2,
            parts: ColourFadeParts::All,
            level: 0,
            end: 0xFF,
        };
    }

    /// `SceneFlightFadeGroundRest`: the second half.
    pub fn flight_fade_ground_rest(&mut self) {
        self.colour_fades[2] = ColourFade {
            kind: ColourFadeKind::Dark,
            first: 0x41,
            count: 0x3F,
            step: 1,
            clock: 0,
            frames: 2,
            parts: ColourFadeParts::All,
            level: 0,
            end: 0xFF,
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::tables::enums::SceneRoutine;
    use crate::data::tables::scenes::{
        SceneCommand, SceneCoreTables, ScenePart, SCENE_DIGITS, SCENE_SCRIPTS, TURN,
    };
    use crate::scene::{COLOUR_FADES, FRAME_TASKS, SceneTasks};

    fn tables() -> SceneCoreTables {
        SceneCoreTables {
            scene_scripts: Vec::<SceneCommand>::new(),
            scene_script_starts: vec![0; SCENE_SCRIPTS],
            scene_sines: vec![0; TURN],
            scene_letter_widths: vec![9; 32],
            scene_letter_tiles: (0..32).map(|n| n as u8).collect(),
            scene_digits: vec![ScenePart::default(); SCENE_DIGITS],
        }
    }

    #[test]
    fn names_fade_in_draw_and_advance_to_the_end() {
        let mut scene = SceneState {
            light: 15,
            tasks: SceneTasks {
                frame: [Some(SceneRoutine::NamesStep); FRAME_TASKS],
                ..SceneTasks::default()
            },
            ..SceneState::default()
        };
        scene.flight.names_to_come = 1;
        scene.flight.names_frames_left = 1;
        scene.flight.names_time = 2;
        scene.flight.names_pause = 1;
        let names = b"AB\x40";
        scene.names_step(names, &tables());
        assert!(scene.flight.names_show);
        assert_eq!(scene.colour_fades[0].kind, ColourFadeKind::Dark);
        assert_eq!(scene.colour_fades[0].level, 0);
        scene.names_step(names, &tables());
        assert_eq!(scene.sprites.drawn_count, 2);
        scene.names_step(names, &tables());
        assert_eq!(scene.flight.names_to_come, 0);
        assert!(!scene.flight.names_show);
        assert_eq!(scene.flight.names_at, 3);
        assert_eq!(scene.tasks.frame[0], None);
    }

    #[test]
    fn fade_helpers_set_the_reference_steps() {
        let mut scene = SceneState::default();
        scene.names_set_place();
        scene.flight_fade_text();
        assert_eq!(scene.colour_fades[0].first, 0xE1);
        assert_eq!(scene.colour_fades[0].end, 0xFF);
        scene.roll_fade_picture();
        assert_eq!(scene.colour_fades[0].kind, ColourFadeKind::Light);
        assert_eq!(scene.colour_fades[0].level, 0xE0);
        scene.flight_fade_ground();
        scene.flight_fade_ground_rest();
        assert_eq!(scene.colour_fades[1].count, 0x40);
        assert_eq!(scene.colour_fades[2].first, 0x41);
        assert_eq!(COLOUR_FADES, 3);
    }
}
