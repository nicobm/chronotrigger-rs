//! `event_start.c`: getting a place's event script ready: taking it from
//! the data, giving every object its first values, and running the start-up
//! part of each object's script.

use crate::data::tables::field::{
    FieldScriptsTables, PlaceRecord, OWN_GATHER_BYTES, OWN_SCRIPT_BYTES, OWN_SHORT_AT,
    OWN_SHORT_BYTES, OWN_WALK_AT, OWN_WALK_BYTES,
};
use crate::field::event_movies::{WAY_MOVIE, WAY_NONE};
use crate::field::object_rows::{NO_ROW_FIELD, object_lists_clear};
use crate::field::sprite_palettes::object_palettes_free;
use crate::field::{
    FieldObject, FieldState, ANIMATE_BY_MOVEMENT, EVENT_LEVELS, FIELD_OBJECTS, NO_COLOUR_EFFECT,
    NO_OBJECT, NO_PALETTE_NUMBER, NO_PLACE_YET, NO_POSE, OBJECT_BARE, OWN_SCRIPT_GATHER,
    OWN_SCRIPT_PUSH, OWN_SCRIPT_WALK, OWN_SCRIPT_WALK_APART, PARTY_STAYS,
};
use crate::system::game::{Game, PARTY};

/// What starting a place asks of the object scripts and party trail.
pub trait FieldStartHost {
    fn event_restart_object(&mut self, state: &mut FieldState, object: u8);
    fn event_run_place_script(&mut self, state: &mut FieldState);
    fn party_trail_start(&mut self, state: &mut FieldState, game: &Game);
    fn object_states_clear(&mut self, state: &mut FieldState);
}

fn write_place_script(state: &mut FieldState, game: &Game, script: &[u8]) {
    let bytes = if script.is_empty() {
        0
    } else {
        (script.len() - 1).min(usize::from(OWN_SCRIPT_GATHER))
    };
    state.script_data[..usize::from(OWN_SCRIPT_GATHER)].fill(0);
    state.object_count = 0;
    if !script.is_empty() {
        if let Some(source) = script.get(1..1 + bytes)
            && let Some(dest) = state.script_data.get_mut(..bytes)
        {
            dest.copy_from_slice(source);
        }
        let count = script[0];
        state.object_count = if usize::from(count) < FIELD_OBJECTS {
            count
        } else {
            u8::try_from(FIELD_OBJECTS).unwrap_or(0)
        };
    }
    state.script_place = game.arrival.place;
    state.script_size = script.len() as u32;
}

fn copy_own(
    state: &mut FieldState,
    own: &[u8],
    source_at: usize,
    source_len: usize,
    dest_at: usize,
) {
    let Some(source) = own.get(source_at..source_at + source_len) else {
        return;
    };
    if let Some(dest) = state
        .script_data
        .get_mut(dest_at..dest_at + source_len)
    {
        dest.copy_from_slice(source);
    }
}

fn add_own_scripts(state: &mut FieldState, own: &[u8]) {
    state.script_data[usize::from(OWN_SCRIPT_GATHER)..].fill(0);
    copy_own(
        state,
        own,
        0,
        OWN_GATHER_BYTES,
        usize::from(OWN_SCRIPT_GATHER),
    );
    for member in 0..PARTY {
        copy_own(
            state,
            own,
            OWN_WALK_AT,
            OWN_WALK_BYTES,
            usize::from(OWN_SCRIPT_WALK) + member * usize::from(OWN_SCRIPT_WALK_APART),
        );
    }
    copy_own(
        state,
        own,
        OWN_SHORT_AT,
        OWN_SHORT_BYTES,
        usize::from(OWN_SCRIPT_PUSH),
    );
}

/// `EventLoadScript`: takes the event script of the place that `game.arrival`
/// names.
pub fn event_load_script(
    state: &mut FieldState,
    game: &Game,
    place: &PlaceRecord,
    scripts: &FieldScriptsTables<'_>,
) {
    let script = scripts
        .place_scripts
        .get(usize::from(place.script))
        .unwrap_or(&[]);
    if game.arrival.place == state.script_place && script.len() as u32 != state.script_size {
        return;
    }
    write_place_script(state, game, script);
}

fn place_is_left(state: &FieldState) -> bool {
    state.field_leaves.way != WAY_NONE && state.field_leaves.way != WAY_MOVIE
}

fn new_object(there: bool) -> FieldObject {
    const TURN_EVERY: u8 = 4;
    const USUAL_SPEED: u8 = 0x10;
    FieldObject {
        object_type: OBJECT_BARE,
        out_of_play: !there,
        x: NO_PLACE_YET,
        y: NO_PLACE_YET,
        speed: USUAL_SPEED,
        keeps_off_closed: true,
        stops_for_objects: true,
        drawing_state: 1,
        animation_kind: ANIMATE_BY_MOVEMENT,
        pose: NO_POSE,
        depth_by_ground: true,
        palette_number: NO_PALETTE_NUMBER,
        colour_effect: NO_COLOUR_EFFECT,
        row: NO_ROW_FIELD,
        before: NO_OBJECT,
        after: NO_OBJECT,
        battle_place: NO_OBJECT,
        level: (EVENT_LEVELS - 1) as u8,
        script_delay: TURN_EVERY,
        ..FieldObject::default()
    }
}

fn start_objects(
    state: &mut FieldState,
    host: &mut dyn FieldStartHost,
) {
    state.event_variables.fill(0);
    state.field_party.sending = PARTY_STAYS;
    state.field_party.gathering = PARTY_STAYS;
    state.field_party.trail = [crate::field::TrailStep::default(); crate::field::TRAIL_STEPS];
    state.script_queue_first = NO_OBJECT;
    state.script_queue_last = NO_OBJECT;
    state.script_queue_next.fill(NO_OBJECT);
    let count = usize::from(state.object_count);
    for (n, object) in state.field_objects.iter_mut().enumerate() {
        *object = new_object(n < count);
    }
    for n in 0..count.min(FIELD_OBJECTS) {
        if place_is_left(state) {
            break;
        }
        host.event_restart_object(state, n as u8);
    }
}

/// `EventStartPlace`: sets every object of a place going as the party comes in.
pub fn event_start_place(
    state: &mut FieldState,
    game: &Game,
    place: &PlaceRecord,
    scripts: &FieldScriptsTables<'_>,
    host: &mut dyn FieldStartHost,
) {
    let script = scripts
        .place_scripts
        .get(usize::from(place.script))
        .unwrap_or(&[]);
    write_place_script(state, game, script);
    add_own_scripts(state, &scripts.own_scripts);
    object_palettes_free(state);
    object_lists_clear(state);
    host.object_states_clear(state);
    start_objects(state, host);
    if place_is_left(state) {
        return;
    }
    host.party_trail_start(state, game);
    host.event_run_place_script(state);
}

const _: () = {
    let _ = OWN_SCRIPT_BYTES;
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::format::BlockSet;
    use crate::data::tables::field::{DIALOGUE_LISTS, FieldScriptsTables, PlaceRecord};
    use crate::field::{FieldState, NO_OBJECT, PARTY_ALL_STARTED};
    use crate::system::game::Game;

    struct Host {
        restarted: Vec<u8>,
        ran_place: usize,
        trails: usize,
        cleared: usize,
        leave_during_start: bool,
    }
    impl FieldStartHost for Host {
        fn event_restart_object(&mut self, state: &mut FieldState, object: u8) {
            self.restarted.push(object);
            if self.leave_during_start {
                state.field_leaves.leave(WAY_SCENE, 1);
            }
        }
        fn event_run_place_script(&mut self, _state: &mut FieldState) {
            self.ran_place += 1;
        }
        fn party_trail_start(&mut self, _state: &mut FieldState, _game: &Game) {
            self.trails += 1;
        }
        fn object_states_clear(&mut self, _state: &mut FieldState) {
            self.cleared += 1;
        }
    }

    const WAY_SCENE: u8 = 2;

    fn scripts(script_bytes: &'static [u8], own: Vec<u8>) -> FieldScriptsTables<'static> {
        FieldScriptsTables {
            place_scripts: BlockSet::from_parts(vec![0, script_bytes.len() as u32], script_bytes),
            own_scripts: own,
            dialogue_texts: std::array::from_fn(|_| BlockSet::from_parts(vec![0, 0], &[])),
            chest_texts: BlockSet::from_parts(vec![0, 0], &[]),
        }
    }

    #[test]
    fn place_script_loads_objects_and_own_scripts() {
        let mut state = FieldState::default();
        let mut game = Game::default();
        let place = PlaceRecord {
            script: 0,
            ..PlaceRecord::default()
        };
        let script_bytes = static_script();
        let mut own = vec![0u8; OWN_SCRIPT_BYTES];
        for (n, byte) in own.iter_mut().enumerate() {
            *byte = n as u8 + 1;
        }
        let tables = scripts(script_bytes, own);
        game.arrival.place = 0x12;
        event_load_script(&mut state, &game, &place, &tables);
        assert_eq!(state.object_count, 2);
        assert_eq!(state.script_place, 0x12);
        assert_eq!(state.script_size, script_bytes.len() as u32);
        assert_eq!(&state.script_data[..5], &[0xAA, 0xBB, 0xCC, 0xDD, 0xEE]);
        let mut host = Host {
            restarted: Vec::new(),
            ran_place: 0,
            trails: 0,
            cleared: 0,
            leave_during_start: false,
        };
        event_start_place(&mut state, &game, &place, &tables, &mut host);
        assert_eq!(host.restarted, vec![0, 1]);
        assert_eq!(host.ran_place, 1);
        assert_eq!(host.trails, 1);
        assert_eq!(host.cleared, 1);
        assert_eq!(state.field_party.sending, PARTY_STAYS);
        assert_eq!(state.field_party.gathering, PARTY_STAYS);
        assert_eq!(state.field_objects[0].object_type, OBJECT_BARE);
        assert_eq!(state.field_objects[0].speed, 0x10);
        assert_eq!(state.field_objects[0].level, (EVENT_LEVELS - 1) as u8);
        assert_eq!(state.field_objects[0].script_delay, 4);
        assert_eq!(state.field_objects[0].palette_number, NO_PALETTE_NUMBER);
        assert_eq!(state.field_objects[0].colour_effect, NO_COLOUR_EFFECT);
        assert_eq!(state.field_objects[0].battle_place, NO_OBJECT);
        assert_eq!(state.field_objects[0].row, NO_ROW_FIELD);
        assert_eq!(state.script_data[usize::from(OWN_SCRIPT_GATHER)], 1);
        assert_eq!(state.script_data[usize::from(OWN_SCRIPT_WALK)], OWN_WALK_AT as u8 + 1);
        assert_eq!(state.script_data[usize::from(OWN_SCRIPT_WALK) + usize::from(OWN_SCRIPT_WALK_APART)], 26);
        assert_eq!(state.script_data[usize::from(OWN_SCRIPT_WALK) + 2 * usize::from(OWN_SCRIPT_WALK_APART)], 26);
        assert_eq!(state.script_data[usize::from(OWN_SCRIPT_PUSH)], OWN_SHORT_AT as u8 + 1);
        let mut leave_host = Host {
            restarted: Vec::new(),
            ran_place: 0,
            trails: 0,
            cleared: 0,
            leave_during_start: true,
        };
        state.field_leaves.way = WAY_NONE;
        event_start_place(&mut state, &game, &place, &tables, &mut leave_host);
        assert_eq!(leave_host.restarted, vec![0]);
        assert_eq!(leave_host.ran_place, 0);
        assert_eq!(leave_host.trails, 0);
        let _ = DIALOGUE_LISTS;
        let _ = PARTY_ALL_STARTED;
    }

    fn static_script() -> &'static [u8] {
        &[2, 0xAA, 0xBB, 0xCC, 0xDD, 0xEE]
    }
}
