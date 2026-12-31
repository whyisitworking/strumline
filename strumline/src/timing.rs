//! Everything a drawing needs to know about a song, kept in a file beside it.
use crate::audio::{Leftover, Part, decode};
use crate::beat::find_beat;
use crate::curves::{energy, height};
use crate::loudness::PITCHES;
use crate::spectrum::RATE;
use crate::strums::{Strum, find_strums};
use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};
use std::fs::{File, TryLockError};
use std::path::{Path, PathBuf};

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

/// FNV-1a, as 16 hex digits.
pub(crate) fn hash(bytes: &[u8]) -> String {
    format!("{:016x}", sum(bytes))
}

/// FNV-1a.
pub(crate) fn sum(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ *b as u64).wrapping_mul(0x100_0000_01b3))
}

/// A hash of the whole file.
pub fn fingerprint(path: &Path) -> Result<String> {
    let bytes = std::fs::read(path).with_context(|| format!("There is no file at {}", path.display()))?;
    Ok(hash(&bytes))
}

impl Timing {
    /// A fingerprint of everything that was heard.
    pub fn print(&self) -> String {
        let mut bytes = serde_json::to_vec(self).expect("timings can be written");
        bytes.extend_from_slice(bytemuck::cast_slice(&self.punch));
        bytes.extend_from_slice(bytemuck::cast_slice(self.pitches.as_flattened()));
        hash(&bytes)
    }
}

/// A time as it is said, such as "1:05".
pub fn said(t: f64) -> String {
    format!("{}:{:02}", t as u64 / 60, t as u64 % 60)
}

/// A time as it is written in names, such as "1m05".
pub fn clock(t: f64) -> String {
    let t = (t * 1000.0).round() / 1000.0;
    let (m, s) = ((t / 60.0) as u64, t % 60.0);
    if s.fract() < 1e-6 { format!("{m}m{s:02.0}") } else { format!("{m}m{s:06.3}") }
}

/// A name beside the song, such as "song-0m20-2m50.timing.json" or "song+guitar.timing.json".
pub fn beside(song: &Path, part: &Part, strums_from: Option<&Path>, ending: &str) -> PathBuf {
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
    // One at a time for each song, so that a second one finds the timings saved. Some disks have no locks, and do without.
    let lock = File::open(song).with_context(|| format!("There is no file at {}", song.display()))?;
    if let Err(TryLockError::WouldBlock) = lock.try_lock() {
        println!("Waiting for another strumline that is listening to {}", song.display());
        let _ = lock.lock();
    }
    let heard = listen_alone(song, part, strums_from, again);
    // Said outright: a program being started elsewhere can hold the file open a moment longer.
    let _ = lock.unlock();
    heard
}

fn listen_alone(song: &Path, part: &Part, strums_from: Option<&Path>, again: bool) -> Result<(Timing, bool)> {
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
        let mut saved: Timing = serde_json::from_str(&text)
            .with_context(|| format!("{} is damaged. Fix it, or add --listen-again to replace it", file.display()))?;
        if (&saved.song, saved.from, saved.to, &saved.strums_from) == (&print, part.from, part.to, &track) {
            saved.strums.retain(|s| s.0 >= 0.0 && s.0 <= saved.end);
            saved.strums.iter_mut().for_each(|s| s.1 = s.1.clamp(0.0, 1.0));
            saved.strums.sort_by(|a, b| a.0.total_cmp(&b.0));
            return Ok((saved, true));
        }
    }

    let run_up = part.from.min(RUN_UP);
    let heard = Part { from: part.from - run_up, to: part.to };
    let before = (run_up * RATE as f64).round() as usize;
    let all = decode(song, RATE, 1, &heard)?;
    let samples = all.get(before..).unwrap_or_default();
    let seconds = |s: &[f32]| s.len() as f64 / RATE as f64;
    let end = seconds(samples);
    if end < 1.0 {
        bail!("There is less than a second of sound in {} there", song.display());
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
    save(&file, &serde_json::to_string(&timing)?).with_context(|| format!("Could not write {}", file.display()))?;
    Ok((timing, false))
}

/// Replaces the saved timings. The old ones may hold edits made by hand, so they are kept, and so are those kept before.
fn save(file: &Path, text: &str) -> Result<()> {
    if file.exists() {
        let old = std::fs::read(file)?;
        if old == text.as_bytes() {
            return Ok(());
        }
        let numbers = std::iter::once(String::new()).chain((2..).map(|n: u32| n.to_string()));
        for backup in numbers.map(|n| file.with_extension(format!("json.bak{n}"))) {
            if !backup.exists() {
                std::fs::copy(file, &backup)?;
                break;
            }
            if std::fs::read(&backup).is_ok_and(|kept| kept == old) {
                break;
            }
        }
    }
    let temporary = Leftover(file.with_extension(format!("json.{}.part", std::process::id())));
    std::fs::write(&temporary.0, text)?;
    Ok(std::fs::rename(&temporary.0, file)?)
}
