//! Where the songs, the joins and the pieces of a playlist video stand, in frames.
use crate::draw;
use anyhow::{Result, ensure};

/// A piece is cut at least this often inside a song, in seconds of the song's own time.
const CUT: usize = 30;

pub struct Song {
    pub name: String,
    /// How long it is, in seconds.
    pub end: f64,
    /// Seconds of change into this song. The first song has none.
    pub join: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Slot {
    pub start: usize,
    pub frames: usize,
    /// Half of the join before the song.
    pub before: usize,
    /// Half of the join after it.
    pub after: usize,
}

/// A stretch of the video that is drawn and kept on its own.
#[derive(Clone, Debug, PartialEq)]
pub struct Piece {
    pub first: usize,
    pub frames: usize,
    /// One song, or two in a join.
    pub songs: Vec<usize>,
}

pub struct Timeline {
    pub fps: u32,
    pub slots: Vec<Slot>,
}

impl Timeline {
    pub fn new(songs: &[Song], fps: u32) -> Result<Timeline> {
        let half = |i: usize| match songs.get(i) {
            Some(song) if i > 0 => (song.join * fps as f64 / 2.0).round() as usize,
            _ => 0,
        };
        let mut slots = Vec::with_capacity(songs.len());
        let mut start = 0;
        for (i, song) in songs.iter().enumerate() {
            // Sums such as 10.1 * 30 come out a hair too large, which must not add a frame.
            let frames = (song.end * fps as f64 - 1e-6).ceil() as usize;
            let (before, after) = (half(i), half(i + 1));
            // Tenths are rounded down, so that a song never looks long enough when it is not.
            ensure!(
                frames >= before + after,
                "{} is {:.1} s long, but its joins need {:.1} s. Use a longer part, or a smaller join=",
                song.name,
                (frames * 10 / fps as usize) as f64 / 10.0,
                (before + after) as f64 / fps as f64,
            );
            slots.push(Slot { start, frames, before, after });
            start += frames;
        }
        Ok(Timeline { fps, slots })
    }

    pub fn frames(&self) -> usize {
        self.slots.last().map_or(0, |s| s.start + s.frames)
    }

    /// The pieces in order. Each join is one, and what is between two joins is cut every 30 s of the song.
    pub fn pieces(&self) -> Vec<Piece> {
        let second = self.fps as usize;
        let mut pieces = Vec::<Piece>::new();
        for (i, slot) in self.slots.iter().enumerate() {
            if slot.before > 0 {
                pieces.push(Piece { first: slot.start - slot.before, frames: 2 * slot.before, songs: vec![i - 1, i] });
            }
            let (mut from, to) = (slot.before, slot.frames - slot.after);
            while from < to {
                let next = ((from / (CUT * second) + 1) * CUT * second).min(to);
                match pieces.last_mut() {
                    // ffmpeg does badly with very short pieces.
                    Some(last) if next - from < second => last.frames += next - from,
                    _ => pieces.push(Piece { first: slot.start + from, frames: next - from, songs: vec![i] }),
                }
                from = next;
            }
        }
        // A short piece at the very start has none before it, so it goes to the one after.
        if pieces.len() > 1 && pieces[0].frames < second {
            let short = pieces.remove(0);
            pieces[0].first = short.first;
            pieces[0].frames += short.frames;
        }
        pieces
    }

    /// How much of a song is seen at a moment of the video, from 0 to 1.
    pub fn strength(&self, song: usize, t: f64) -> f64 {
        let slot = self.slots[song];
        let now = t * self.fps as f64;
        // How much of the change at `middle`, so many frames to each side, is done.
        let change = |middle: usize, half: usize| {
            if half == 0 {
                if now < middle as f64 { 0.0 } else { 1.0 }
            } else {
                draw::ease((now - (middle - half) as f64) / (2 * half) as f64)
            }
        };
        change(slot.start, slot.before) * (1.0 - change(slot.start + slot.frames, slot.after))
    }

    /// How far into a song that moment is, in seconds. Below 0 before it starts.
    pub fn inside(&self, song: usize, t: f64) -> f64 {
        t - self.slots[song].start as f64 / self.fps as f64
    }
}
