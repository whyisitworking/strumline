//! Pictures of a figure in a scene, until `strumline` itself has settings for scenes:
//! cargo run --release --example scene_still -- hall unfurl SONG 0:50,1:10 FOLDER [WIDTHxHEIGHT [FROM-TO]]
use anyhow::{Context, Result, bail};
use std::path::PathBuf;
use strumline::audio::{Part, decode, parse_time};
use strumline::circles::Circles;
use strumline::curl::Curl;
use strumline::draw::Scene;
use strumline::fern::Fern;
use strumline::film::Film;
use strumline::loudness;
use strumline::one_line::OneLine;
use strumline::ring::Ring;
use strumline::spectrum::RATE;
use strumline::stage::layout::Wish;
use strumline::stage::{Place, Stage};
use strumline::timing::listen;
use strumline::unfurl::Unfurl;
use strumline::video::Size;

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [place, visual, song, times, folder, rest @ ..] = &args[..] else {
        bail!("scene_still SCENE FIGURE SONG TIMES FOLDER [WIDTHxHEIGHT [FROM-TO]]")
    };
    let (width, height) = rest.first().map_or(Some(("1920", "1080")), |s| s.split_once('x')).context("Which size?")?;
    let size = Size { width: width.parse()?, height: height.parse()?, fps: 60 };
    let song = PathBuf::from(song);
    let read = |time: &str| parse_time(time).map_err(anyhow::Error::msg);
    let part = match rest.get(1).and_then(|s| s.split_once('-')) {
        Some((from, to)) => Part { from: read(from)?, to: Some(read(to)?) },
        None => Part::default(),
    };
    let mut timing = listen(&song, &part, None, false)?.0;
    (timing.punch, timing.pitches) = loudness::hear(&decode(&song, RATE, 1, &part)?);
    let figure: Box<dyn Scene> = match &visual[..] {
        "unfurl" => Box::new(Unfurl::from_timing(&timing, 0.0)),
        "curl" => Box::new(Curl::from_timing(&timing, 0.0)),
        "one-line" => Box::new(OneLine::from_timing(&timing, 0.0)?),
        "fern" => Box::new(Fern::from_timing(&timing, 0.0)),
        "circles" => Box::new(Circles::from_timing(&timing, 0.0)),
        "ring" => Box::new(Ring::from_timing(&timing, 0.0)),
        other => bail!("There is no figure called {other}"),
    };
    let which = match &place[..] {
        "lake" => Place::Lake,
        "forest" => Place::Forest,
        "hall" => Place::Hall,
        "rain-window" => Place::RainWindow,
        "desert" => Place::Desert,
        "star-chart" => Place::StarChart,
        other => bail!("There is no scene called {other}"),
    };
    let start = std::time::Instant::now();
    let stage = Stage::new(which, figure, timing.end, size, Wish::default())?;
    println!("Ready after {:.1} s", start.elapsed().as_secs_f64());
    for time in times.split(',') {
        let t = read(time)? - part.from;
        let start = std::time::Instant::now();
        let picture = stage.picture(t, size);
        let took = start.elapsed().as_secs_f64() * 1000.0;
        let file = PathBuf::from(folder).join(format!("{place}-{visual}-{}.png", time.replace(':', "m")));
        let mut encoder = png::Encoder::new(std::io::BufWriter::new(std::fs::File::create(&file)?), width.parse()?, height.parse()?);
        encoder.set_color(png::ColorType::Rgb);
        let colours: Vec<u8> = picture.chunks_exact(4).flat_map(|p| [p[2], p[1], p[0]]).collect();
        encoder.write_header()?.write_image_data(&colours)?;
        println!("{} in {took:.0} ms", file.display());
    }
    Ok(())
}
