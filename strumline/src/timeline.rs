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
    /// Whether it is in another scene than the song before it. Then, of a change of 14.5 s, that song has
    /// 12 to go and this one 4 to come, so that both are heard for 1.5 s. A longer or shorter change has the same shares. In one
    /// scene, each song has its half.
    pub moves: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Slot {
    pub start: usize,
    pub frames: usize,
    /// The whole join before the song.
    pub join: usize,
    /// How much of that join is in the song.
    pub before: usize,
    /// How much of the join after it is in the song.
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
        // The whole change into a song, how much of it is in the song before, and how much in the song.
        let change = |i: usize| match songs.get(i) {
            Some(song) if i > 0 => {
                let of = |share: f64| (song.join * fps as f64 * share).round() as usize;
                if song.moves { (of(1.0), of(12.0 / 14.5), of(4.0 / 14.5)) } else { (2 * of(0.5), of(0.5), of(0.5)) }
            }
            _ => (0, 0, 0),
        };
        let mut slots = Vec::with_capacity(songs.len());
        let mut start = 0;
        for (i, song) in songs.iter().enumerate() {
            // Sums such as 10.1 * 30 come out a hair too large, which must not add a frame.
            let frames = (song.end * fps as f64 - 1e-6).ceil() as usize;
            let ((join, out, before), (_, after, _)) = (change(i), change(i + 1));
            // Both songs are heard for as long as the two ways are longer than the change.
            start -= out + before - join;
            // Tenths are rounded down, so that a song never looks long enough when it is not.
            ensure!(
                frames >= before + after,
                "{} is {:.1} s long, but its joins need {:.1} s. Use a longer part, or a smaller join=",
                song.name,
                (frames * 10 / fps as usize) as f64 / 10.0,
                (before + after) as f64 / fps as f64,
            );
            slots.push(Slot { start, frames, join, before, after });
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
                pieces.push(Piece { first: slot.start + slot.before - slot.join, frames: slot.join, songs: vec![i - 1, i] });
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
        let now = t * self.fps as f64;
        // How much of the change into a song is done.
        let done = |song: usize| match self.slots.get(song) {
            Some(slot) if slot.join > 0 => draw::ease((now - (slot.start + slot.before - slot.join) as f64) / slot.join as f64),
            Some(slot) => (now >= slot.start as f64) as u8 as f64,
            None => (now >= self.frames() as f64) as u8 as f64,
        };
        done(song) * (1.0 - done(song + 1))
    }

    /// How much of a song's figure is seen, where no two are seen together: one is gone before the next comes.
    pub fn alone(&self, song: usize, t: f64) -> f64 {
        let now = t * self.fps as f64;
        // The change into a song: where it starts, where the figures change places, and where it ends.
        let change = |song: usize| {
            let slot = self.slots.get(song).filter(|slot| slot.join > 0)?;
            let (before, end) = (self.slots[song - 1], (slot.start + slot.before) as f64);
            Some((end - slot.join as f64, (slot.start + before.start + before.frames) as f64 / 2.0, end))
        };
        let come = change(song).map_or(1.0, |(_, middle, end)| draw::ease((now - middle) / (end - middle)));
        let gone = change(song + 1).map_or(0.0, |(start, middle, _)| draw::ease((now - start) / (middle - start)));
        come * (1.0 - gone)
    }

    /// How far into a song that moment is, in seconds. Below 0 before it starts.
    pub fn inside(&self, song: usize, t: f64) -> f64 {
        t - self.slots[song].start as f64 / self.fps as f64
    }
}
