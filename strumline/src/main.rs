use anyhow::{Result, anyhow, bail, ensure};
use clap::{Args, Parser, Subcommand, ValueEnum};
use std::ffi::OsString;
use std::io::Write;
use std::path::{Path, PathBuf};
use strumline::audio::{Part, decode, encode_m4a, fade_cuts, parse_time};
use strumline::circles::Circles;
use strumline::clicks::add_clicks;
use strumline::curl::Curl;
use strumline::draw::{Page, Scene};
use strumline::fern::Fern;
use strumline::film::Film;
use strumline::flicker::LIMIT;
use strumline::language::{Colour, Group, Item, PLACING, SETTINGS, WHOLE, arrange, colour, command, fps, item, nearest, number, scene};
use strumline::look::Look;
use strumline::loudness;
use strumline::one_line::OneLine;
use strumline::preview::play;
use strumline::ring::Ring;
use strumline::spectrum::RATE;
use strumline::stage::{Place, Stage, layout};
use strumline::timing::{Timing, beside, clock, listen};
use strumline::unfurl::Unfurl;
use strumline::video::{DRAFT, FULL, SCENE, SOUND_RATE, Size, save, save_still};

/// Glowing lines that follow the strums of a song.
#[derive(Parser)]
#[command(args_conflicts_with_subcommands = true, subcommand_negates_reqs = true)]
struct Cli {
    #[command(subcommand)]
    command: Option<Command>,
    /// The song, then its settings: visual=ring, colour=ember, scene=lake. All of them are listed in the README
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
    /// Save pictures of these moments of the song instead of a video, such as 0:50,1:10
    #[arg(long, value_name = "TIMES", conflicts_with = "preview", value_delimiter = ',')]
    still: Vec<String>,
    /// Turn all the colours round the colour wheel by this many degrees
    #[arg(long, value_name = "DEGREES", allow_negative_numbers = true)]
    colour: Option<i32>,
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

    /// A value of the setting `visual`.
    fn read(value: &str) -> Result<Visual> {
        ensure!(!value.is_empty(), "visual= has no value. Write for example visual=ring");
        if value == "auto" {
            return Ok(Visual::Ring);
        }
        if let Ok(visual) = Visual::from_str(value, false) {
            return Ok(visual);
        }
        let names: Vec<String> = Visual::value_variants().iter().map(|v| v.name()).chain(["auto".into()]).collect();
        let known: Vec<&str> = names.iter().map(String::as_str).collect();
        match nearest(value, &known) {
            Some(near) => bail!("There is no figure called {value}. Did you mean {near}?"),
            None => bail!("There is no figure called {value}. There are {}.", known.join(", ")),
        }
    }
}

/// What to draw of which song, and in which colours.
struct Wish {
    song: PathBuf,
    visual: Visual,
    look: Look,
    /// Where the figure is. Without a scene it is on black.
    place: Option<Place>,
    spot: layout::Wish,
    size: Size,
    /// The figure and every setting that changes the picture, for the name of the video.
    label: String,
}

/// Refuses a setting that does not exist or cannot be read.
fn check(name: &str, value: &str) -> Result<()> {
    match name {
        "visual" => drop(Visual::read(value)?),
        "colour" => drop(colour(value)?),
        "scene" => drop(scene(value)?),
        "fps" => drop(fps(value)?),
        "size" | "x" | "y" | "width" | "height" => drop(number(name, value)?),
        _ => match nearest(name, &SETTINGS) {
            Some(near) => bail!("There is no setting called {name}. Did you mean {near}?"),
            None => bail!("There is no setting called {name}. There are {}.", SETTINGS.join(", ")),
        },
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
fn understand(cli: &Cli) -> Result<Wish> {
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
    let (all, mut songs) = arrange(&cli.items)?;
    for (song, _) in &songs {
        find(song)?;
    }
    ensure!(songs.len() == 1, "Playlists are not ready yet. Give one song.");
    let (song, own) = songs.remove(0);
    let late = WHOLE.into_iter().find(|name| own.contains_key(*name));
    let mut settings = all;
    settings.extend(own);
    if let Some(name) = late {
        bail!("{name} is for the whole video, so it goes before the song: {}", command(&song, &settings));
    }

    let no_setting_yet =
        cli.colour.is_some() || cli.hearing.from.is_some() || cli.hearing.to.is_some() || cli.hearing.strums_from.is_some();
    if !settings.is_empty() && (cli.visual.is_some() || no_setting_yet) {
        let refusal = "Use either options such as --visual or settings such as visual=ring, not both.";
        let Some(visual) = cli.visual.filter(|_| !no_setting_yet && !settings.contains_key("visual")) else { bail!("{refusal}") };
        settings.insert("visual".into(), visual.name());
        bail!("{refusal} With settings: {}", command(&song, &settings));
    }
    let visual = match settings.get("visual") {
        Some(value) => Visual::read(value)?,
        None => cli.visual.unwrap_or(Visual::Ring),
    };
    let (look, colours) = match (settings.get("colour"), cli.colour) {
        (Some(value), _) => (colour(value)?.look(), colour(value)?.label()),
        (None, Some(degrees)) if degrees != 0 => (Look::from(degrees as f64), format!("colour{degrees}")),
        _ => (Look::default(), String::new()),
    };
    let place = settings.get("scene").map(|value| scene(value)).transpose()?.flatten();
    let mut label = format!("-{}", visual.name());
    for part in [colours, place.map_or(String::new(), |place| place.name().into())].iter().filter(|part| !part.is_empty()) {
        label += &format!("-{part}");
    }
    let mut spot = layout::Wish::default();
    for name in PLACING {
        let Some(value) = settings.get(name) else { continue };
        if place.is_none() {
            let example = Group::from([("scene".into(), "lake".into()), (name.into(), value.clone())]);
            bail!("{name} needs a scene. For example: {}", command(&song, &example));
        }
        let value = number(name, value)?;
        match name {
            "size" => spot.size = value,
            "x" => spot.x = Some(value),
            _ => spot.y = Some(value),
        }
        if name != "size" || value != 1.0 {
            label += &format!("-{name}{value}");
        }
    }
    let (size, shape) = shape(&settings, place.is_some(), cli.draft)?;
    ensure!(place.is_none() || !cli.preview, "Scenes cannot be played in a window yet. Leave out --preview.");
    label += &shape;
    Ok(Wish { song, visual, look, place, spot, size, label })
}

/// The moments to save as pictures, from the start of the part. Each comes with its name in the file.
fn moments(times: &[String], part: &Part, end: f64) -> Result<Vec<(f64, String)>> {
    let moment = |time: &String| {
        let t = parse_time(time)?;
        let (from, to) = (part.from, part.from + end);
        let said = |t: f64| format!("{}:{:02}", t as u64 / 60, t as u64 % 60);
        ensure!(t >= from && t < to, "{time} is not in the part that is used, which is from {} to {}.", said(from), said(to));
        Ok((t - from, clock(t)))
    };
    times.iter().map(moment).collect()
}

#[derive(Subcommand)]
enum Command {
    /// Find the strums, and make a copy of the song with a click on each one
    Listen {
        song: PathBuf,
        #[command(flatten)]
        hearing: Hearing,
    },
    /// Install the newest strumline, compose and glow-scenes skill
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

/// The part of the song to use, and its timings.
fn hear(song: &Path, h: &Hearing) -> Result<(Part, Timing)> {
    let part = Part { from: h.from.unwrap_or(0.0), to: h.to };
    let (timing, saved) = listen(song, &part, h.strums_from.as_deref(), h.listen_again)?;
    let source = if saved { "Using the saved timings" } else { "Listened" };
    let beat = match timing.bpm {
        Some(bpm) => format!("a steady {bpm:.1} beats a minute"),
        None => "no steady beat".into(),
    };
    println!("{source}: {} strums in {:.1} s, {beat}", timing.strums.len(), timing.end);
    println!("Timings: {}", beside(song, &part, h.strums_from.as_deref(), ".timing.json").display());
    Ok((part, timing))
}

/// The sound of a part of the song, in stereo.
fn sound(song: &Path, part: &Part, rate: u32) -> Result<Vec<f32>> {
    let mut sound = decode(song, rate, 2, part)?;
    fade_cuts(&mut sound, rate, 2, part);
    Ok(sound)
}

fn main() -> Result<()> {
    let cli = Cli::parse();
    if let Some(Command::Update) = cli.command {
        return update();
    }
    if let Some(Command::Listen { song, hearing }) = cli.command {
        let (part, timing) = hear(&song, &hearing)?;
        let mut sound = sound(&song, &part, SOUND_RATE)?;
        add_clicks(&mut sound, SOUND_RATE, 2, &timing.strums);
        let clicks = beside(&song, &part, hearing.strums_from.as_deref(), "-clicks.m4a");
        encode_m4a(&sound, SOUND_RATE, 2, &clicks)?;
        println!("Clicks:  {}", clicks.display());
        return Ok(());
    }
    let Wish { song, visual, look, place, spot, size, label } = understand(&cli)?;
    for time in &cli.still {
        parse_time(time)?;
    }
    let (part, mut timing) = hear(&song, &cli.hearing)?;
    let moments = moments(&cli.still, &part, timing.end)?;
    (timing.punch, timing.pitches) = loudness::hear(&decode(&song, RATE, 1, &part)?);
    // In a scene, the figure keeps its own page and the scene has the shape of the video.
    let page = if place.is_some() { Page::TALL } else { Page::of(size) };
    let scene: Box<dyn Scene> = match visual {
        Visual::Unfurl => Box::new(Unfurl::from_timing(&timing, look).on(page)),
        Visual::Curl => Box::new(Curl::from_timing(&timing, look).on(page)),
        Visual::OneLine => Box::new(OneLine::from_timing(&timing, look)?.on(page)),
        Visual::Fern => Box::new(Fern::from_timing(&timing, look).on(page)),
        Visual::Circles => Box::new(Circles::from_timing(&timing, look).on(page)),
        Visual::Ring => Box::new(Ring::from_timing(&timing, look).on(page)),
    };
    if cli.preview {
        let title = format!("{} - {}", song.file_stem().unwrap_or_default().display(), visual.name());
        return play(&*scene, timing.end, size, &title, |rate| sound(&song, &part, rate));
    }
    let film: Box<dyn Film> = match place {
        Some(place) => {
            println!("Preparing the scene");
            Box::new(Stage::new(place, scene, timing.end, size, spot)?)
        }
        None => Box::new(scene),
    };
    let name = |ending: &str| beside(&song, &part, cli.hearing.strums_from.as_deref(), &format!("{label}{ending}"));
    if !moments.is_empty() {
        for (t, moment) in moments {
            let out = name(&format!("-{moment}.png"));
            save_still(&film.picture(t, size), size, &out)?;
            println!("Picture: {}", out.display());
        }
        return Ok(());
    }
    let out = name(".mp4");
    let saved = save(&*film, &sound(&song, &part, SOUND_RATE)?, timing.end, size, &out, |done, all| {
        if done * 100 / all != (done - 1) * 100 / all {
            print!("\rDrawing: {}%", done * 100 / all);
            let _ = std::io::stdout().flush();
        }
    });
    println!();
    let flicker = saved?;
    if place.is_some() {
        let at = (part.from + flicker.at) as u64;
        let much = if flicker.worst > LIMIT { format!(". TOO MUCH, around {}:{:02}", at / 60, at % 60) } else { String::new() };
        println!("Flicker: at worst {:.1}% of the picture flashes fast (limit {LIMIT}%){much}", flicker.worst);
    }
    println!("Video:   {}", out.display());
    Ok(())
}
