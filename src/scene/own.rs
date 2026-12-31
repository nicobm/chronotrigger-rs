//! `scene_own.c`: numbers of single scenes that their scripts change.

use crate::data::tables::scenes::SceneNumber;
use crate::scene::{SCENE_MASK, SceneState};

impl SceneState {
    fn set_work(&mut self, value: i16) {
        if (self.number & SCENE_MASK) == 5 {
            self.whirl.frames_left = value as u8;
        } else {
            self.craft.sway = value as u16;
        }
    }

    /// `SceneOwnNumber`: sets a number in its scene's own state.
    pub fn own_number(&mut self, number: SceneNumber, value: i16) {
        match number {
            SceneNumber::LightsStay => self.future_is_dark = value != 0,
            SceneNumber::MosaicFrames => self.whirl.step_frames = value as u8,
            SceneNumber::Work => self.set_work(value),
            SceneNumber::WhirlMoves => self.whirl.moves = value != 0,
            SceneNumber::Mosaic => self.whirl.mosaic = value as u8,
            SceneNumber::NamesPlace => {
                self.flight.names_place_column = value as u8;
                self.flight.names_place_line = (value >> 8) as u8;
            }
            SceneNumber::Sway => self.flight.sway = value as u8,
            SceneNumber::Leaving => self.title.closes = value != 0,
            SceneNumber::LateLineFrames => self.title.late_line_frames = value,
            SceneNumber::LargeFlyer => self.flight.large = value != 0,
            SceneNumber::NamesPause => self.flight.names_pause = value as u16,
            SceneNumber::NamesTime => self.flight.names_time = value as u16,
            SceneNumber::NamesFramesLeft => self.flight.names_frames_left = value as u16,
            SceneNumber::NamesToCome => self.flight.names_to_come = value as u16,
            SceneNumber::CompanionsLeave => self.flight.fireworks_end = value != 0,
            SceneNumber::ReadyPicture => self.flight.ready = value as u8,
            SceneNumber::Lines => self.flight.lines = value as u8,
            SceneNumber::ColoursFirst => self.colour_fades[0].first = value as u8,
            SceneNumber::ColoursSpeed => self.colour_fades[0].step = value as u8,
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::tables::scenes::SceneNumber;

    #[test]
    fn own_numbers_reach_the_right_scene_state() {
        let mut scene = SceneState::default();
        scene.own_number(SceneNumber::LightsStay, 1);
        assert!(scene.future_is_dark);
        scene.own_number(SceneNumber::NamesPlace, 0x0307);
        assert_eq!(scene.flight.names_place_column, 7);
        assert_eq!(scene.flight.names_place_line, 3);
        scene.own_number(SceneNumber::Leaving, -1);
        assert!(scene.title.closes);
        scene.own_number(SceneNumber::ColoursFirst, 5);
        assert_eq!(scene.colour_fades[0].first, 5);
        scene.number = 5;
        scene.own_number(SceneNumber::Work, 9);
        assert_eq!(scene.whirl.frames_left, 9);
        scene.number = 6;
        scene.own_number(SceneNumber::Work, 9);
        assert_eq!(scene.craft.sway, 9);
    }
}
