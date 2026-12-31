//! Pictures and sound in, a finished MP4 out.
use crate::audio::{Leftover, complaints, file_url, start};
use crate::draw::{SHORT, Scene};
use crate::film::Film;
use crate::flicker::{Flicker, Watch, squares};
use anyhow::{Context, Result, bail};
use skia_safe::{AlphaType, Canvas, ColorType, ImageInfo, Region, surfaces};
use std::fs::{File, TryLockError};
use std::io::{Error, Write};
use std::ops::Range;
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::mpsc::sync_channel;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Size {
    pub width: i32,
    pub height: i32,
    pub fps: u32,
}

pub const FULL: Size = Size { width: 1080, height: 1920, fps: 60 };
pub const DRAFT: Size = Size { width: 540, height: 960, fps: 30 };
/// The normal size of a scene.
pub const SCENE: Size = Size { width: 1920, height: 1080, fps: 60 };
/// Samples a second in the sound of a video, which has two channels.
pub const SOUND_RATE: u32 = 48_000;

/// One picture, in the size of the page that the figure is on or any other of that shape. It comes as rows of blue, green, red and an unused byte.
pub fn picture(scene: &(impl Scene + ?Sized), t: f64, size: Size) -> Vec<u8> {
    picture_in(scene, t, size, Stand::on_page(size), None)
}

/// Where a figure stands in its picture: how many pixels a unit takes, and where the units start.
#[derive(Clone, Copy, Debug)]
pub struct Stand {
    pub scale: f32,
    pub start: [f32; 2],
}

impl Stand {
    /// The picture is the page.
    pub fn on_page(size: Size) -> Stand {
        Stand { scale: size.width.min(size.height) as f32 / SHORT as f32, start: [0.0; 2] }
    }

    pub fn enter(&self, canvas: &Canvas) {
        canvas.translate((self.start[0], self.start[1])).scale((self.scale, self.scale));
    }
}

/// The same with the figure anywhere. Only the pixels of `region` are drawn if it is given, and the others stay black.
pub fn picture_in(scene: &(impl Scene + ?Sized), t: f64, size: Size, stand: Stand, region: Option<&Region>) -> Vec<u8> {
    let row = size.width as usize * 4;
    let mut pixels = vec![0; row * size.height as usize];
    let info = ImageInfo::new((size.width, size.height), ColorType::BGRA8888, AlphaType::Premul, None);
    let mut surface = surfaces::wrap_pixels(&info, &mut pixels, row, None).expect("the buffer has the right size");
    if let Some(region) = region {
        surface.canvas().clip_region(region, None);
    }
    stand.enter(surface.canvas());
    scene.draw(surface.canvas(), t);
    drop(surface);
    pixels
}

/// Saves what `picture` gives as a PNG file.
pub fn save_still(picture: &[u8], size: Size, out: &Path) -> Result<()> {
    let said = || format!("Could not write {}", out.display());
    let colours: Vec<u8> = picture.chunks_exact(4).flat_map(|p| [p[2], p[1], p[0]]).collect();
    let file = std::io::BufWriter::new(File::create(out).with_context(said)?);
    let mut encoder = png::Encoder::new(file, size.width as u32, size.height as u32);
    encoder.set_color(png::ColorType::Rgb);
    let mut writer = encoder.write_header().with_context(said)?;
    writer.write_image_data(&colours).with_context(said)?;
    writer.finish().with_context(said)
}

/// How many threads draw at once.
pub fn workers() -> usize {
    std::thread::available_parallelism().map_or(4, |n| n.get()).saturating_sub(2).clamp(1, 8)
}

static STOPPED: AtomicBool = AtomicBool::new(false);

/// From now on Ctrl-C ends the drawing instead of the program.
pub fn catch_stop() {
    let _ = ctrlc::set_handler(|| STOPPED.store(true, Relaxed)); // it is already set
}

pub fn stopped() -> bool {
    STOPPED.load(Relaxed)
}

/// The reason that comes first when the graphics chip fails while a video is being drawn.
#[derive(Debug)]
pub struct Undrawn;

impl std::fmt::Display for Undrawn {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str(
            "The graphics chip could not draw a picture, most likely because its memory is full. Close other programs and run the same \
             command again, or choose a smaller size. The finished pieces of a playlist are kept.",
        )
    }
}

/// Says which video could not be made, unless it was stopped or could not be drawn. Ctrl-C also reaches ffmpeg, which may be the
/// first to complain.
fn unless_stopped<T>(done: Result<T>, out: &Path) -> Result<T> {
    if done.is_err() && stopped() {
        bail!("stopped");
    }
    if done.as_ref().is_err_and(|why| why.is::<Undrawn>()) {
        return done;
    }
    done.with_context(|| format!("Could not write {}", out.display()))
}

/// Draws every frame and saves it with `sound`. `progress` hears how many frames are done, out of how many.
/// Tells how much the video flickers.
pub fn save(
    film: &(impl Film + ?Sized),
    sound: &[f32],
    end: f64,
    size: Size,
    out: &Path,
    progress: impl Fn(usize, usize),
) -> Result<Flicker> {
    let said = || format!("Could not write {}", out.display());
    let [pictures, samples] = ["part.mp4", "part.f32"].map(|e| out.with_extension(e));
    // The sound file is also the lock: two runs writing the same video would ruin it.
    let mut lock = File::options().write(true).create(true).truncate(false).open(&samples).with_context(said)?;
    match lock.try_lock() {
        Err(TryLockError::WouldBlock) => bail!("{} is already being made", out.display()),
        locked => locked.map_err(Error::from).with_context(said)?,
    }
    // Ctrl-C ends the save instead of the program, so that nothing half-finished is left.
    catch_stop();
    // In this order, so that the lock file is the last to go.
    let [samples, pictures] = [samples, pictures].map(Leftover);
    lock.set_len(0).with_context(said)?;
    let sound = &sound[..sound.len().min((end * SOUND_RATE as f64).round() as usize * 2)];
    lock.write_all(&sound.iter().flat_map(|s| s.to_le_bytes()).collect::<Vec<u8>>()).with_context(said)?;
    let frames = 0..(end * size.fps as f64).ceil() as usize;
    let flicker = unless_stopped(write(film, frames, size, &pictures.0, Some(&samples.0), progress), out)?;
    std::fs::rename(&pictures.0, out).with_context(said)?;
    Ok(flicker)
}

/// Draws some frames without sound. Frame i is the moment i / fps of the film.
/// It writes straight to `out`, which stays half made when something goes wrong.
pub fn draw_pictures(
    film: &(impl Film + ?Sized),
    frames: Range<usize>,
    size: Size,
    out: &Path,
    progress: impl Fn(usize, usize),
) -> Result<Flicker> {
    unless_stopped(write(film, frames, size, out, None, progress), out)
}

/// How bright an HDR video gets, for ffmpeg and for x265.
const SCREEN: &str = "G(13250,34500)B(7500,3000)R(34000,16000)WP(15635,16450)L(10000000,50)";
const BRIGHTEST: &str = "1000,400";

/// H.264, which plays everywhere.
fn for_all(command: &mut Command, size: Size, grain: bool, chip: bool) {
    command.args(["-vf", "scale=in_range=pc:out_range=tv:out_color_matrix=bt709,format=yuv420p,setparams=range=tv:colorspace=bt709:color_primaries=bt709:color_trc=bt709"]);
    if chip {
        command.args(["-c:v", "h264_videotoolbox", "-profile:v", "high", "-q:v", "80"]);
    } else {
        command
            .args(["-c:v", "libx264", "-preset", "medium", "-flags", "+cgop"])
            // Without grain, extra bits for the dark parts keep the soft glows free of bands.
            .args(if grain { ["-crf", "17", "-aq-mode", "1"] } else { ["-crf", "15", "-aq-mode", "3"] });
    }
    command.args(["-g", &(size.fps / 2).to_string()]).args([
        "-colorspace",
        "bt709",
        "-color_primaries",
        "bt709",
        "-color_trc",
        "bt709",
        "-color_range",
        "tv",
    ]);
}

/// HDR10: H.265 with 10 bits, and word of how bright it gets.
fn for_hdr(command: &mut Command, size: Size, grain: bool, chip: bool) {
    let pixels = if chip { "p010le" } else { "yuv420p10le" };
    command.args(["-vf", &format!("scale=in_range=pc:out_range=tv:out_color_matrix=bt2020,format={pixels},setparams=range=tv:colorspace=bt2020nc:color_primaries=bt2020:color_trc=smpte2084")]);
    if chip {
        // A small picture shows bands sooner than a large one. On black, the best costs little.
        let quality = match (grain, size.width as i64 * size.height as i64 >= LARGE) {
            (true, true) => "66",
            (true, false) => "72",
            (false, _) => "74",
        };
        command.args(["-c:v", "hevc_videotoolbox", "-profile:v", "main10", "-q:v", quality, "-g", &(size.fps / 2).to_string()]);
    } else {
        let about = format!(
            "log-level=error:keyint={}:open-gop=0:aq-mode={}:repeat-headers=1:hdr10=1:max-cll={BRIGHTEST}:master-display={SCREEN}",
            size.fps / 2,
            if grain { 1 } else { 3 }
        );
        command.args(["-c:v", "libx265", "-preset", "fast", "-crf", if grain { "18" } else { "16" }, "-x265-params", &about]);
    }
    command.args(["-tag:v", "hvc1"]).args([
        "-colorspace",
        "bt2020nc",
        "-color_primaries",
        "bt2020",
        "-color_trc",
        "smpte2084",
        "-color_range",
        "tv",
    ]);
}

/// Pixels of a picture that counts as large: 3840 x 2160.
const LARGE: i64 = 3840 * 2160;

/// An ffmpeg that takes raw pictures. `chip`: encoded by the video chip of the Mac, several times as fast as by the processor.
fn encoder(size: Size, bright: bool, grain: bool, chip: bool, samples: Option<&Path>) -> Command {
    let mut command = Command::new("ffmpeg");
    command.args(["-v", "error", "-y", "-f", "rawvideo", "-pix_fmt", if bright { "rgb48le" } else { "bgr0" }]).args([
        "-s",
        &format!("{}x{}", size.width, size.height),
        "-r",
        &size.fps.to_string(),
    ]);
    if bright && chip {
        command.args(["-mastering_display", SCREEN, "-content_light", BRIGHTEST]);
    }
    command.args(["-i", "-"]);
    if let Some(samples) = samples {
        command.args(["-f", "f32le", "-ar", &SOUND_RATE.to_string(), "-ac", "2", "-i"]).arg(file_url(samples));
        command.args(["-map", "0:v", "-map", "1:a"]);
    }
    if bright {
        for_hdr(&mut command, size, grain, chip);
    } else {
        for_all(&mut command, size, grain, chip);
    }
    command
}

/// Whether the video chip should and can make this video, tried with one picture: an older ffmpeg, or one built without it, can't.
/// On black without HDR it leaves more bands in the soft glows than the processor does.
fn chip_can(size: Size, bright: bool, grain: bool) -> bool {
    if !bright && !grain {
        return false;
    }
    let one = vec![0; size.width as usize * size.height as usize * if bright { 6 } else { 4 }];
    let mut command = encoder(size, bright, grain, true, None);
    command.args(["-f", "mp4", "-movflags", "frag_keyframe+empty_moov", "-"]);
    let Ok(mut child) = command.stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::null()).spawn() else { return false };
    let sent = child.stdin.take().expect("stdin was piped").write_all(&one);
    child.wait().is_ok_and(|done| done.success()) && sent.is_ok()
}

fn write(
    film: &(impl Film + ?Sized),
    frames: Range<usize>,
    size: Size,
    out: &Path,
    samples: Option<&Path>,
    progress: impl Fn(usize, usize),
) -> Result<Flicker> {
    let bright = film.is_bright();
    let grain = film.has_grain();
    let mut command = encoder(size, bright, grain, chip_can(size, bright, grain), samples);
    let mut child = start(
        command
            .args(["-c:a", "aac", "-b:a", "256k", "-movflags", "+faststart", "-f", "mp4"])
            .arg(file_url(out))
            .stdin(Stdio::piped())
            .stderr(Stdio::piped()),
    )?;
    let mut pipe = child.stdin.take().expect("stdin was piped");
    let errors = child.stderr.take().expect("stderr was piped");
    let (first, frames) = (frames.start, frames.len());
    let workers = workers();
    // Each worker draws every nth frame, and waits when it is two ahead, so frames arrive in order.
    let mut watch = Watch::new(size.fps);
    let (sent, why) = std::thread::scope(|scope| {
        let listener = scope.spawn(|| complaints(errors));
        let (lanes, artists): (Vec<_>, Vec<_>) = (0..workers)
            .map(|w| {
                let (give, take) = sync_channel(2);
                let artist = scope.spawn(move || {
                    for i in (w..frames).step_by(workers) {
                        let t = (first + i) as f64 / size.fps as f64;
                        let drawn = if bright {
                            film.shot(t, size).map(|shot| (shot.pixels, shot.squares))
                        } else {
                            film.picture(t, size).map(|picture| {
                                let light = squares(&picture, size);
                                (picture, light)
                            })
                        };
                        let failed = drawn.is_err();
                        if give.send(drawn).is_err() || failed {
                            return; // ffmpeg stopped, or there is nothing more to send
                        }
                    }
                });
                (take, artist)
            })
            .unzip();
        let mut send = || -> Result<()> {
            for i in 0..frames {
                if STOPPED.load(Relaxed) {
                    bail!("stopped");
                }
                let (frame, light) = lanes[i % workers].recv().context("a picture could not be drawn")??;
                pipe.write_all(&frame)?;
                watch.see(light);
                progress(i + 1, frames);
            }
            Ok(())
        };
        let sent = send();
        drop(pipe);
        drop(lanes);
        for artist in artists {
            let _ = artist.join(); // a failed one has already ended the sending
        }
        (sent, listener.join().unwrap_or_default())
    });
    let done = child.wait()?;
    match sent {
        Err(e) if e.downcast_ref::<Error>().is_none_or(|e| e.kind() != std::io::ErrorKind::BrokenPipe) => Err(e),
        _ if !done.success() => bail!("ffmpeg stopped: {}", if why.is_empty() { done.to_string() } else { why }),
        sent => sent.map(|()| watch.result()),
    }
}
