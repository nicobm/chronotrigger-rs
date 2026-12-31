//! `scene_stars.c`: stars that fly past, each a sprite.

use crate::scene::{MOVING_OBJECT, SCENE_SPRITES, SceneState};
use crate::system::game::PlayTime;
use crate::system::window_wipe::{RandomState, system_random, system_random_word};
use crate::video::picture::{Picture, SCREEN_LINES, SCREEN_WIDTH, Sprite};
use crate::video::view::View;

const STARS: usize = 1024;
const STARS_MOST: usize = 8192;
const HALF_SCREEN: i32 = 128;
const DEPTHS: i32 = 0x80;
const STAR_TILE: u16 = 0x60;
const STAR_PALETTE: u8 = 1;
const STAR_SIDE: i32 = 8;
const NEAR_TILES: u32 = 8;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Star {
    across: i16,
    down: i16,
    depth: u8,
}

/// The star field of a scene.
#[derive(Clone, Debug, Default)]
pub struct SceneStars {
    stars: Vec<Star>,
    all_behind: bool,
    chance: u32,
}

impl SceneStars {
    fn more_chance(&mut self) -> u16 {
        self.chance = self.chance.wrapping_mul(1_103_515_245).wrapping_add(12345);
        (self.chance >> 16) as u16
    }

    fn star_somewhere(
        &mut self,
        number: usize,
        random: &mut RandomState,
        time: &PlayTime,
    ) -> Star {
        if number >= STARS {
            let across = self.more_chance() as i16;
            let down = self.more_chance() as i16;
            let depth = (self.more_chance() & (DEPTHS as u16 - 1)) as u8;
            Star {
                across,
                down,
                depth,
            }
        } else {
            Star {
                across: system_random_word(random, time) as i16,
                down: system_random_word(random, time) as i16,
                depth: system_random(random, time) & (DEPTHS as u8 - 1),
            }
        }
    }
}

fn seen_at(place: i16, half: i32, distance: i32) -> i32 {
    let size = (i32::from(place).abs() * half / HALF_SCREEN / distance) >> 1;
    if place < 0 { -size } else { size }
}

fn larger(view: &View) -> i32 {
    if view.margin > 0 { 2 } else { 1 }
}

fn half_wide(view: &View) -> i32 {
    (HALF_SCREEN + i32::from(view.margin)) * larger(view)
}

fn half_high(view: &View) -> i32 {
    let half = SCREEN_LINES as i32 / 2 + i32::from(view.margin_rows);
    half.max(HALF_SCREEN) * larger(view)
}

impl SceneState {
    /// `SceneStarsScatter`: gives all stars a place in space by chance.
    pub fn stars_scatter(&mut self, random: &mut RandomState, time: &PlayTime) {
        self.stars.all_behind = false;
        self.stars.stars = (0..STARS_MOST)
            .map(|i| self.stars.star_somewhere(i, random, time))
            .collect();
    }

    /// `SceneStarsBehind`: from now on all stars are behind what else there is.
    pub fn stars_behind(&mut self) {
        self.stars.all_behind = true;
    }

    /// `SceneStarsDraw`: where the stars are now, behind existing sprites.
    pub fn stars_draw(&mut self, view: &View, picture: &Picture) {
        let count = (half_wide(view) * larger(view)).clamp(0, STARS_MOST as i32) as usize;
        let mut sprites = Vec::with_capacity(count);
        for star in self.stars.stars.iter().take(count).copied() {
            let distance = i32::from(star.depth) + DEPTHS;
            let number = ((distance >> 3) & 15) as u32;
            let x = HALF_SCREEN + seen_at(star.across, half_wide(view), distance);
            let y = SCREEN_LINES as i32 / 2 + seen_at(star.down, half_high(view), distance);
            if view.margin > 0
                && (x <= -i32::from(view.margin) - STAR_SIDE
                    || x >= SCREEN_WIDTH as i32 + i32::from(view.margin)
                    || y <= picture.first_line(view) - STAR_SIDE
                    || y > picture.last_line(view))
            {
                continue;
            }
            sprites.push(Sprite {
                x: x as i16,
                y: y as i16,
                tile: STAR_TILE + number as u16,
                palette: STAR_PALETTE,
                priority: if !self.stars.all_behind && number < NEAR_TILES {
                    3
                } else {
                    0
                },
                ..Sprite::default()
            });
        }
        for sprite in sprites {
            self.sprite_add(sprite);
        }
    }

    /// `SceneStarsMove`: flies all stars on and draws them.
    pub fn stars_move(
        &mut self,
        view: &View,
        picture: &Picture,
        random: &mut RandomState,
        time: &PlayTime,
    ) {
        let depth_speed = self.objects[MOVING_OBJECT].of.words[0] as i8;
        let across_speed = self.objects[MOVING_OBJECT].of.words[1] as i8;
        let down_speed = self.objects[MOVING_OBJECT].of.words[2] as i8;
        let wide = half_wide(view);
        let high = half_high(view);
        for i in 0..STARS_MOST {
            let Some(star) = self.stars.stars.get(i).copied() else {
                break;
            };
            let mut star = star;
            let depth = i32::from(star.depth) + i32::from(depth_speed);
            if !(0..DEPTHS - 1).contains(&depth) {
                star = self.stars.star_somewhere(i, random, time);
            } else {
                star.depth = depth as u8;
            }
            star.across = (i32::from(star.across)
                + i32::from(across_speed) * 256 * HALF_SCREEN / wide) as i16;
            star.down = (i32::from(star.down)
                + i32::from(down_speed) * 256 * HALF_SCREEN / high) as i16;
            if let Some(slot) = self.stars.stars.get_mut(i) {
                *slot = star;
            }
        }
        self.stars_draw(view, picture);
    }
}

// Keep the sprite limit visible to the scene module's contract.
const _: usize = SCENE_SPRITES;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::system::game::PlayTime;
    use crate::system::window_wipe::RandomState;
    use crate::video::picture::Picture;
    use crate::video::view::View;

    #[test]
    fn scatter_then_draw_produces_the_visible_star_count() {
        let mut scene = SceneState::default();
        let mut random = RandomState::default();
        let time = PlayTime::default();
        let view = View::default();
        let mut picture = Picture::new();
        picture.wide = true;
        picture.tall = true;
        scene.stars_scatter(&mut random, &time);
        scene.stars_draw(&view, &picture);
        assert_eq!(scene.sprites.drawn_count, 128);
        assert!(scene.sprites.lists[0].iter().all(|sprite| {
            sprite.tile >= STAR_TILE && sprite.tile < STAR_TILE + 16 && sprite.palette == 1
        }));
        scene.stars_behind();
        scene.sprites_clear();
        scene.stars_draw(&view, &picture);
        assert!(scene.sprites.lists[0].iter().all(|sprite| sprite.priority == 0));
    }

    #[test]
    fn move_uses_the_moving_word_speeds_and_redraws() {
        let mut scene = SceneState::default();
        let mut random = RandomState::default();
        let time = PlayTime::default();
        let view = View::default();
        let picture = Picture::new();
        scene.stars_scatter(&mut random, &time);
        scene.objects[MOVING_OBJECT].of.words[0] = 1;
        scene.objects[MOVING_OBJECT].of.words[1] = 2;
        scene.stars_move(&view, &picture, &mut random, &time);
        assert_eq!(scene.sprites.drawn_count, 128);
        assert_eq!(scene.stars.stars.len(), STARS_MOST);
    }
}
