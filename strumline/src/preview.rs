//! Plays a film with its song in a window.
use crate::film::Film;
use crate::painter::{Painter, Picture};
use crate::transport::Transport;
use crate::video::Size;
use anyhow::{Context, Result, anyhow};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{ErrorKind, OutputCallbackInfo, Stream};
use minifb::{InputCallback, Key, ScaleMode, Window, WindowOptions};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

/// The most a window takes at first, in points. That is small enough for a laptop screen.
const LARGEST: (f64, f64) = (960.0, 864.0);
/// How far Left and Right go, in seconds.
const JUMP: f64 = 5.0;
/// How long to look for a sound device after one went away. Changing over takes a moment.
const PATIENCE: Duration = Duration::from_secs(3);
const NO_SOUND: &str = "There is no sound device to play on";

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
    fn open(player: &Shared, sound_at: &impl Fn(u32) -> Result<Vec<f32>>) -> Result<Speaker> {
        let device = cpal::default_host().default_output_device().context(NO_SOUND)?;
        let config = device.default_output_config().context(NO_SOUND)?.config();
        if lock(player).rate != config.sample_rate {
            let sound = sound_at(config.sample_rate)?;
            let mut player = lock(player);
            player.transport.replace_sound(sound, config.sample_rate);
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

    /// Moves to the device that is the default now, and carries on from the same moment.
    fn reopen(self, player: &Shared, window: &mut Window, sound_at: &impl Fn(u32) -> Result<Vec<f32>>) -> Result<Speaker> {
        let was_playing = {
            let mut player = lock(player);
            let since_fill = player.filled.elapsed().as_secs_f64();
            let was_playing = player.transport.is_playing();
            if was_playing {
                player.transport.hold(since_fill);
            }
            was_playing
        };
        drop(self);
        let start = Instant::now();
        let speaker = loop {
            match Speaker::open(player, sound_at) {
                // The window must go on: macOS tells about new devices on the thread that serves it.
                Err(_) if start.elapsed() < PATIENCE && window.is_open() => {
                    window.update();
                    std::thread::sleep(Duration::from_millis(50));
                }
                done => break done?,
            }
        };
        if was_playing {
            lock(player).transport.toggle();
        }
        Ok(speaker)
    }
}

/// Passes on each key once when it goes down, however short the press and however long it is held.
struct Keys {
    down: Vec<Key>,
    tell: Sender<Key>,
}

impl InputCallback for Keys {
    fn add_char(&mut self, _: u32) {}

    fn set_key_state(&mut self, key: Key, down: bool) {
        if !down {
            self.down.retain(|k| *k != key);
        } else if !self.down.contains(&key) {
            self.down.push(key);
            let _ = self.tell.send(key);
        }
    }
}

/// The size of the pictures for a window of this many points. The window library scales without smoothing, so each
/// pixel of a picture should be one of the screen: a laptop has two for each point. A window too tall for a laptop is
/// on an ordinary screen, which has one.
pub fn fitting(points: (usize, usize), video: Size) -> Size {
    let (wide, high) = (video.width as usize, video.height as usize);
    let width = points.0.min(points.1 * wide / high).max(1) as i32;
    let width = if width * 2 <= video.width { width * 2 } else { width.min(video.width) };
    Size { width, height: ((width as f64 * high as f64 / wide as f64).round() as i32).max(1), ..video }
}

/// The size of a new window in points, in the shape of the video.
pub fn window(video: Size) -> (usize, usize) {
    let (width, height) = (video.width as f64, video.height as f64);
    let scale = (LARGEST.0 / width).min(LARGEST.1 / height);
    ((width * scale).round() as usize, (height * scale).round() as usize)
}

/// Plays until the window is closed. `sound_at` gives the song in stereo at a number of samples a second.
pub fn play(film: &(impl Film + ?Sized), end: f64, size: Size, title: &str, sound_at: impl Fn(u32) -> Result<Vec<f32>>) -> Result<()> {
    let sound_at = |rate: u32| -> Result<Vec<f32>> {
        let mut sound = sound_at(rate)?;
        sound.resize((end * rate as f64).round() as usize * 2, 0.0);
        Ok(sound)
    };
    // `open` sees that this is no real rate, and gets the sound.
    let player = Arc::new(Mutex::new(Player { transport: Transport::new(vec![], 1), rate: 0, filled: Instant::now() }));
    let options = WindowOptions { resize: true, scale_mode: ScaleMode::AspectRatioStretch, ..WindowOptions::default() };
    let (wide, high) = window(size);
    let mut window = Window::new(title, wide, high, options).map_err(|e| anyhow!("Could not open a window ({e})"))?;
    // Twice as often as there are pictures: the pause between looks is always a little too long.
    window.set_target_fps(120);
    let (tell, keys) = channel();
    window.set_input_callback(Box::new(Keys { down: vec![], tell }));
    println!("Space: pause or play   Left and Right: jump 5 seconds   Esc: close");

    let bad = |e| anyhow!("Could not draw in the window ({e})");
    window.update_with_buffer(&vec![0; wide * high], wide, high).map_err(bad)?;
    let mut points = window.get_size();

    Painter::run(film, end, fitting(points, size), |painter| {
        let mut speaker = Speaker::open(&player, &sound_at)?;
        while window.is_open() {
            if speaker.changed.try_recv().is_ok() {
                speaker = speaker.reopen(&player, &mut window, &sound_at)?;
                painter.jumped(heard(&player));
            }
            for key in keys.try_iter() {
                let before = heard(&player);
                match key {
                    Key::Escape => return Ok(()),
                    Key::Space => lock(&player).transport.toggle(),
                    Key::Left => lock(&player).transport.jump(-JUMP),
                    Key::Right => lock(&player).transport.jump(JUMP),
                    _ => continue,
                }
                let now = heard(&player);
                // Playing on needs nothing new. A pause needs the picture of its own moment.
                if key != Key::Space || now < before || !lock(&player).transport.is_playing() {
                    painter.jumped(now);
                }
            }
            if window.get_size() != points {
                points = window.get_size();
                painter.resized(fitting(points, size), heard(&player));
            }
            // Only new pictures go to the screen: others would queue up and make the next ones late.
            match painter.show(heard(&player)) {
                Some(Picture { size, pixels, .. }) => {
                    window.update_with_buffer(&pixels, size.width as usize, size.height as usize).map_err(bad)?
                }
                None => window.update(),
            }
        }
        Ok(())
    })
}
