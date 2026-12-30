//! The song as the sound device plays it, which is also the clock of the preview.
use std::cell::Cell;

pub struct Transport {
    /// Stereo, left and right in turn.
    sound: Vec<f32>,
    rate: u32,
    playing: bool,
    /// The next frame to give to the device.
    next: usize,
    /// When the last block given to the device starts, in seconds of the song. Runs on after the end.
    block: f64,
    /// How long that block is, in seconds.
    length: f64,
    /// Seconds from giving a block to hearing it.
    delay: f64,
    /// The latest moment told to anyone since the last jump or start: the clock never goes back before it.
    told: Cell<f64>,
}

impl Transport {
    /// Starts playing at 0.
    pub fn new(sound: Vec<f32>, rate: u32) -> Transport {
        Transport { sound, rate, playing: true, next: 0, block: 0.0, length: 0.0, delay: 0.0, told: Cell::new(0.0) }
    }

    fn frames(&self) -> usize {
        self.sound.len() / 2
    }

    /// The end of what was given to the device, in seconds.
    fn given(&self) -> f64 {
        self.next as f64 / self.rate as f64
    }

    /// Called by the sound device for its next samples, which are heard after `delay` seconds.
    pub fn fill(&mut self, out: &mut [f32], channels: usize, delay: f64) {
        out.fill(0.0);
        self.block = if self.playing { self.given() } else { self.block + self.length };
        self.length = (out.len() / channels) as f64 / self.rate as f64;
        self.delay = delay;
        if !self.playing {
            return;
        }
        for (to, from) in out.chunks_exact_mut(channels).zip(self.sound[self.next * 2..].chunks_exact(2)) {
            match to {
                [one] => *one = (from[0] + from[1]) / 2.0,
                many => many[..2].copy_from_slice(from),
            }
        }
        self.next = (self.next + out.len() / channels).min(self.frames());
        self.playing = self.next < self.frames();
    }

    /// The moment being heard, `since_fill` seconds after the last `fill`.
    pub fn heard(&self, since_fill: f64) -> f64 {
        let now = (self.block + since_fill - self.delay).min(self.given()).max(self.told.get());
        self.told.set(now);
        now
    }

    pub fn is_playing(&self) -> bool {
        self.playing
    }

    pub fn end(&self) -> f64 {
        self.frames() as f64 / self.rate as f64
    }

    /// Pauses, or plays on. At the end it plays again from the start.
    pub fn toggle(&mut self) {
        if self.playing {
            return self.pause();
        }
        if self.next == self.frames() {
            self.go_to(0);
        }
        self.playing = true;
    }

    /// Stops where the device will have played everything it was given.
    pub fn pause(&mut self) {
        self.playing = false;
        self.told.set(self.given());
    }

    /// Pauses at the moment being heard: what the device was given after it will never come out.
    pub fn hold(&mut self, since_fill: f64) {
        let heard = self.heard(since_fill);
        self.playing = false;
        self.go_to((heard * self.rate as f64).round() as usize);
    }

    /// Moves by this many seconds. At the end it stops.
    pub fn jump(&mut self, seconds: f64) {
        let to = (self.given() + seconds).max(0.0) * self.rate as f64;
        self.go_to(to.round() as usize);
        self.playing &= self.next < self.frames();
    }

    /// The same song at another rate, from the same moment.
    pub fn replace_sound(&mut self, sound: Vec<f32>, rate: u32) {
        let now = self.given();
        (self.sound, self.rate) = (sound, rate);
        self.go_to((now * rate as f64).round() as usize);
    }

    fn go_to(&mut self, frame: usize) {
        self.next = frame.min(self.frames());
        self.told.set(self.given());
    }
}
