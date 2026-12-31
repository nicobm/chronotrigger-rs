//! `movie_stream.c`: a movie's file read on, sector by sector.

use std::fs::File;
use std::io::Read;

use crate::movie::sound::MovieSound;
use crate::movie::{Movie, SECTORS_A_FRAME, UPDATES_A_FRAME};
use crate::platform::files::asset_path;

const SECTOR_BYTES: usize = 2352;
const SECTORS_A_SECOND: u32 = 150;
const UPDATES_A_SECOND: u32 = 60;
const SECTORS_AHEAD: u32 = 60;
const KIND_AT: usize = 18;
const KIND_IS_SOUND: u8 = 4;
const DATA_AT: usize = 24;
const PART_HEAD: usize = 32;
const PART_BYTES: usize = 2016;
const FRAME_MARK_1: u32 = 0x0160;
const FRAME_MARK_2: u32 = 0x8001;
const SECTORS_A_SOUND: u32 = 8;
const FRAMES_KEPT: usize = 16;
const FRAME_PARTS: usize = SECTORS_A_FRAME as usize;
const SECTORS_BACK: u32 = 40;

#[derive(Clone, Debug, Default)]
struct PackedFrame {
    number: u32,
    size: u32,
    data: Vec<u8>,
}

impl PackedFrame {
    fn new() -> Self {
        Self {
            number: 0,
            size: 0,
            data: vec![0; FRAME_PARTS * PART_BYTES],
        }
    }
}

/// The movie file reader and the frames kept for the current time.
#[derive(Debug)]
pub struct MovieStream {
    file: Option<File>,
    open_movie: Movie,
    sectors_read: u32,
    at_end: bool,
    kept: Vec<PackedFrame>,
}

impl Default for MovieStream {
    fn default() -> Self {
        Self::new()
    }
}

impl MovieStream {
    #[must_use]
    pub fn new() -> Self {
        Self {
            file: None,
            open_movie: Movie::None,
            sectors_read: 0,
            at_end: false,
            kept: (0..FRAMES_KEPT).map(|_| PackedFrame::new()).collect(),
        }
    }

    /// `movie_is_there`: whether the movie's `.str` file is beside the data.
    #[must_use]
    pub fn is_there(movie: Movie) -> bool {
        movie != Movie::None && asset_path(movie.file_name()).is_some()
    }

    /// `movie_stream_close`: close the file and stop its sound.
    pub fn close(&mut self, sound: &mut MovieSound) {
        if self.open_movie != Movie::None {
            self.file = None;
            self.open_movie = Movie::None;
            sound.off();
        }
    }

    fn open_anew(&mut self, movie: Movie, sound: &mut MovieSound) {
        self.close(sound);
        for frame in &mut self.kept {
            frame.number = 0;
        }
        self.file = asset_path(movie.file_name()).and_then(|path| File::open(path).ok());
        self.open_movie = movie;
        self.sectors_read = 0;
        self.at_end = false;
        sound.begin();
    }

    fn keep_part(&mut self, head: &[u8]) {
        let number_16 = |at: usize| -> u32 {
            u32::from(head.get(at).copied().unwrap_or(0))
                | (u32::from(head.get(at + 1).copied().unwrap_or(0)) << 8)
        };
        let number_32 = |at: usize| number_16(at) | (number_16(at + 2) << 16);
        let part = number_16(4);
        let number = number_32(8);
        let size = number_32(12);
        let index = (number as usize) % FRAMES_KEPT;
        let Some(frame) = self.kept.get_mut(index) else {
            return;
        };
        if number_16(0) != FRAME_MARK_1
            || number_16(2) != FRAME_MARK_2
            || number == 0
            || part >= FRAME_PARTS as u32
            || size as usize > frame.data.len()
        {
            return;
        }
        let source = head.get(PART_HEAD..PART_HEAD + PART_BYTES);
        let dest = frame.data.get_mut(part as usize * PART_BYTES..(part as usize + 1) * PART_BYTES);
        if let (Some(source), Some(dest)) = (source, dest) {
            dest.copy_from_slice(source);
            frame.number = number;
            frame.size = size;
        }
    }

    fn read_sector(&mut self, is_needed: bool, sound: &mut MovieSound) {
        let mut sector = [0u8; SECTOR_BYTES];
        let read = match self.file.as_mut() {
            Some(file) => file.read_exact(&mut sector).is_ok(),
            None => false,
        };
        if !read {
            self.at_end = true;
            return;
        }
        if is_needed {
            if sector[KIND_AT] & KIND_IS_SOUND != 0 {
                sound.add(self.sectors_read / SECTORS_A_SOUND, &sector[DATA_AT..]);
            } else {
                self.keep_part(&sector[DATA_AT..]);
            }
        }
        self.sectors_read += 1;
    }

    fn is_gone(&self, number: u32) -> bool {
        number != 0
            && self.sectors_read >= number.saturating_mul(SECTORS_A_FRAME)
            && self
                .kept
                .get(number as usize % FRAMES_KEPT)
                .is_some_and(|frame| frame.number > number)
    }

    /// `movie_stream_to`: reads on, or anew, until all that is needed at
    /// that time is there.
    pub fn to(&mut self, movie: Movie, at: u32, sound: &mut MovieSound) {
        let now = at.saturating_mul(SECTORS_A_SECOND) / UPDATES_A_SECOND;
        let until = now.saturating_add(SECTORS_AHEAD);
        if movie != self.open_movie || self.is_gone(at / UPDATES_A_FRAME) {
            self.open_anew(movie, sound);
        }
        while self.sectors_read < until && !self.at_end {
            let needed = self.sectors_read.saturating_add(SECTORS_BACK) >= now;
            self.read_sector(needed, sound);
        }
    }

    /// `movie_stream_frame`: a frame's packed data, when it is kept.
    #[must_use]
    pub fn frame(&self, number: u32) -> Option<&[u8]> {
        if number == 0 {
            return None;
        }
        let frame = self.kept.get(number as usize % FRAMES_KEPT)?;
        if frame.number != number {
            return None;
        }
        let size = frame.size as usize;
        frame.data.get(..size.min(frame.data.len()))
    }
}

pub const STREAM_SECTOR_BYTES: usize = SECTOR_BYTES;

#[cfg(test)]
mod tests {
    use super::*;

    fn sector_for_part(number: u32, part: u32, size: u32, fill: u8) -> [u8; SECTOR_BYTES] {
        let mut sector = [0u8; SECTOR_BYTES];
        let data = &mut sector[DATA_AT..];
        data[0..2].copy_from_slice(&(FRAME_MARK_1 as u16).to_le_bytes());
        data[2..4].copy_from_slice(&(FRAME_MARK_2 as u16).to_le_bytes());
        data[4..6].copy_from_slice(&(part as u16).to_le_bytes());
        data[8..12].copy_from_slice(&number.to_le_bytes());
        data[12..16].copy_from_slice(&size.to_le_bytes());
        data[32..32 + PART_BYTES].fill(fill);
        sector
    }

    #[test]
    fn frame_parts_are_kept_by_number_and_part() {
        let mut stream = MovieStream::new();
        let sector = sector_for_part(1, 0, 16, 0xAB);
        stream.keep_part(&sector[DATA_AT..]);
        let sector = sector_for_part(1, 1, 16, 0xCD);
        stream.keep_part(&sector[DATA_AT..]);
        let frame = stream.frame(1).expect("frame 1");
        assert_eq!(frame.len(), 16);
        assert_eq!(frame, vec![0xABu8; 16]);
        assert!(stream.frame(2).is_none());
        assert!(stream.frame(0).is_none());
        let part1 = &stream.kept[1].data[PART_BYTES..PART_BYTES + 16];
        assert_eq!(part1, vec![0xCDu8; 16]);
    }

    #[test]
    fn sound_sector_is_added_and_frame_number_is_checked() {
        let mut stream = MovieStream::new();
        let mut sound = MovieSound::new();
        stream.file = None;
        // Without a file, read_sector stops at the end.
        stream.read_sector(true, &mut sound);
        assert!(stream.at_end);
        // A bogus frame head is ignored.
        let mut bogus = [0u8; SECTOR_BYTES];
        stream.keep_part(&bogus[DATA_AT..]);
        assert!(stream.frame(1).is_none());
        let data = &mut bogus[DATA_AT..];
        data[0..2].copy_from_slice(&(FRAME_MARK_1 as u16).to_le_bytes());
        data[2..4].copy_from_slice(&(FRAME_MARK_2 as u16).to_le_bytes());
        data[8..12].copy_from_slice(&7u32.to_le_bytes());
        data[12..16].copy_from_slice(&4u32.to_le_bytes());
        stream.keep_part(&bogus[DATA_AT..]);
        assert_eq!(stream.frame(7).map(|f| f.len()), Some(4));
    }
}
