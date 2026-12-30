//! Sound in and out, through ffmpeg.
use crate::draw::ease;
use anyhow::{Context, Result, bail};
use std::ffi::OsString;
use std::io::{ErrorKind, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{ChildStderr, Command, Stdio};

/// The stretch of a song to use, in seconds.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Part {
    pub from: f64,
    pub to: Option<f64>,
}

impl Part {
    pub fn is_whole(&self) -> bool {
        self.from == 0.0 && self.to.is_none()
    }
}

/// Reads "1:05.5" or "65.5" as seconds.
pub fn parse_time(text: &str) -> Result<f64> {
    let bad = || format!("\"{text}\" is not a time. Write it like 1:05 or 65");
    let number = |s: &str| -> Result<f64> {
        if s.is_empty() || !s.chars().all(|c| c.is_ascii_digit() || c == '.') {
            bail!(bad());
        }
        s.parse().with_context(bad)
    };
    match text.split_once(':') {
        None => number(text),
        Some((minutes, seconds)) => {
            let (m, s) = (number(minutes)?, number(seconds)?);
            if s >= 60.0 || m.fract() != 0.0 {
                bail!(bad());
            }
            Ok(m * 60.0 + s)
        }
    }
}

/// A file that must not stay behind, whatever happens.
pub(crate) struct Leftover(pub PathBuf);

impl Drop for Leftover {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

/// "file:" keeps ffmpeg from reading a leading dash or a colon as something else.
pub(crate) fn file_url(path: &Path) -> OsString {
    let mut url = OsString::from("file:");
    url.push(path);
    url
}

pub(crate) fn start(command: &mut Command) -> Result<std::process::Child> {
    command.spawn().map_err(|e| match e.kind() {
        ErrorKind::NotFound => anyhow::anyhow!("ffmpeg is not installed. Install it with: brew install ffmpeg"),
        _ => e.into(),
    })
}

/// What ffmpeg says until it ends. It has to be read all the while, or ffmpeg waits.
pub(crate) fn complaints(mut errors: ChildStderr) -> String {
    let mut why = vec![];
    let _ = errors.read_to_end(&mut why);
    String::from_utf8_lossy(&why).trim().to_owned()
}

/// Decodes part of a file to interleaved samples.
pub fn decode(path: &Path, rate: u32, channels: u16, part: &Part) -> Result<Vec<f32>> {
    if !path.is_file() {
        bail!("There is no file at {}", path.display());
    }
    let mut command = Command::new("ffmpeg");
    command.args(["-nostdin", "-v", "error", "-i"]).arg(file_url(path));
    // Seeking after the input decodes from the start, which is exact for every format.
    command.args(["-ss", &part.from.to_string()]);
    if let Some(to) = part.to {
        command.args(["-t", &(to - part.from).to_string()]);
    }
    command.args(["-map", "0:a:0", "-ac", &channels.to_string(), "-ar", &rate.to_string(), "-f", "f32le", "-"]);
    let out = start(command.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped()))?.wait_with_output()?;
    if !out.status.success() {
        let why = String::from_utf8_lossy(&out.stderr);
        bail!("Could not read any sound from {} ({})", path.display(), why.lines().last().unwrap_or("ffmpeg gave no reason"));
    }
    Ok(out.stdout.as_chunks::<4>().0.iter().map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]])).collect())
}

/// Writes AAC sound, under a temporary name until it is complete.
pub fn encode_m4a(samples: &[f32], rate: u32, channels: u16, out: &Path) -> Result<()> {
    let temporary = Leftover(out.with_extension(format!("{}.part.m4a", std::process::id())));
    let mut child = start(
        Command::new("ffmpeg")
            .args(["-v", "error", "-y", "-f", "f32le", "-ar", &rate.to_string(), "-ac", &channels.to_string(), "-i", "-"])
            .args(["-c:a", "aac", "-b:a", "256k", "-f", "ipod"])
            .arg(file_url(&temporary.0))
            .stdin(Stdio::piped())
            .stderr(Stdio::piped()),
    )?;
    let bytes: Vec<u8> = samples.iter().flat_map(|s| s.to_le_bytes()).collect();
    let sent = child.stdin.take().expect("stdin was piped").write_all(&bytes);
    let done = child.wait_with_output()?;
    if sent.is_err() || !done.status.success() {
        bail!("Could not write {} ({})", out.display(), String::from_utf8_lossy(&done.stderr).trim());
    }
    std::fs::rename(&temporary.0, out).with_context(|| format!("Could not write {}", out.display()))
}

/// The same for a song between others: a cut end fades over all of the change that lies in the song, and a cut start over a second and
/// a half of it at most. `before` and `after` are these stretches, in samples of each channel. The song's own start and end stay as they
/// are.
pub fn fade_joins(samples: &mut [f32], rate: u32, channels: u16, part: &Part, [before, after]: [usize; 2]) {
    // The next song is soon there, and only the one before it takes its time to go.
    let before = if part.from > 0.0 { before.min(rate as usize * 3 / 2) } else { 0 };
    let after = if part.to.is_some() { after } else { 0 };
    // Where nothing comes before or after, the short fade stays.
    let outer = Part { from: if before > 0 { 0.0 } else { part.from }, to: part.to.filter(|_| after == 0) };
    fade_cuts(samples, rate, channels, &outer);
    let ch = channels as usize;
    let gain = |i: usize, long: usize| ease(i as f64 / long as f64) as f32;
    for (i, frame) in samples.chunks_exact_mut(ch).take(before).enumerate() {
        frame.iter_mut().for_each(|s| *s *= gain(i, before));
    }
    for (i, frame) in samples.chunks_exact_mut(ch).rev().take(after).enumerate() {
        frame.iter_mut().for_each(|s| *s *= gain(i, after));
    }
}

/// Softens the ends of a stretch that was cut out of a song.
pub fn fade_cuts(samples: &mut [f32], rate: u32, channels: u16, part: &Part) {
    let ch = channels as usize;
    let frames = samples.len() / ch;
    let long = (rate as usize * 3 / 10).min(frames / 2);
    for i in 0..long {
        let gain = i as f32 / long as f32;
        for c in 0..ch {
            if part.from > 0.0 {
                samples[i * ch + c] *= gain;
            }
            if part.to.is_some() {
                samples[(frames - 1 - i) * ch + c] *= gain;
            }
        }
    }
}
