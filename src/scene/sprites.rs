//! `scene_sprites.c`: the sprite list a scene draws anew each frame.

use crate::data::tables::scenes::{SceneCoreTables, ScenePart};
use crate::scene::{SCENE_SPRITES, SceneState};
use crate::video::picture::{Picture, SPRITES, Sprite};

pub const TEXT_PLACE: u8 = 0x00;
pub const TEXT_SPACE: u8 = 0x20;
pub const TEXT_NEXT_LINE: u8 = 0x2F;
pub const TEXT_ENDS: u8 = 0x40;
const LETTER_FIRST: u8 = b'A';
const LETTERS_OF_SPRITES: usize = 32;
const SCENE_DIGITS: usize = 5;

impl SceneState {
    /// `SceneSpriteAdd`: behind those that are already there.
    pub fn sprite_add(&mut self, mut sprite: Sprite) {
        if self.sprites.drawn_count < SCENE_SPRITES {
            sprite.shown = true;
            let drawn = usize::from(self.sprites.drawn & 1);
            if let Some(list) = self.sprites.lists.get_mut(drawn) {
                list.push(sprite);
            }
            self.sprites.drawn_count += 1;
        }
    }

    /// `SceneSpritesClear`: begins a new list.
    pub fn sprites_clear(&mut self) {
        self.sprites.drawn_count = 0;
        let drawn = usize::from(self.sprites.drawn & 1);
        if let Some(list) = self.sprites.lists.get_mut(drawn) {
            list.clear();
        }
    }

    /// `SceneSendSprites`: shows the sprites drawn and begins a new list.
    pub fn send_sprites(&mut self, picture: &mut Picture) {
        let drawn = usize::from(self.sprites.drawn & 1);
        let list = self.sprites.lists.get(drawn).cloned().unwrap_or_default();
        let first = self.sprites.drawn_count.min(SPRITES);
        picture.sprites = [Sprite::default(); SPRITES];
        for (slot, sprite) in picture.sprites.iter_mut().zip(list.iter()).take(first) {
            *slot = *sprite;
        }
        picture.side_sprites = list
            .iter()
            .skip(first)
            .take(self.sprites.drawn_count.saturating_sub(first))
            .copied()
            .collect();
        self.sprites.drawn ^= 1;
        self.sprites_clear();
    }

    /// `SceneDrawPart`: draws one sprite of a list, moved to a place.
    pub fn draw_part(&mut self, part: &ScenePart, x: i32, y: i32) {
        self.sprite_add(Sprite {
            x: (x + i32::from(part.x)) as i16,
            y: (y + i32::from(part.y)) as i16,
            tile: part.tile,
            palette: part.palette,
            priority: part.priority,
            hflip: part.hflip,
            vflip: part.vflip,
            large: part.large,
            ..Sprite::default()
        });
    }

    /// `SceneDrawParts`: draws a list of sprites, all moved to a place.
    pub fn draw_parts(&mut self, parts: &[ScenePart], x: i32, y: i32) {
        for part in parts {
            self.draw_part(part, x, y);
        }
    }

    /// `SceneDrawNumber`: draws a number of up to five digits, without leading
    /// zeros.
    pub fn draw_number(&mut self, mut number: u16, x: i32, y: i32, digits: &[ScenePart]) {
        const ZERO_TILE: u16 = 0x20;
        for (i, digit) in digits.iter().take(SCENE_DIGITS).enumerate() {
            if i != 0 && number == 0 {
                break;
            }
            let mut part = *digit;
            part.tile = part.tile.wrapping_add(ZERO_TILE + number % 10);
            self.draw_part(&part, x, y);
            number /= 10;
        }
    }

    /// `SceneTextDraw`: draws a text with sprites letter by letter; returns
    /// how many bytes of `text` were consumed.
    pub fn text_draw(
        &mut self,
        text: &[u8],
        column: &mut u8,
        line: &mut u8,
        first_tile: u16,
        palette: u8,
        tables: &SceneCoreTables,
    ) -> usize {
        const LINE_HEIGHT: i32 = 16;
        const SPACE_WIDTH: i32 = 8;
        const NARROW: u8 = 9;
        const NEXT_ROW: u16 = 0x10;
        let mut x = i32::from(*column);
        let mut y = i32::from(*line);
        let mut at = 0usize;
        while let Some(&code) = text.get(at) {
            at += 1;
            if code == TEXT_ENDS {
                break;
            }
            let mut letter = Sprite {
                palette,
                priority: 3,
                ..Sprite::default()
            };
            let number = code.wrapping_sub(LETTER_FIRST);
            if code == TEXT_PLACE {
                let next_column = text.get(at).copied().unwrap_or(0);
                let next_line = text.get(at + 1).copied().unwrap_or(0);
                at = at.saturating_add(2);
                x = i32::from(next_column);
                y = i32::from(next_line);
                *column = next_column;
                *line = next_line;
            } else if code == TEXT_NEXT_LINE {
                x = i32::from(*column);
                y += LINE_HEIGHT;
            } else if code == TEXT_SPACE {
                x += SPACE_WIDTH;
            } else if usize::from(number) < LETTERS_OF_SPRITES {
                let width = tables
                    .scene_letter_widths
                    .get(usize::from(number))
                    .copied()
                    .unwrap_or(0);
                let tile = tables
                    .scene_letter_tiles
                    .get(usize::from(number))
                    .copied()
                    .unwrap_or(0);
                letter.x = x as i16;
                letter.y = y as i16;
                letter.tile = first_tile.wrapping_add(u16::from(tile));
                letter.large = width >= NARROW;
                self.sprite_add(letter);
                if !letter.large {
                    letter.y += 8;
                    letter.tile = letter.tile.wrapping_add(NEXT_ROW);
                    self.sprite_add(letter);
                }
                x += i32::from(width) + 1;
            }
        }
        at
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::tables::scenes::{
        SceneCommand, SceneCoreTables, ScenePart, SCENE_DIGITS, SCENE_SCRIPTS, TURN,
    };

    fn tables() -> SceneCoreTables {
        SceneCoreTables {
            scene_scripts: Vec::<SceneCommand>::new(),
            scene_script_starts: vec![0; SCENE_SCRIPTS],
            scene_sines: vec![0; TURN],
            scene_letter_widths: (0..32).map(|n| if n % 2 == 0 { 9 } else { 7 }).collect(),
            scene_letter_tiles: (0..32).map(|n| n as u8).collect(),
            scene_digits: vec![ScenePart::default(); SCENE_DIGITS],
        }
    }

    #[test]
    fn sprites_are_added_and_sent_to_the_picture() {
        let mut scene = SceneState::default();
        let mut picture = Picture::new();
        for n in 0..(SPRITES + 3) {
            scene.sprite_add(Sprite {
                x: n as i16,
                ..Sprite::default()
            });
        }
        assert_eq!(scene.sprites.drawn_count, SPRITES + 3);
        scene.send_sprites(&mut picture);
        assert!(picture.sprites.iter().all(|sprite| sprite.shown));
        assert_eq!(picture.side_sprites.len(), 3);
        assert_eq!(scene.sprites.drawn, 1);
        assert_eq!(scene.sprites.drawn_count, 0);
    }

    #[test]
    fn number_and_text_drawing_use_the_expected_parts() {
        let mut scene = SceneState::default();
        let digits = vec![ScenePart::default(); SCENE_DIGITS];
        scene.draw_number(0, 10, 20, &digits);
        assert_eq!(scene.sprites.drawn_count, 1);
        assert_eq!(scene.sprites.lists[0][0].tile, 0x20);
        scene.sprites_clear();
        scene.draw_number(123, 0, 0, &digits);
        assert_eq!(scene.sprites.drawn_count, 3);
        scene.sprites_clear();
        let tables = tables();
        let mut column = 8u8;
        let mut line = 16u8;
        // 'A' (wide), 'B' (narrow -> two sprites), then end.
        let text = [b'A', b'B', TEXT_ENDS];
        let used = scene.text_draw(&text, &mut column, &mut line, 0x100, 2, &tables);
        assert_eq!(used, 3);
        assert_eq!(scene.sprites.drawn_count, 3);
        assert!(scene.sprites.lists[0][0].large);
        assert!(!scene.sprites.lists[0][1].large);
        assert_eq!(scene.sprites.lists[0][2].tile, 0x101 + 0x10);
    }
}
