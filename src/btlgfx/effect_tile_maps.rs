//! `effect_tile_maps.c`: the screen effect's colours, maps and pictures.
//! Loading the effect's colours is ported; the map spreading/picture loading
//! waits for the field maps and effect resources modules.

/// `BattleGfxLoadEffectColours`: loads the effect's colours, two sets of
/// three: 25 to 27 and 29 to 31.
pub fn battle_gfx_load_effect_colours(
    screen_colours: &mut [u16; 256],
    shown_colours: &mut [u16; 256],
    colour_sets: &[u8; 2],
    effect_colours: &[[u16; 3]],
) {
    const PALETTE: usize = 4;
    const COLOURS: usize = 3;
    const EFFECT_COLOURS_FIRST: usize = 24;
    const EFFECT_NONE: u8 = 0xFF;
    for (n, &set) in colour_sets.iter().enumerate() {
        if set == EFFECT_NONE {
            continue;
        }
        let Some(colours) = effect_colours.get(usize::from(set)) else {
            continue;
        };
        for colour in 0..COLOURS {
            let number = EFFECT_COLOURS_FIRST + n * PALETTE + 1 + colour;
            if let Some(&value) = colours.get(colour) {
                screen_colours[number] = value;
                shown_colours[number] = value;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn effect_colours_fill_the_two_three_colour_sets() {
        let mut screen = [0u16; 256];
        let mut shown = [0u16; 256];
        let mut sets = vec![[0u16; 3]; 2];
        sets[0] = [10, 11, 12];
        sets[1] = [20, 21, 22];
        battle_gfx_load_effect_colours(&mut screen, &mut shown, &[0, 0xFF], &sets);
        assert_eq!(&screen[25..28], &[10, 11, 12]);
        assert_eq!(&shown[25..28], &[10, 11, 12]);
        assert_eq!(&screen[29..32], &[0, 0, 0]);
        battle_gfx_load_effect_colours(&mut screen, &mut shown, &[0, 1], &sets);
        assert_eq!(&screen[25..28], &[10, 11, 12]);
        assert_eq!(&screen[29..32], &[20, 21, 22]);
        assert_eq!(&shown[29..32], &[20, 21, 22]);
    }
}
