//! `field_sound.c`: what the map itself asks of the sound program: a place's
//! music, doors and chests, and the change of music around a battle.

use crate::data::tables::field::PlaceRecord;
use crate::field::{party_object, FieldState};
use crate::sound::{
    SOUND_EFFECT_LOWER, SOUND_EFFECT_LOWER_VOLUME, SOUND_EFFECT_SET, SOUND_EFFECT_VOLUME,
    SOUND_FULL, SOUND_MIDDLE, SOUND_SONG, SOUND_SONG_KEEP, SOUND_SONG_SECOND_PART,
    SOUND_SONG_VOLUME, SoundEffectSet,
};
use crate::system::game::{
    BATTLE_MAY_BE_LOST, BATTLE_MUSIC_PLAYS_ON, BattleRequest, BattleResult, Game, story_byte,
};

/// What the map's music code asks of the sound module.
pub trait FieldMusicHost {
    fn sound_request(&mut self, command: u8, value_1: u8, value_2: u8, value_3: u8);
    fn sound_want_effect_set(&mut self, set: SoundEffectSet);
}

/// `FieldStartMusic`: starts the music of the place being entered.
pub fn field_start_music(
    state: &FieldState,
    game: &mut Game,
    place: &PlaceRecord,
    host: &mut dyn FieldMusicHost,
) {
    const MUSIC_STAYS: u8 = 0x80;
    let _ = state;
    if game.story[story_byte::BATTLE_SONG_OFF] == 0 {
        host.sound_request(SOUND_SONG_VOLUME, 0, SOUND_FULL, 0xFF);
        if place.song & MUSIC_STAYS != 0 {
            return;
        }
        game.song = place.song;
    }
    host.sound_request(SOUND_SONG, game.song, 0, 0);
}

fn play_at_leader(state: &FieldState, sound: u8, host: &mut dyn FieldMusicHost) {
    let screen_x = party_object(state, 0)
        .and_then(|object| state.field_objects.get(object))
        .map_or(SOUND_MIDDLE, |leader| leader.screen_x as u8);
    host.sound_request(SOUND_EFFECT_LOWER, sound, screen_x, 0);
}

/// `FieldPlayDoorSound`: plays the sound of an opening door.
pub fn field_play_door_sound(state: &FieldState, host: &mut dyn FieldMusicHost) {
    play_at_leader(state, state.field_doors.door_sound, host);
}

/// `FieldPlayChestSound`: plays the sound of an opening chest.
pub fn field_play_chest_sound(state: &FieldState, host: &mut dyn FieldMusicHost) {
    play_at_leader(state, state.field_doors.chest_sound, host);
}

/// `FieldBattleMusic`: changes from the place's music to the battle's.
pub fn field_battle_music(
    state: &FieldState,
    request: &BattleRequest,
    host: &mut dyn FieldMusicHost,
) {
    if request.options & BATTLE_MUSIC_PLAYS_ON != 0 {
        host.sound_request(
            SOUND_EFFECT_SET,
            SoundEffectSet::SetOfBattles.as_u8(),
            0,
            0,
        );
        return;
    }
    host.sound_want_effect_set(SoundEffectSet::SetOfBattles);
    host.sound_request(SOUND_SONG_KEEP, state.battle_song, 0, 0);
}

fn change_song(
    host: &mut dyn FieldMusicHost,
    command: u8,
    song: u8,
    steps: u8,
) {
    host.sound_want_effect_set(SoundEffectSet::SetOfPlaces);
    host.sound_request(SOUND_SONG_VOLUME, 0, 0, 0xFF);
    host.sound_request(command, song, 0, 0);
    host.sound_request(SOUND_SONG_VOLUME, steps, SOUND_FULL, 0xFF);
    host.sound_request(SOUND_EFFECT_VOLUME, 0, SOUND_FULL, 0);
    host.sound_request(SOUND_EFFECT_LOWER_VOLUME, 0, SOUND_FULL, 0);
}

/// `FieldMusicBack`: changes the music after a battle.
pub fn field_music_back(
    game: &Game,
    request: &BattleRequest,
    host: &mut dyn FieldMusicHost,
) {
    const SONG_OF_DEFEAT: u8 = 0x26;
    const STEPS_OF_DEFEAT: u8 = 0x80;
    const STEPS_OF_PLACE: u8 = 0x40;
    if game.story[story_byte::BATTLE_RESULT] == BattleResult::Lost as u8
        && request.options & BATTLE_MAY_BE_LOST == 0
    {
        change_song(host, SOUND_SONG_KEEP, SONG_OF_DEFEAT, STEPS_OF_DEFEAT);
    } else if request.options & BATTLE_MUSIC_PLAYS_ON != 0 {
        host.sound_request(
            SOUND_EFFECT_SET,
            SoundEffectSet::SetOfPlaces.as_u8(),
            0,
            0,
        );
    } else {
        change_song(host, SOUND_SONG_SECOND_PART, game.song, STEPS_OF_PLACE);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::field::{FieldObject, FieldState, NO_OBJECT, WalkStep};
    use crate::system::game::{BattleRequest, BattleResult, Game, story_byte};

    struct Host {
        requests: Vec<(u8, u8, u8, u8)>,
        sets: Vec<SoundEffectSet>,
    }
    impl FieldMusicHost for Host {
        fn sound_request(&mut self, command: u8, value_1: u8, value_2: u8, value_3: u8) {
            self.requests.push((command, value_1, value_2, value_3));
        }
        fn sound_want_effect_set(&mut self, set: SoundEffectSet) {
            self.sets.push(set);
        }
    }

    #[test]
    fn field_music_and_sounds_follow_place_story_and_battle() {
        let _ = WalkStep::default();
        let mut state = FieldState::default();
        let mut game = Game::default();
        let mut host = Host {
            requests: Vec::new(),
            sets: Vec::new(),
        };
        let place = PlaceRecord {
            song: 0x12,
            ..PlaceRecord::default()
        };
        field_start_music(&state, &mut game, &place, &mut host);
        assert_eq!(game.song, 0x12);
        assert_eq!(host.requests[0], (SOUND_SONG_VOLUME, 0, SOUND_FULL, 0xFF));
        assert_eq!(host.requests[1], (SOUND_SONG, 0x12, 0, 0));
        host.requests.clear();
        let stays = PlaceRecord {
            song: 0x80 | 3,
            ..PlaceRecord::default()
        };
        field_start_music(&state, &mut game, &stays, &mut host);
        assert_eq!(game.song, 0x12);
        assert_eq!(host.requests.len(), 1);
        game.story[story_byte::BATTLE_SONG_OFF] = 1;
        host.requests.clear();
        field_start_music(&state, &mut game, &place, &mut host);
        assert_eq!(host.requests, vec![(SOUND_SONG, 0x12, 0, 0)]);
        state.field_party.members = [0, NO_OBJECT, NO_OBJECT];
        state.field_objects[0] = FieldObject {
            screen_x: 0x20,
            ..FieldObject::default()
        };
        state.field_doors.door_sound = 5;
        state.field_doors.chest_sound = 6;
        host.requests.clear();
        field_play_door_sound(&state, &mut host);
        field_play_chest_sound(&state, &mut host);
        assert_eq!(host.requests[0], (SOUND_EFFECT_LOWER, 5, 0x20, 0));
        assert_eq!(host.requests[1], (SOUND_EFFECT_LOWER, 6, 0x20, 0));
        state.field_party.members = [NO_OBJECT; 3];
        host.requests.clear();
        field_play_door_sound(&state, &mut host);
        assert_eq!(host.requests[0], (SOUND_EFFECT_LOWER, 5, SOUND_MIDDLE, 0));
        state.battle_song = 9;
        let request = BattleRequest {
            options: BATTLE_MUSIC_PLAYS_ON,
            ..BattleRequest::default()
        };
        host.requests.clear();
        field_battle_music(&state, &request, &mut host);
        assert_eq!(host.requests[0], (SOUND_EFFECT_SET, 1, 0, 0));
        let request = BattleRequest::default();
        host.requests.clear();
        field_battle_music(&state, &request, &mut host);
        assert_eq!(host.sets, vec![SoundEffectSet::SetOfBattles]);
        assert_eq!(host.requests[0], (SOUND_SONG_KEEP, 9, 0, 0));
        game.story[story_byte::BATTLE_RESULT] = BattleResult::Lost as u8;
        host.requests.clear();
        host.sets.clear();
        field_music_back(&game, &request, &mut host);
        assert_eq!(host.sets, vec![SoundEffectSet::SetOfPlaces]);
        assert_eq!(host.requests[1], (SOUND_SONG_KEEP, 0x26, 0, 0));
        assert_eq!(host.requests[2], (SOUND_SONG_VOLUME, 0x80, SOUND_FULL, 0xFF));
        game.story[story_byte::BATTLE_RESULT] = BattleResult::Won as u8;
        let request = BattleRequest {
            options: BATTLE_MUSIC_PLAYS_ON,
            ..BattleRequest::default()
        };
        host.requests.clear();
        field_music_back(&game, &request, &mut host);
        assert_eq!(host.requests[0], (SOUND_EFFECT_SET, 0, 0, 0));
        let request = BattleRequest::default();
        host.requests.clear();
        field_music_back(&game, &request, &mut host);
        assert_eq!(host.requests[1], (SOUND_SONG_SECOND_PART, 0x12, 0, 0));
        assert_eq!(host.requests[2], (SOUND_SONG_VOLUME, 0x40, SOUND_FULL, 0xFF));
    }
}
