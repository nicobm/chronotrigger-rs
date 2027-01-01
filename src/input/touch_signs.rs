//! `touch_signs.c`: the few pictures of the touch controls that the game has none for, in the colours of the menus' hand.

use crate::pause::art::art_dot;
use crate::pause::ArtScreen;

/// `TouchSign`: one of the drawn signs.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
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
pub const TOUCH_SIGN: usize = 16;

/// `SignTurned`: how the sign is turned.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum SignTurned {
    #[default]
    AsItIs,
    Mirrored,
    UpsideDown,
}

/// The hand picture colours the signs are drawn with (`PICTURE_HAND` colours 1, 2, 3).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TouchSignColours {
    pub white: u16,
    pub grey: u16,
    pub dark: u16,
}

impl TouchSignColours {
    /// Builds the sign colours from a shell hand picture's palette.
    #[must_use]
    pub fn from_colours(colours: &[u16; 16]) -> Self {
        Self {
            white: colours[1],
            grey: colours[2],
            dark: colours[3],
        }
    }
}

const SIGNS: [[[u8; TOUCH_SIGN]; TOUCH_SIGN]; TOUCH_SIGNS] = [
    // SIGN_BACK
    [
        *b"................",
        *b".....kk.........",
        *b"....kwk.........",
        *b"...kwwk.........",
        *b"..kwwwkkkkkk....",
        *b".kwwwwwwwwwwkk..",
        *b"kwwwwwwwwwwwwwk.",
        *b".klwwwwwwwwwwwk.",
        *b"..klwwkkkkkllwwk",
        *b"...klwk....klwwk",
        *b"....klk....klwwk",
        *b".....kk....klwwk",
        *b"..kkkkkkkkkklwlk",
        *b"..kwwwwwwwwwwlk.",
        *b"..kllllllllllk..",
        *b"..kkkkkkkkkkk...",
    ],
    // SIGN_DONE
    [
        *b"................",
        *b"............kkk.",
        *b"...........kwwlk",
        *b"..........kwwwlk",
        *b".........kwwwlk.",
        *b".kkk....kwwwlk..",
        *b"kwwlk..kwwwlk...",
        *b"kwwwlkkwwwlk....",
        *b".kwwwwwwwwlk....",
        *b"..kwwwwwwlk.....",
        *b"...kwwwwwlk.....",
        *b"....kwwwlk......",
        *b".....kwlk.......",
        *b"......kk........",
        *b"................",
        *b"................",
    ],
    // SIGN_ERASE
    [
        *b"................",
        *b"................",
        *b".....kkkkkkkkkkk",
        *b"....kwwwwwwwwwwk",
        *b"...kwwwwwwwwwwwk",
        *b"..kwwwkkwwkkwwlk",
        *b".kwwwwkkkkkkwwlk",
        *b"kwwwwwwkkkkwwwlk",
        *b"kwwwwwwkkkkwwwlk",
        *b".klwwwkkkkkkwwlk",
        *b"..klwwkkwwkkwwlk",
        *b"...klwwwwwwwwwlk",
        *b"....kllllllllllk",
        *b".....kkkkkkkkkkk",
        *b"................",
        *b"................",
    ],
    // SIGN_KEYBOARD
    [
        *b"................",
        *b"................",
        *b"................",
        *b"kkkkkkkkkkkkkkkk",
        *b"kwwwwwwwwwwwwwwk",
        *b"kwkkwkkwkkwkkwlk",
        *b"kwkkwkkwkkwkkwlk",
        *b"kwwwwwwwwwwwwwlk",
        *b"kwwkkwkkwkkwwwlk",
        *b"kwwkkwkkwkkwwwlk",
        *b"kwwwwwwwwwwwwwlk",
        *b"kwwwkkkkkkkkwwlk",
        *b"kwlllllllllllllk",
        *b"kkkkkkkkkkkkkkkk",
        *b"................",
        *b"................",
    ],
    // SIGN_LESS
    [
        *b"................",
        *b"................",
        *b"................",
        *b"................",
        *b"................",
        *b"................",
        *b"..kkkkkkkkkkkk..",
        *b"..kwwwwwwwwwwk..",
        *b"..kllllllllllk..",
        *b"..kkkkkkkkkkkk..",
        *b"................",
        *b"................",
        *b"................",
        *b"................",
        *b"................",
        *b"................",
    ],
    // SIGN_MORE
    [
        *b"................",
        *b"................",
        *b"......kkkk......",
        *b"......kwwk......",
        *b"......kwwk......",
        *b"......kwwk......",
        *b"..kkkkkwwkkkkk..",
        *b"..kwwwwwwwwwwk..",
        *b"..klllwwwwlllk..",
        *b"..kkkkkwwkkkkk..",
        *b"......kwwk......",
        *b"......kwwk......",
        *b"......kllk......",
        *b"......kkkk......",
        *b"................",
        *b"................",
    ],
    // SIGN_TALK
    [
        *b"................",
        *b"...kkkkkkkkkk...",
        *b"..kwwwwwwwwwwk..",
        *b".kwwwwwwwwwwwwk.",
        *b"kwwwwwwwwwwwwwwk",
        *b"kwwkkwwkkwwkkwwk",
        *b"kwwkkwwkkwwkkwwk",
        *b"kwwwwwwwwwwwwwwk",
        *b"kwwwwwwwwwwwwwlk",
        *b".kwwwwwwwwwwwlk.",
        *b"..klwwwwwllllk..",
        *b"...kkkwwlkkkk...",
        *b".....kwlk.......",
        *b".....klk........",
        *b".....kk.........",
        *b"................",
    ],
    // SIGN_DOOR
    [
        *b".....kkkkkk.....",
        *b"...kkwwwwwwkk...",
        *b"..kwwwllllwwwk..",
        *b".kwwlkkkkkklwwk.",
        *b".kwlkoboobokwwk.",
        *b"kwwkoboobobokwwk",
        *b"kwlkoboobobokllk",
        *b"kwlkoboobobokllk",
        *b"kwlkoboobobokllk",
        *b"kwlkoboobyyokllk",
        *b"kwlkoboobyyokllk",
        *b"kwlkoboobobokllk",
        *b"kwlkoboobobokllk",
        *b"kwlkoboobobokllk",
        *b"kllkoboobobokllk",
        *b"kkkkkkkkkkkkkkkk",
    ],
    // SIGN_CLOCK
    [
        *b".....kkkkkk.....",
        *b"...kkyyyyyykk...",
        *b"..kyywwwwwwyok..",
        *b".kywwwwkkwwwwok.",
        *b".kywwwwkkwwwwok.",
        *b"kywwwwwkkwwwwwok",
        *b"kywwwwwkkwwwwwok",
        *b"kywwwwwkkwwwwwok",
        *b"kywwwwwkkkkkwwok",
        *b"kywwwwwwkkkkwwok",
        *b"kywwwwwwwwwwwwok",
        *b".kywwwwwwwwwwok.",
        *b".kyywwwwwwwwook.",
        *b"..kyywwwwwwook..",
        *b"...kkooooookk...",
        *b".....kkkkkk.....",
    ],
    // SIGN_CUP
    [
        *b"................",
        *b"...kkkkkkkk.....",
        *b"..kwwwwwwwwk....",
        *b".kwwwwwwwwwwk...",
        *b".kwwwwlwwwwwkkk.",
        *b".klwyywyywylkwwk",
        *b".kwyyyyyyyylkkwk",
        *b".kwyyyyyyyolk.kk",
        *b".kwyyyyyyyolk.kk",
        *b".kwyyyyyyyolk.kk",
        *b".kwyyyyyyyolkkwk",
        *b".kwyyyyyyoolkwwk",
        *b".kwoyyyyooolkkk.",
        *b".klllllllllkk...",
        *b"..kkkkkkkkkk....",
        *b"................",
    ],
    // SIGN_BIN
    [
        *b"......kkkk......",
        *b"..kkkkwwwwkkkk..",
        *b".kwwwwwwwwwwwlk.",
        *b".kkkkkkkkkkkkkk.",
        *b"..kwwwwwwwwwlk..",
        *b"..kwkwwkwwkwlk..",
        *b"..kwkwwkwwkwlk..",
        *b"..kwkwwkwwkwlk..",
        *b"..kwkwwkwwkwlk..",
        *b"..kwkwwkwwkwlk..",
        *b"..kwkwwkwwkwlk..",
        *b"..kwkwwkwwkwlk..",
        *b"...kwwwwwwwlk...",
        *b"...klllllllkk...",
        *b"....kkkkkkkk....",
        *b"................",
    ],
    // SIGN_RESET
    [
        *b"......kkkkk.....",
        *b".kk.kkwwwwwkk...",
        *b".kwkwwwwwwwwwk..",
        *b".kwwwwlkkklwwwk.",
        *b".kwwwlk...klwwk.",
        *b".kwwwwk....klwwk",
        *b".kwwwwwk.kk.kwwk",
        *b".kkkkkkkkwwkkwwk",
        *b"........kwlkkwwk",
        *b"kkkk.....kk.kwwk",
        *b"kwwk.......klwwk",
        *b"klwwk.....klwwk.",
        *b".klwwkkkkklwwwk.",
        *b"..klwwwwwwwwlk..",
        *b"...kkllllllkk...",
        *b".....kkkkkk.....",
    ],
    // SIGN_CLOSE
    [
        *b"................",
        *b"..kk........kk..",
        *b".kwwk......kwwk.",
        *b".kwwwk....kwwlk.",
        *b"..kwwwk..kwwlk..",
        *b"...kwwwkkwwlk...",
        *b"....kwwwwwlk....",
        *b".....kwwwlk.....",
        *b".....kwwwwk.....",
        *b"....kwwwwwwk....",
        *b"...kwwlkkwwwk...",
        *b"..kwwlk..kwwwk..",
        *b".kwwlk....kwwwk.",
        *b".kllk......kllk.",
        *b"..kk........kk..",
        *b"................",
    ],
    // SIGN_TURN
    [
        *b"................",
        *b"....kk..........",
        *b"...kwk..........",
        *b"..kwwkkkkkk.....",
        *b".kwwwwwwwwwkk...",
        *b"kwwwwwwwwwwwwk..",
        *b".klwwllllllwwwk.",
        *b"..klwkkkkkklwwwk",
        *b"...klk.....klwwk",
        *b"....kk......kwwk",
        *b"............kwwk",
        *b"...........kwwlk",
        *b"......kkkkkwwlk.",
        *b"......kwwwwwlk..",
        *b"......kllllkk...",
        *b"......kkkkk.....",
    ],
    // SIGN_NEARER
    [
        *b"....kkkkkk......",
        *b"..kkwwwwwwkk....",
        *b".kwwkkkkkkwwk...",
        *b".kwkggkkggkwk...",
        *b"kwkgggkkgggkwk..",
        *b"kwkgggkkgggkwk..",
        *b"kwkgkkkkkkgkwk..",
        *b"kwkgkkkkkkgkwk..",
        *b"kwkgggkkgggkwk..",
        *b"kwkgggkkgggkwk..",
        *b".kwkggkkggkwk...",
        *b".kwwkkkkkkwwwk..",
        *b"..kkwwwwwwkwwwk.",
        *b"....kkkkkk.kwwwk",
        *b"............klwk",
        *b".............kk.",
    ],
    // SIGN_FARTHER
    [
        *b"....kkkkkk......",
        *b"..kkwwwwwwkk....",
        *b".kwwkkkkkkwwk...",
        *b".kwkggggggkwk...",
        *b"kwkggggggggkwk..",
        *b"kwkggggggggkwk..",
        *b"kwkgkkkkkkgkwk..",
        *b"kwkgkkkkkkgkwk..",
        *b"kwkggggggggkwk..",
        *b"kwkggggggggkwk..",
        *b".kwkggggggkwk...",
        *b".kwwkkkkkkwwwk..",
        *b"..kkwwwwwwkwwwk.",
        *b"....kkkkkk.kwwwk",
        *b"............klwk",
        *b".............kk.",
    ],
];

/// The hand's own white, grey and dark, and what a door, a clock and a cup are made of.
#[must_use]
fn colour_for(letter: u8, colours: TouchSignColours) -> u16 {
    const GLASS: u16 = 0x6F16;
    const WOOD: u16 = 0x10AD;
    const BRASS_DARK: u16 = 0x11F5;
    const BRASS: u16 = 0x2B3E;
    match letter {
        b'k' => colours.dark,
        b'w' => colours.white,
        b'l' => colours.grey,
        b'g' => GLASS,
        b'b' => WOOD,
        b'o' => BRASS_DARK,
        _ => BRASS,
    }
}

/// `touch_sign`: draws a sign by its middle onto an art screen.
pub fn touch_sign(
    screen: &mut ArtScreen,
    x: i32,
    y: i32,
    sign: TouchSign,
    turned: SignTurned,
    colours: TouchSignColours,
) {
    let rows = SIGNS.get(sign as usize).copied().unwrap_or([[b'.'; TOUCH_SIGN]; TOUCH_SIGN]);
    for row in 0..TOUCH_SIGN {
        let source_row = if turned == SignTurned::UpsideDown {
            TOUCH_SIGN - 1 - row
        } else {
            row
        };
        let letters = &rows[source_row];
        for column in 0..TOUCH_SIGN {
            let source_column = if turned == SignTurned::Mirrored {
                TOUCH_SIGN - 1 - column
            } else {
                column
            };
            let letter = letters[source_column];
            if letter != b'.' {
                art_dot(
                    screen,
                    x - TOUCH_SIGN as i32 / 2 + column as i32,
                    y - TOUCH_SIGN as i32 / 2 + row as i32,
                    colour_for(letter, colours),
                );
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn colours() -> TouchSignColours {
        let mut palette = [0u16; 16];
        palette[1] = 0x7FFF;
        palette[2] = 0x7BDE;
        palette[3] = 0x0000;
        TouchSignColours::from_colours(&palette)
    }

    #[test]
    fn every_sign_draws_and_turns_round_its_middle() {
        let signs = [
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
        ];
        let colours = colours();
        for sign in signs {
            let mut screen = ArtScreen::new();
            touch_sign(&mut screen, 64, 64, sign, SignTurned::AsItIs, colours);
            assert!(screen.dots.iter().any(|&dot| dot != 0), "{sign:?}");
            let mut mirrored = ArtScreen::new();
            touch_sign(&mut mirrored, 64, 64, sign, SignTurned::Mirrored, colours);
            for y in 0..TOUCH_SIGN as i32 {
                for x in 0..TOUCH_SIGN as i32 {
                    assert_eq!(
                        screen.at(64 - 8 + x, 64 - 8 + y),
                        mirrored.at(64 - 8 + (15 - x), 64 - 8 + y),
                    );
                }
            }
            let mut upside = ArtScreen::new();
            touch_sign(&mut upside, 64, 64, sign, SignTurned::UpsideDown, colours);
            for y in 0..TOUCH_SIGN as i32 {
                for x in 0..TOUCH_SIGN as i32 {
                    assert_eq!(
                        screen.at(64 - 8 + x, 64 - 8 + y),
                        upside.at(64 - 8 + x, 64 - 8 + (15 - y)),
                    );
                }
            }
        }
    }

    #[test]
    fn hand_palette_colours_and_fixed_brass_are_used() {
        let colours = colours();
        assert_eq!(colour_for(b'k', colours), 0x0000);
        assert_eq!(colour_for(b'w', colours), 0x7FFF);
        assert_eq!(colour_for(b'l', colours), 0x7BDE);
        assert_eq!(colour_for(b'g', colours), 0x6F16);
        assert_eq!(colour_for(b'b', colours), 0x10AD);
        assert_eq!(colour_for(b'o', colours), 0x11F5);
        assert_eq!(colour_for(b'y', colours), 0x2B3E);
    }
}
