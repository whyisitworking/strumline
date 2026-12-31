//! What the pass before drawing found out, kept on disk so that the same figure needs it only once.
use super::survey::Survey;
use crate::audio::Leftover;
use crate::timing::hash;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// The most that is kept, in bytes. A song of three minutes takes about 2.6 million.
const MOST: u64 = 50_000_000;
const ENDING: &str = "light";

/// The folder, beside the one where the installer keeps its download.
fn folder() -> Option<PathBuf> {
    let set = |name: &str| std::env::var_os(name).map(PathBuf::from).filter(|path| path.is_absolute());
    let caches = set("XDG_CACHE_HOME").or_else(|| Some(set("HOME")?.join(".cache")))?;
    Some(caches.join("strumline-light"))
}

/// This very build of the program: another one may draw a figure in another way.
fn build() -> Option<String> {
    let about = std::env::current_exe().and_then(|file| file.metadata()).ok()?;
    let changed = about.modified().ok()?.duration_since(UNIX_EPOCH).ok()?;
    Some(format!("{} {} {}", env!("CARGO_PKG_VERSION"), about.len(), changed.as_nanos()))
}

/// Gives what was kept for these words, or does `find` and keeps that. Words of `None` are never kept. Trouble with the disk only
/// means that the work is done again.
pub fn survey(words: Option<String>, find: impl FnOnce() -> Survey) -> Survey {
    let place = words.and_then(|words| Some((folder()?, hash(format!("{} {words}", build()?).as_bytes()))));
    let Some((folder, key)) = place else { return find() };
    survey_in(&folder, &key, MOST, find)
}

/// The same in any folder, which grows to at most this many bytes.
pub fn survey_in(folder: &Path, key: &str, most: u64, find: impl FnOnce() -> Survey) -> Survey {
    let file = folder.join(format!("{key}.{ENDING}"));
    if let Some(kept) = std::fs::read(&file).ok().and_then(|bytes| Survey::from_bytes(&bytes)) {
        // What was used last is deleted last.
        let _ = std::fs::File::options().append(true).open(&file).and_then(|file| file.set_modified(SystemTime::now()));
        return kept;
    }
    let found = find();
    // Under another name first, so that half a file is never read.
    let part = Leftover(folder.join(format!("{key}.{}.part", std::process::id())));
    let written = std::fs::create_dir_all(folder)
        .and_then(|()| std::fs::write(&part.0, found.to_bytes()))
        .and_then(|()| std::fs::rename(&part.0, &file));
    if written.is_ok() {
        tidy(folder, most);
    }
    found
}

/// Deletes what was not used for longest, until the rest is small enough.
fn tidy(folder: &Path, most: u64) {
    let Ok(entries) = std::fs::read_dir(folder) else { return };
    let about = entries.flatten().filter_map(|entry| {
        let about = entry.metadata().ok()?;
        Some((about.modified().ok()?, about.len(), entry.path()))
    });
    let ends_in = |path: &Path, ending: &str| path.extension().is_some_and(|e| e == ending);
    let (mut files, others): (Vec<_>, Vec<_>) = about.partition(|(_, _, path)| ends_in(path, ENDING));
    // Left by a run that was killed while writing, which takes a moment.
    let old = |when: &SystemTime| when.elapsed().is_ok_and(|age| age > Duration::from_secs(3600));
    for (_, _, path) in others.iter().filter(|(when, _, path)| ends_in(path, "part") && old(when)) {
        let _ = std::fs::remove_file(path);
    }
    files.sort_by(|a, b| b.cmp(a));
    let mut all = 0;
    for (_, long, path) in files {
        all += long;
        if all > most {
            let _ = std::fs::remove_file(path);
        }
    }
}
