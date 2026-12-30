//! The folder of kept pieces, and joining them into one video.
use crate::audio::{file_url, start};
use crate::video::SOUND_RATE;
use anyhow::{Context, Result, bail};
use serde::Serialize;
use std::fs::File;
use std::io::{self, BufWriter, ErrorKind, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// What a key can end in, in the folder: a piece, one being made, and what was noted about it.
const ENDINGS: [&str; 3] = [".mp4", ".part.mp4", ".json"];

pub struct Parts {
    folder: PathBuf,
    lock_file: File,
}

impl Drop for Parts {
    fn drop(&mut self) {
        // Said outright: a program being started elsewhere can hold the file open a moment longer.
        let _ = self.lock_file.unlock();
    }
}

/// A file that must not stay behind, whatever happens.
struct Leftover(PathBuf);

impl Drop for Leftover {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

/// Sound on its way to ffmpeg, noting when ffmpeg no longer takes it.
struct Pipe<W> {
    to: W,
    broken: bool,
}

impl<W: Write> Write for Pipe<W> {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.to.write(bytes).inspect_err(|e| self.broken |= e.kind() != ErrorKind::Interrupted)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.to.flush().inspect_err(|_| self.broken = true)
    }
}

impl Parts {
    /// Makes the folder if needed. Refuses while another run is using it.
    pub fn open(folder: &Path) -> Result<Parts> {
        let said = || format!("Could not use {}", folder.display());
        std::fs::create_dir_all(folder).with_context(said)?;
        let lock = File::options().write(true).create(true).truncate(false).open(folder.join("lock")).with_context(said)?;
        if lock.try_lock().is_err() {
            bail!("{} is being used by another strumline", folder.display());
        }
        let parts = Parts { folder: folder.to_owned(), lock_file: lock };
        // With the lock held, a piece still being made was left by a stopped run.
        parts.delete(|_, ending| ending == ".part.mp4")?;
        Ok(parts)
    }

    pub fn has(&self, key: &str) -> bool {
        self.file(key).is_file()
    }

    pub fn file(&self, key: &str) -> PathBuf {
        self.folder.join(format!("{key}.mp4"))
    }

    /// Draws a piece under another name first, so that a half piece is never taken for a whole one.
    pub fn make(&self, key: &str, draw: impl FnOnce(&Path) -> Result<()>) -> Result<()> {
        let part = Leftover(self.folder.join(format!("{key}.part.mp4")));
        draw(&part.0)?;
        std::fs::rename(&part.0, self.file(key)).with_context(|| format!("Could not write {}", self.file(key).display()))
    }

    pub fn bytes(&self) -> Result<u64> {
        let said = || format!("Could not read {}", self.folder.display());
        let mut bytes = 0;
        for entry in std::fs::read_dir(&self.folder).with_context(said)? {
            let about = entry.and_then(|e| e.metadata()).with_context(said)?;
            bytes += if about.is_file() { about.len() } else { 0 };
        }
        Ok(bytes)
    }

    /// Deletes the pieces that are not in `keys`. Touches nothing that is not a piece.
    pub fn keep_only(&self, keys: &[String]) -> Result<()> {
        self.delete(|key, _| !keys.iter().any(|k| k == key))
    }

    /// Deletes those files of pieces that `unwanted` picks by key and ending.
    fn delete(&self, unwanted: impl Fn(&str, &str) -> bool) -> Result<()> {
        let said = || format!("Could not tidy {}", self.folder.display());
        for entry in std::fs::read_dir(&self.folder).with_context(said)? {
            let entry = entry.with_context(said)?;
            let name = entry.file_name();
            let Some((key, ending)) = name.to_str().and_then(|n| n.split_at_checked(16)) else { continue };
            let is_key = key.bytes().all(|c| matches!(c, b'0'..=b'9' | b'a'..=b'f'));
            if is_key && ENDINGS.contains(&ending) && !entry.file_type().with_context(said)?.is_dir() && unwanted(key, ending) {
                std::fs::remove_file(entry.path()).with_context(said)?;
            }
        }
        Ok(())
    }

    /// Joins pieces into `out` with sound written by `sound`, without encoding the pictures again.
    pub fn join(&self, keys: &[String], out: &Path, sound: impl FnOnce(&mut dyn Write) -> Result<()>) -> Result<()> {
        self.join_as(false, keys, out, sound)
    }

    /// The same for pieces that are all HDR, or all not.
    pub fn join_as(&self, hdr: bool, keys: &[String], out: &Path, sound: impl FnOnce(&mut dyn Write) -> Result<()>) -> Result<()> {
        let said = || format!("Could not write {}", out.display());
        let list = Leftover(self.folder.join("join.txt"));
        let lines: String = keys.iter().map(|k| format!("file {k}.mp4\n")).collect();
        std::fs::write(&list.0, format!("ffconcat version 1.0\n{lines}")).with_context(said)?;
        // ffmpeg runs inside the folder, so that nothing in the folder's name can be read as something else.
        let part = Leftover(std::path::absolute(out.with_extension("part.mp4")).with_context(said)?);
        self.run(hdr, &part.0, sound).with_context(said)?;
        std::fs::rename(&part.0, out).with_context(said)
    }

    fn run(&self, hdr: bool, out: &Path, sound: impl FnOnce(&mut dyn Write) -> Result<()>) -> Result<()> {
        let [matrix, colours, curve] = if hdr { ["bt2020nc", "bt2020", "smpte2084"] } else { ["bt709"; 3] };
        let mut child = start(
            Command::new("ffmpeg")
                .current_dir(&self.folder)
                // Without -xerror a damaged piece is only left out, and ffmpeg says all went well.
                .args(["-v", "error", "-xerror", "-y", "-f", "concat", "-safe", "1", "-i", "join.txt"])
                .args(["-f", "f32le", "-ar", &SOUND_RATE.to_string(), "-ac", "2", "-i", "-"])
                .args(["-map", "0:v", "-map", "1:a", "-c:v", "copy"])
                .args(["-colorspace", matrix, "-color_primaries", colours, "-color_trc", curve, "-color_range", "tv"])
                .args(if hdr { &["-tag:v", "hvc1"][..] } else { &[] })
                .args(["-c:a", "aac", "-b:a", "256k", "-movflags", "+faststart", "-f", "mp4"])
                .arg(file_url(out))
                .stdin(Stdio::piped())
                .stderr(Stdio::piped()),
        )?;
        let mut pipe = Pipe { to: BufWriter::new(child.stdin.take().expect("stdin was piped")), broken: false };
        let mut errors = child.stderr.take().expect("stderr was piped");
        std::thread::scope(|scope| {
            let listener = scope.spawn(move || {
                let mut why = vec![];
                let _ = errors.read_to_end(&mut why);
                String::from_utf8_lossy(&why).trim().to_owned()
            });
            let sent = sound(&mut pipe).and_then(|()| Ok(pipe.flush()?));
            // When the sound itself failed, ffmpeg must not finish a video with what it has.
            if sent.is_err() && !pipe.broken {
                let _ = child.kill();
            }
            let broken = pipe.broken;
            drop(pipe);
            let done = child.wait()?;
            let why = listener.join().unwrap_or_default();
            match sent {
                Err(e) if !broken => Err(e),
                _ if !done.success() => bail!("ffmpeg stopped: {}", if why.is_empty() { done.to_string() } else { why }),
                sent => sent,
            }
        })
    }
}

/// A name for everything that decides what a piece looks like: 16 hex digits.
pub fn key(recipe: &impl Serialize) -> Result<String> {
    // FNV-1a, as for the fingerprint of a song.
    let hash = serde_json::to_vec(recipe)?.iter().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ *b as u64).wrapping_mul(0x100_0000_01b3));
    Ok(format!("{hash:016x}"))
}

/// Free space on the disk that holds `folder`, in bytes.
pub fn free(folder: &Path) -> Result<u64> {
    let said = || format!("Could not find the free space for {}", folder.display());
    let out = Command::new("df").args(["-Pk", "--"]).arg(folder).output().with_context(said)?;
    let text = String::from_utf8_lossy(&out.stdout);
    // The free kilobytes stand just before the share used, and names with spaces may stand before both.
    let words: Vec<&str> = text.lines().nth(1).unwrap_or_default().split_whitespace().collect();
    let kilobytes = words.windows(2).find(|w| w[1].ends_with('%')).and_then(|w| w[0].parse::<u64>().ok());
    Ok(kilobytes.with_context(said)? * 1024)
}
