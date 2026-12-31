//! `scene_touch.c`: what the touch controls have to know of the scenes.

use crate::input::touch_game::{
    TouchGame, TouchLayout, TouchSpot, spot_bit,
};
use crate::scene::race::RaceStep;
use crate::scene::{SCENE_MASK, SCENE_RACE, SCENE_RACE_OTHER, SceneState};
use crate::system::game::Game;
use crate::video::picture::Picture;
use crate::video::view::View;

const GAUGES_LINE: i32 = 0xC0;

fn say_race(scene: &SceneState, game: &Game, view: &View, picture: &Picture) -> TouchGame {
    let mut say = TouchGame {
        layout: TouchLayout::Race,
        leader: game.march.first().copied().unwrap_or(0) & 7,
        free_to: (GAUGES_LINE + picture.rows_below(view)) as i16,
        ..TouchGame::default()
    };
    if scene.race.boosts != 0 && scene.race.boost_wait == 0 {
        say.spots |= spot_bit(TouchSpot::Boost);
    }
    if scene.race.view_moves {
        say.spots |= spot_bit(TouchSpot::Nearer) | spot_bit(TouchSpot::Farther);
        if scene.race.other_form {
            say.spots |= spot_bit(TouchSpot::TurnLeft) | spot_bit(TouchSpot::TurnRight);
        }
    }
    say
}

impl SceneState {
    /// `SceneTouchGame`: the touch layout and spots for the current scene.
    pub fn touch_game(&self, game: &Game, view: &View, picture: &Picture) -> TouchGame {
        let scene = (self.number & SCENE_MASK) as u8;
        if (scene == SCENE_RACE || scene == SCENE_RACE_OTHER)
            && !self.race.watched
            && !self.race.lost
            && self.race.step_kind() == Some(RaceStep::Runs)
        {
            return say_race(self, game, view, picture);
        }
        TouchGame {
            layout: TouchLayout::Watch,
            leader: game.march.first().copied().unwrap_or(0) & 7,
            ..TouchGame::default()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::input::touch_game::TouchSpot;
    use crate::video::picture::Picture;
    use crate::video::view::View;

    #[test]
    fn watched_or_finished_races_use_the_watch_layout() {
        let mut scene = SceneState::default();
        let game = Game::default();
        let view = View::default();
        let picture = Picture::new();
        scene.number = u16::from(crate::scene::SCENE_STAFF_PAGES);
        let game_view = scene.touch_game(&game, &view, &picture);
        assert_eq!(game_view.layout, TouchLayout::Watch);
        scene.number = 0;
        scene.race.watched = false;
        scene.race.lost = false;
        scene.race.step = RaceStep::Runs as u8;
        scene.race.boosts = 1;
        scene.race.boost_wait = 0;
        scene.race.view_moves = true;
        scene.race.other_form = true;
        let race = scene.touch_game(&game, &view, &picture);
        assert_eq!(race.layout, TouchLayout::Race);
        assert!(race.spots & spot_bit(TouchSpot::Boost) != 0);
        assert!(race.spots & spot_bit(TouchSpot::Nearer) != 0);
        assert!(race.spots & spot_bit(TouchSpot::Farther) != 0);
        assert!(race.spots & spot_bit(TouchSpot::TurnLeft) != 0);
        scene.race.lost = true;
        assert_eq!(
            scene.touch_game(&game, &view, &picture).layout,
            TouchLayout::Watch
        );
    }
}
