//! Everything a drawing needs to know about a song, kept in a file beside it.
use crate::audio::{Part, decode};
use crate::beat::find_beat;
use crate::curves::{energy, height};
use crate::loudness::PITCHES;
use crate::spectrum::RATE;
use crate::strums::{Strum, find_strums};
use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

pub const LONGEST: f64 = 180.0;
/// Seconds heard before a cut, so that a note already ringing is not taken for a strum.
const RUN_UP: f64 = 0.3;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Track {
    pub path: PathBuf,
    pub print: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Timing {
    /// Fingerprint of the song file, so that a replaced song is noticed.
    pub song: String,
    pub from: f64,
    pub to: Option<f64>,
    pub strums_from: Option<Track>,
    /// Length in seconds.
    pub end: f64,
    /// Beats a minute, when the song keeps one steady beat.
    pub bpm: Option<f64>,
    pub strums: Vec<Strum>,
    pub energy: Vec<f32>,
    pub height: Vec<f32>,
    /// How hard the sound hits, and how loud each pitch is, for every analysis frame. Heard afresh every time.
    #[serde(skip)]
    pub punch: Vec<f32>,
    #[serde(skip)]
    pub pitches: Vec<[f32; PITCHES]>,
}

/// FNV-1a over the whole file.
fn fingerprint(path: &Path) -> Result<String> {
    let bytes = std::fs::read(path).with_context(|| format!("There is no file at {}", path.display()))?;
    let hash = bytes.iter().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ *b as u64).wrapping_mul(0x100_0000_01b3));
    Ok(format!("{hash:016x}"))
}

/// A name beside the song, such as "song-0m20-2m50.timing.json" or "song+guitar.timing.json".
pub fn beside(song: &Path, part: &Part, strums_from: Option<&Path>, ending: &str) -> PathBuf {
    let clock = |t: f64| {
        let tenths = (t * 1000.0).round() / 1000.0;
        let (m, s) = ((tenths / 60.0) as u64, tenths % 60.0);
        if s.fract() < 1e-6 { format!("{m}m{s:02.0}") } else { format!("{m}m{s:06.3}") }
    };
    let mut name = song.file_stem().unwrap_or_default().to_os_string();
    if !part.is_whole() {
        name.push(format!("-{}-{}", clock(part.from), part.to.map_or("end".into(), clock)));
    }
    if let Some(track) = strums_from.and_then(Path::file_stem) {
        name.push("+");
        name.push(track);
    }
    name.push(ending);
    song.with_file_name(name)
}

/// Reads the saved timings, or listens to the song and saves them.
/// The flag says whether saved timings were used.
pub fn listen(song: &Path, part: &Part, strums_from: Option<&Path>, again: bool) -> Result<(Timing, bool)> {
    let print = fingerprint(song)?;
    let track = match strums_from {
        Some(p) => Some(Track { print: fingerprint(p)?, path: p.canonicalize()? }),
        None => None,
    };
    if part.to.is_some_and(|to| to <= part.from) {
        bail!("--to has to be later than --from");
    }
    let file = beside(song, part, strums_from, ".timing.json");
    if file.exists() && !again {
        let text = std::fs::read_to_string(&file)?;
        let mut saved: Timing = serde_json::from_str(&text).with_context(|| {
            format!("{} is damaged. Fix it, or add --listen-again to replace it", file.display())
        })?;
        if (&saved.song, saved.from, saved.to, &saved.strums_from) == (&print, part.from, part.to, &track) {
            saved.strums.retain(|s| s.0 >= 0.0 && s.0 <= saved.end);
            saved.strums.iter_mut().for_each(|s| s.1 = s.1.clamp(0.0, 1.0));
            saved.strums.sort_by(|a, b| a.0.total_cmp(&b.0));
            return Ok((saved, true));
        }
    }

    // One second more than is allowed is enough to know that a song is too long.
    let run_up = part.from.min(RUN_UP);
    let heard = Part { from: part.from - run_up, to: Some(part.to.unwrap_or(f64::INFINITY).min(part.from + LONGEST + 1.0)) };
    let before = (run_up * RATE as f64).round() as usize;
    let all = decode(song, RATE, 1, &heard)?;
    let samples = all.get(before..).unwrap_or_default();
    let seconds = |s: &[f32]| s.len() as f64 / RATE as f64;
    let end = seconds(samples);
    let end = if end <= LONGEST + 0.05 { end.min(LONGEST) } else { end }; // a rounding hair over is fine
    if end < 1.0 {
        bail!("There is less than a second of sound in {} there", song.display());
    }
    if end > LONGEST {
        bail!("That is longer than 3:00, the most a Short can be. Choose a part, such as --from 0:20 --to 2:50");
    }
    let guitar = match strums_from {
        None => None,
        Some(p) => {
            let g = decode(p, RATE, 1, &heard)?;
            let long = seconds(&g) - run_up;
            if (long - end).abs() > 1.0 {
                bail!("{} is {:.1} s long there but the song is {end:.1} s. They have to be the same recording", p.display(), long);
            }
            Some(g)
        }
    };
    // Drums in the full song keep the best time, so the beat always comes from there.
    let beat = find_beat(&all);
    let mut strums = find_strums(guitar.as_deref().unwrap_or(&all), beat);
    strums.iter_mut().for_each(|s| s.0 = ((s.0 - run_up) * 1000.0).round() / 1000.0);
    strums.retain(|s| (-0.01..=end).contains(&s.0));
    strums.iter_mut().for_each(|s| s.0 = s.0.max(0.0));
    if strums.is_empty() {
        bail!("No strums were found in {}", strums_from.unwrap_or(song).display());
    }
    let timing = Timing {
        song: print,
        from: part.from,
        to: part.to,
        strums_from: track,
        end,
        bpm: beat.map(|b| (b.bpm * 100.0).round() / 100.0),
        strums,
        energy: energy(samples),
        height: height(samples),
        punch: vec![],
        pitches: vec![],
    };
    let temporary = file.with_extension("json.part");
    std::fs::write(&temporary, serde_json::to_string(&timing)?)?;
    if file.exists() {
        std::fs::rename(&file, file.with_extension("json.bak"))?; // it may hold edits made by hand
    }
    std::fs::rename(&temporary, &file)?;
    Ok((timing, false))
}
