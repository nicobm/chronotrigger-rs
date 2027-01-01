//! `battle_handover.c`: from the map into a battle: who takes part, where
//! everybody stands on the screen, and what the ground is there.

use crate::data::tables::field::MapGround;
use crate::field::battle_return::field_gather_party;
use crate::field::dialogue_window::field_dialogue_close;
use crate::field::object_ahead::{object_column, object_row};
use crate::field::screen_lines::field_lines_show;
use crate::field::sprite_palettes::object_find_enemy_palette;
use crate::field::field_video::FieldVideo;
use crate::field::{
    map_inside, party_object, FieldColoursTables, FieldMap, FieldObject, FieldState, LOOK_HUGE,
    NO_OBJECT, NO_PALETTE_NUMBER, OBJECT_ENEMY, OBJECT_ENEMY_STAYS,
};
use crate::system::game::{
    BattleEnemyPlace, BattlePlace, BattleRequest, Game, BATTLE_ENEMIES, PARTY,
};
use crate::video::lines::ColourRegion;
use crate::video::picture::Picture;
use crate::video::view::View;

const ENEMIES_CHOSEN: usize = 6;
const CLOSED: u8 = 0x80;
const BEFORE_ALL: u8 = 0x10;

fn from_view(tile: u8, view: u8) -> u8 {
    tile.wrapping_sub(view >> 1)
}

fn object_is_enemy(object: &FieldObject) -> bool {
    (object.object_type == OBJECT_ENEMY || object.object_type == OBJECT_ENEMY_STAYS)
        && !object.out_of_play
}

fn place_on_screen(
    object: &FieldObject,
    pose: u8,
    field_map: &FieldMap,
) -> BattlePlace {
    BattlePlace {
        column: from_view(object_column(object), field_map.view_left()),
        row: from_view(object_row(object), field_map.view_top()),
        dot_x: (object.screen_x & 0x0F) as u8,
        dot_y: (object.screen_y & 0x0F) as u8,
        pose,
    }
}

fn find_enemies(state: &FieldState, field_map: &FieldMap) -> ([u8; ENEMIES_CHOSEN], usize) {
    const COLUMNS_END: u8 = 15;
    const ROWS_END: u8 = 14;
    let mut found = [0u8; ENEMIES_CHOSEN];
    let mut count = 0usize;
    let total = usize::from(state.object_count).min(crate::field::FIELD_OBJECTS);
    for number in (1..total).rev() {
        if count >= ENEMIES_CHOSEN {
            break;
        }
        let Some(object) = state.field_objects.get(number) else {
            continue;
        };
        let column = from_view(object_column(object), field_map.view_left());
        let row = from_view(object_row(object), field_map.view_top());
        if object_is_enemy(object)
            && (object.drawing_state < 0 || object.on_screen)
            && column != 0
            && column < COLUMNS_END
            && row != 0
            && row < ROWS_END
        {
            found[count] = number as u8;
            count += 1;
        }
    }
    (found, count)
}

fn tell_ground(
    state: &mut FieldState,
    field_map: &FieldMap,
    battle_request: &mut BattleRequest,
    screen_colours: &[u16; 256],
    shown_colours: &mut [u16; 256],
) {
    let left = i32::from(field_map.view_left() >> 1);
    let top = i32::from(field_map.view_top() >> 1);
    for row in 0..16usize {
        for column in 0..16usize {
            let tile = map_inside(
                field_map,
                left + column as i32,
                top + row as i32,
            );
            let ground = field_map
                .ground
                .get(usize::from(tile.row))
                .and_then(|line| line.get(usize::from(tile.column)))
                .copied()
                .unwrap_or(MapGround::default());
            if let Some(walls) = battle_request.walls.get_mut(0)
                && let Some(line) = walls.get_mut(row)
                && let Some(slot) = line.get_mut(column)
            {
                *slot = if ground.square_closed { CLOSED } else { 0 };
            }
            if let Some(walls) = battle_request.walls.get_mut(1)
                && let Some(line) = walls.get_mut(row)
                && let Some(slot) = line.get_mut(column)
            {
                *slot = if ground.closed_to_objects { CLOSED } else { 0 };
            }
        }
    }
    shown_colours.copy_from_slice(screen_colours);
    for palette in &mut state.object_palettes {
        palette.shown = palette.meant;
    }
}

fn tell_party(state: &mut FieldState, field_map: &FieldMap, battle_request: &mut BattleRequest) {
    let before = battle_request.setup & BEFORE_ALL != 0;
    let priority = if before { 3 } else { 2 };
    for member in 0..PARTY {
        let Some(index) = party_object(state, member) else {
            continue;
        };
        let Some(place) = state
            .field_objects
            .get(index)
            .map(|object| place_on_screen(object, object.pose, field_map))
        else {
            continue;
        };
        if let Some(slot) = battle_request.party.get_mut(member) {
            *slot = place;
        }
        if let Some(object) = state.field_objects.get_mut(index) {
            object.upper_priority = priority;
            object.lower_priority = priority;
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn tell_enemy(
    state: &mut FieldState,
    field_map: &FieldMap,
    battle_request: &mut BattleRequest,
    screen_colours: &mut [u16; 256],
    shown_colours: &mut [u16; 256],
    tables: &FieldColoursTables<'_>,
    number: u8,
) {
    let index = usize::from(number);
    let Some(object) = state.field_objects.get(index).cloned() else {
        return;
    };
    if object.battle_place >= BATTLE_ENEMIES as u8 {
        return;
    }
    let battle_place = usize::from(object.battle_place);
    if let Some(slot) = state.battle_objects.get_mut(battle_place) {
        *slot = number;
    }
    if object.drawing_state < 0 {
        object_find_enemy_palette(state, screen_colours, shown_colours, tables, index);
    }
    let Some(object) = state.field_objects.get(index).cloned() else {
        return;
    };
    let pose = if object.look.size == LOOK_HUGE {
        0
    } else {
        object.pose
    };
    let enemy = BattleEnemyPlace {
        place: place_on_screen(&object, pose, field_map),
        there: true,
        kind: object.kind,
        flags: 0,
        size: object.look.size,
        stays: object.object_type == OBJECT_ENEMY_STAYS,
        kept_back: object.drawing_state < 0,
        palette: if object.palette_number == NO_PALETTE_NUMBER {
            0
        } else {
            object.palette_number
        },
        picture_set: object.look.figure,
        colours: object.colours,
        seen: false,
        remains: false,
    };
    if let Some(slot) = battle_request.enemies.get_mut(battle_place) {
        *slot = enemy;
    }
}

/// `FieldPrepareBattle`: gets the field ready for the battle a script has
/// asked for. False when there is nobody to fight.
#[allow(clippy::too_many_arguments)]
pub fn field_prepare_battle(
    state: &mut FieldState,
    game: &mut Game,
    battle_request: &mut BattleRequest,
    field_map: &FieldMap,
    screen_colours: &mut [u16; 256],
    shown_colours: &mut [u16; 256],
    tables: &FieldColoursTables<'_>,
) -> bool {
    let (enemies, count) = find_enemies(state, field_map);
    let leader = party_object(state, 0);
    if count == 0 {
        field_gather_party(state, battle_request);
        return false;
    }
    if state.dialogue.step != crate::field::DIALOGUE_NONE {
        field_dialogue_close(state);
    }
    tell_ground(
        state,
        field_map,
        battle_request,
        screen_colours,
        shown_colours,
    );
    tell_party(state, field_map, battle_request);
    battle_request.enemies.fill(BattleEnemyPlace::default());
    state.battle_objects.fill(NO_OBJECT);
    for &number in enemies.iter().take(count) {
        tell_enemy(
            state,
            field_map,
            battle_request,
            screen_colours,
            shown_colours,
            tables,
            number,
        );
    }
    state.field_screen.main = field_map.main;
    state.field_screen.sub = field_map.sub;
    state.field_screen.mixing = field_map.mixing;
    state.field_screen.unmixed = ColourRegion::Never;
    if let Some(index) = leader
        && let Some(leader) = state.field_objects.get(index)
    {
        game.arrival.x = object_column(leader);
        game.arrival.y = object_row(leader);
        game.arrival.facing = leader.facing;
    }
    true
}

/// `FieldBattleLines`: what the place changes from line to line, for a
/// battle, which goes on with the field's picture.
pub fn field_battle_lines(
    state: &FieldState,
    field_map: &FieldMap,
    video: &FieldVideo,
    picture: &mut Picture,
    view: &View,
) {
    field_lines_show(
        true,
        &state.dialogue,
        &state.field_screen,
        &state.field_effect,
        field_map,
        video,
        picture,
        view,
    );
}

const _: () = {
    let _ = (NO_OBJECT, MapGround::default);
};


#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::tables::field::{FigureLook, PlaceColourMove};
    use crate::field::{
        DIALOGUE_NONE, DIALOGUE_WAITS, FACE_DOWN, FieldObject, FieldState, LOOK_HUGE, MapLayer,
        NO_PALETTE_NUMBER, OBJECT_ENEMY, OBJECT_ENEMY_STAYS, OBJECT_LEADER, PARTY_IS_THERE,
    };

    fn empty_colours<'a>(
        figures: &'a [[u16; 12]],
        places: &'a [[[u16; 15]; 7]],
        windows: &'a [[u16; 8]],
        moves: &'a [[PlaceColourMove; 6]],
    ) -> FieldColoursTables<'a> {
        FieldColoursTables {
            figure_colours: figures,
            place_colours: places,
            window_design_colours: windows,
            moving_colours: moves,
            moving_colour_pictures: &[],
            moving_colour_lists: &[],
        }
    }

    #[test]
    fn prepare_without_enemies_gathers_the_party() {
        let mut state = FieldState::default();
        let mut game = Game::default();
        let mut request = BattleRequest::default();
        let map = FieldMap::default();
        let mut screen = [0u16; 256];
        let mut shown = [0u16; 256];
        let figures: Vec<[u16; 12]> = vec![];
        let places: Vec<[[u16; 15]; 7]> = vec![];
        let windows: Vec<[u16; 8]> = vec![];
        let moves: Vec<[PlaceColourMove; 6]> = vec![];
        let tables = empty_colours(&figures, &places, &windows, &moves);
        assert!(!field_prepare_battle(
            &mut state,
            &mut game,
            &mut request,
            &map,
            &mut screen,
            &mut shown,
            &tables,
        ));
        assert!(state.field_party.player_control);
        assert_eq!(state.field_party.gathering, PARTY_IS_THERE);
    }

    #[test]
    fn prepare_tells_battle_enemies_party_ground_and_arrival() {
        let mut state = FieldState::default();
        let mut game = Game::default();
        let mut request = BattleRequest {
            setup: 0x10,
            ..BattleRequest::default()
        };
        let mut map = FieldMap {
            layers: [MapLayer {
                columns: 64,
                rows: 64,
                column_mask: 63,
                row_mask: 63,
                there: true,
                ..MapLayer::default()
            }; 3],
            ..FieldMap::default()
        };
        map.ground[0][0].square_closed = true;
        map.ground[0][1].closed_to_objects = true;
        state.object_count = 2;
        state.field_party.members[0] = 0;
        state.field_objects[0] = FieldObject {
            object_type: OBJECT_LEADER,
            x: 0x0224,
            y: 0x0312,
            facing: FACE_DOWN,
            pose: 2,
            screen_x: 0x15,
            screen_y: 0x2A,
            drawing_state: 1,
            on_screen: true,
            ..FieldObject::default()
        };
        state.field_objects[1] = FieldObject {
            object_type: OBJECT_ENEMY_STAYS,
            kind: 9,
            look: FigureLook {
                figure: 7,
                colours: 2,
                size: LOOK_HUGE,
                ..FigureLook::default()
            },
            colours: 5,
            x: 0x0300,
            y: 0x0400,
            pose: 3,
            screen_x: 0x35,
            screen_y: 0x48,
            drawing_state: 1,
            on_screen: true,
            battle_place: 0,
            palette_number: 2,
            ..FieldObject::default()
        };
        state.dialogue.step = DIALOGUE_WAITS;
        state.object_palettes[1].meant[3] = 0xABCD;
        let mut screen = [0x1111u16; 256];
        let mut shown = [0u16; 256];
        let figures: Vec<[u16; 12]> = vec![];
        let places: Vec<[[u16; 15]; 7]> = vec![];
        let windows: Vec<[u16; 8]> = vec![];
        let moves: Vec<[PlaceColourMove; 6]> = vec![];
        let tables = empty_colours(&figures, &places, &windows, &moves);
        assert!(field_prepare_battle(
            &mut state,
            &mut game,
            &mut request,
            &map,
            &mut screen,
            &mut shown,
            &tables,
        ));
        assert_eq!(state.dialogue.step, DIALOGUE_NONE);
        assert_eq!(state.field_objects[0].upper_priority, 3);
        assert_eq!(state.field_objects[0].lower_priority, 3);
        assert_eq!(state.battle_objects[0], 1);
        assert_eq!(request.party[0].column, 2);
        assert_eq!(request.party[0].row, 3);
        assert_eq!(request.party[0].dot_x, 5);
        assert_eq!(request.party[0].dot_y, 10);
        assert_eq!(request.party[0].pose, 2);
        let enemy = request.enemies[0];
        assert!(enemy.there);
        assert_eq!(enemy.kind, 9);
        assert!(enemy.stays);
        assert!(!enemy.kept_back);
        assert_eq!(enemy.palette, 2);
        assert_eq!(enemy.picture_set, 7);
        assert_eq!(enemy.colours, 5);
        assert_eq!(enemy.place.column, 3);
        assert_eq!(enemy.place.row, 4);
        assert_eq!(enemy.place.dot_x, 5);
        assert_eq!(enemy.place.dot_y, 8);
        assert_eq!(enemy.place.pose, 0);
        assert_eq!(game.arrival.x, 2);
        assert_eq!(game.arrival.y, 3);
        assert_eq!(game.arrival.facing, FACE_DOWN);
        assert_eq!(state.field_screen.main, map.main);
        assert_eq!(state.field_screen.sub, map.sub);
        assert_eq!(state.field_screen.unmixed, ColourRegion::Never);
        assert_eq!(request.walls[0][0][0], CLOSED);
        assert_eq!(request.walls[1][0][1], CLOSED);
        assert_eq!(request.walls[0][0][1], 0);
        assert_eq!(shown, screen);
        assert_eq!(state.object_palettes[1].shown[3], 0xABCD);
    }

    #[test]
    fn hidden_enemy_takes_a_palette_and_is_kept_back() {
        let mut state = FieldState::default();
        let mut game = Game::default();
        let mut request = BattleRequest::default();
        let map = FieldMap {
            layers: [MapLayer {
                columns: 64,
                rows: 64,
                column_mask: 63,
                row_mask: 63,
                there: true,
                ..MapLayer::default()
            }; 3],
            ..FieldMap::default()
        };
        state.object_count = 2;
        state.field_objects[1] = FieldObject {
            object_type: OBJECT_ENEMY,
            x: 0x0200,
            y: 0x0300,
            drawing_state: -1,
            battle_place: 0,
            palette_number: NO_PALETTE_NUMBER,
            colours: 5,
            look: FigureLook {
                figure: 3,
                colours: 1,
                size: 0,
                ..FigureLook::default()
            },
            ..FieldObject::default()
        };
        let mut screen = [0u16; 256];
        let mut shown = [0u16; 256];
        let figures: Vec<[u16; 12]> = vec![];
        let places: Vec<[[u16; 15]; 7]> = vec![];
        let windows: Vec<[u16; 8]> = vec![];
        let moves: Vec<[PlaceColourMove; 6]> = vec![];
        let tables = empty_colours(&figures, &places, &windows, &moves);
        assert!(field_prepare_battle(
            &mut state,
            &mut game,
            &mut request,
            &map,
            &mut screen,
            &mut shown,
            &tables,
        ));
        assert!(request.enemies[0].kept_back);
        assert_ne!(request.enemies[0].palette, 0);
        assert_eq!(state.field_objects[1].palette_number, request.enemies[0].palette);
        assert_ne!(state.field_objects[1].palette_number, NO_PALETTE_NUMBER);
    }
}
