//! Loops and jumps in a track, and the look ahead along them
//! (`driver/track_jumps.c`).
//!
//! A track has four places for loops and uses them in a ring, so a fifth
//! inside the others would take the first one's.

use crate::data::sound_tables::{SoundEvent, SoundEventKind};

use super::main::SoundDriver;
use super::track_switches::end_slur_and_roll;
use super::{LOOP_SLOTS, Loop, Track};

/// The loop around this one.
fn loop_around(loop_index: u8) -> u8 {
    ((loop_index as usize + LOOP_SLOTS - 1) % LOOP_SLOTS) as u8
}

/// Starts a loop: what follows is played `passes` times, or for ever for 0.
pub fn start_loop(track: &mut Track, passes: u8) {
    track.loop_index = ((track.loop_index as usize + 1) % LOOP_SLOTS) as u8;
    if let Some(slot) = track.loops.get_mut(track.loop_index as usize) {
        *slot = Loop {
            start: track.next,
            passes_left: passes,
            pass: 1,
        };
    }
}

/// The end of a loop: goes back, or on after the last pass.
pub fn end_loop(track: &mut Track) {
    let index = track.loop_index as usize;
    let Some(loop_slot) = track.loops.get(index).copied() else {
        return;
    };
    if let Some(slot) = track.loops.get_mut(index) {
        slot.pass = slot.pass.wrapping_add(1);
    }
    if loop_slot.passes_left == 1 {
        track.loop_index = loop_around(track.loop_index);
        return;
    }
    if let Some(slot) = track.loops.get_mut(index)
        && slot.passes_left != 0
    {
        slot.passes_left -= 1;
    }
    track.next = loop_slot.start;
}

/// Leaves a loop for another place on a given pass, for repeats with different
/// endings.
///
/// On the loop's last pass that is the end of it. On an earlier one the loop is
/// still there, and its end can come later at the other place.
pub fn jump_on_pass(track: &mut Track, event: &SoundEvent) {
    let Some(loop_slot) = track.loops.get(track.loop_index as usize).copied() else {
        return;
    };
    if loop_slot.pass != event.value {
        return;
    }
    if loop_slot.passes_left == 1 {
        track.loop_index = loop_around(track.loop_index);
    }
    track.next = event.target;
}

impl SoundDriver {
    /// Goes on somewhere else once things in the game have come to a given
    /// level, and else plays on.
    pub fn jump_at_level(&mut self, track: &mut Track, event: &SoundEvent) {
        if self.song_level >= event.value {
            track.next = event.target;
        }
    }

    /// Looks ahead in a track for its next note, tie, rest or end without
    /// playing anything, so that the note in hand knows how it will end.
    ///
    /// Loops and jumps are followed as they will go. A slur or a roll that
    /// starts or ends on the way ends the one under way now, so that its last
    /// note is let go. So does a new instrument, and the look ahead goes no
    /// further than that: it takes it for a note, so that a tie behind it does
    /// not hold the note in hand. That can be heard, and is kept.
    pub fn find_next_note(&mut self, track: &mut Track) -> SoundEventKind {
        const CLOCKS_OF_COMMAND_AHEAD: u32 = 65;
        let mut at = track.next;
        let mut in_loop = track.loop_index;
        loop {
            let Some(event) = super::super::tables()
                .and_then(|t| t.event(at as usize))
                .copied()
            else {
                return SoundEventKind::End;
            };
            let Some(loop_slot) = track.loops.get(in_loop as usize).copied() else {
                return SoundEventKind::End;
            };
            at = at.wrapping_add(1);
            if event.kind > SoundEventKind::Rest as u8 {
                self.count_work(track, CLOCKS_OF_COMMAND_AHEAD);
            }
            if event.kind > SoundEventKind::Expression as u8 {
                continue;
            }
            match event.kind() {
                SoundEventKind::Note => return SoundEventKind::Note,
                SoundEventKind::Tie => return SoundEventKind::Tie,
                SoundEventKind::Rest => return SoundEventKind::Rest,
                SoundEventKind::End => return SoundEventKind::End,
                SoundEventKind::Instrument => {
                    end_slur_and_roll(track);
                    return SoundEventKind::Note;
                }
                SoundEventKind::SlurOn
                | SoundEventKind::SlurOff
                | SoundEventKind::RollOn
                | SoundEventKind::RollOff => {
                    end_slur_and_roll(track);
                }
                SoundEventKind::Jump | SoundEventKind::EffectTrack => {
                    at = event.target;
                }
                SoundEventKind::JumpAtLevel => {
                    if self.song_level >= event.value {
                        at = event.target;
                    }
                }
                SoundEventKind::LoopEnd => {
                    if loop_slot.passes_left == 1 {
                        in_loop = loop_around(in_loop);
                    } else {
                        at = loop_slot.start;
                    }
                }
                SoundEventKind::JumpOnPass if loop_slot.pass == event.value => {
                    at = event.target;
                    if loop_slot.passes_left == 1 {
                        in_loop = loop_around(in_loop);
                    }
                }
                _ => {}
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loop_ring_and_passes() {
        let mut track = Track {
            next: 10,
            ..Track::default()
        };
        start_loop(&mut track, 2);
        assert_eq!(track.loop_index, 1);
        let slot = track.loops[1];
        assert_eq!(slot.start, 10);
        assert_eq!(slot.passes_left, 2);
        assert_eq!(slot.pass, 1);

        // First end: back to start, one pass left, pass becomes 2.
        track.next = 20;
        end_loop(&mut track);
        assert_eq!(track.next, 10);
        assert_eq!(track.loops[1].passes_left, 1);
        assert_eq!(track.loops[1].pass, 2);

        // Second end: leaves the loop.
        end_loop(&mut track);
        assert_eq!(track.loop_index, 0);
        assert_eq!(track.loops[1].passes_left, 1);
    }

    #[test]
    fn jump_on_pass_only_takes_matching_pass() {
        let mut track = Track {
            next: 10,
            ..Track::default()
        };
        start_loop(&mut track, 1);
        let event = SoundEvent {
            target: 99,
            kind: SoundEventKind::JumpOnPass as u8,
            value: 2,
            ..SoundEvent::default()
        };
        jump_on_pass(&mut track, &event);
        assert_eq!(track.next, 10); // pass 1, no match
        assert_eq!(track.loop_index, 1);

        let event = SoundEvent {
            value: 1,
            ..event
        };
        jump_on_pass(&mut track, &event);
        assert_eq!(track.next, 99);
        assert_eq!(track.loop_index, 0); // last pass leaves the loop
    }
}
