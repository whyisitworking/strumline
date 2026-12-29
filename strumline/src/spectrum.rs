//! Spectra, and curves of how suddenly the sound rises.
use realfft::RealFftPlanner;

pub const RATE: u32 = 22_050;
pub const STEP: usize = 220;

/// Analysis frames in a second.
pub fn frame_rate() -> f64 {
    RATE as f64 / STEP as f64
}

/// How loud each frequency is, frame by frame.
pub struct Spectrum {
    pub bins: usize,
    /// Width of one bin.
    pub hz: f32,
    pub data: Vec<f32>,
}

impl Spectrum {
    pub fn frames(&self) -> usize {
        self.data.len() / self.bins
    }
    pub fn frame(&self, i: usize) -> &[f32] {
        &self.data[i * self.bins..(i + 1) * self.bins]
    }
    /// Bins from `lo` up to but not including `hi`.
    pub fn band(&self, lo: f32, hi: f32) -> std::ops::Range<usize> {
        let at = |f: f32| ((f / self.hz).ceil() as usize).min(self.bins);
        at(lo)..at(hi)
    }
}

pub fn spectrum(samples: &[f32], size: usize) -> Spectrum {
    let mut padded = vec![0.0; size / 2];
    padded.extend_from_slice(samples);
    padded.resize(samples.len() + size, 0.0);
    let window: Vec<f32> =
        (0..size).map(|i| 0.5 - 0.5 * (std::f32::consts::TAU * i as f32 / (size - 1) as f32).cos()).collect();
    let fft = RealFftPlanner::<f32>::new().plan_fft_forward(size);
    let (mut input, mut output) = (fft.make_input_vec(), fft.make_output_vec());
    let bins = size / 2 + 1;
    let mut data = Vec::with_capacity((samples.len() / STEP + 1) * bins);
    for start in (0..=samples.len()).step_by(STEP) {
        for (x, (s, w)) in input.iter_mut().zip(padded[start..start + size].iter().zip(&window)) {
            *x = s * w;
        }
        fft.process(&mut input, &mut output).expect("buffer sizes come from the plan");
        data.extend(output.iter().map(|c| c.norm()));
    }
    Spectrum { bins, hz: RATE as f32 / size as f32, data }
}

/// How much the sound between `lo` and `hi` Hz grows around each frame.
/// `delay` moves the curve later by that many frames.
pub fn rise(s: &Spectrum, gain: f32, full: f32, lo: f32, hi: f32, delay: usize) -> Vec<f32> {
    let band = s.band(lo, hi);
    let level = |a: f32| (1.0 + gain * a / full).ln();
    let mut out = vec![0.0; s.frames()];
    for i in 1..s.frames().saturating_sub(1) {
        let (before, after) = (&s.frame(i - 1)[band.clone()], &s.frame(i + 1)[band.clone()]);
        let sum: f32 = before.iter().zip(after).map(|(&b, &a)| if a > b { level(a) - level(b) } else { 0.0 }).sum();
        if let Some(slot) = out.get_mut(i + delay) {
            *slot = sum / band.len() as f32;
        }
    }
    out
}

/// The value below which `p` percent of the values lie.
pub fn percentile(values: &[f32], p: f32) -> f32 {
    if values.is_empty() {
        return 0.0;
    }
    let mut v = values.to_vec();
    let at = (v.len() - 1) as f64 * p as f64 / 100.0;
    let low = at as usize;
    let (_, &mut a, above) = v.select_nth_unstable_by(low, f32::total_cmp);
    let b = above.iter().copied().fold(f32::INFINITY, f32::min);
    if b.is_finite() { a + (b - a) * (at - low as f64) as f32 } else { a }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tone_lands_in_its_own_bin() {
        let x: Vec<f32> = (0..RATE).map(|i| (std::f32::consts::TAU * 1000.0 * i as f32 / RATE as f32).sin()).collect();
        let s = spectrum(&x, 1024);
        let frame = s.frame(50);
        let top = (0..s.bins).max_by(|&a, &b| frame[a].total_cmp(&frame[b])).unwrap();
        assert!((top as f32 * s.hz - 1000.0).abs() <= s.hz);
    }

    #[test]
    fn percentile_matches_numpy() {
        assert_eq!(percentile(&[3.0, 0.0, 2.0, 1.0], 50.0), 1.5);
        assert_eq!(percentile(&[3.0, 0.0, 2.0, 1.0], 100.0), 3.0);
        assert_eq!(percentile(&[], 50.0), 0.0);
    }

    #[test]
    fn a_click_is_where_the_sound_rises() {
        let mut x = vec![0.0; 2 * RATE as usize];
        x[RATE as usize] = 1.0;
        let s = spectrum(&x, 1024);
        let r = rise(&s, 100.0, 1.0, 200.0, 5000.0, 0);
        let top = (0..r.len()).max_by(|&a, &b| r[a].total_cmp(&r[b])).unwrap();
        assert!((top as f64 / frame_rate() - 1.0).abs() < 0.03, "{top}");
    }
}
