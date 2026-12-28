//! The commands for a track's volume and where it stands between left and
//! right (`driver/track_levels.c`).

use super::sound_fades::fade_start;
use super::{Layer, Track};

/// Sets the second volume of a song's track, for swells inside the volume it
/// has.
pub fn set_expression(track: &mut Track, value: u8) {
    track.expression = value;
    track.volume_changed = true;
}

/// Brings a track's volume to a new one, 0 to 127, over some ticks, or at once
/// for 0.
pub fn fade_track_volume(track: &mut Track, ticks: u8, value: u8) {
    fade_start(&mut track.volume, value as i32, ticks);
    if ticks == 0 {
        track.volume_changed = true;
    }
}

/// Moves a track to another place between left, 0, and right, 254, over some
/// ticks, or at once for 0. An effect stays where it was started.
pub fn fade_track_pan(track: &mut Track, ticks: u8, value: u8) {
    if track.layer != Layer::Song {
        return;
    }
    fade_start(&mut track.pan, value as i32, ticks);
    if ticks == 0 {
        track.volume_changed = true;
    }
}
