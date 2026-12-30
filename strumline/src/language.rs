//! The small language of songs and settings: `visual=ring one.wav colour=ember`.
//! Settings before the first song are for all songs, the others for the song before them.
use crate::look::{Look, palette_names};
use anyhow::{Context, Result, bail, ensure};
use std::collections::BTreeMap;
use std::ffi::{OsStr, OsString};
use std::path::PathBuf;

/// Every setting there is.
pub const SETTINGS: [&str; 2] = ["visual", "colour"];
const MOST_CODES: usize = 5;

#[derive(Debug, PartialEq)]
pub enum Item {
    Setting(String, String),
    File(PathBuf),
}

/// Settings by name, so that their order never matters.
pub type Group = BTreeMap<String, String>;

/// A setting starts with lower-case letters directly followed by `=`. Everything else is a file.
pub fn item(raw: &OsStr) -> Result<Item> {
    let bytes = raw.as_encoded_bytes();
    let letters = bytes.iter().take_while(|b| b.is_ascii_lowercase()).count();
    if letters == 0 || bytes.get(letters) != Some(&b'=') {
        return Ok(Item::File(raw.into()));
    }
    let name = String::from_utf8_lossy(&bytes[..letters]);
    let text = raw.to_str().with_context(|| format!("The value of {name} has letters that cannot be read"))?;
    Ok(Item::Setting(name.into(), text[letters + 1..].into()))
}

/// The settings for all songs, then each song with its own.
pub fn arrange(items: &[OsString]) -> Result<(Group, Vec<(PathBuf, Group)>)> {
    let (mut all, mut songs) = (Group::new(), Vec::<(PathBuf, Group)>::new());
    for raw in items {
        match item(raw)? {
            Item::File(file) => songs.push((file, Group::new())),
            Item::Setting(name, value) => {
                let (group, whose) = match songs.last_mut() {
                    Some((file, group)) => (group, file.display().to_string()),
                    None => (&mut all, "all songs".into()),
                };
                ensure!(!group.contains_key(&name), "{name} is given twice for {whose}. Give it once.");
                group.insert(name, value);
            }
        }
    }
    ensure!(!songs.is_empty(), "Which song? For example: strumline song.mp3 visual=ring");
    Ok((all, songs))
}

/// A value of the setting `colour`.
#[derive(Clone, Debug, PartialEq)]
pub enum Colour {
    Auto,
    Original,
    Palette(String),
    Codes(Vec<u32>),
}

/// A palette's name, or one to five codes such as `#ff5a3c`, joined with `+`.
pub fn colour(value: &str) -> Result<Colour> {
    ensure!(!value.is_empty(), "colour= has no value. Write for example colour=ember");
    match value {
        "auto" => return Ok(Colour::Auto),
        "original" => return Ok(Colour::Original),
        _ if palette_names().contains(&value) => return Ok(Colour::Palette(value.into())),
        _ => {}
    }
    if !value.contains(['#', '+']) {
        let known = [palette_names(), vec!["auto", "original"]].concat();
        let Some(near) = nearest(value, &known) else {
            bail!(
                "There is no palette called {value}. There are {}. A colour of your own is written as a code, such as #ff5a3c.",
                known.join(", ")
            );
        };
        bail!("There is no palette called {value}. Did you mean {near}?");
    }
    let codes: Vec<u32> = value
        .split('+')
        .map(|code| {
            let digits = code.strip_prefix('#').filter(|d| d.len() == 6 && d.bytes().all(|b| b.is_ascii_hexdigit()));
            digits.and_then(|d| u32::from_str_radix(d, 16).ok())
        })
        .collect::<Option<_>>()
        .with_context(|| {
            format!("colour={value} cannot be read. Write codes such as #ff5a3c, joined with +, or the name of one palette.")
        })?;
    ensure!(codes.len() <= MOST_CODES, "colour={value} has {} codes. Give at most {MOST_CODES}.", codes.len());
    Ok(Colour::Codes(codes))
}

impl Colour {
    pub fn look(&self) -> Look {
        match self {
            Colour::Auto | Colour::Original => Look::default(),
            Colour::Palette(name) => Look::palette(name).expect("only palettes that exist are read"),
            Colour::Codes(codes) => Look::codes(codes),
        }
    }

    /// For the name of the video. Empty for the figure's own colours.
    pub fn label(&self) -> String {
        match self {
            Colour::Auto | Colour::Original => String::new(),
            Colour::Palette(name) => name.clone(),
            Colour::Codes(codes) => codes.iter().map(|c| format!("{c:06x}")).collect::<Vec<_>>().join("+"),
        }
    }
}

/// The known name that `word` was probably meant to be: at most 2 letters different, and fewer than half of them.
/// Capitals do not count.
pub fn nearest<'a>(word: &str, known: &[&'a str]) -> Option<&'a str> {
    let word = word.to_lowercase();
    let letters = word.chars().count();
    let (off, near) = known.iter().map(|k| (difference(&word, k), *k)).min_by_key(|(off, _)| *off)?;
    (off <= 2 && off * 2 < letters).then_some(near)
}

/// How many letters have to be changed, added or left out.
fn difference(a: &str, b: &str) -> usize {
    let b: Vec<char> = b.chars().collect();
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, x) in a.chars().enumerate() {
        let mut corner = std::mem::replace(&mut row[0], i + 1);
        for (j, y) in b.iter().enumerate() {
            let changed = corner + (x != *y) as usize;
            corner = row[j + 1];
            row[j + 1] = changed.min(corner + 1).min(row[j] + 1);
        }
    }
    row[b.len()]
}
