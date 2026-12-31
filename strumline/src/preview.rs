//! Plays a film with its song in a window.
use crate::film::Film;
use crate::painter::Painter;
use crate::screen::Screen;
use crate::timing::said;
use crate::transport::Transport;
use crate::video::Size;
use anyhow::{Context, Error, Result};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{ErrorKind, OutputCallbackInfo, Stream};
use std::io::{IsTerminal, Write, stdout};
use std::sync::mpsc::{Receiver, channel};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};
use winit::application::ApplicationHandler;
use winit::dpi::LogicalSize;
use winit::event::WindowEvent;
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::keyboard::{Key, NamedKey};
use winit::window::{Window, WindowId};

/// The most a window takes at first, in points. That is small enough for a laptop screen.
const LARGEST: (f64, f64) = (960.0, 864.0);
/// How far Left and Right go, in seconds.
const JUMP: f64 = 5.0;
/// How long to look for a sound device after one went away. Changing over takes a moment.
const PATIENCE: Duration = Duration::from_secs(3);
/// The window has its new size when it did not change for this long.
const SETTLED: Duration = Duration::from_millis(120);
const NO_SOUND: &str = "There is no sound device to play on";

/// What is played, in seconds.
pub struct Song {
    /// How long it is.
    pub end: f64,
    /// Where to start in it.
    pub start: f64,
    /// How much of the file comes before it, when only a part is played. Positions are told as in the file.
    pub before: f64,
}

impl Song {
    /// Where the song is and whether it plays, in a line that other programs can read too.
    pub fn position(&self, t: f64, playing: bool) -> String {
        let [now, end] = [t, self.end].map(|t| said(self.before + t));
        format!("{}: {now} of {end}", if playing { "Playing" } else { "Paused" })
    }
}

/// What the sound device and the window share.
struct Player {
    transport: Transport,
    rate: u32,
    /// When the device last took samples.
    filled: Instant,
}

type Shared = Arc<Mutex<Player>>;

fn lock(player: &Shared) -> MutexGuard<'_, Player> {
    player.lock().unwrap_or_else(|broken| broken.into_inner())
}

fn heard(player: &Shared) -> f64 {
    let player = lock(player);
    player.transport.heard(player.filled.elapsed().as_secs_f64())
}

/// An open sound device, and word from it when it changes or goes away.
struct Speaker {
    _stream: Stream,
    changed: Receiver<()>,
}

impl Speaker {
    /// Opens the default device. Asks `sound_at` for the song again if the device runs at another rate.
    /// The first time, it starts `start` seconds into the song.
    fn open(player: &Shared, start: f64, sound_at: &impl Fn(u32) -> Result<Vec<f32>>) -> Result<Speaker> {
        let device = cpal::default_host().default_output_device().context(NO_SOUND)?;
        let config = device.default_output_config().context(NO_SOUND)?.config();
        if lock(player).rate != config.sample_rate {
            let sound = sound_at(config.sample_rate)?;
            let mut player = lock(player);
            player.transport.replace_sound(sound, config.sample_rate);
            if player.rate == 0 {
                player.transport.jump(start);
            }
            player.rate = config.sample_rate;
        }
        let channels = config.channels as usize;
        let shared = player.clone();
        let fill = move |out: &mut [f32], info: &OutputCallbackInfo| {
            let time = info.timestamp();
            let mut player = lock(&shared);
            player.transport.fill(out, channels, time.playback.saturating_duration_since(time.callback).as_secs_f64());
            player.filled = Instant::now();
        };
        let (tell, changed) = channel();
        let trouble = move |e: cpal::Error| {
            if matches!(e.kind(), ErrorKind::StreamInvalidated | ErrorKind::DeviceNotAvailable | ErrorKind::DeviceChanged) {
                let _ = tell.send(());
            }
        };
        let stream = device.build_output_stream(config, fill, trouble, None).context(NO_SOUND)?;
        stream.play().context(NO_SOUND)?;
        Ok(Speaker { _stream: stream, changed })
    }
}

/// The size of the pictures for a window of this many pixels: one for each, but not more than the video has.
pub fn fitting(pixels: (usize, usize), video: Size) -> Size {
    let (wide, high) = (video.width as usize, video.height as usize);
    let width = pixels.0.min(pixels.1 * wide / high).clamp(1, wide) as i32;
    Size { width, height: ((width as f64 * high as f64 / wide as f64).round() as i32).max(1), ..video }
}

/// The size of a new window in points, in the shape of the video.
pub fn window(video: Size) -> (usize, usize) {
    let (width, height) = (video.width as f64, video.height as f64);
    let scale = (LARGEST.0 / width).min(LARGEST.1 / height);
    ((width * scale).round() as usize, (height * scale).round() as usize)
}

/// Plays until the window is closed. `sound_at` gives the song in stereo at a number of samples a second.
pub fn play(film: &(impl Film + ?Sized), song: &Song, size: Size, title: &str, sound_at: impl Fn(u32) -> Result<Vec<f32>>) -> Result<()> {
    let sound_at = |rate: u32| -> Result<Vec<f32>> {
        let mut sound = sound_at(rate)?;
        sound.resize((song.end * rate as f64).round() as usize * 2, 0.0);
        Ok(sound)
    };
    let events = EventLoop::new().context("Could not open a window")?;
    // `open` sees that this is no real rate, and gets the sound.
    let player = Arc::new(Mutex::new(Player { transport: Transport::new(vec![], 1), rate: 0, filled: Instant::now() }));
    let (wide, high) = window(size);
    Painter::run(film, song.end, fitting((wide, high), size), |painter| {
        let mut show = Show {
            painter,
            player,
            sound_at: &sound_at,
            song,
            told: String::new(),
            title,
            size,
            bright: film.is_bright(),
            open: None,
            speaker: None,
            lost: None,
            resized: None,
            trouble: None,
        };
        let ran = events.run_app(&mut show).context("Could not open a window");
        if !show.told.is_empty() && stdout().is_terminal() {
            println!();
        }
        ran?;
        show.trouble.map_or(Ok(()), Err)
    })
}

/// A sound device that went away: since when, when to look for another, and whether the song was playing.
struct Lost {
    since: Instant,
    again: Instant,
    playing: bool,
}

/// The window while it is open.
struct Show<'a, S> {
    painter: &'a Painter,
    player: Shared,
    sound_at: &'a S,
    song: &'a Song,
    /// The last position that was told.
    told: String,
    title: &'a str,
    size: Size,
    bright: bool,
    open: Option<(Arc<Window>, Screen)>,
    speaker: Option<Speaker>,
    lost: Option<Lost>,
    /// When the window last got another size. Maximizing sends dozens of them.
    resized: Option<Instant>,
    trouble: Option<Error>,
}

impl<S: Fn(u32) -> Result<Vec<f32>>> Show<'_, S> {
    fn start(&mut self, events: &ActiveEventLoop) -> Result<()> {
        let (wide, high) = window(self.size);
        let look = Window::default_attributes().with_title(self.title).with_inner_size(LogicalSize::new(wide as f64, high as f64));
        let window = Arc::new(events.create_window(look).context("Could not open a window")?);
        let screen = Screen::new(window.clone(), self.bright)?;
        self.open = Some((window, screen));
        self.fit(self.song.start);
        self.speaker = Some(Speaker::open(&self.player, self.song.start, self.sound_at)?);
        println!("Space: pause or play   Left and Right: jump 5 seconds   Esc: close");
        Ok(())
    }

    /// Tells the position when it is another second, and when playing starts or stops. In a terminal the line is replaced, and
    /// anywhere else each one is a line of its own.
    fn tell(&mut self) {
        // It did not start, which is an error of its own.
        if self.speaker.is_none() && self.lost.is_none() {
            return;
        }
        let playing = lock(&self.player).transport.is_playing();
        let line = self.song.position(heard(&self.player), playing);
        if line == self.told {
            return;
        }
        let mut out = stdout();
        // Nobody may be reading any more, and the window goes on.
        let _ = if out.is_terminal() { write!(out, "\r{line}\x1b[K").and_then(|()| out.flush()) } else { writeln!(out, "{line}") };
        self.told = line;
    }

    /// Asks for pictures of the size of the window, from the moment `t`.
    fn fit(&mut self, t: f64) {
        if let Some((window, _)) = &self.open {
            let pixels = window.inner_size();
            self.painter.resized(fitting((pixels.width as usize, pixels.height as usize), self.size), t);
        }
    }

    fn press(&mut self, key: NamedKey, events: &ActiveEventLoop) {
        let before = heard(&self.player);
        match key {
            NamedKey::Escape => return events.exit(),
            // While there is no device, this says whether to play once there is.
            NamedKey::Space if self.lost.is_some() => {
                self.lost.iter_mut().for_each(|lost| lost.playing = !lost.playing);
                return;
            }
            NamedKey::Space => lock(&self.player).transport.toggle(),
            NamedKey::ArrowLeft => lock(&self.player).transport.jump(-JUMP),
            NamedKey::ArrowRight => lock(&self.player).transport.jump(JUMP),
            _ => return,
        }
        let now = heard(&self.player);
        // Playing on needs nothing new. A pause needs the picture of its own moment.
        if key != NamedKey::Space || now < before || !lock(&self.player).transport.is_playing() {
            self.painter.jumped(now);
        }
    }

    /// Moves to the device that is the default now, and carries on from the same moment.
    fn mind_speaker(&mut self) -> Result<()> {
        if self.speaker.as_ref().is_some_and(|speaker| speaker.changed.try_recv().is_ok()) {
            let mut player = lock(&self.player);
            let since_fill = player.filled.elapsed().as_secs_f64();
            let playing = player.transport.is_playing();
            if playing {
                player.transport.hold(since_fill);
            }
            drop(player);
            self.speaker = None;
            self.lost = Some(Lost { since: Instant::now(), again: Instant::now(), playing });
        }
        let Some(lost) = &mut self.lost else { return Ok(()) };
        if Instant::now() < lost.again {
            return Ok(());
        }
        match Speaker::open(&self.player, 0.0, self.sound_at) {
            Ok(speaker) => {
                self.speaker = Some(speaker);
                if lost.playing {
                    lock(&self.player).transport.toggle();
                }
                self.lost = None;
                self.painter.jumped(heard(&self.player));
            }
            // The window goes on meanwhile: macOS tells about new devices on the thread that serves it.
            Err(_) if lost.since.elapsed() < PATIENCE => lost.again = Instant::now() + Duration::from_millis(50),
            Err(e) => return Err(e),
        }
        Ok(())
    }
}

impl<S: Fn(u32) -> Result<Vec<f32>>> ApplicationHandler for Show<'_, S> {
    fn resumed(&mut self, events: &ActiveEventLoop) {
        if self.open.is_none()
            && let Err(e) = self.start(events)
        {
            self.trouble = Some(e);
            events.exit();
        }
    }

    fn window_event(&mut self, events: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        match event {
            WindowEvent::CloseRequested => events.exit(),
            WindowEvent::KeyboardInput { event, .. } if event.state.is_pressed() && !event.repeat => {
                if let Key::Named(key) = event.logical_key {
                    self.press(key, events);
                }
            }
            WindowEvent::Resized(size) => {
                if let Some((_, screen)) = &mut self.open {
                    screen.resize(size.width, size.height);
                }
                self.resized = Some(Instant::now());
            }
            WindowEvent::RedrawRequested | WindowEvent::Occluded(false) => {
                if let Some((_, screen)) = &mut self.open {
                    screen.draw();
                }
            }
            _ => {}
        }
    }

    fn about_to_wait(&mut self, events: &ActiveEventLoop) {
        if let Err(e) = self.mind_speaker() {
            self.trouble = Some(e);
            return events.exit();
        }
        if self.resized.is_some_and(|when| when.elapsed() > SETTLED) {
            self.resized = None;
            self.fit(heard(&self.player));
        }
        // Only new pictures go to the screen: others would queue up and make the next ones late.
        if let (Some((_, screen)), Some(picture)) = (&mut self.open, self.painter.show(heard(&self.player))) {
            screen.show(&picture.pixels, picture.size);
        }
        self.tell();
        // Twice as often as there are pictures: the pause between looks is always a little too long.
        events.set_control_flow(ControlFlow::WaitUntil(Instant::now() + Duration::from_secs(1) / 120));
    }
}
