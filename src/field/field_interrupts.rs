//! `field_interrupts.c`: the work of each frame on the map: pads, moving tiles
//! and the picture.

use crate::field::choice_pointer::field_choice_show;
use crate::field::field_video::FieldVideo;
use crate::field::{
    party_object, FieldState, CHOICE_NONE, DIALOGUE_NONE, PARTY_IS_THERE, PARTY_STAYS,
};
use crate::field::object_ahead::{object_column, object_row};
use crate::input::pads::{Buttons, PadButtons, BUTTONS_ALL};
use crate::system::game::{play_time_goes_on, Game};
use crate::video::picture::{Picture, VideoResources};

const FULL_BRIGHTNESS: u8 = 15;

/// The button reading and the picture work that the field's frame calls.
pub trait FieldInterruptsHost {
    fn menu_read_pad(&mut self);
    fn field_move_tiles(&mut self);
    fn show(&mut self);
    fn system_frame_work_field(&mut self);
    fn field_find_record(&mut self);
    fn window_load_frame_tiles(&mut self);
    fn window_load_pointer_tiles(&mut self);
    fn event_load_script(&mut self);
}

/// What the field's frame work remembers from one frame to the next.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FieldInterruptsState {
    pub bare_before: Buttons,
    pub tiles_rest: bool,
}

/// `FieldFrameWork`: a frame's work on the map.
#[allow(clippy::too_many_arguments)]
pub fn field_frame_work(
    intr: &mut FieldInterruptsState,
    state: &mut FieldState,
    game: &mut Game,
    play_time_stopped: bool,
    buttons: &PadButtons,
    video: &FieldVideo,
    resources: &mut VideoResources,
    host: &mut dyn FieldInterruptsHost,
) {
    host.menu_read_pad();
    state.pad_pressed = buttons.bare & !intr.bare_before;
    intr.bare_before = buttons.bare;
    play_time_goes_on(game, play_time_stopped);
    field_choice_show(&state.dialogue, video, resources);
    intr.tiles_rest = !intr.tiles_rest;
    if !intr.tiles_rest {
        host.field_move_tiles();
    }
    host.show();
}

/// `FieldTakeScreen`: gives the field the screen.
pub fn field_take_screen(
    intr: &mut FieldInterruptsState,
    state: &mut FieldState,
    video: &FieldVideo,
    picture: &mut Picture,
    host: &mut dyn FieldInterruptsHost,
) {
    host.system_frame_work_field();
    intr.bare_before = BUTTONS_ALL;
    state.pad_pressed = 0;
    crate::field::field_video::field_picture_start(video, picture);
    host.show();
}

/// `FieldMayQuickSave`: whether the party stands free on the map.
#[must_use]
pub fn field_may_quick_save(state: &FieldState) -> bool {
    use crate::field::event_movies::WAY_NONE;
    state.field_party.player_control
        && party_object(state, 0).is_some()
        && !state.menu_forbidden
        && !state.dialogue.is_open()
        && state.dialogue.step == DIALOGUE_NONE
        && state.dialogue.choice == CHOICE_NONE
        && state.field_leaves.way == WAY_NONE
        && !state.field_requests.battle
        && !state.field_requests.leave
        && !state.field_requests.menu
        && !state.brightness_fade.goes_on
        && state.field_screen.brightness == FULL_BRIGHTNESS
        && state.field_effect.number == 0
        && (state.field_party.gathering == PARTY_STAYS
            || state.field_party.gathering == PARTY_IS_THERE)
}

/// `FieldQuickNote`: notes the leader's place for a quick save.
pub fn field_quick_note(game: &mut Game, state: &FieldState) {
    let Some(leader) = party_object(state, 0).and_then(|index| state.field_objects.get(index)) else {
        return;
    };
    game.arrival = crate::system::game::Arrival {
        place: game.arrival.place,
        x: object_column(leader),
        y: object_row(leader),
        facing: leader.facing,
    };
}

/// `FieldLanguageChanged`: loads the language's data anew.
pub fn field_language_changed(
    state: &mut FieldState,
    host: &mut dyn FieldInterruptsHost,
) {
    host.field_find_record();
    host.window_load_frame_tiles();
    host.window_load_pointer_tiles();
    host.event_load_script();
    if state.dialogue.step != DIALOGUE_NONE {
        crate::field::dialogue_window::field_dialogue_again(state);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::field::field_video::FieldVideo;
    use crate::field::{FieldObject, FieldState, MapLayer};
    use crate::field::event_movies::WAY_NONE;
    use crate::input::pads::PadButtons;
    use crate::system::game::Game;
    use crate::video::picture::{Picture, VideoResources};

    struct Host {
        calls: Vec<&'static str>,
    }
    impl FieldInterruptsHost for Host {
        fn menu_read_pad(&mut self) {
            self.calls.push("pad");
        }
        fn field_move_tiles(&mut self) {
            self.calls.push("tiles");
        }
        fn show(&mut self) {
            self.calls.push("show");
        }
        fn system_frame_work_field(&mut self) {
            self.calls.push("frame_work");
        }
        fn field_find_record(&mut self) {
            self.calls.push("record");
        }
        fn window_load_frame_tiles(&mut self) {
            self.calls.push("frame_tiles");
        }
        fn window_load_pointer_tiles(&mut self) {
            self.calls.push("pointer_tiles");
        }
        fn event_load_script(&mut self) {
            self.calls.push("script");
        }
    }

    #[test]
    fn frame_work_take_screen_quick_save_note_and_language_work() {
        let mut resources = VideoResources::new();
        let video = FieldVideo::new(&mut resources);
        let mut picture = Picture::new();
        let mut state = FieldState::default();
        let mut intr = FieldInterruptsState::default();
        let mut game = Game::default();
        let buttons = PadButtons {
            bare: 0x00FF,
            ..PadButtons::default()
        };
        let mut host = Host { calls: Vec::new() };
        field_frame_work(
            &mut intr,
            &mut state,
            &mut game,
            false,
            &buttons,
            &video,
            &mut resources,
            &mut host,
        );
        assert_eq!(state.pad_pressed, 0x00FF);
        assert_eq!(intr.bare_before, 0x00FF);
        assert!(intr.tiles_rest);
        assert_eq!(game.time.frames, 1);
        assert_eq!(host.calls, vec!["pad", "show"]);
        let buttons2 = PadButtons {
            bare: 0x0100,
            ..PadButtons::default()
        };
        host.calls.clear();
        field_frame_work(
            &mut intr,
            &mut state,
            &mut game,
            true,
            &buttons2,
            &video,
            &mut resources,
            &mut host,
        );
        assert_eq!(state.pad_pressed, 0x0100);
        assert!(!intr.tiles_rest);
        assert_eq!(host.calls, vec!["pad", "tiles", "show"]);
        host.calls.clear();
        field_take_screen(&mut intr, &mut state, &video, &mut picture, &mut host);
        assert_eq!(intr.bare_before, BUTTONS_ALL);
        assert_eq!(state.pad_pressed, 0);
        assert!(picture.wide && picture.tall);
        assert_eq!(host.calls, vec!["frame_work", "show"]);
        state.field_party.player_control = true;
        state.field_party.members = [0, crate::field::NO_OBJECT, crate::field::NO_OBJECT];
        state.field_screen.brightness = 15;
        state.field_effect.number = 0;
        state.field_leaves.way = WAY_NONE;
        state.field_party.gathering = PARTY_STAYS;
        assert!(field_may_quick_save(&state));
        state.menu_forbidden = true;
        assert!(!field_may_quick_save(&state));
        state.menu_forbidden = false;
        state.field_party.gathering = 2;
        assert!(!field_may_quick_save(&state));
        state.field_party.gathering = PARTY_IS_THERE;
        assert!(field_may_quick_save(&state));
        state.field_objects[0] = FieldObject {
            x: 0x0300,
            y: 0x0400,
            facing: 2,
            ..FieldObject::default()
        };
        game.arrival.place = 0x123;
        field_quick_note(&mut game, &state);
        assert_eq!(game.arrival.place, 0x123);
        assert_eq!(game.arrival.x, 3);
        assert_eq!(game.arrival.y, 4);
        assert_eq!(game.arrival.facing, 2);
        state.dialogue.step = 5;
        host.calls.clear();
        field_language_changed(&mut state, &mut host);
        assert_eq!(
            host.calls,
            vec![
                "record",
                "frame_tiles",
                "pointer_tiles",
                "script"
            ]
        );
        assert_eq!(state.dialogue.step, crate::field::DIALOGUE_OPENS);
        let _ = MapLayer::default;
    }
}
