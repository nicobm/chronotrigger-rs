//! `map_scroll_pixels.c`: the three map layers moving by whole dots.

use crate::field::{
    FieldMap, FieldScreen, MapHost, FIELD_LAYERS, LAYER_3,
};

const WAVE_LINES_A_DOT: i32 = 4;

fn half_steps(place: &mut i32, step: &mut u8, count: i32) {
    if count >= 0 {
        for _ in 0..count {
            if *step == 0x1F {
                *step = 0;
            } else {
                *step = step.wrapping_add(1);
            }
            if *step & 1 == 0 {
                *place = place.wrapping_add(1);
            }
        }
    } else {
        for _ in 0..count.unsigned_abs() {
            if *step == 0 {
                *step = 0x1F;
            } else {
                *step = step.wrapping_sub(1);
            }
            if *step & 1 == 0 {
                *place = place.wrapping_sub(1);
            }
        }
    }
}

/// `MapScrollLayers`: scrolls the three layers by the dots worked out for
/// them.
pub fn map_scroll_layers(
    field_map: &mut FieldMap,
    field_screen: &mut FieldScreen,
    dots_x: &[i32; FIELD_LAYERS],
    dots_y: &[i32; FIELD_LAYERS],
    host: &mut dyn MapHost,
) {
    for layer in 0..FIELD_LAYERS {
        let Some(of) = field_map.layers.get_mut(layer) else {
            continue;
        };
        if of.half_speed {
            let mut place_x = of.x >> 1;
            let mut place_y = of.y >> 1;
            half_steps(&mut place_x, &mut of.half_step_x, dots_x[layer]);
            half_steps(&mut place_y, &mut of.half_step_y, dots_y[layer]);
            of.x = place_x.wrapping_mul(2);
            of.y = place_y.wrapping_mul(2);
        } else {
            of.x = of.x.wrapping_add(dots_x[layer]);
            of.y = of.y.wrapping_add(dots_y[layer]);
        }
        field_screen.scroll_x[layer] = of.x_dots();
        field_screen.scroll_y[layer] = of.y_dots();
    }
    host.map_draw_waiting(field_map, field_screen);
    let wave = i32::from(field_screen.wave_line)
        .wrapping_add(dots_y[LAYER_3].wrapping_mul(WAVE_LINES_A_DOT));
    field_screen.wave_line = wave as u8;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::field::{FieldMap, MapCopy, MapHost, MapLayer};

    struct Host {
        waiting: usize,
    }
    impl MapHost for Host {
        fn field_screen_show(&mut self, _field_map: &crate::field::FieldMap, _field_screen: &crate::field::FieldScreen, _shown: &[u16; 256]) {}
        fn map_draw_waiting(&mut self, _field_map: &crate::field::FieldMap, _field_screen: &crate::field::FieldScreen) {
            self.waiting += 1;
        }
        fn map_draw_tiles(&mut self, _field_map: &crate::field::FieldMap, _l: usize, _c: i32, _r: i32, _cs: i32, _rs: i32) {}
        fn map_tiles_wait(&mut self, _l: usize, _c: i32, _r: i32, _cs: i32, _rs: i32) {}
        fn map_sides_follow(&mut self, _field_map: &crate::field::FieldMap, _copy: &MapCopy) {}
    }

    #[test]
    fn layers_scroll_and_half_speed_uses_halves() {
        let mut map = FieldMap::default();
        map.layers[0] = MapLayer::default();
        map.layers[1] = MapLayer {
            half_speed: true,
            ..MapLayer::default()
        };
        let mut screen = FieldScreen {
            wave_line: 254,
            ..FieldScreen::default()
        };
        let mut host = Host { waiting: 0 };
        let dots_x = [3, 4, -2];
        let dots_y = [2, 5, -3];
        map_scroll_layers(&mut map, &mut screen, &dots_x, &dots_y, &mut host);
        assert_eq!(map.layers[0].x, 3);
        assert_eq!(screen.scroll_x[0], 3);
        assert_eq!(map.layers[1].x, 4);
        assert_eq!(screen.scroll_x[1], 2);
        assert_eq!(screen.scroll_y[1], 2);
        assert_eq!(screen.scroll_x[2], -2);
        assert_eq!(screen.wave_line, 242);
        assert_eq!(host.waiting, 1);
    }

    #[test]
    fn half_speed_step_parity_matches_the_original_drift() {
        let mut map = FieldMap::default();
        map.layers[1] = MapLayer {
            half_speed: true,
            ..MapLayer::default()
        };
        let mut screen = FieldScreen::default();
        let mut host = Host { waiting: 0 };
        let steps = [0, 1, 0];
        map_scroll_layers(&mut map, &mut screen, &steps, &[0; 3], &mut host);
        // Forward one half-step from 0 leaves step 1 and no whole dot.
        assert_eq!(map.layers[1].x_dots(), 0);
        map_scroll_layers(&mut map, &mut screen, &[0, -1, 0], &[0; 3], &mut host);
        // Back one half-step from 1 lands on 0 and decrements: display is -1.
        assert_eq!(map.layers[1].x_dots(), -1);
        // Forward from 31 wraps to 0 and increments.
        map.layers[1].half_step_x = 0x1F;
        map.layers[1].x = 0;
        map_scroll_layers(&mut map, &mut screen, &[0, 1, 0], &[0; 3], &mut host);
        assert_eq!(map.layers[1].x_dots(), 1);
        // Back from 0 wraps to 31 and does not decrement.
        map.layers[1].half_step_x = 0;
        map.layers[1].x = 0;
        map_scroll_layers(&mut map, &mut screen, &[0, -1, 0], &[0; 3], &mut host);
        assert_eq!(map.layers[1].x_dots(), 0);
    }
}
