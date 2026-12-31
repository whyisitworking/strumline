//! The playlist file: the same language as the command line, one song on each line.
//! The text is kept as it was written, so that the user's notes and spacing stay.
use crate::language::{Group, Item, SETTINGS, item};
use anyhow::{Context, Result, anyhow, bail, ensure};
use std::collections::BTreeSet;
use std::ffi::OsStr;
use std::ops::Range;
use std::path::{Path, PathBuf};

const BOM: char = '\u{feff}';

pub struct Playlist {
    /// Each with its line ending.
    lines: Vec<String>,
    /// The line of each song.
    at: Vec<usize>,
    all: Group,
    songs: Vec<(PathBuf, Group)>,
}

impl Playlist {
    pub fn new(all: &Group, songs: &[(PathBuf, Group)]) -> Result<Playlist> {
        let mut text = String::new();
        if !all.is_empty() {
            let words = names([all]).into_iter().map(|name| setting(name, &all[name]));
            text = words.collect::<Vec<_>>().join("  ") + "\n\n";
            for (name, value) in all {
                ensure!(!broken(value), "{name} for all songs has a line break. Write it on one line.");
            }
        }
        let columns = names(songs.iter().map(|(_, group)| group));
        let mut rows = Vec::new();
        for (file, group) in songs {
            let name = file.to_str().filter(|name| !broken(name)).with_context(|| {
                format!("{file:?} cannot be written in a playlist: its name has a line break or letters that cannot be read. Rename it.")
            })?;
            for (setting, value) in group {
                ensure!(!broken(value), "{setting} for {name} has a line break. Write it on one line.");
            }
            let mut row = vec![file_word(name)?];
            row.extend(columns.iter().map(|&column| group.get(column).map_or(String::new(), |value| setting(column, value))));
            rows.push(row);
        }
        let widths: Vec<usize> = (0..=columns.len()).map(|i| rows.iter().map(|row| row[i].chars().count()).max().unwrap_or(0)).collect();
        for row in rows {
            let line: String = row.iter().zip(&widths).map(|(word, &width)| format!("{word:width$}  ")).collect();
            // Only spaces: a name may end in another kind of blank.
            text += line.trim_end_matches(' ');
            text.push('\n');
        }
        Playlist::read(&text)
    }

    pub fn read(text: &str) -> Result<Playlist> {
        let lines: Vec<String> = text.split_inclusive('\n').map(String::from).collect();
        let (mut at, mut all, mut songs) = (Vec::new(), Group::new(), Vec::<(PathBuf, Group)>::new());
        for (number, line) in lines.iter().enumerate() {
            let from = if number == 0 && line.starts_with(BOM) { BOM.len_utf8() } else { 0 };
            read_line(line, from, &mut all, &mut songs).map_err(|error| anyhow!("Line {}: {error}", number + 1))?;
            if songs.len() > at.len() {
                at.push(number);
            }
        }
        ensure!(!songs.is_empty(), "There are no songs in the playlist. Write one on each line, such as song.wav visual=ring");
        Ok(Playlist { lines, at, all, songs })
    }

    pub fn all(&self) -> &Group {
        &self.all
    }

    /// Paths as written.
    pub fn songs(&self) -> &[(PathBuf, Group)] {
        &self.songs
    }

    /// Gives a song a value, only where it has none or `auto` of its own.
    pub fn fill(&mut self, song: usize, name: &str, value: &str) {
        assert!(!broken(value), "{name} has a line break");
        let old = self.songs[song].1.get(name);
        if old.is_some_and(|old| old != "auto") {
            return;
        }
        let number = self.at[song];
        let line = &mut self.lines[number];
        let from = if number == 0 && line.starts_with(BOM) { BOM.len_utf8() } else { 0 };
        let items = items(line, from).expect("the line was read before");
        let word = setting(name, value);
        if old.is_some() {
            let (place, _) = items.iter().find(|(_, i)| matches!(i, Item::Setting(n, _) if n == name)).expect("the song has it");
            line.replace_range(place.clone(), &word);
        } else {
            let end = items.last().expect("a song's line has its file").0.end;
            line.insert_str(end, &format!(" {word}"));
        }
        self.songs[song].1.insert(name.into(), value.into());
    }

    pub fn text(&self) -> String {
        self.lines.concat()
    }
}

/// The items of one line, as the shell would split them.
pub fn split(line: &str) -> Result<Vec<Item>> {
    Ok(items(line, 0)?.into_iter().map(|(_, item)| item).collect())
}

/// The first thing `given` says that `kept` does not. None when they agree.
pub fn disagreement(given: &(Group, Vec<(PathBuf, Group)>), kept: &(Group, Vec<(PathBuf, Group)>)) -> Option<String> {
    let ((all, songs), (kept_all, kept_songs)) = (given, kept);
    for (i, ((file, _), (other, _))) in songs.iter().zip(kept_songs).enumerate() {
        if file != other {
            let (file, other) = (file.display(), other.display());
            return Some(format!("Song {} is {file} in the command and {other} in the playlist file.", i + 1));
        }
    }
    if songs.len() != kept_songs.len() {
        let (more, place) = if songs.len() > kept_songs.len() { (songs, "command") } else { (kept_songs, "playlist file") };
        let first = songs.len().min(kept_songs.len());
        let count = |n: usize| format!("{n} song{}", if n == 1 { "" } else { "s" });
        return Some(format!(
            "Song {}, {}, is only in the {place}: the command has {}, the playlist file has {}.",
            first + 1,
            more[first].0.display(),
            count(songs.len()),
            count(kept_songs.len())
        ));
    }
    for (i, ((file, own), (_, kept_own))) in songs.iter().zip(kept_songs).enumerate() {
        for name in names([all, own]) {
            // Nothing comes before the first song, so a join for all songs is not for it.
            if i == 0 && name == "join" {
                continue;
            }
            let Some(value) = own.get(name).or_else(|| all.get(name)).filter(|value| *value != "auto") else { continue };
            let kept = kept_own.get(name).or_else(|| kept_all.get(name));
            if kept != Some(value) {
                let kept = kept.map_or_else(|| format!("no {name}"), |kept| setting(name, kept));
                let (file, given) = (file.display(), setting(name, value));
                return Some(format!("For {file} the command says {given}, and the playlist file says {kept}."));
            }
        }
    }
    None
}

/// The names in these groups: first as in `SETTINGS`, then the others by letter.
fn names<'a>(groups: impl IntoIterator<Item = &'a Group>) -> Vec<&'a str> {
    let used: BTreeSet<&str> = groups.into_iter().flat_map(|group| group.keys().map(String::as_str)).collect();
    let known = SETTINGS.iter().copied().filter(|name| used.contains(name));
    known.chain(used.iter().copied().filter(|name| !SETTINGS.contains(name))).collect()
}

/// Whether a text is on more than one line.
pub fn broken(text: &str) -> bool {
    text.contains(['\n', '\r'])
}

fn quoted(text: &str) -> String {
    format!("\"{}\"", text.replace('\\', r"\\").replace('"', "\\\""))
}

/// Whether a whole name or value has to go in quotes to be read back.
fn needs_quotes(text: &str) -> bool {
    text.is_empty() || text.contains([' ', '\t']) || text.starts_with('"')
}

/// A setting as it is written in the file.
pub fn setting(name: &str, value: &str) -> String {
    if needs_quotes(value) { format!("{name}={}", quoted(value)) } else { format!("{name}={value}") }
}

fn file_word(name: &str) -> Result<String> {
    let name = match item(OsStr::new(name))? {
        Item::Setting(..) => format!("./{name}"),
        Item::File(_) => name.into(),
    };
    // At the start of a line, `#` makes a note, and the mark at the start of a file is skipped.
    Ok(if needs_quotes(&name) || name.starts_with(['#', BOM]) { quoted(&name) } else { name })
}

/// Adds what one line says to what the lines before it said.
fn read_line(line: &str, from: usize, all: &mut Group, songs: &mut Vec<(PathBuf, Group)>) -> Result<()> {
    let mut items = items(line, from)?.into_iter().map(|(_, item)| item).peekable();
    let song_line = matches!(items.peek(), Some(Item::File(_)));
    let (group, whose) = match items.peek() {
        None => return Ok(()),
        Some(Item::Setting(name, value)) => {
            ensure!(
                songs.is_empty(),
                "this line starts with {}. Settings for all songs go before the first song, a song's own after its file.",
                setting(name, value)
            );
            (all, "all songs".into())
        }
        Some(Item::File(file)) => {
            let file = file.clone();
            items.next();
            songs.push((file.clone(), Group::new()));
            (&mut songs.last_mut().expect("just added").1, file.display().to_string())
        }
    };
    for next in items {
        match next {
            Item::Setting(name, value) => {
                ensure!(!group.contains_key(&name), "{name} is given twice for {whose}. Give it once.");
                group.insert(name, value);
            }
            Item::File(file) if song_line => bail!(
                "{whose} and {} are on one line. Write each song on its own line, and put a name with spaces in quotes.",
                file.display()
            ),
            Item::File(file) => bail!("{} comes after a setting. Write the file first, then its settings.", file.display()),
        }
    }
    Ok(())
}

/// Each item of a line with the place where it is written, starting at `from`.
fn items(line: &str, from: usize) -> Result<Vec<(Range<usize>, Item)>> {
    let line = line.trim_end_matches(['\n', '\r']);
    let mut found = Vec::new();
    if line[from..].starts_with('#') {
        return Ok(found);
    }
    let mut start = from;
    loop {
        start = line.len() - line[start..].trim_start_matches([' ', '\t']).len();
        let rest = &line[start..];
        if rest.is_empty() {
            return Ok(found);
        }
        let letters = rest.bytes().take_while(u8::is_ascii_lowercase).count();
        let (item, end) = if rest.starts_with('"') {
            let (inside, end) = unquote(line, start)?;
            if let Item::Setting(name, value) = item(OsStr::new(&inside))? {
                let right = setting(&name, &value);
                bail!(
                    "quotes go round the value, not the whole setting: write {right} for the setting, or {} for a file.",
                    quoted(&format!("./{inside}"))
                );
            }
            (Item::File(Path::new(&inside).into()), end)
        } else if letters > 0 && rest[letters..].starts_with("=\"") {
            let (value, end) = unquote(line, start + letters + 1)?;
            (Item::Setting(rest[..letters].into(), value), end)
        } else {
            let end = start + rest.find([' ', '\t']).unwrap_or(rest.len());
            (item(OsStr::new(&line[start..end]))?, end)
        };
        found.push((start..end, item));
        start = end;
    }
}

/// What is inside the quotes that open at `open`, and where the text after them starts.
fn unquote(line: &str, open: usize) -> Result<(String, usize)> {
    let mut inside = String::new();
    let mut letters = line[open + 1..].char_indices();
    while let Some((i, letter)) = letters.next() {
        match letter {
            '"' => {
                let end = open + 1 + i + 1;
                let after = &line[end..];
                ensure!(after.is_empty() || after.starts_with([' ', '\t']), "put a space after the closing quote of \"{inside}\".");
                return Ok((inside, end));
            }
            '\\' => match letters.next() {
                Some((_, next @ ('"' | '\\'))) => inside.push(next),
                _ => bail!(r#"inside quotes, write \\ for a backslash and \" for a quote mark."#),
            },
            _ => inside.push(letter),
        }
    }
    bail!("there is no closing quote. Write \" after the name or value: {}", &line[open..])
}
