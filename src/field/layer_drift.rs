//! `layer_drift.c`: the layers that move by themselves while a battle is
//! fought in the place.

use crate::field::{
    FieldMap, FieldScreen, MapHost, LAYER_2, LAYER_3, STEP_DOT,
};

fn drift(place: &mut i32, shown: &mut i32, rest: &mut i8, step: i8) {
    let sum = i32::from(rest.wrapping_add(step));
    let dots = sum / STEP_DOT;
    *rest = (sum - dots * STEP_DOT) as i8;
    *place = place.wrapping_add(dots);
    *shown = shown.wrapping_add(dots);
}

fn drift_layers(field_map: &mut FieldMap, field_screen: &mut FieldScreen) {
    for layer in LAYER_2..=LAYER_3 {
        let Some(of) = field_map.layers.get_mut(layer) else {
            continue;
        };
        if of.goes_round {
            let step_x = of.drift_x;
            let step_y = of.drift_y;
            drift(
                &mut of.x,
                &mut field_screen.scroll_x[layer],
                &mut of.rest_x,
                step_x,
            );
            drift(
                &mut of.y,
                &mut field_screen.scroll_y[layer],
                &mut of.rest_y,
                step_y,
            );
        }
    }
}

/// `FieldEnterBattlePicture`: the place's part of a battle's picture, once a
/// frame: the layers that move by themselves go on, and the place is shown.
pub fn field_battle_picture(
    field_map: &mut FieldMap,
    field_screen: &mut FieldScreen,
    shown_colours: &[u16; 256],
    host: &mut dyn MapHost,
) {
    drift_layers(field_map, field_screen);
    host.field_screen_show(field_map, field_screen, shown_colours);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::field::{FieldMap, MapCopy, MapHost, MapLayer};

    struct Host {
        shown: usize,
    }
    impl MapHost for Host {
        fn field_screen_show(&mut self, _field_map: &crate::field::FieldMap, _field_screen: &crate::field::FieldScreen, _shown: &[u16; 256]) {
            self.shown += 1;
        }
        fn map_draw_waiting(&mut self, _field_map: &crate::field::FieldMap, _field_screen: &crate::field::FieldScreen) {}
        fn map_draw_tiles(&mut self, _field_map: &crate::field::FieldMap, _l: usize, _c: i32, _r: i32, _cs: i32, _rs: i32) {}
        fn map_tiles_wait(&mut self, _l: usize, _c: i32, _r: i32, _cs: i32, _rs: i32) {}
        fn map_sides_follow(&mut self, _field_map: &crate::field::FieldMap, _copy: &MapCopy) {}
    }

    #[test]
    fn drifting_layers_accumulate_sixteenths_and_show() {
        let mut map = FieldMap::default();
        map.layers[1] = MapLayer {
            goes_round: true,
            drift_x: 8,
            drift_y: -8,
            ..MapLayer::default()
        };
        map.layers[2] = MapLayer {
            goes_round: true,
            drift_x: 3,
            ..MapLayer::default()
        };
        let mut screen = FieldScreen::default();
        let mut host = Host { shown: 0 };
        field_battle_picture(&mut map, &mut screen, &[0u16; 256], &mut host);
        assert_eq!(map.layers[1].rest_x, 8);
        assert_eq!(screen.scroll_x[1], 0);
        field_battle_picture(&mut map, &mut screen, &[0u16; 256], &mut host);
        assert_eq!(map.layers[1].rest_x, 0);
        assert_eq!(map.layers[1].x, 1);
        assert_eq!(screen.scroll_x[1], 1);
        assert_eq!(map.layers[1].y, -1);
        assert_eq!(screen.scroll_y[1], -1);
        assert_eq!(host.shown, 2);
    }
}
