use anyhow::{Result, anyhow, bail, ensure};
use clap::{Args, Parser, Subcommand, ValueEnum};
use std::ffi::OsString;
use std::io::Write;
use std::path::{Path, PathBuf};
use strumline::audio::{Part, decode, encode_m4a, fade_cuts, parse_time};
use strumline::circles::Circles;
use strumline::clicks::add_clicks;
use strumline::curl::Curl;
use strumline::draw::Scene;
use strumline::fern::Fern;
use strumline::language::{Colour, Item, SETTINGS, arrange, colour, item, nearest};
use strumline::look::Look;
use strumline::loudness;
use strumline::one_line::OneLine;
use strumline::preview::play;
use strumline::ring::Ring;
use strumline::spectrum::RATE;
use strumline::timing::{Timing, beside, listen};
use strumline::unfurl::Unfurl;
use strumline::video::{DRAFT, FULL, SOUND_RATE, save};

/// Glowing lines that follow the strums of a song.
#[derive(Parser)]
#[command(args_conflicts_with_subcommands = true, subcommand_negates_reqs = true)]
struct Cli {
    #[command(subcommand)]
    command: Option<Command>,
    /// The song, then its settings: visual=ring, colour=ember. Palettes and figures are listed in the README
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
    /// The colours, for the name of the video.
    label: String,
}

/// Refuses a setting that does not exist or cannot be read.
fn check(name: &str, value: &str) -> Result<()> {
    match name {
        "visual" => drop(Visual::read(value)?),
        "colour" => drop(colour(value)?),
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
    } else {
        bail!("There is no file called {word}.");
    };
    bail!("There is no file called {word}. Did you mean {setting}={word}?")
}

/// Everything that can be wrong is found here, before listening to the song.
fn understand(cli: &Cli) -> Result<Wish> {
    for raw in &cli.items {
        if let Item::Setting(name, value) = item(raw)? {
            // The name of a file can begin like a setting.
            let hint = if Path::new(raw).exists() { format!(" If you mean the file, write ./{name}={value}") } else { String::new() };
            check(&name, &value).map_err(|e| anyhow!("{e}{hint}"))?;
        }
    }
    let (all, mut songs) = arrange(&cli.items)?;
    for (song, _) in &songs {
        find(song)?;
    }
    ensure!(songs.len() == 1, "Playlists are not ready yet. Give one song.");
    let (song, own) = songs.remove(0);
    let mut settings = all;
    settings.extend(own);

    let no_setting_yet =
        cli.colour.is_some() || cli.hearing.from.is_some() || cli.hearing.to.is_some() || cli.hearing.strums_from.is_some();
    if !settings.is_empty() && (cli.visual.is_some() || no_setting_yet) {
        let refusal = "Use either options such as --visual or settings such as visual=ring, not both.";
        let Some(visual) = cli.visual.filter(|_| !no_setting_yet && !settings.contains_key("visual")) else { bail!("{refusal}") };
        // A name that begins like an option would be taken for one.
        let place = if song.as_os_str().as_encoded_bytes().starts_with(b"-") { "./" } else { "" };
        // What the shell would change inside double quotes gets a backslash.
        let name: String =
            song.display().to_string().chars().flat_map(|c| "\\\"$`".contains(c).then_some('\\').into_iter().chain([c])).collect();
        let given: String = settings.iter().map(|(name, value)| format!(" {name}={value}")).collect();
        bail!("{refusal} With settings: strumline \"{place}{name}\" visual={}{given}", visual.name());
    }
    let visual = match settings.get("visual") {
        Some(value) => Visual::read(value)?,
        None => cli.visual.unwrap_or(Visual::Ring),
    };
    let (look, label) = match (settings.get("colour"), cli.colour) {
        (Some(value), _) => (colour(value)?.look(), colour(value)?.label()),
        (None, Some(degrees)) if degrees != 0 => (Look::from(degrees as f64), format!("colour{degrees}")),
        _ => (Look::default(), String::new()),
    };
    Ok(Wish { song, visual, look, label })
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
    let Wish { song, visual, look, label } = understand(&cli)?;
    let (part, mut timing) = hear(&song, &cli.hearing)?;
    (timing.punch, timing.pitches) = loudness::hear(&decode(&song, RATE, 1, &part)?);
    let scene: Box<dyn Scene> = match visual {
        Visual::Unfurl => Box::new(Unfurl::from_timing(&timing, look)),
        Visual::Curl => Box::new(Curl::from_timing(&timing, look)),
        Visual::OneLine => Box::new(OneLine::from_timing(&timing, look)?),
        Visual::Fern => Box::new(Fern::from_timing(&timing, look)),
        Visual::Circles => Box::new(Circles::from_timing(&timing, look)),
        Visual::Ring => Box::new(Ring::from_timing(&timing, look)),
    };
    let name = visual.name();
    if cli.preview {
        let title = format!("{} - {name}", song.file_stem().unwrap_or_default().display());
        return play(&*scene, timing.end, &title, |rate| sound(&song, &part, rate));
    }
    let colour = if label.is_empty() { label } else { format!("-{label}") };
    let ending = format!("-{name}{colour}{}.mp4", if cli.draft { "-draft" } else { "" });
    let out = beside(&song, &part, cli.hearing.strums_from.as_deref(), &ending);
    let size = if cli.draft { DRAFT } else { FULL };
    let saved = save(&*scene, &sound(&song, &part, SOUND_RATE)?, timing.end, size, &out, |done, all| {
        if done * 100 / all != (done - 1) * 100 / all {
            print!("\rDrawing: {}%", done * 100 / all);
            let _ = std::io::stdout().flush();
        }
    });
    println!();
    saved?;
    println!("Video:   {}", out.display());
    Ok(())
}
