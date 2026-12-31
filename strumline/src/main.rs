use anyhow::{Result, anyhow, bail, ensure};
use clap::{Args, Parser, Subcommand, ValueEnum};
use std::ffi::OsString;
use std::io::Write;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use strumline::audio::{Part, decode, encode_m4a, fade_cuts, parse_time};
use strumline::bright::Bright;
use strumline::circles::Circles;
use strumline::clicks::add_clicks;
use strumline::curl::Curl;
use strumline::draw::{Known, Page, Scene};
use strumline::fern::Fern;
use strumline::film::Film;
use strumline::flicker::LIMIT;
use strumline::language::{
    Colour, Group, IN_SCENE, Item, NUMBERS, SETTINGS, WHOLE, arrange, colour, command, fps, item, normal_join, number, part, part_value,
    scene, switch, unknown,
};
use strumline::look::Look;
use strumline::loudness;
use strumline::one_line::OneLine;
use strumline::playlist::broken;
use strumline::preview::{Song, play};
use strumline::ring::Ring;
use strumline::spectrum::RATE;
use strumline::stage::{Place, Stage, layout};
use strumline::timing::{Timing, beside, clock, listen, said};
use strumline::title::{self, Title, Titled};
use strumline::unfurl::Unfurl;
use strumline::video::{DRAFT, FULL, SCENE, SOUND_RATE, Size, save, save_still};

mod several;

/// Glowing lines that follow the strums of a song.
#[derive(Parser)]
#[command(version, args_conflicts_with_subcommands = true, subcommand_negates_reqs = true)]
struct Cli {
    #[command(subcommand)]
    command: Option<Command>,
    /// The song, then its settings: visual=ring, colour=ember, scene=lake. All of them are listed in the README.
    /// Several songs make one video, and a .playlist file is given alone
    #[arg(required = true, value_name = "SONG AND SETTINGS")]
    items: Vec<OsString>,
    /// What to draw. The same as the setting visual=
    #[arg(long)]
    visual: Option<Visual>,
    /// Half size and 30 frames a second, for a quick look
    #[arg(long)]
    draft: bool,
    /// Play it in a window instead of making a video
    #[arg(long, conflicts_with = "draft")]
    preview: bool,
    /// Start the preview at this moment of the song, such as 1:10
    #[arg(long, value_name = "TIME", requires = "preview")]
    at: Option<String>,
    /// Save pictures of these moments of the song instead of a video, such as 0:50,1:10
    #[arg(long, value_name = "TIMES", conflicts_with = "preview", value_delimiter = ',')]
    still: Vec<String>,
    /// Turn all the colours round the colour wheel by this many degrees
    #[arg(long, value_name = "DEGREES", allow_negative_numbers = true)]
    colour: Option<i32>,
    /// Replace the video that is already there, with out= and for several songs. For a playlist, also start its file afresh if the command says otherwise
    #[arg(long)]
    force: bool,
    /// Check everything and print what would be made, without drawing
    #[arg(long, conflicts_with_all = ["preview", "still"])]
    check: bool,
    #[command(flatten)]
    hearing: Hearing,
}

#[derive(Clone, Copy, ValueEnum)]
enum Visual {
    Unfurl,
    Curl,
    OneLine,
    Fern,
    Circles,
    Ring,
}

impl Visual {
    fn name(self) -> String {
        self.to_possible_value().expect("no visual is hidden").get_name().to_owned()
    }

    /// A value of the setting `visual`. `None` is `auto`.
    fn read(value: &str) -> Result<Option<Visual>> {
        ensure!(!value.is_empty(), "visual= has no value. Write for example visual=ring");
        if value == "auto" {
            return Ok(None);
        }
        if let Ok(visual) = Visual::from_str(value, false) {
            return Ok(Some(visual));
        }
        let names: Vec<String> = Visual::value_variants().iter().map(|v| v.name()).chain(["auto".into()]).collect();
        let known: Vec<&str> = names.iter().map(String::as_str).collect();
        Err(unknown("figure", value, &known))
    }
}

/// What to draw of which song, and in which colours.
struct Wish {
    song: PathBuf,
    /// `None` is `auto`, or nothing said.
    visual: Option<Visual>,
    colour: Option<Colour>,
    /// Degrees of --colour.
    turn: i32,
    /// Where the figure is. Without a scene it is on black.
    place: Option<Place>,
    spot: layout::Wish,
    /// How much the figure brightens on a strum. 1 is normal.
    glow: f64,
    part: Part,
    strums: Option<PathBuf>,
    /// Shown as the song starts. Empty for none.
    title: String,
    /// Whether the name of the file is shown where there is no title.
    filename: bool,
    /// Seconds of change into this song.
    join: f64,
}

impl Wish {
    /// The numbers that change the picture and are not at their normal value, in the order of `SETTINGS`.
    fn numbers(&self) -> impl Iterator<Item = (&'static str, f64)> {
        let unusual = |value: f64| Some(value).filter(|value| *value != 1.0);
        let layout::Wish { size, x, y, light, haze } = self.spot;
        let all =
            [("size", unusual(size)), ("x", x), ("y", y), ("light", unusual(light)), ("haze", unusual(haze)), ("glow", unusual(self.glow))];
        all.into_iter().filter_map(|(name, value)| Some((name, value?)))
    }

    /// The words that are shown as the song starts. Empty for none.
    fn words(&self) -> String {
        if self.title.is_empty() && self.filename {
            return self.song.file_stem().unwrap_or_default().display().to_string();
        }
        self.title.clone()
    }

    /// The title of the song, if it has one and there is time for it. `start` and `end` are as `title::times` takes them, and
    /// `at` is where in the video the song starts.
    fn title(&self, look: &Look, size: Size, (start, end): (f64, f64), at: f64) -> Result<Option<Title>> {
        let words = self.words();
        let Some((from, until)) = title::times(start, end).filter(|_| !words.is_empty()) else { return Ok(None) };
        let lines = title::set(&words, title::room(size))?;
        Ok(Some(Title { lines, colour: look.palest(), from: at + from, until: at + until }))
    }
}

/// Everything that was asked for, checked.
struct Asked {
    songs: Vec<Wish>,
    size: Size,
    /// Light brighter than white, for screens that can show it.
    hdr: bool,
    /// How the size is called in the name of the file.
    shape: String,
    /// Where to save the video. `None` is beside the song.
    out: Option<PathBuf>,
}

/// Refuses a setting that does not exist or cannot be read.
fn check(name: &str, value: &str) -> Result<()> {
    match name {
        "visual" => drop(Visual::read(value)?),
        "colour" => drop(colour(value)?),
        "scene" => drop(scene(value)?),
        "fps" => drop(fps(value)?),
        "hdr" | "filename" => drop(switch(name, value)?),
        "title" => ensure!(!broken(value), "title has a line break. Write it on one line."),
        _ if NUMBERS.contains(&name) => drop(number(name, value)?),
        "part" => drop(part(value)?),
        // Files are looked for once it is known which settings count.
        "strums" | "out" => {}
        _ => return Err(unknown("setting", name, &SETTINGS)),
    }
    Ok(())
}

/// Refuses a song that is not there. It may be a setting without its name.
fn find(song: &Path) -> Result<()> {
    if song.exists() && !song.is_dir() {
        return Ok(());
    }
    let word = song.display().to_string();
    let setting = if Visual::from_str(&word, false).is_ok() {
        "visual"
    } else if matches!(colour(&word), Ok(Colour::Palette(_) | Colour::Codes(_))) {
        "colour"
    } else if matches!(scene(&word), Ok(Some(_))) {
        "scene"
    } else {
        bail!("There is no file called {word}.");
    };
    bail!("There is no file called {word}. Did you mean {setting}={word}?")
}

/// How large the video is, and how it is called in the name of the file. Empty for the normal size.
fn shape(settings: &Group, scene: bool, draft: bool) -> Result<(Size, String)> {
    let [width, height] = ["width", "height"].map(|name| settings.get(name).map(|value| number(name, value)).transpose());
    let normal = if scene { SCENE } else { FULL };
    let mut size = match (width?, height?) {
        (Some(width), Some(height)) => Size { width: width as i32, height: height as i32, ..normal },
        (None, None) => normal,
        _ => bail!("width and height go together. For example: width=1920 height=1080"),
    };
    let mut label = if size == normal { String::new() } else { format!("-{}x{}", size.width, size.height) };
    if let Some(value) = settings.get("fps") {
        size.fps = fps(value)?;
        ensure!(!draft || size.fps == DRAFT.fps, "--draft is always 30 pictures a second. Leave out fps={value} or --draft.");
    }
    if draft {
        // Half the size, in even numbers.
        size = Size { width: size.width / 4 * 2, height: size.height / 4 * 2, fps: DRAFT.fps };
        label += "-draft";
    } else if size.fps != normal.fps {
        label += &format!("-{}fps", size.fps);
    }
    Ok((size, label))
}

/// Everything that can be wrong is found here, before listening to the song.
fn understand(cli: &Cli) -> Result<Asked> {
    for raw in &cli.items {
        if let Item::Setting(name, value) = item(raw)? {
            // The name of a file can begin like a setting.
            let hint = if Path::new(raw).exists() { format!(" If you mean the file, write ./{name}={value}") } else { String::new() };
            check(&name, &value).map_err(|e| {
                let said = e.to_string();
                let stop = if hint.is_empty() || said.ends_with(['.', '?']) { "" } else { "." };
                anyhow!("{said}{stop}{hint}")
            })?;
        }
    }
    let (all, songs) = arrange(&cli.items)?;
    ask(all, songs, cli)
}

/// Every rule about settings, for any number of songs.
fn ask(mut all: Group, mut songs: Vec<(PathBuf, Group)>, cli: &Cli) -> Result<Asked> {
    for (name, value) in all.iter().chain(songs.iter().flat_map(|(_, own)| own)) {
        check(name, value)?;
    }
    for (song, _) in &songs {
        find(song)?;
    }
    let several = songs.len() > 1;
    if several {
        for (i, (_, own)) in songs.iter().enumerate() {
            if let Some(name) = WHOLE.into_iter().find(|name| own.contains_key(*name)) {
                bail!("{name} is for the whole video, so it goes before the first song.");
            }
            ensure!(
                i > 0 || !own.contains_key("join"),
                "join is the change into a song, and nothing comes before the first one. Put it after a later song, or before all songs."
            );
        }
    } else {
        // One song has one set of settings.
        let (song, own) = &mut songs[0];
        let late = WHOLE.into_iter().find(|name| own.contains_key(*name));
        all.append(own);
        if let Some(name) = late {
            bail!("{name} is for the whole video, so it goes before the song: {}", command(song, &all));
        }
        if let Some(value) = all.get("join") {
            bail!("join is the change into a song, and one song has nothing to join. Leave out join={value}");
        }
    }

    one_way(&all, &songs, cli)?;
    let place = |own: &Group| anyhow::Ok(own.get("scene").or(all.get("scene")).map(|value| scene(value)).transpose()?.flatten());
    let places = songs.iter().map(|(_, own)| place(own)).collect::<Result<Vec<_>>>()?;
    ensure!(
        places.iter().all(|place| place.is_some() == places[0].is_some()),
        "Some songs have a scene and others have none. Give every song a scene, or put scene= before the first song."
    );
    let mut wishes: Vec<Wish> = Vec::new();
    for (i, (song, own)) in songs.iter().enumerate() {
        let join = normal_join(i > 0 && places[i] != places[i - 1]);
        let mut settings = all.clone();
        settings.extend(own.clone());
        wishes.push(wish(song, &settings, places[i], join, several, cli)?);
    }

    let scene = wishes[0].place.is_some();
    let (size, mut shape) = shape(&all, scene, cli.draft)?;
    for wish in &wishes {
        title::set(&wish.words(), title::room(size)).map_err(|missing| {
            let song = wish.song.display();
            let what = if wish.title.is_empty() { "name" } else { "title" };
            anyhow!("The {what} of {song} has letters that cannot be shown: {missing}. Titles are in Latin letters. Write one with title=, such as title=\"Porch Light\"")
        })?;
    }
    let hdr = all.get("hdr").map(|value| switch("hdr", value)).transpose()?.unwrap_or(false);
    if hdr {
        shape += "-hdr";
    }
    ensure!(!hdr || cli.still.is_empty(), "Pictures cannot be HDR. Leave out hdr=on or --still.");
    ensure!(!several || !cli.preview, "--preview is for one song. Leave it out, or give one song.");
    ensure!(!several || cli.still.is_empty(), "--still is for one song. Leave it out, or give one song.");

    // This speaks of strums=. The track of --strums-from is looked for when it is heard.
    let tracks: Vec<&PathBuf> =
        wishes.iter().filter_map(|wish| wish.strums.as_ref()).filter(|_| cli.hearing.strums_from.is_none()).collect();
    for track in &tracks {
        ensure!(
            track.is_file(),
            "There is no file called {}. Write strums= with a separate track of the same song, or leave it out.",
            track.display()
        );
    }
    let out = all.get("out").filter(|value| !value.is_empty()).map(PathBuf::from);
    if let Some(out) = &out {
        let songs: Vec<&PathBuf> = wishes.iter().map(|wish| &wish.song).collect();
        // Stills and the preview make no video, so nothing is in their way. A playlist looks later, once its file agrees.
        let saves = wishes.len() == 1 && cli.still.is_empty() && !cli.preview && !cli.check;
        check_out(out, &songs, &tracks, saves && !cli.force)?;
    }
    Ok(Asked { songs: wishes, size, hdr, shape, out })
}

/// Refuses options together with settings, and options for several songs.
fn one_way(all: &Group, songs: &[(PathBuf, Group)], cli: &Cli) -> Result<()> {
    let h = &cli.hearing;
    let cut = h.from.is_some() || h.to.is_some();
    if cli.visual.is_none() && cli.colour.is_none() && !cut && h.strums_from.is_none() {
        return Ok(());
    }
    ensure!(
        songs.len() == 1,
        "Options such as --visual are for one song. With several songs, write settings such as visual=ring after a song."
    );
    if all.is_empty() {
        return Ok(());
    }
    // The same command with settings, where every option has one and none is said twice.
    let mut written = all.clone();
    // --colour has no setting, and a part must end after it starts.
    let mut clear = cli.colour.is_none() && h.to.is_none_or(|to| to > h.from.unwrap_or(0.0));
    let mut say = |name: &str, value: String| clear &= written.insert(name.into(), value).is_none();
    if let Some(visual) = cli.visual {
        say("visual", visual.name());
    }
    if cut {
        say("part", part_value(&h.part()));
    }
    if let Some(track) = &h.strums_from {
        say("strums", track.display().to_string());
    }
    let refusal = "Use either options such as --visual or settings such as visual=ring, not both.";
    ensure!(clear, "{refusal}");
    bail!("{refusal} With settings: {}", command(&songs[0].0, &written))
}

/// What is asked for one song, by its settings and those for all songs together.
fn wish(song: &Path, settings: &Group, place: Option<Place>, join: f64, several: bool, cli: &Cli) -> Result<Wish> {
    let mut spot = layout::Wish::default();
    for name in IN_SCENE {
        let Some(value) = settings.get(name) else { continue };
        if place.is_none() {
            ensure!(!several, "{name} needs a scene. For example, write scene=lake before the first song.");
            let example = Group::from([("scene".into(), "lake".into()), (name.into(), value.clone())]);
            bail!("{name} needs a scene. For example: {}", command(song, &example));
        }
        let value = number(name, value)?;
        match name {
            "size" => spot.size = value,
            "x" => spot.x = Some(value),
            "y" => spot.y = Some(value),
            "light" => spot.light = value,
            _ => spot.haze = value,
        }
    }
    // An empty file name is the same as none.
    let strums = settings.get("strums").filter(|value| !value.is_empty()).map(PathBuf::from);
    Ok(Wish {
        song: song.to_owned(),
        visual: settings.get("visual").map(|value| Visual::read(value)).transpose()?.unwrap_or(cli.visual),
        colour: settings.get("colour").map(|value| colour(value)).transpose()?.filter(|colour| *colour != Colour::Auto),
        turn: cli.colour.unwrap_or(0),
        place,
        spot,
        glow: settings.get("glow").map(|value| number("glow", value)).transpose()?.unwrap_or(1.0),
        part: settings.get("part").map(|value| part(value)).transpose()?.unwrap_or(cli.hearing.part()),
        strums: strums.or_else(|| cli.hearing.strums_from.clone()),
        title: settings.get("title").cloned().unwrap_or_default(),
        filename: settings.get("filename").map(|value| switch("filename", value)).transpose()?.unwrap_or(false),
        join: settings.get("join").map(|value| number("join", value)).transpose()?.unwrap_or(join),
    })
}

/// Refuses a place where the video cannot or should not be saved.
fn check_out(out: &Path, songs: &[&PathBuf], tracks: &[&PathBuf], keep: bool) -> Result<()> {
    let name = out.display();
    ensure!(
        out.extension().is_some_and(|ending| ending == "mp4"),
        "out={name} cannot be used. Write the name of a video that ends in .mp4, for example out=video.mp4"
    );
    let folder = out.parent().filter(|folder| !folder.as_os_str().is_empty()).unwrap_or(Path::new("."));
    ensure!(
        folder.is_dir(),
        "out={name} cannot be used. There is no folder called {}. Make it first, or choose another name.",
        folder.display()
    );
    let Ok(there) = out.metadata() else { return Ok(()) };
    // The same file, however its name is written.
    let same = |file: &&PathBuf| file.metadata().is_ok_and(|file| (file.dev(), file.ino()) == (there.dev(), there.ino()));
    let other = "Choose another name, such as out=video.mp4";
    ensure!(!there.is_dir(), "out={name} cannot be used, because it is a folder. {other}");
    ensure!(!songs.iter().any(same), "out={name} cannot be used, because it is one of the songs. {other}");
    ensure!(!tracks.iter().any(same), "out={name} cannot be used, because it is a strums track. {other}");
    ensure!(!keep, "{name} is already there. Add --force to replace it, or choose another name.");
    Ok(())
}

/// What a figure is drawn on. In a scene it keeps its own page, and the scene has the shape of the video.
fn page(wish: &Wish, size: Size) -> Result<Page> {
    wish.place.map_or(Ok(Page::of(size)), |place| place.page(size))
}

fn draw(visual: Visual, look: Look, timing: &Timing, page: Page, glow: f64) -> Result<Box<dyn Scene>> {
    let print = format!("{} {look:?} {} {page:?} {glow:?}", visual.name(), timing.print());
    let scene: Box<dyn Scene> = match visual {
        Visual::Unfurl => Box::new(Unfurl::from_timing(timing, look).on(page).glowing(glow)),
        Visual::Curl => Box::new(Curl::from_timing(timing, look).on(page).glowing(glow)),
        Visual::OneLine => Box::new(OneLine::from_timing(timing, look)?.on(page).glowing(glow)),
        Visual::Fern => Box::new(Fern::from_timing(timing, look).on(page).glowing(glow)),
        Visual::Circles => Box::new(Circles::from_timing(timing, look).on(page).glowing(glow)),
        Visual::Ring => Box::new(Ring::from_timing(timing, look).on(page).glowing(glow)),
    };
    Ok(Box::new(Known { scene, print }))
}

/// The figure and every setting that changes the picture, for the name of the video.
fn label(wish: &Wish, visual: Visual, shape: &str) -> String {
    let colours = match &wish.colour {
        Some(colour) => colour.label(),
        None if wish.turn != 0 => format!("colour{}", wish.turn),
        None => String::new(),
    };
    let place = wish.place.map_or(String::new(), |place| place.name().into());
    let mut label = format!("-{}", visual.name());
    for word in [colours, place].iter().filter(|word| !word.is_empty()) {
        label += &format!("-{word}");
    }
    for (name, value) in wish.numbers() {
        label += &format!("-{name}{value}");
    }
    label + shape
}

/// The end of a playlist video's name: the scene, or `mix` for several, and the size if it is not the normal one.
fn label_of_video(asked: &Asked) -> String {
    let first = asked.songs[0].place;
    let same = asked.songs.iter().all(|wish| wish.place == first);
    let place = first.map_or(String::new(), |place| format!("-{}", if same { place.name() } else { "mix" }));
    place + &asked.shape
}

/// The moments to save as pictures or to start at, from the start of the part. Each comes with its name in the file.
fn moments<'a>(times: impl IntoIterator<Item = &'a String>, part: &Part, end: f64) -> Result<Vec<(f64, String)>> {
    let moment = |time: &String| {
        let t = parse_time(time)?;
        let (from, to) = (part.from, part.from + end);
        ensure!(t >= from && t < to, "{time} is not in the part that is used, which is from {} to {}.", said(from), said(to));
        Ok((t - from, clock(t)))
    };
    times.into_iter().map(moment).collect()
}

#[derive(Subcommand)]
enum Command {
    /// Find the strums, and make a copy of the song with a click on each one
    Listen {
        song: PathBuf,
        #[command(flatten)]
        hearing: Hearing,
    },
    /// Install the newest strumline and its skill for coding agents
    Update,
}

const INSTALLER: &str = "https://raw.githubusercontent.com/whyisitworking/strumline/main/install.sh";

fn update() -> Result<()> {
    let line = format!("set -o pipefail; curl -fsSL {INSTALLER} | bash");
    let status = std::process::Command::new("/bin/bash").args(["-c", &line]).status()?;
    ensure!(status.success(), "The update did not finish");
    Ok(())
}

#[derive(Args)]
struct Hearing {
    /// Start here, such as 0:20
    #[arg(long, value_parser = parse_time)]
    from: Option<f64>,
    /// Stop here, such as 2:50
    #[arg(long, value_parser = parse_time)]
    to: Option<f64>,
    /// Find the strums in this separate track of the same song
    #[arg(long, value_name = "TRACK")]
    strums_from: Option<PathBuf>,
    /// Ignore and replace the saved timings
    #[arg(long)]
    listen_again: bool,
}

impl Hearing {
    fn part(&self) -> Part {
        Part { from: self.from.unwrap_or(0.0), to: self.to }
    }
}

/// Finds the strums, and saves a copy of the song with a click on each one.
fn click(song: &Path, hearing: &Hearing) -> Result<()> {
    let (part, strums) = (hearing.part(), hearing.strums_from.as_deref());
    let timing = hear(song, &part, strums, hearing.listen_again)?;
    let mut sound = sound(song, &part, SOUND_RATE)?;
    add_clicks(&mut sound, SOUND_RATE, 2, &timing.strums);
    let clicks = beside(song, &part, strums, "-clicks.m4a");
    encode_m4a(&sound, SOUND_RATE, 2, &clicks)?;
    println!("Clicks:  {}", clicks.display());
    Ok(())
}

/// The timings of a part of the song.
fn hear(song: &Path, part: &Part, strums: Option<&Path>, again: bool) -> Result<Timing> {
    let (timing, saved) = listen(song, part, strums, again)?;
    let source = if saved { "Using the saved timings" } else { "Listened" };
    let beat = match timing.bpm {
        Some(bpm) => format!("a steady {bpm:.1} beats a minute"),
        None => "no steady beat".into(),
    };
    println!("{source}: {} strums in {:.1} s, {beat}", timing.strums.len(), timing.end);
    println!("Timings: {}", beside(song, part, strums, ".timing.json").display());
    Ok(timing)
}

/// The sound of a part of the song, in stereo.
fn sound(song: &Path, part: &Part, rate: u32) -> Result<Vec<f32>> {
    let mut sound = decode(song, rate, 2, part)?;
    fade_cuts(&mut sound, rate, 2, part);
    Ok(sound)
}

/// Tells how much is drawn, each time it is another percent.
fn show_drawn(done: usize, all: usize) {
    if done * 100 / all != (done - 1) * 100 / all {
        print!("\rDrawing: {}%", done * 100 / all);
        let _ = std::io::stdout().flush();
    }
}

/// Tells how much of the picture flashes at worst, and where in the song or video if it is too much.
fn show_flicker(worst: f64, at: f64) {
    let at = at as u64;
    let much = if worst > LIMIT { format!(". TOO MUCH, around {}:{:02}", at / 60, at % 60) } else { String::new() };
    println!("Flicker: at worst {worst:.1}% of the picture flashes fast (limit {LIMIT}%){much}");
}

fn main() -> Result<()> {
    let cli = Cli::parse();
    match &cli.command {
        Some(Command::Update) => return update(),
        Some(Command::Listen { song, hearing }) => return click(song, hearing),
        None => {}
    }
    if let Some(file) = several::given_file(&cli.items)? {
        return several::from_file(&cli, &file);
    }
    let asked = understand(&cli)?;
    if asked.songs.len() > 1 || cli.check {
        return several::from_command(&cli, asked);
    }
    let Asked { mut songs, size, hdr, shape, out } = asked;
    let wish = songs.remove(0);
    for time in cli.still.iter().chain(&cli.at) {
        parse_time(time)?;
    }
    let (song, part, strums) = (&wish.song, wish.part, wish.strums.as_deref());
    let mut timing = hear(song, &part, strums, cli.hearing.listen_again)?;
    let start = moments(&cli.at, &part, timing.end)?.first().map_or(0.0, |(t, _)| *t);
    let moments = moments(&cli.still, &part, timing.end)?;
    (timing.punch, timing.pitches) = loudness::hear(&decode(song, RATE, 1, &part)?);
    let visual = wish.visual.unwrap_or(Visual::Ring);
    let look = match &wish.colour {
        Some(colour) => colour.look(),
        None if wish.turn != 0 => Look::from(wish.turn as f64),
        None => Look::default(),
    };
    let label = label(&wish, visual, &shape);
    let title = wish.title(&look, size, (0.0, timing.end), 0.0)?;
    let scene = draw(visual, look, &timing, page(&wish, size)?, wish.glow)?;
    let place = wish.place;
    let film: Box<dyn Film> = match place {
        Some(place) => {
            println!("Preparing the scene");
            Box::new(Stage::new(place, scene, timing.end, size, wish.spot)?)
        }
        None => Box::new(scene),
    };
    let film = Box::new(Titled { film, titles: title.into_iter().collect() });
    let film: Box<dyn Film> = if hdr { Box::new(Bright(film)) } else { film };
    if cli.preview {
        let title = format!("{} - {}", song.file_stem().unwrap_or_default().display(), visual.name());
        let played = Song { end: timing.end, start, before: part.from };
        return play(&*film, &played, size, &title, |rate| sound(song, &part, rate));
    }
    let name = |ending: &str| beside(song, &part, strums, &format!("{label}{ending}"));
    if !moments.is_empty() {
        for (t, moment) in moments {
            let out = name(&format!("-{moment}.png"));
            save_still(&film.picture(t, size)?, size, &out)?;
            println!("Picture: {}", out.display());
        }
        return Ok(());
    }
    let out = out.unwrap_or_else(|| name(".mp4"));
    let saved = save(&*film, &sound(song, &part, SOUND_RATE)?, timing.end, size, &out, show_drawn);
    println!();
    let flicker = saved?;
    if place.is_some() {
        show_flicker(flicker.worst, part.from + flicker.at);
    }
    println!("Video:   {}", out.display());
    Ok(())
}
