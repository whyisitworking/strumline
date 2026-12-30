use anyhow::{Context, Result, ensure};
use clap::{Args, Parser, Subcommand, ValueEnum};
use std::io::Write;
use std::path::{Path, PathBuf};
use strumline::audio::{Part, decode, encode_m4a, fade_cuts, parse_time};
use strumline::circles::Circles;
use strumline::clicks::add_clicks;
use strumline::curl::Curl;
use strumline::draw::Scene;
use strumline::fern::Fern;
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
    #[arg(required = true)]
    song: Option<PathBuf>,
    /// What to draw
    #[arg(long, required = true)]
    visual: Option<Visual>,
    /// Half size and 30 frames a second, for a quick look
    #[arg(long)]
    draft: bool,
    /// Play it in a window instead of making a video
    #[arg(long, conflicts_with = "draft")]
    preview: bool,
    /// Turn all the colours round the colour wheel by this many degrees
    #[arg(long, value_name = "DEGREES", default_value_t = 0, allow_negative_numbers = true)]
    colour: i32,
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
    let song = cli.song.context("Which song?")?;
    let visual = cli.visual.context("Which visual?")?;
    let (part, mut timing) = hear(&song, &cli.hearing)?;
    (timing.punch, timing.pitches) = loudness::hear(&decode(&song, RATE, 1, &part)?);
    let turn = cli.colour as f64;
    let scene: Box<dyn Scene> = match visual {
        Visual::Unfurl => Box::new(Unfurl::from_timing(&timing, turn)),
        Visual::Curl => Box::new(Curl::from_timing(&timing, turn)),
        Visual::OneLine => Box::new(OneLine::from_timing(&timing, turn)?),
        Visual::Fern => Box::new(Fern::from_timing(&timing, turn)),
        Visual::Circles => Box::new(Circles::from_timing(&timing, turn)),
        Visual::Ring => Box::new(Ring::from_timing(&timing, turn)),
    };
    let name = visual.to_possible_value().expect("no visual is hidden").get_name().to_owned();
    if cli.preview {
        let title = format!("{} - {name}", song.file_stem().unwrap_or_default().display());
        return play(&*scene, timing.end, &title, |rate| sound(&song, &part, rate));
    }
    let colour = if cli.colour == 0 { String::new() } else { format!("-colour{}", cli.colour) };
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
