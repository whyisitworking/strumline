//! The small language of songs and settings: `visual=ring one.wav colour=ember`.
//! Settings before the first song are for all songs, the others for the song before them.
use crate::audio::Part;
use crate::look::{Look, palette_names};
use crate::stage::Place;
use anyhow::{Context, Error, Result, anyhow, bail, ensure};
use std::collections::BTreeMap;
use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};

/// Every setting there is, in the order they are written in.
pub const SETTINGS: [&str; 19] = [
    "visual", "colour", "scene", "size", "x", "y", "light", "haze", "glow", "join", "part", "strums", "title", "filename", "fps", "width",
    "height", "hdr", "out",
];
/// Those that describe the whole video, and so stand before the first song.
pub const WHOLE: [&str; 5] = ["fps", "width", "height", "hdr", "out"];
/// Those that need a scene.
pub const IN_SCENE: [&str; 5] = ["size", "x", "y", "light", "haze"];
/// Those whose value `number` reads.
pub const NUMBERS: [&str; 9] = ["size", "x", "y", "light", "haze", "glow", "join", "width", "height"];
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

/// A value of the setting `scene`. `None` is plain black.
pub fn scene(value: &str) -> Result<Option<Place>> {
    ensure!(!value.is_empty(), "scene= has no value. Write for example scene=lake");
    if value == "none" {
        return Ok(None);
    }
    if let Some(place) = Place::ALL.into_iter().find(|place| place.name() == value) {
        return Ok(Some(place));
    }
    let known: Vec<&str> = Place::ALL.iter().map(|place| place.name()).chain(["none"]).collect();
    Err(unknown("scene", value, &known))
}

/// The seconds of change into a song where `join=` is not written. Another scene comes slowly.
pub fn normal_join(moves: bool) -> f64 {
    if moves { 14.5 } else { 4.0 }
}

/// A value of one of `NUMBERS`. Only digits, with a point between them if needed.
pub fn number(name: &str, value: &str) -> Result<f64> {
    let (kind, low, high, example) = match name {
        "size" => ("a number", 0.1, 4.0, "1.2"),
        "light" => ("a number", 0.3, 2.0, "0.6"),
        "haze" => ("a number", 0.0, 2.0, "1.5"),
        "glow" => ("a number", 0.0, 1.5, "0.5"),
        "join" => ("a number", 1.0, 20.0, "4"),
        "width" => ("an even number", 240.0, 3840.0, "1920"),
        "height" => ("an even number", 240.0, 3840.0, "1080"),
        _ => ("a number", 0.0, 1.0, "0.5"),
    };
    let even = kind.contains("even");
    let digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    let written = digits(value) || (!even && value.split_once('.').is_some_and(|(a, b)| digits(a) && digits(b)));
    let write = format!("Write {kind} from {low} to {high}, for example {name}={example}");
    let number = value.parse::<f64>().ok().filter(|_| written).with_context(|| format!("{name}={value} cannot be read. {write}"))?;
    ensure!((low..=high).contains(&number) && (!even || number % 2.0 == 0.0), "{name}={value} cannot be used. {write}");
    Ok(number)
}

/// A value of the setting `fps`.
pub fn fps(value: &str) -> Result<u32> {
    match value {
        "60" => Ok(60),
        "30" => Ok(30),
        _ => bail!("fps={value} cannot be used. Write fps=60 or fps=30"),
    }
}

/// A value of the settings `hdr` and `filename`.
pub fn switch(name: &str, value: &str) -> Result<bool> {
    match value {
        "on" => Ok(true),
        "off" => Ok(false),
        _ => bail!("{name}={value} cannot be used. Write {name}=on or {name}=off"),
    }
}

/// A value of the setting `part`: the start and the end, such as `0:20-2:40` or `0:20-end`.
pub fn part(value: &str) -> Result<Part> {
    ensure!(!value.is_empty(), "part= has no value. Write for example part=0:20-2:40");
    let unreadable = || {
        format!(
            "part={value} cannot be read. Write the start and the end as m:ss or h:mm:ss, joined with -, for example part=0:20-2:40 or part=0:20-end"
        )
    };
    let (from, to) = value.split_once('-').with_context(unreadable)?;
    let (from, start) = read_time(from).with_context(unreadable)?;
    let (to, end) = match to {
        "end" => (None, to.into()),
        _ => read_time(to).map(|(to, written)| (Some(to), written)).with_context(unreadable)?,
    };
    ensure!(
        to.is_none_or(|to| to > from),
        "part={value} cannot be used. The end has to be later than the start, for example part=0:20-2:40"
    );
    let right = format!("{start}-{end}");
    ensure!(right == value, "part={value} cannot be used. Write part={right}");
    Ok(Part { from, to })
}

/// A time as `m:ss` or `h:mm:ss`: the seconds it stands for, and the one way to write it.
fn read_time(text: &str) -> Option<(f64, String)> {
    let digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    let (before, seconds) = text.rsplit_once(':')?;
    let (whole, rest) = seconds.split_once('.').map_or((seconds, None), |(a, b)| (a, Some(b)));
    if whole.len() != 2 || !digits(whole) || !rest.is_none_or(digits) {
        return None;
    }
    let number = |s: &str| digits(s).then(|| s.parse::<u32>().ok()).flatten().map(u64::from);
    let minutes = match before.split_once(':') {
        Some((h, m)) => number(h)? * 60 + number(m).filter(|&under| m.len() == 2 && under < 60)?,
        None => number(before)?,
    };
    let s = seconds.parse::<f64>().ok().filter(|s| *s < 60.0)?;
    Some((minutes as f64 * 60.0 + s, written(minutes, seconds)))
}

fn written(minutes: u64, seconds: &str) -> String {
    match minutes / 60 {
        0 => format!("{minutes}:{seconds}"),
        hours => format!("{hours}:{:02}:{seconds}", minutes % 60),
    }
}

/// How to write a part as a value of the setting `part`.
pub fn part_value(part: &Part) -> String {
    let time = |t: f64| {
        let millionths = (t * 1e6).round() as u64;
        let (minutes, left) = (millionths / 60_000_000, millionths % 60_000_000);
        let mut seconds = format!("{:02}.{:06}", left / 1_000_000, left % 1_000_000);
        seconds.truncate(seconds.trim_end_matches('0').trim_end_matches('.').len());
        written(minutes, &seconds)
    };
    format!("{}-{}", time(part.from), part.to.map_or("end".into(), time))
}

/// How to write one song with these settings, each in its right place.
pub fn command(song: &Path, settings: &Group) -> String {
    // A name that begins like an option would be taken for one.
    let place = if song.as_os_str().as_encoded_bytes().starts_with(b"-") { "./" } else { "" };
    // What the shell would change inside double quotes gets a backslash.
    let escaped =
        |text: &str| -> String { text.chars().flat_map(|c| "\\\"$`".contains(c).then_some('\\').into_iter().chain([c])).collect() };
    let name = escaped(&song.display().to_string());
    // A value needs quotes only where the shell would split or change it.
    let word = |name: &str, value: &str| {
        let plain = !value.contains(|c: char| c.is_whitespace() || "\\\"'$`&;|<>()*?[]{}!~".contains(c));
        if plain { format!("{name}={value}") } else { format!("{name}=\"{}\"", escaped(value)) }
    };
    let given = |whole: bool| SETTINGS.iter().filter(move |s| WHOLE.contains(s) == whole).filter_map(|s| Some((s, settings.get(*s)?)));
    let before: String = given(true).map(|(name, value)| word(name, value) + " ").collect();
    let after: String = given(false).map(|(name, value)| format!(" {}", word(name, value))).collect();
    format!("strumline {before}\"{place}{name}\"{after}")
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

/// Says that there is no `kind` called `word`, and which there are.
pub fn unknown(kind: &str, word: &str, known: &[&str]) -> Error {
    match nearest(word, known) {
        Some(near) => anyhow!("There is no {kind} called {word}. Did you mean {near}?"),
        None => anyhow!("There is no {kind} called {word}. There are {}.", known.join(", ")),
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
