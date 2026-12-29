use anyhow::{Context, Result};
use clap::{Args, Parser, Subcommand, ValueEnum};
use std::io::Write;
use std::path::PathBuf;
use strumline::audio::{Part, decode, encode_m4a, fade_cuts, parse_time};
use strumline::clicks::add_clicks;
use strumline::circles::Circles;
use strumline::curl::Curl;
use strumline::draw::Scene;
use strumline::fern::Fern;
use strumline::loudness;
use strumline::one_line::OneLine;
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

/// The timings of a song and its sound, ready for a click version or a video.
fn hear(song: &PathBuf, h: &Hearing) -> Result<(Part, Timing, Vec<f32>)> {
    let part = Part { from: h.from.unwrap_or(0.0), to: h.to };
    let (timing, saved) = listen(song, &part, h.strums_from.as_deref(), h.listen_again)?;
    let mut sound = decode(song, SOUND_RATE, 2, &part)?;
    fade_cuts(&mut sound, SOUND_RATE, 2, &part);
    let source = if saved { "Using the saved timings" } else { "Listened" };
    let beat = match timing.bpm {
        Some(bpm) => format!("a steady {bpm:.1} beats a minute"),
        None => "no steady beat".into(),
    };
    println!("{source}: {} strums in {:.1} s, {beat}", timing.strums.len(), timing.end);
    println!("Timings: {}", beside(song, &part, h.strums_from.as_deref(), ".timing.json").display());
    Ok((part, timing, sound))
}

fn main() -> Result<()> {
    let cli = Cli::parse();
    if let Some(Command::Listen { song, hearing }) = cli.command {
        let (part, timing, mut sound) = hear(&song, &hearing)?;
        add_clicks(&mut sound, SOUND_RATE, 2, &timing.strums);
        let clicks = beside(&song, &part, hearing.strums_from.as_deref(), "-clicks.m4a");
        encode_m4a(&sound, SOUND_RATE, 2, &clicks)?;
        println!("Clicks:  {}", clicks.display());
        return Ok(());
    }
    let song = cli.song.context("Which song?")?;
    let visual = cli.visual.context("Which visual?")?;
    let (part, mut timing, sound) = hear(&song, &cli.hearing)?;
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
    let colour = if cli.colour == 0 { String::new() } else { format!("-colour{}", cli.colour) };
    let ending = format!("-{name}{colour}{}.mp4", if cli.draft { "-draft" } else { "" });
    let out = beside(&song, &part, cli.hearing.strums_from.as_deref(), &ending);
    let size = if cli.draft { DRAFT } else { FULL };
    let saved = save(&*scene, &sound, timing.end, size, &out, |done, all| {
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
