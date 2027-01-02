//! `native/ct/src/input/touch_signs.c`: the few pictures of the touch controls
//! that the game has none for, in the colours of its menus' hand.

use crate::pause::art::{ArtScreen, art_dot};

/// `TouchSign`: the drawn signs.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(usize)]
pub enum TouchSign {
    #[default]
    Back = 0,
    Done,
    Erase,
    Keyboard,
    Less,
    More,
    Talk,
    Door,
    Clock,
    Cup,
    Bin,
    Reset,
    Close,
    Turn,
    Nearer,
    Farther,
}

pub const TOUCH_SIGNS: usize = 16;
/// `TOUCH_SIGN`: dots, each way.
pub const TOUCH_SIGN: i32 = 16;

/// `SignTurned`: how a sign is turned when drawn.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SignTurned {
    #[default]
    AsItIs,
    Mirrored,
    UpsideDown,
}

const SIGNS: [[&str; TOUCH_SIGN as usize]; TOUCH_SIGNS] = [
    [
        "................",
        ".....kk.........",
        "....kwk.........",
        "...kwwk.........",
        "..kwwwkkkkkk....",
        ".kwwwwwwwwwwkk..",
        "kwwwwwwwwwwwwwk.",
        ".klwwwwwwwwwwwk.",
        "..klwwkkkkkllwwk",
        "...klwk....klwwk",
        "....klk....klwwk",
        ".....kk....klwwk",
        "..kkkkkkkkkklwlk",
        "..kwwwwwwwwwwlk.",
        "..kllllllllllk..",
        "..kkkkkkkkkkk...",
    ],
    [
        "................",
        "............kkk.",
        "...........kwwlk",
        "..........kwwwlk",
        ".........kwwwlk.",
        ".kkk....kwwwlk..",
        "kwwlk..kwwwlk...",
        "kwwwlkkwwwlk....",
        ".kwwwwwwwwlk....",
        "..kwwwwwwlk.....",
        "...kwwwwwlk.....",
        "....kwwwlk......",
        ".....kwlk.......",
        "......kk........",
        "................",
        "................",
    ],
    [
        "................",
        "................",
        ".....kkkkkkkkkkk",
        "....kwwwwwwwwwwk",
        "...kwwwwwwwwwwwk",
        "..kwwwkkwwkkwwlk",
        ".kwwwwkkkkkkwwlk",
        "kwwwwwwkkkkwwwlk",
        "kwwwwwwkkkkwwwlk",
        ".klwwwkkkkkkwwlk",
        "..klwwkkwwkkwwlk",
        "...klwwwwwwwwwlk",
        "....kllllllllllk",
        ".....kkkkkkkkkkk",
        "................",
        "................",
    ],
    [
        "................",
        "................",
        "................",
        "kkkkkkkkkkkkkkkk",
        "kwwwwwwwwwwwwwwk",
        "kwkkwkkwkkwkkwlk",
        "kwkkwkkwkkwkkwlk",
        "kwwwwwwwwwwwwwlk",
        "kwwkkwkkwkkwwwlk",
        "kwwkkwkkwkkwwwlk",
        "kwwwwwwwwwwwwwlk",
        "kwwwkkkkkkkkwwlk",
        "kwlllllllllllllk",
        "kkkkkkkkkkkkkkkk",
        "................",
        "................",
    ],
    [
        "................",
        "................",
        "................",
        "................",
        "................",
        "................",
        "..kkkkkkkkkkkk..",
        "..kwwwwwwwwwwk..",
        "..kllllllllllk..",
        "..kkkkkkkkkkkk..",
        "................",
        "................",
        "................",
        "................",
        "................",
        "................",
    ],
    [
        "................",
        "................",
        "......kkkk......",
        "......kwwk......",
        "......kwwk......",
        "......kwwk......",
        "..kkkkkwwkkkkk..",
        "..kwwwwwwwwwwk..",
        "..klllwwwwlllk..",
        "..kkkkkwwkkkkk..",
        "......kwwk......",
        "......kwwk......",
        "......kllk......",
        "......kkkk......",
        "................",
        "................",
    ],
    [
        "................",
        "...kkkkkkkkkk...",
        "..kwwwwwwwwwwk..",
        ".kwwwwwwwwwwwwk.",
        "kwwwwwwwwwwwwwwk",
        "kwwkkwwkkwwkkwwk",
        "kwwkkwwkkwwkkwwk",
        "kwwwwwwwwwwwwwwk",
        "kwwwwwwwwwwwwwlk",
        ".kwwwwwwwwwwwlk.",
        "..klwwwwwllllk..",
        "...kkkwwlkkkk...",
        ".....kwlk.......",
        ".....klk........",
        ".....kk.........",
        "................",
    ],
    [
        ".....kkkkkk.....",
        "...kkwwwwwwkk...",
        "..kwwwllllwwwk..",
        ".kwwlkkkkkklwwk.",
        ".kwlkoboobokwwk.",
        "kwwkoboobobokwwk",
        "kwlkoboobobokllk",
        "kwlkoboobobokllk",
        "kwlkoboobobokllk",
        "kwlkoboobyyokllk",
        "kwlkoboobyyokllk",
        "kwlkoboobobokllk",
        "kwlkoboobobokllk",
        "kwlkoboobobokllk",
        "kllkoboobobokllk",
        "kkkkkkkkkkkkkkkk",
    ],
    [
        ".....kkkkkk.....",
        "...kkyyyyyykk...",
        "..kyywwwwwwyok..",
        ".kywwwwkkwwwwok.",
        ".kywwwwkkwwwwok.",
        "kywwwwwkkwwwwwok",
        "kywwwwwkkwwwwwok",
        "kywwwwwkkwwwwwok",
        "kywwwwwkkkkkwwok",
        "kywwwwwwkkkkwwok",
        "kywwwwwwwwwwwwok",
        ".kywwwwwwwwwwok.",
        ".kyywwwwwwwwook.",
        "..kyywwwwwwook..",
        "...kkooooookk...",
        ".....kkkkkk.....",
    ],
    [
        "................",
        "...kkkkkkkk.....",
        "..kwwwwwwwwk....",
        ".kwwwwwwwwwwk...",
        ".kwwwwlwwwwwkkk.",
        ".klwyywyywylkwwk",
        ".kwyyyyyyyylkkwk",
        ".kwyyyyyyyolk.kk",
        ".kwyyyyyyyolk.kk",
        ".kwyyyyyyyolk.kk",
        ".kwyyyyyyyolkkwk",
        ".kwyyyyyyoolkwwk",
        ".kwoyyyyooolkkk.",
        ".klllllllllkk...",
        "..kkkkkkkkkk....",
        "................",
    ],
    [
        "......kkkk......",
        "..kkkkwwwwkkkk..",
        ".kwwwwwwwwwwwlk.",
        ".kkkkkkkkkkkkkk.",
        "..kwwwwwwwwwlk..",
        "..kwkwwkwwkwlk..",
        "..kwkwwkwwkwlk..",
        "..kwkwwkwwkwlk..",
        "..kwkwwkwwkwlk..",
        "..kwkwwkwwkwlk..",
        "..kwkwwkwwkwlk..",
        "..kwkwwkwwkwlk..",
        "...kwwwwwwwlk...",
        "...klllllllkk...",
        "....kkkkkkkk....",
        "................",
    ],
    [
        "......kkkkk.....",
        ".kk.kkwwwwwkk...",
        ".kwkwwwwwwwwwk..",
        ".kwwwwlkkklwwwk.",
        ".kwwwlk...klwwk.",
        ".kwwwwk....klwwk",
        ".kwwwwwk.kk.kwwk",
        ".kkkkkkkkwwkkwwk",
        "........kwlkkwwk",
        "kkkk.....kk.kwwk",
        "kwwk.......klwwk",
        "klwwk.....klwwk.",
        ".klwwkkkkklwwwk.",
        "..klwwwwwwwwlk..",
        "...kkllllllkk...",
        ".....kkkkkk.....",
    ],
    [
        "................",
        "..kk........kk..",
        ".kwwk......kwwk.",
        ".kwwwk....kwwlk.",
        "..kwwwk..kwwlk..",
        "...kwwwkkwwlk...",
        "....kwwwwwlk....",
        ".....kwwwlk.....",
        ".....kwwwwk.....",
        "....kwwwwwwk....",
        "...kwwlkkwwwk...",
        "..kwwlk..kwwwk..",
        ".kwwlk....kwwwk.",
        ".kllk......kllk.",
        "..kk........kk..",
        "................",
    ],
    [
        "................",
        "....kk..........",
        "...kwk..........",
        "..kwwkkkkkk.....",
        ".kwwwwwwwwwkk...",
        "kwwwwwwwwwwwwk..",
        ".klwwllllllwwwk.",
        "..klwkkkkkklwwwk",
        "...klk.....klwwk",
        "....kk......kwwk",
        "............kwwk",
        "...........kwwlk",
        "......kkkkkwwlk.",
        "......kwwwwwlk..",
        "......kllllkk...",
        "......kkkkk.....",
    ],
    [
        "....kkkkkk......",
        "..kkwwwwwwkk....",
        ".kwwkkkkkkwwk...",
        ".kwkggkkggkwk...",
        "kwkgggkkgggkwk..",
        "kwkgggkkgggkwk..",
        "kwkgkkkkkkgkwk..",
        "kwkgkkkkkkgkwk..",
        "kwkgggkkgggkwk..",
        "kwkgggkkgggkwk..",
        ".kwkggkkggkwk...",
        ".kwwkkkkkkwwwk..",
        "..kkwwwwwwkwwwk.",
        "....kkkkkk.kwwwk",
        "............klwk",
        ".............kk.",
    ],
    [
        "....kkkkkk......",
        "..kkwwwwwwkk....",
        ".kwwkkkkkkwwk...",
        ".kwkggggggkwk...",
        "kwkggggggggkwk..",
        "kwkggggggggkwk..",
        "kwkgkkkkkkgkwk..",
        "kwkgkkkkkkgkwk..",
        "kwkggggggggkwk..",
        "kwkggggggggkwk..",
        ".kwkggggggkwk...",
        ".kwwkkkkkkwwwk..",
        "..kkwwwwwwkwwwk.",
        "....kkkkkk.kwwwk",
        "............klwk",
        ".............kk.",
    ],
];

fn colour_for(letter: char, hand_colours: &[u16]) -> u16 {
    const WHITE: usize = 1;
    const GREY: usize = 2;
    const DARK: usize = 3;
    const GLASS: u16 = 0x6F16;
    const WOOD: u16 = 0x10AD;
    const BRASS_DARK: u16 = 0x11F5;
    const BRASS: u16 = 0x2B3E;
    match letter {
        'k' => hand_colours.get(DARK).copied().unwrap_or(0),
        'w' => hand_colours.get(WHITE).copied().unwrap_or(0),
        'l' => hand_colours.get(GREY).copied().unwrap_or(0),
        'g' => GLASS,
        'b' => WOOD,
        'o' => BRASS_DARK,
        _ => BRASS,
    }
}

/// `touch_sign`: draws a sign by its middle in the hand's colours.
pub fn touch_sign(
    screen: &mut ArtScreen,
    x: i32,
    y: i32,
    sign: TouchSign,
    turned: SignTurned,
    hand_colours: &[u16],
) {
    let rows = SIGNS.get(sign as usize).copied().unwrap_or(["................"; 16]);
    for (row, line) in rows.iter().enumerate() {
        let letters = if turned == SignTurned::UpsideDown {
            rows.get(TOUCH_SIGN as usize - 1 - row).copied().unwrap_or(line)
        } else {
            line
        };
        for column in 0..TOUCH_SIGN as usize {
            let index = if turned == SignTurned::Mirrored {
                TOUCH_SIGN as usize - 1 - column
            } else {
                column
            };
            let Some(&letter) = letters.as_bytes().get(index) else {
                continue;
            };
            if letter != b'.' {
                art_dot(
                    screen,
                    x - TOUCH_SIGN / 2 + column as i32,
                    y - TOUCH_SIGN / 2 + row as i32,
                    colour_for(char::from(letter), hand_colours),
                );
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn signs_draw_in_hand_colours_and_can_turn() {
        let colours = [0u16, 0x1111, 0x2222, 0x3333];
        let mut screen = ArtScreen::new();
        touch_sign(&mut screen, 32, 32, TouchSign::Talk, SignTurned::AsItIs, &colours);
        assert_ne!(screen.at(32, 32), 0);
        let mut mirrored = ArtScreen::new();
        touch_sign(&mut mirrored, 32, 32, TouchSign::Talk, SignTurned::Mirrored, &colours);
        assert_ne!(screen.dots, mirrored.dots);
        let mut upside = ArtScreen::new();
        touch_sign(&mut upside, 32, 32, TouchSign::Talk, SignTurned::UpsideDown, &colours);
        assert_ne!(screen.dots, upside.dots);
        // All signs are printable and draw something.
        for sign in [
            TouchSign::Back,
            TouchSign::Done,
            TouchSign::Erase,
            TouchSign::Keyboard,
            TouchSign::Less,
            TouchSign::More,
            TouchSign::Talk,
            TouchSign::Door,
            TouchSign::Clock,
            TouchSign::Cup,
            TouchSign::Bin,
            TouchSign::Reset,
            TouchSign::Close,
            TouchSign::Turn,
            TouchSign::Nearer,
            TouchSign::Farther,
        ] {
            let mut one = ArtScreen::new();
            touch_sign(&mut one, 32, 32, sign, SignTurned::AsItIs, &colours);
            assert!(one.dots.iter().any(|&pixel| pixel != 0), "{sign:?}");
        }
    }

    #[test]
    fn colour_for_uses_the_hand_and_fixed_colours() {
        let colours = [0u16, 0x1111, 0x2222, 0x3333];
        assert_eq!(colour_for('w', &colours), 0x1111);
        assert_eq!(colour_for('l', &colours), 0x2222);
        assert_eq!(colour_for('k', &colours), 0x3333);
        assert_eq!(colour_for('g', &colours), 0x6F16);
        assert_eq!(colour_for('b', &colours), 0x10AD);
        assert_eq!(colour_for('o', &colours), 0x11F5);
        assert_eq!(colour_for('y', &colours), 0x2B3E);
    }
}
