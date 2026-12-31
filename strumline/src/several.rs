//! Playlists: several songs in one video, from the command or a `.playlist` file to the finished video.
use crate::{Asked, Cli, Visual, Wish, ask, check_out, draw, label_of_video, page, show_drawn, show_flicker};
use anyhow::{Context, Result, anyhow, bail, ensure};
use serde::Serialize;
use std::collections::btree_map::Entry;
use std::collections::{BTreeMap, BTreeSet};
use std::ffi::{OsStr, OsString};
use std::io::Write;
use std::path::{Path, PathBuf};
use strumline::audio::{decode, fade_joins};
use strumline::bright::Bright;
use strumline::draw::Scene;
use strumline::figure::FEWEST;
use strumline::film::Film;
use strumline::flicker::Flicker;
use strumline::language::{Colour, Group, Item, NUMBERS, arrange, colour, command, item, normal_join, number, part_value};
use strumline::loudness;
use strumline::parts::{self, Parts};
use strumline::pick;
use strumline::playlist::{Playlist, disagreement, setting};
use strumline::show::{InScenes, OnBlack};
use strumline::spectrum::RATE;
use strumline::stage::{Actor, Place, Stage};
use strumline::timeline::{Piece, Song, Timeline};
use strumline::timing::{Timing, beside, fingerprint, listen};
use strumline::title::{Title, Titled, times};
use strumline::video::{SOUND_RATE, Size, Undrawn, catch_stop, draw_pictures, stopped};

/// Seconds of picture that a figure is looked at before and after its song: 5, or more where its half of a join is longer.
fn margin(timeline: &Timeline, song: usize) -> f64 {
    let slot = &timeline.slots[song];
    let after = timeline.slots.get(song + 1).map_or(0, |next| next.join - slot.after);
    ((slot.join - slot.before).max(after) as f64 / timeline.fps as f64).max(5.0)
}

/// The seconds of a song between the changes on its two sides, as `title::times` takes them.
fn between(timeline: &Timeline, song: usize) -> (f64, f64) {
    let (slot, fps) = (timeline.slots[song], timeline.fps as f64);
    (slot.before as f64 / fps, (slot.frames - slot.after) as f64 / fps)
}

/// Bytes for a second of a 1920 x 1080 scene at 60 pictures a second. Half as many on black.
const BYTES: f64 = 4e6;

/// The playlist file that goes with a run.
pub struct Kept {
    file: PathBuf,
    playlist: Playlist,
    /// What was in the file when it was read. None if there was no file.
    before: Option<Vec<u8>>,
    /// The file that is there says something else, and is set aside.
    afresh: bool,
}

/// The `.playlist` file, when that is what was given. It is given alone.
pub fn given_file(items: &[OsString]) -> Result<Option<PathBuf>> {
    let mut files = Vec::new();
    for raw in items {
        if let Item::File(file) = item(raw)?
            && file.extension() == Some(OsStr::new("playlist"))
        {
            files.push(file);
        }
    }
    let Some(file) = files.pop() else { return Ok(None) };
    ensure!(items.len() == 1, "A .playlist file is given alone. To change something, change it in the file.");
    Ok(Some(file))
}

/// Makes the video that a `.playlist` file describes.
pub fn from_file(cli: &Cli, file: &Path) -> Result<()> {
    let h = &cli.hearing;
    let options = [
        ("--visual", cli.visual.is_some()),
        ("--colour", cli.colour.is_some()),
        ("--from", h.from.is_some()),
        ("--to", h.to.is_some()),
        ("--strums-from", h.strums_from.is_some()),
        ("--preview", cli.preview),
        ("--still", !cli.still.is_empty()),
    ];
    if let Some((option, _)) = options.iter().find(|(_, given)| *given) {
        bail!("{option} is not for a playlist file. Leave it out, and change the file instead.");
    }
    ensure!(file.is_file(), "There is no file called {}.", file.display());
    let file = std::path::absolute(file)?;
    let before = std::fs::read(&file).ok();
    let playlist = read(&file)?;
    let (all, songs) = resolve(&playlist, folder_of(&file), &file)?;
    let asked = ask(all, songs, cli)?;
    make(cli, asked, Some(Kept { file, playlist, before, afresh: false }))
}

/// Makes the video for a command with several songs, or checks what a command would make.
pub fn from_command(cli: &Cli, asked: Asked) -> Result<()> {
    if asked.songs.len() == 1 {
        // One song has no playlist file. This is only for --check.
        return make(cli, asked, None);
    }
    let (all, songs) = arrange(&cli.items)?;
    let first = std::path::absolute(asked.out.as_ref().unwrap_or(&asked.songs[0].song))?;
    let folder = folder_of(&first);
    let file = match &asked.out {
        Some(_) => first.with_extension("playlist"),
        None => {
            // Its real name, also when the songs were given as ../song.wav.
            let real = folder.canonicalize().unwrap_or_else(|_| folder.to_owned());
            let mut name = real.file_name().unwrap_or(OsStr::new("playlist")).to_owned();
            name.push(".playlist");
            folder.join(name)
        }
    };
    let new = playlist_of(&all, &songs, folder)?;
    let before = std::fs::read(&file).ok();
    let (playlist, afresh) = match file.exists().then(|| read(&file)) {
        None => (new, false),
        Some(Ok(kept)) => {
            let given = plain(&all, &songs, &std::env::current_dir()?, false);
            let there = plain(kept.all(), kept.songs(), folder, true);
            match disagreement(&given, &there) {
                None => (kept, false),
                Some(_) if cli.force => (new, true),
                Some(said) => {
                    bail!(
                        "{said} To use the file, run: {}. To make another video, write out= with a new name before the first song. To start \
                         this one afresh with the command, add --force: it replaces the video, and keeps the old file as a backup.",
                        command(&file, &Group::new())
                    )
                }
            }
        }
        Some(Err(_)) if cli.force => (new, true),
        Some(Err(e)) => bail!("{e} Fix the file, or add --force to start afresh with this command."),
    };
    let (all, songs) = resolve(&playlist, folder, &file)?;
    let asked = ask(all, songs, cli)?;
    make(cli, asked, Some(Kept { file, playlist, before, afresh }))
}

fn folder_of(file: &Path) -> &Path {
    file.parent().unwrap_or(Path::new("/"))
}

fn read(file: &Path) -> Result<Playlist> {
    let text = std::fs::read_to_string(file).with_context(|| format!("Could not read {}", file.display()))?;
    Playlist::read(&text).map_err(|e| anyhow!("{}, {e}", file.display()))
}

fn text_of(path: &Path) -> Result<String> {
    let text = path.to_str().with_context(|| format!("{path:?} has letters that cannot be read. Rename it."))?;
    Ok(text.to_owned())
}

/// Settings with each file in them written as `name` says.
fn with_files(group: &Group, name: impl Fn(&Path) -> Result<PathBuf>) -> Result<Group> {
    let mut group = group.clone();
    for setting in ["strums", "out"] {
        if let Some(value) = group.get_mut(setting).filter(|value| !value.is_empty()) {
            *value = text_of(&name(Path::new(value))?)?;
        }
    }
    Ok(group)
}

/// A new playlist for a command, with each file written as it is found from the playlist's folder.
fn playlist_of(all: &Group, songs: &[(PathBuf, Group)], folder: &Path) -> Result<Playlist> {
    // Relative where the file lies in or under the folder.
    let written = |path: &Path| -> Result<PathBuf> {
        let full = std::path::absolute(path)?;
        Ok(full.strip_prefix(folder).map(Path::to_owned).unwrap_or(full))
    };
    let songs = songs.iter().map(|(song, own)| Ok((written(song)?, with_files(own, written)?))).collect::<Result<Vec<_>>>()?;
    Playlist::new(&with_files(all, written)?, &songs)
}

/// The settings of a playlist file, with each file as it is found from anywhere.
fn resolve(playlist: &Playlist, folder: &Path, file: &Path) -> Result<(Group, Vec<(PathBuf, Group)>)> {
    let found = |path: &Path| Ok(std::path::absolute(folder.join(path))?);
    let mut songs = Vec::new();
    for (song, own) in playlist.songs() {
        let name = file.file_name().unwrap_or_default().display();
        ensure!(!song.as_os_str().is_empty(), "A song in {name} has no name. Write the name of its file between the quotes.");
        songs.push((found(song)?, with_files(own, found)?));
    }
    Ok((with_files(playlist.all(), found)?, songs))
}

/// Settings written one way only, so that two that mean the same are the same text. For the playlist file, `normal`
/// also writes out what it leaves at the normal value.
fn plain(all: &Group, songs: &[(PathBuf, Group)], folder: &Path, normal: bool) -> (Group, Vec<(PathBuf, Group)>) {
    // The same file however its name is written. A video may not be there yet, but its folder is.
    let real = |path: &Path| {
        let path = std::path::absolute(folder.join(path)).unwrap_or_else(|_| folder.join(path));
        let of_folder = || Some(path.parent()?.canonicalize().ok()?.join(path.file_name()?));
        path.canonicalize().ok().or_else(of_folder).unwrap_or(path)
    };
    let settings = |group: &Group| -> Group {
        let one = |(name, value): (&String, &String)| {
            let value = match name.as_str() {
                "strums" | "out" if !value.is_empty() => real(Path::new(value)).display().to_string(),
                name if NUMBERS.contains(&name) => number(name, value).map_or(value.clone(), |n| n.to_string()),
                "colour" if value.starts_with('#') => value.to_lowercase(),
                _ => value.clone(),
            };
            (name.clone(), value)
        };
        group.iter().map(one).collect()
    };
    let mut every = settings(all);
    if normal {
        // `ask` makes sure that all songs have a scene or none has.
        let scene = songs.first().and_then(|(_, own)| own.get("scene")).or(all.get("scene")).is_some_and(|scene| scene != "none");
        // As in `shape`.
        let [width, height] = if scene { ["1920", "1080"] } else { ["1080", "1920"] };
        let values = [
            ("scene", "none"),
            ("size", "1"),
            ("light", "1"),
            ("haze", "1"),
            ("glow", "1"),
            ("part", "0:00-end"),
            ("strums", ""),
            ("title", ""),
            ("filename", "off"),
            ("out", ""),
            ("fps", "60"),
            ("hdr", "off"),
            ("width", width),
            ("height", height),
        ];
        for (name, value) in values {
            every.entry(name.into()).or_insert_with(|| value.into());
        }
    }
    let mut own: Vec<(PathBuf, Group)> = songs.iter().map(|(song, own)| (real(song), settings(own))).collect();
    if normal && !every.contains_key("join") {
        // How long a change normally is depends on the scenes around it.
        let place = |i: usize| songs[i].1.get("scene").or(every.get("scene"));
        for (i, (_, own)) in own.iter_mut().enumerate() {
            let join = normal_join(i > 0 && place(i) != place(i - 1));
            own.entry("join".into()).or_insert_with(|| join.to_string());
        }
    }
    (every, own)
}

/// A colour as it is written after `colour=`.
fn written_colour(colour: &Colour) -> String {
    match colour {
        Colour::Auto => "auto".into(),
        Colour::Original => "original".into(),
        Colour::Palette(name) => name.clone(),
        Colour::Codes(codes) => codes.iter().map(|c| format!("#{c:06x}")).collect::<Vec<_>>().join("+"),
    }
}

fn name_of(song: &Path) -> String {
    song.file_name().unwrap_or(song.as_os_str()).display().to_string()
}

/// A moment or a length, such as 1:05.5.
fn minutes(frames: usize, fps: u32) -> String {
    let tenths = frames * 10 / fps as usize;
    format!("{}:{:02}.{}", tenths / 600, tenths / 10 % 60, tenths % 10)
}

/// What is known of every song before anything is drawn.
struct Plan {
    timings: Vec<Timing>,
    visuals: Vec<String>,
    colours: Vec<String>,
    timeline: Timeline,
}

/// Listens to every song, and picks what was left open.
fn plan(cli: &Cli, asked: &Asked) -> Result<Plan> {
    let songs = &asked.songs;
    let mut saved = BTreeMap::new();
    for wish in songs {
        let file = beside(&wish.song, &wish.part, wish.strums.as_deref(), ".timing.json");
        let from = (&wish.song, &wish.strums);
        if let Some(other) = saved.insert(file, from).filter(|other| *other != from) {
            bail!(
                "{} and {} would keep their timings in one file, because their names differ only in the ending. Rename one of them.",
                name_of(other.1.as_ref().filter(|_| other.0 == from.0).unwrap_or(other.0)),
                name_of(from.1.as_ref().filter(|_| other.0 == from.0).unwrap_or(from.0))
            );
        }
    }
    let mut timings = Vec::with_capacity(songs.len());
    for (i, wish) in songs.iter().enumerate() {
        println!("Listening to song {} of {}: {}", i + 1, songs.len(), name_of(&wish.song));
        let again = cli.hearing.listen_again;
        timings.push(listen(&wish.song, &wish.part, wish.strums.as_deref(), again)?.0);
    }
    let strums: Vec<usize> = timings.iter().map(|t| t.strums.len()).collect();
    let given: Vec<Option<String>> = songs.iter().map(|wish| wish.visual.map(Visual::name)).collect();
    let visuals = pick::visuals(&given.iter().map(Option::as_deref).collect::<Vec<_>>(), &strums);
    for ((wish, visual), strums) in songs.iter().zip(&visuals).zip(strums) {
        ensure!(
            visual != "one-line" || strums >= FEWEST,
            "{} has {strums} strums, and visual=one-line needs at least {FEWEST}. Use a longer part, or another visual.",
            name_of(&wish.song)
        );
    }
    let given: Vec<Option<String>> = songs.iter().map(|wish| wish.colour.as_ref().map(written_colour)).collect();
    let colours = pick::colours(&given.iter().map(Option::as_deref).collect::<Vec<_>>(), &visuals);
    let length = |i: usize| Song {
        name: name_of(&songs[i].song),
        end: timings[i].end,
        join: songs[i].join,
        moves: i > 0 && songs[i].place != songs[i - 1].place,
    };
    let lengths: Vec<Song> = (0..songs.len()).map(length).collect();
    let timeline = Timeline::new(&lengths, asked.size.fps)?;
    Ok(Plan { timings, visuals, colours, timeline })
}

/// Prints every song with what it will look like.
fn table(asked: &Asked, plan: &Plan) {
    let fps = plan.timeline.fps;
    let mut rows = vec![["#", "song", "start", "length", "figure", "colours", "settings"].map(String::from)];
    for (i, (wish, slot)) in asked.songs.iter().zip(&plan.timeline.slots).enumerate() {
        let mut settings = Vec::new();
        if let Some(place) = wish.place {
            settings.push(format!("scene={}", place.name()));
        }
        settings.extend(wish.numbers().map(|(name, value)| format!("{name}={value}")));
        if i > 0 && wish.join != normal_join(wish.place != asked.songs[i - 1].place) {
            settings.push(format!("join={}", wish.join));
        }
        if !wish.part.is_whole() {
            settings.push(format!("part={}", part_value(&wish.part)));
        }
        settings.extend(wish.strums.as_ref().map(|track| format!("strums={}", name_of(track))));
        if !wish.title.is_empty() {
            settings.push(setting("title", &wish.title));
        } else if wish.filename {
            settings.push("filename=on".into());
        }
        let mut colours = plan.colours[i].clone();
        if wish.turn != 0 {
            colours = format!("{colours}, turned {}", wish.turn);
        }
        rows.push([
            (i + 1).to_string(),
            name_of(&wish.song),
            minutes(slot.start, fps),
            minutes(slot.frames, fps),
            plan.visuals[i].clone(),
            colours,
            settings.join(" "),
        ]);
    }
    let widths: [usize; 7] = std::array::from_fn(|c| rows.iter().map(|row| row[c].chars().count()).max().unwrap_or(0));
    println!();
    for row in rows {
        let line: String = row.iter().zip(widths).map(|(word, width)| format!("{word:width$}  ")).collect();
        println!("{}", line.trim_end());
    }
    let Size { width, height, fps } = asked.size;
    println!("The video: {width} x {height}, {fps} pictures a second, {} long", minutes(plan.timeline.frames(), fps));
    for (i, wish) in asked.songs.iter().enumerate() {
        let (start, end) = between(&plan.timeline, i);
        if !wish.words().is_empty() && times(start, end).is_none() {
            println!("{} is too short to show its title. Use a longer part, or a smaller join=", name_of(&wish.song));
        }
    }
    for later in pick::alike(&plan.colours, &plan.visuals) {
        println!(
            "Songs {later} and {} have colours that are alike. Write another colour= for one of them if you want them to differ.",
            later + 1
        );
    }
    if asked.songs.iter().any(|wish| wish.place == Some(Place::StarChart) && wish.spot.haze != 1.0) {
        println!("haze does nothing in the star chart, which has none.");
    }
    println!();
}

fn make(cli: &Cli, asked: Asked, kept: Option<Kept>) -> Result<()> {
    if let Some(kept) = kept.as_ref().filter(|_| !cli.check) {
        // Before the songs are heard, which takes a while.
        let songs: Vec<&PathBuf> = asked.songs.iter().map(|wish| &wish.song).collect();
        let tracks: Vec<&PathBuf> = asked.songs.iter().filter_map(|wish| wish.strums.as_ref()).collect();
        check_out(&outputs(&asked, &kept.file).0, &songs, &tracks, !cli.force)?;
    }
    let plan = plan(cli, &asked)?;
    table(&asked, &plan);
    if cli.check {
        return Ok(());
    }
    render(asked, plan, kept.expect("only --check has no playlist file"))
}

/// Everything that decides what a piece looks like.
#[derive(Serialize)]
struct Recipe<'a> {
    program: &'a str,
    size: [i32; 3],
    frames: usize,
    songs: Vec<SongRecipe<'a>>,
    /// In a scene, where in the video the piece is.
    at: Option<usize>,
    /// In a scene, the length of a video so short that the slow push in depends on it.
    whole: Option<usize>,
}

#[derive(Serialize)]
struct SongRecipe<'a> {
    song: &'a str,
    timing: &'a str,
    strums: Option<&'a str>,
    from: f64,
    to: Option<f64>,
    scene: Option<&'a str>,
    visual: &'a str,
    colour: &'a str,
    size: f64,
    x: Option<f64>,
    y: Option<f64>,
    light: f64,
    haze: f64,
    glow: f64,
    /// The words of the title, and when they are seen in the song's own time, where the piece has some of that.
    title: Option<(String, f64, f64)>,
    /// The first picture of the piece, in the song's own time.
    first: i64,
    /// The change into the song, where the piece has some of it: how many of its frames are in the song, and how many
    /// there are.
    rise: Option<(usize, usize)>,
    /// The change out of the song, in the same way, with the frame where the song ends in front.
    fall: Option<(usize, usize, usize)>,
    /// In a scene, how far the figure is looked at beyond its song, where the piece has some of a change.
    margin: Option<f64>,
}

fn keys(asked: &Asked, plan: &Plan, pieces: &[Piece]) -> Result<Vec<String>> {
    let program = fingerprint(&std::env::current_exe()?)?;
    // The timings that are drawn, not the files: those may be changed while the songs are heard.
    let timings = plan.timings.iter().map(parts::key).collect::<Result<Vec<_>>>()?;
    let Size { width, height, fps } = asked.size;
    let black = asked.songs[0].place.is_none();
    let frames = plan.timeline.frames();
    let key = |piece: &Piece| {
        let song = |&i: &usize| {
            let (wish, timing, slot) = (&asked.songs[i], &plan.timings[i], plan.timeline.slots[i]);
            let first = piece.first as i64 - slot.start as i64;
            // Whether the piece has some of a change of so many frames that ends there.
            let shows = |end: usize, long: usize| first < end as i64 && first + piece.frames as i64 > end as i64 - long as i64;
            let next = plan.timeline.slots.get(i + 1).map_or(0, |next| next.join);
            let over = slot.frames - slot.after + next;
            let rise = shows(slot.before, slot.join).then_some((slot.before, slot.join));
            let fall = shows(over, next).then_some((slot.frames, slot.after, next));
            let (start, end) = between(&plan.timeline, i);
            // Whether one of the pictures of the piece is at a moment when the title is seen.
            let titled = |&(from, until): &(f64, f64)| {
                let second = |frame: i64| frame as f64 / fps as f64;
                second(first) < until && second(first + piece.frames as i64 - 1) > from
            };
            let title = times(start, end).filter(titled).map(|(from, until)| (wish.words(), from, until));
            SongRecipe {
                song: &timing.song,
                timing: &timings[i],
                strums: timing.strums_from.as_ref().map(|track| track.print.as_str()),
                from: wish.part.from,
                to: wish.part.to,
                scene: wish.place.map(Place::name),
                visual: &plan.visuals[i],
                colour: &plan.colours[i],
                size: wish.spot.size,
                x: wish.spot.x,
                y: wish.spot.y,
                light: wish.spot.light,
                haze: wish.spot.haze,
                glow: wish.glow,
                title: title.filter(|(words, ..)| !words.is_empty()),
                first,
                rise,
                fall,
                margin: (!black && (rise.is_some() || fall.is_some())).then(|| margin(&plan.timeline, i)),
            }
        };
        parts::key(&Recipe {
            program: &program,
            size: [width, height, fps as i32],
            frames: piece.frames,
            songs: piece.songs.iter().map(song).collect(),
            at: (!black).then_some(piece.first),
            // Up to 20 s, see `Stage::push`.
            whole: (!black && frames <= 20 * fps as usize).then_some(frames),
        })
    };
    pieces.iter().map(key).collect()
}

/// The video, and the folder of its pieces. The folder stays the same whatever the video is called, and whatever the scenes are:
/// another scene for one song changes the name of the video, but not the pieces of the other songs.
fn outputs(asked: &Asked, file: &Path) -> (PathBuf, PathBuf) {
    let named = |ending: String| {
        let mut name = file.file_stem().unwrap_or_default().to_owned();
        name.push(ending);
        file.with_file_name(name)
    };
    let video = asked.out.clone().unwrap_or_else(|| named(label_of_video(asked) + ".mp4"));
    (video, named(asked.shape.clone() + ".parts"))
}

/// Saves the playlist file with the figures and colours that were picked.
fn save(kept: &mut Kept, plan: &Plan) -> Result<()> {
    for i in 0..plan.visuals.len() {
        for (name, value) in [("visual", &plan.visuals[i]), ("colour", &plan.colours[i])] {
            let playlist = &mut kept.playlist;
            let said = playlist.songs()[i].1.get(name).or_else(|| playlist.all().get(name));
            if said.is_none_or(|said| said == "auto") {
                playlist.fill(i, name, value);
            }
        }
    }
    let file = &kept.file;
    // A file that the command makes gets its columns lined up.
    if kept.afresh || !file.exists() {
        kept.playlist = Playlist::new(kept.playlist.all(), kept.playlist.songs())?;
    }
    let text = kept.playlist.text();
    if std::fs::read_to_string(file).is_ok_and(|there| there == text) {
        return Ok(());
    }
    ensure!(
        std::fs::read(file).ok() == kept.before,
        "{} was changed while the songs were being heard. Nothing was drawn, and your changes are still there. Run the same command again.",
        file.display()
    );
    let said = || format!("Could not write {}", file.display());
    if kept.afresh {
        // An older backup may hold the only copy of someone's notes.
        let numbers = std::iter::once(String::new()).chain((2..).map(|n: u32| n.to_string()));
        let free = numbers.map(|n| file.with_extension(format!("playlist.bak{n}"))).find(|old| !old.exists());
        let old = free.expect("there is always another number");
        std::fs::copy(file, &old).with_context(said)?;
        println!("The playlist file from before is kept as {}", old.display());
    }
    // A link to the file stays a link.
    let real = file.canonicalize().unwrap_or_else(|_| file.clone());
    let temporary = real.with_extension("playlist.part");
    std::fs::write(&temporary, text).with_context(said)?;
    std::fs::rename(&temporary, &real).with_context(said)
}

fn render(asked: Asked, plan: Plan, mut kept: Kept) -> Result<()> {
    let (video, folder) = outputs(&asked, &kept.file);
    let size = asked.size;
    let pieces = plan.timeline.pieces();
    let keys = keys(&asked, &plan, &pieces)?;
    let parts = Parts::open(&folder)?;
    let noted = |key: &str| parts.file(key).with_extension("json");
    // Two pieces that look alike are one file.
    let mut seen = BTreeSet::new();
    let missing: Vec<(&Piece, &String)> =
        pieces.iter().zip(&keys).filter(|(_, key)| seen.insert(*key) && !(parts.has(key) && noted(key).is_file())).collect();
    let new: usize = missing.iter().map(|(piece, _)| piece.frames).sum();

    // Room for the pieces that are missing, and for the video.
    let black = asked.songs[0].place.is_none();
    let rate = BYTES * (size.width * size.height) as f64 / (1920.0 * 1080.0) * size.fps as f64 / 60.0;
    let rate = if black { rate / 2.0 } else { rate };
    let needed = (new + plan.timeline.frames()) as f64 / size.fps as f64 * rate;
    let free = parts::free(&folder)? as f64;
    ensure!(
        free >= needed,
        "There is not enough room for {}: about {:.1} GB are needed and {:.1} GB are free. Make room, or write out= for another disk.",
        video.display(),
        needed / 1e9,
        free / 1e9
    );

    save(&mut kept, &plan)?;
    println!("Playlist: {}", kept.file.display());
    catch_stop();
    let finished = draw_missing(&asked, &plan, &parts, &missing).and_then(|()| {
        println!("Joining");
        parts
            .join(asked.hdr, &keys, &video, |pipe| write_sound(&asked, &plan.timeline, pipe))
            .with_context(|| format!("If a piece is damaged, delete {} and run again", folder.display()))
    });
    if finished.is_err() && stopped() {
        bail!("Stopped. Run the same command again to continue.");
    }
    finished?;

    let mut worst = Flicker { worst: 0.0, at: 0.0 };
    for (piece, key) in pieces.iter().zip(&keys) {
        let text = std::fs::read_to_string(noted(key))?;
        let (much, at): (f64, f64) = serde_json::from_str(&text).with_context(|| format!("{} is damaged", noted(key).display()))?;
        if much > worst.worst {
            worst = Flicker { worst: much, at: piece.first as f64 / size.fps as f64 + at };
        }
    }
    parts.keep_only(&keys)?;
    show_flicker(worst.worst, worst.at);
    println!("Video:   {}", video.display());
    println!("Pieces:  {} ({:.0} MB). They can be deleted at any time.", folder.display(), parts.bytes()? as f64 / 1e6);
    Ok(())
}

/// The figure of a song, which needs the song to be heard first.
fn figure(asked: &Asked, plan: &Plan, song: usize) -> Result<Box<dyn Scene>> {
    let wish: &Wish = &asked.songs[song];
    let mut timing = plan.timings[song].clone();
    (timing.punch, timing.pitches) = loudness::hear(&decode(&wish.song, RATE, 1, &wish.part)?);
    let visual = Visual::read(&plan.visuals[song])?.expect("a figure was picked");
    draw(visual, colour(&plan.colours[song])?.look(), &timing, page(wish, asked.size), wish.glow)
}

/// Draws the pieces that are not there yet, in order.
fn draw_missing(asked: &Asked, plan: &Plan, parts: &Parts, missing: &[(&Piece, &String)]) -> Result<()> {
    let size = asked.size;
    let all: usize = missing.iter().map(|(piece, _)| piece.frames).sum();
    if all == 0 {
        println!("Nothing new to draw");
        return Ok(());
    }
    let place = |song: &usize| asked.songs[*song].place;
    let black = place(&0).is_none();
    if !black {
        println!("Preparing the scene");
    }
    // Only what the piece being drawn needs: scenes take a lot of memory. The songs are figures on black, or actors in their scenes.
    let mut stages = Vec::<(Place, Stage)>::new();
    let mut figures = BTreeMap::<usize, Box<dyn Scene>>::new();
    let mut actors = BTreeMap::<usize, Actor>::new();
    let mut before = 0;
    for &(piece, key) in missing {
        ensure!(!stopped(), "stopped");
        figures.retain(|song, _| piece.songs.contains(song));
        actors.retain(|song, _| piece.songs.contains(song));
        stages.retain(|(there, _)| piece.songs.iter().any(|song| place(song) == Some(*there)));
        for &i in &piece.songs {
            let Some(place) = place(&i) else {
                if let Entry::Vacant(free) = figures.entry(i) {
                    free.insert(figure(asked, plan, i)?);
                }
                continue;
            };
            let at = match stages.iter().position(|(there, _)| *there == place) {
                Some(at) => at,
                None => {
                    let made = Stage::empty(place, plan.timeline.frames() as f64 / size.fps as f64, size);
                    // Once something was drawn, the size is not what is wrong.
                    let made = if before > 0 || !stages.is_empty() { made.context(Undrawn)? } else { made? };
                    stages.push((place, made));
                    stages.len() - 1
                }
            };
            if let Entry::Vacant(free) = actors.entry(i) {
                free.insert(stages[at].1.actor(
                    figure(asked, plan, i)?,
                    plan.timings[i].end,
                    margin(&plan.timeline, i),
                    &asked.songs[i].spot,
                ));
            }
        }
        let timeline = &plan.timeline;
        let film: Box<dyn Film + '_> = if black {
            Box::new(OnBlack { timeline, figures: figures.iter().map(|(&i, figure)| (i, &**figure)).collect() })
        } else {
            let of = |there: Place| actors.iter().filter(|(i, _)| place(i) == Some(there)).map(|(&i, actor)| (i, actor)).collect();
            Box::new(InScenes { timeline, scenes: stages.iter().map(|(there, stage)| (stage, of(*there))).collect() })
        };
        let title = |&i: &usize| {
            let (look, at) = (colour(&plan.colours[i])?.look(), timeline.slots[i].start as f64 / size.fps as f64);
            asked.songs[i].title(&look, size, between(timeline, i), at)
        };
        let titles = piece.songs.iter().map(title).collect::<Result<Vec<Option<Title>>>>()?;
        let film = Box::new(Titled { film, titles: titles.into_iter().flatten().collect() });
        let film: Box<dyn Film + '_> = if asked.hdr { Box::new(Bright(film)) } else { film };
        parts.make(key, |out| {
            let flicker =
                draw_pictures(&*film, piece.first..piece.first + piece.frames, size, out, |done, _| show_drawn(before + done, all))?;
            // Kept beside the piece, so that a run that continues can tell of the whole video.
            std::fs::write(parts.file(key).with_extension("json"), serde_json::to_string(&(flicker.worst, flicker.at))?)?;
            Ok(())
        })?;
        before += piece.frames;
    }
    println!();
    Ok(())
}

/// The sound of the whole video. Each song is as long as its pictures. Where the next one starts before a song is over, both are heard.
fn write_sound(asked: &Asked, timeline: &Timeline, pipe: &mut dyn Write) -> Result<()> {
    let long = (SOUND_RATE / timeline.fps) as usize;
    // What is left of the song before.
    let mut rest = Vec::<f32>::new();
    for (i, (wish, slot)) in asked.songs.iter().zip(&timeline.slots).enumerate() {
        ensure!(!stopped(), "stopped");
        let mut samples = decode(&wish.song, SOUND_RATE, 2, &wish.part)?;
        fade_joins(&mut samples, SOUND_RATE, 2, &wish.part, [slot.before * long, slot.after * long]);
        samples.resize(slot.frames * long * 2, 0.0);
        samples.iter_mut().zip(&rest).for_each(|(s, before)| *s += before);
        let own = timeline.slots.get(i + 1).map_or(slot.frames, |next| next.start - slot.start);
        rest = samples.split_off(own * long * 2);
        for some in samples.chunks(1 << 16) {
            pipe.write_all(&some.iter().flat_map(|s| s.to_le_bytes()).collect::<Vec<u8>>())?;
        }
    }
    Ok(())
}
