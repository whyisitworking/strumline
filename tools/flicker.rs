use strumline::{one_line::OneLine, ring::Ring, unfurl::Unfurl, curl::Curl, fern::Fern, circles::Circles, draw::Scene, timing::Timing, video::{picture, Size}};
fn main() {
    let lin: Vec<f64> = (0..256).map(|v| { let x = v as f64 / 255.0; if x <= 0.04045 { x / 12.92 } else { ((x + 0.055) / 1.055f64).powf(2.4) } }).collect();
    for f in std::env::args().skip(1) {
        let mut t: Timing = serde_json::from_str(&std::fs::read_to_string(&f).unwrap()).unwrap();
      let song = std::path::PathBuf::from(f.replace("-0m00-3m00", "").replace(".timing.json", ".mp3"));
      let part = strumline::audio::Part { from: 0.0, to: Some(t.end) };
      (t.punch, t.pitches) = strumline::loudness::hear(&strumline::audio::decode(&song, 22050, 1, &part).unwrap());
      for name in ["unfurl", "curl", "one-line", "fern", "circles", "ring"] {
        let c: Box<dyn Scene> = match name { "unfurl" => Box::new(Unfurl::from_timing(&t, 0.0)), "one-line" => Box::new(OneLine::from_timing(&t, 0.0).unwrap()), "ring" => Box::new(Ring::from_timing(&t, 0.0)), "curl" => Box::new(Curl::from_timing(&t, 0.0)), "fern" => Box::new(Fern::from_timing(&t, 0.0)), _ => Box::new(Circles::from_timing(&t, 0.0)) };
        let n = (t.end * 60.0) as usize;
        let size = Size { width: 540, height: 960, fps: 60 };
        let next = std::sync::atomic::AtomicUsize::new(0);
        let mut x = vec![vec![]; n];
        std::thread::scope(|s| {
            let hs: Vec<_> = (0..8).map(|_| s.spawn(|| { let mut out = vec![]; loop {
                let i = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed); if i >= n { return out; }
                let p = picture(&*c, i as f64 / 60.0, size);
                let mut a = vec![[0u64; 3]; 27 * 48];
                for (k, q) in p.chunks_exact(4).enumerate() { let (y, x) = (k / 540 / 20, k % 540 / 20); for c in 0..3 { a[y * 27 + x][c] += q[c] as u64; } }
                out.push((i, a.iter().map(|q| { let l = |c: usize| lin[(q[c] as f64 / 400.0).round() as usize]; 0.0722 * l(0) + 0.7152 * l(1) + 0.2126 * l(2) }).collect::<Vec<f64>>()));
            } })).collect();
            for h in hs { for (i, a) in h.join().unwrap() { x[i] = a; } }
        });
        let cells = 27 * 48;
        // How much light and movement answer a strum: the average course around all strums, low to high, against its mean.
        let light: Vec<f64> = x.iter().map(|a| a.iter().sum::<f64>() / cells as f64).collect();
        let moves: Vec<f64> = (0..n).map(|i| if i == 0 { 0.0 } else { x[i].iter().zip(&x[i - 1]).map(|(a, b)| (a - b).abs()).sum::<f64>() / cells as f64 }).collect();
        let answer = |v: &[f64]| { let mut c = vec![0.0; 15]; let mut m = 0.0; for s in &t.strums { let i = (s.0 * 60.0) as usize; if i + 15 < n { for j in 0..15 { c[j] += v[i + j]; m += v[i + j] / 15.0; } } }
            let (lo, hi) = (c.iter().copied().fold(f64::MAX, f64::min), c.iter().copied().fold(0.0, f64::max)); (100.0 * (hi - lo) / m, 1e4 * (hi - lo) / t.strums.len() as f64) };
        let ((lp, la), (mp, ma)) = (answer(&light), answer(&moves));
        print!("{name:8} light {lp:3.0}% ({la:5.1})  movement {mp:3.0}% ({ma:5.2})  mean {:.3}  ", light.iter().sum::<f64>() / n as f64);
        let (mut r, mut up) = (x[0].clone(), vec![false; cells]);
        let mut falls = vec![vec![false; cells]; n];
        let mut count = vec![0; cells];
        let (mut worst, mut at, mut over, mut who) = (0, 0, 0, vec![]);
        for i in 1..n {
            for c in 0..cells {
                let v = x[i][c];
                if !up[c] && v - r[c] >= 0.1 { up[c] = true; r[c] = v; }
                else if up[c] && r[c] - v >= 0.1 { up[c] = false; r[c] = v; falls[i][c] = true; count[c] += 1; }
                else { r[c] = if up[c] { r[c].max(v) } else { r[c].min(v) }; }
                if i >= 60 && falls[i - 60][c] { count[c] -= 1; }
            }
            let bad: Vec<usize> = (0..cells).filter(|c| count[*c] > 3).collect();
            if bad.len() * 50 > cells { over += 1; }
            if bad.len() > worst { worst = bad.len(); at = i; who = bad; }
        }
        let (xs, ys): (Vec<_>, Vec<_>) = (who.iter().map(|c| c % 27).collect(), who.iter().map(|c| c / 27).collect());
        println!("{} worst {:.2}% at {:.1} s, {} frames over 2%, x {:?}-{:?} y {:?}-{:?}", f.rsplit("/").next().unwrap()[..4].to_string(), 100.0 * worst as f64 / cells as f64, at as f64 / 60.0, over, xs.iter().min(), xs.iter().max(), ys.iter().min(), ys.iter().max());
      }
    }
}
