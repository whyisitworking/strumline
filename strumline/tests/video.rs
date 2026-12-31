mod common;
use common::{folder, gpu, tool};
use skia_safe::{Canvas, Color, Color4f};
use std::process::Command;
use strumline::audio::{Part, decode, encode_m4a, fade_cuts, fade_joins};
use strumline::draw::Scene;
use strumline::film::Film;
use strumline::timing::listen;
use strumline::video::{DRAFT, FULL, SOUND_RATE, Size, save};

/// White for a tenth of a second at each time.
struct Flashes(Vec<f64>);

impl Scene for Flashes {
    fn draw(&self, canvas: &Canvas, t: f64) {
        let on = self.0.iter().any(|f| t >= *f - 1e-6 && t < f + 0.1);
        canvas.clear(if on { Color::WHITE } else { Color::BLACK });
    }
}

fn beeps(times: &[f64], end: f64) -> Vec<f32> {
    let mut sound = vec![0.0; (end * SOUND_RATE as f64) as usize * 2];
    for t in times {
        let first = (t * SOUND_RATE as f64) as usize;
        for i in 0..4800 {
            let v = (i as f32 * 0.13).sin() * 0.6 * (-(i as f32) / 1500.0).exp();
            sound[(first + i) * 2] = v;
            sound[(first + i) * 2 + 1] = v;
        }
    }
    sound
}

/// When pictures turn white, and when sound starts, in a finished file.
fn starts(file: &std::path::Path) -> (Vec<f64>, Vec<f64>) {
    let out = Command::new("ffmpeg")
        .args(["-v", "error", "-i"])
        .arg(file)
        .args(["-map", "0:v", "-vf", "scale=1:1", "-f", "rawvideo", "-pix_fmt", "gray", "-"])
        .output()
        .unwrap()
        .stdout;
    let seen = (1..out.len()).filter(|&i| out[i] > 128 && out[i - 1] <= 128).map(|i| i as f64 / DRAFT.fps as f64).collect();
    let sound = decode(file, 48_000, 1, &Part::default()).unwrap();
    let mut heard = vec![];
    for (i, s) in sound.iter().enumerate() {
        let t = i as f64 / 48_000.0;
        if s.abs() > 0.1 && heard.last().is_none_or(|h| t - h > 0.4) {
            heard.push(t);
        }
    }
    (seen, heard)
}

fn together(seen: &[f64], heard: &[f64], count: usize) {
    println!("seen {seen:.3?} heard {heard:.3?}");
    assert_eq!((seen.len(), heard.len()), (count, count));
    assert!(seen.iter().zip(heard).all(|(a, b)| (a - b).abs() <= 1.0 / DRAFT.fps as f64));
}

#[test]
fn picture_and_sound_stay_together() {
    let out = folder("together").join("a video.mp4");
    let times = [1.0, 30.0, 59.0];
    save(&Flashes(times.to_vec()), &beeps(&times, 60.0), 60.0, DRAFT, &out, |_, _| {}).unwrap();
    let (seen, heard) = starts(&out);
    together(&seen, &heard, 3);
    let facts = Command::new("ffprobe")
        .args([
            "-v",
            "error",
            "-count_frames",
            "-select_streams",
            "v",
            "-show_entries",
            "stream=codec_name,width,height,r_frame_rate,nb_read_frames,pix_fmt,color_range,color_space,color_transfer,color_primaries",
            "-of",
            "default=nw=1",
        ])
        .arg(&out)
        .output()
        .unwrap();
    let facts = String::from_utf8(facts.stdout).unwrap();
    for wanted in [
        "codec_name=h264",
        "width=540",
        "height=960",
        "r_frame_rate=30/1",
        "nb_read_frames=1800",
        "pix_fmt=yuv420p",
        "color_range=tv",
        "color_space=bt709",
        "color_transfer=bt709",
        "color_primaries=bt709",
    ] {
        assert!(facts.contains(wanted), "{wanted} is missing from:\n{facts}");
    }
    assert_eq!(std::fs::read_dir(out.parent().unwrap()).unwrap().count(), 1, "only the video is left");
}

#[test]
fn a_part_of_a_song_stays_together() {
    let dir = folder("part");
    let (song, out) = (dir.join("song.m4a"), dir.join("out.mp4"));
    encode_m4a(&beeps(&[1.0, 4.0, 6.5, 9.0], 12.0), SOUND_RATE, 2, &song).unwrap();
    let part = Part { from: 3.0, to: Some(11.0) };
    let timing = listen(&song, &part, None, false).unwrap().0;
    let mut sound = decode(&song, SOUND_RATE, 2, &part).unwrap();
    fade_cuts(&mut sound, SOUND_RATE, 2, &part);
    save(&Flashes(timing.strums.iter().map(|s| s.0).collect()), &sound, timing.end, DRAFT, &out, |_, _| {}).unwrap();
    let (seen, heard) = starts(&out);
    together(&seen, &heard, 3);
}

#[test]
fn a_cut_song_fades_over_its_half_of_a_change() {
    // Ten steps are a second, and every moment has two channels.
    let faded = |from: f64, to: Option<f64>, joins: [usize; 2]| {
        let mut sound = vec![1.0f32; 200];
        fade_joins(&mut sound, 10, 2, &Part { from, to }, joins);
        assert!(sound.chunks_exact(2).all(|both| both[0] == both[1]));
        sound.into_iter().step_by(2).collect::<Vec<f32>>()
    };
    let both = faded(5.0, Some(15.0), [40, 20]);
    // A start is there after a second and a half at most. An end takes all of its half.
    assert_eq!((both[0], both[15], both[60], both[79], both[89], both[99]), (0.0, 1.0, 1.0, 1.0, 0.5, 0.0));
    assert!((both[3] + both[12] - 1.0).abs() < 1e-6 && both[15..80].iter().all(|v| *v == 1.0));
    assert!(both[..=15].windows(2).all(|w| w[0] < w[1]) && both[79..].windows(2).all(|w| w[0] > w[1]));
    // A song's own start and end stay as they are, and where nothing comes before or after, the short fade stays.
    assert_eq!(faded(0.0, None, [40, 20]), [1.0; 100]);
    assert_eq!(faded(0.0, Some(10.0), [40, 20])[..80], [1.0; 80]);
    let mut short = vec![1.0f32; 200];
    fade_cuts(&mut short, 10, 2, &Part { from: 5.0, to: Some(15.0) });
    assert_eq!(faded(5.0, Some(15.0), [0, 0]), short.into_iter().step_by(2).collect::<Vec<f32>>());
}

#[test]
fn a_failed_save_says_why_and_leaves_nothing() {
    let dir = folder("failed");
    let missing = dir.join("no such folder/out.mp4");
    let error = save(&Flashes(vec![]), &beeps(&[], 1.0), 1.0, DRAFT, &missing, |_, _| {}).unwrap_err();
    assert!(error.to_string().contains("Could not write"), "{error}");
    // ffmpeg itself failing part-way must not hang, and must not leave a video behind.
    let taken = dir.join("taken.mp4");
    std::fs::create_dir(dir.join("taken.part.mp4")).unwrap();
    let error = save(&Flashes(vec![]), &beeps(&[], 20.0), 20.0, DRAFT, &taken, |_, _| {}).unwrap_err();
    assert!(format!("{error:#}").contains("ffmpeg stopped"), "{error:#}");
    assert!(!taken.exists() && !dir.join("taken.part.f32").exists());
}

struct Orange;

impl Scene for Orange {
    fn draw(&self, canvas: &Canvas, _: f64) {
        canvas.clear(Color4f::new(1.0, 0.6, 0.3, 1.0));
    }
}

#[test]
fn full_size_keeps_its_colours_and_speed() {
    let out = folder("full").join("full.mp4");
    save(&Orange, &beeps(&[0.5], 2.5), 2.0, FULL, &out, |_, _| {}).unwrap();
    let ask = |what: &str| {
        let out = Command::new("ffprobe")
            .args(["-v", "error", "-count_frames", "-show_entries", what, "-of", "csv=p=0"])
            .arg(&out)
            .output()
            .unwrap();
        String::from_utf8(out.stdout).unwrap()
    };
    let facts = ask("stream=width,height,r_frame_rate,nb_read_frames");
    assert!(facts.contains("1080,1920,60/1,120"), "{facts}");
    let long: Vec<f64> = ask("stream=duration").lines().map(|l| l.trim_matches(',').parse().unwrap()).collect();
    assert!(long.len() == 2 && long.iter().all(|d| (d - 2.0).abs() < 0.03), "{long:?}");
    let pixel = Command::new("ffmpeg")
        .args(["-v", "error", "-ss", "1", "-i"])
        .arg(&out)
        .args(["-frames:v", "1", "-vf", "scale=1:1:in_color_matrix=bt709,format=rgb24", "-f", "rawvideo", "-"])
        .output()
        .unwrap()
        .stdout;
    assert!(pixel.iter().zip([255, 153, 77]).all(|(a, b)| a.abs_diff(b) <= 4), "{pixel:?}");
}

/// Does something unexpected one second in.
struct Trouble<F: Fn() + Sync>(F);

impl<F: Fn() + Sync> Scene for Trouble<F> {
    fn draw(&self, canvas: &Canvas, t: f64) {
        canvas.clear(Color::BLACK);
        if t == 1.0 {
            (self.0)();
        }
    }
}

#[test]
fn trouble_part_way_leaves_nothing() {
    let dir = folder("trouble");
    let out = dir.join("video.mp4");
    let sound = beeps(&[], 20.0);
    let error = save(&Trouble(|| panic!("on purpose")), &sound, 20.0, DRAFT, &out, |_, _| {}).unwrap_err();
    assert!(format!("{error:#}").contains("could not be drawn"), "{error:#}");
    assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 0);

    // Only the ffmpeg that writes this very file is ended.
    let name = dir.join("video.part.mp4").display().to_string();
    let end = || drop(Command::new("pkill").args(["-9", "-f", &format!("ffmpeg.*{name}")]).status());
    let error = save(&Trouble(end), &sound, 20.0, DRAFT, &out, |_, _| {}).unwrap_err();
    assert!(format!("{error:#}").contains("ffmpeg stopped: signal"), "{error:#}");
    assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 0);
}

#[test]
fn the_same_video_is_never_made_twice_at_once() {
    let out = folder("twice").join("video.mp4");
    let sound = beeps(&[], 3.0);
    let second = std::sync::Mutex::new(String::new());
    let again = || *second.lock().unwrap() = format!("{:#}", save(&Orange, &sound, 1.0, DRAFT, &out, |_, _| {}).unwrap_err());
    save(&Trouble(again), &sound, 3.0, DRAFT, &out, |_, _| {}).unwrap();
    assert!(second.lock().unwrap().contains("already being made"));
    assert_eq!(starts(&out).0.len(), 0);
}

#[test]
fn a_preview_is_not_a_draft() {
    let dir = folder("preview");
    let (worked, _, said) = tool(&dir, &["song.mp3", "--visual", "curl", "--preview", "--draft"]);
    assert!(!worked && said.contains("--preview") && said.contains("--draft") && said.contains("cannot be used"), "{said}");
    let help = tool(&dir, &["--help"]).1;
    assert!(help.contains("--preview") && help.contains("Play it in a window instead of making a video"), "{help}");
}

struct Flashing {
    /// How many times a second.
    speed: f64,
    /// How much of the width flashes.
    part: f32,
}

impl Scene for Flashing {
    fn draw(&self, canvas: &Canvas, t: f64) {
        canvas.clear(Color::BLACK);
        if (t * self.speed).fract() < 0.5 {
            let paint = skia_safe::Paint::new(Color4f::new(1.0, 1.0, 1.0, 1.0), None);
            canvas.draw_rect(skia_safe::Rect::from_wh(540.0 * self.part, 960.0), &paint);
        }
    }
}

#[test]
fn flicker_counts_flashes() {
    let out = folder("flicker").join("video.mp4");
    let look = |speed: f64, part: f32| save(&Flashing { speed, part }, &beeps(&[], 3.0), 3.0, DRAFT, &out, |_, _| {}).unwrap();
    let fast = look(5.0, 1.0);
    assert_eq!(fast.worst, 100.0);
    // The fourth flash ends at 0.9 s.
    assert!((0.9..1.0).contains(&fast.at), "{}", fast.at);
    assert_eq!(look(2.0, 1.0).worst, 0.0);
    assert!((look(5.0, 1.0 / 3.0).worst - 100.0 / 3.0).abs() < 0.1);
}

#[test]
fn a_stopped_scene_leaves_nothing() {
    use strumline::film::Film;
    use strumline::stage::{Place, Stage, layout::Wish};
    if gpu().is_none() {
        return;
    }
    /// Does something unexpected one second in.
    struct Trouble<F: Fn() + Sync>(Stage, F);
    impl<F: Fn() + Sync> Film for Trouble<F> {
        fn picture(&self, t: f64, size: Size) -> anyhow::Result<Vec<u8>> {
            if t == 1.0 {
                (self.1)();
            }
            self.0.picture(t, size)
        }

        fn light(&self, t: f64, size: Size) -> anyhow::Result<Vec<u16>> {
            self.0.light(t, size)
        }
    }
    let dir = folder("stopped-scene");
    let out = dir.join("video.mp4");
    let size = Size { width: 480, height: 270, fps: 30 };
    let stage = || Stage::new(Place::StarChart, Box::new(Orange), 20.0, size, Wish::default()).unwrap();
    let error = save(&Trouble(stage(), || panic!("on purpose")), &beeps(&[], 20.0), 20.0, size, &out, |_, _| {}).unwrap_err();
    assert!(format!("{error:#}").contains("could not be drawn"), "{error:#}");
    assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 0);
    let name = dir.join("video.part.mp4").display().to_string();
    let end = || drop(Command::new("pkill").args(["-9", "-f", &format!("ffmpeg.*{name}")]).status());
    let error = save(&Trouble(stage(), end), &beeps(&[], 20.0), 20.0, size, &out, |_, _| {}).unwrap_err();
    assert!(format!("{error:#}").contains("ffmpeg stopped: signal"), "{error:#}");
    assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 0);
}

#[test]
fn a_scene_is_saved_like_the_approved_clips() {
    use strumline::stage::{Place, Stage, layout::Wish};
    if gpu().is_none() {
        return;
    }
    let out = folder("grain").join("video.mp4");
    let size = Size { width: 480, height: 270, fps: 30 };
    // x264 writes its settings into the video, and the video chip, which makes the scenes, does not. Glows on black get finer ones.
    let settings = || String::from_utf8_lossy(&std::fs::read(&out).unwrap()).into_owned();
    let stage = Stage::new(Place::StarChart, Box::new(Orange), 1.0, size, Wish::default()).unwrap();
    save(&stage, &beeps(&[], 1.0), 1.0, size, &out, |_, _| {}).unwrap();
    assert!(!settings().contains("crf="));
    save(&Orange, &beeps(&[], 1.0), 1.0, DRAFT, &out, |_, _| {}).unwrap();
    assert!(settings().contains("crf=15.0") && settings().contains("aq=3:"));
}

/// Grey that gets lighter, as a scene with grain, with HDR or without.
struct Grey {
    bright: bool,
}

impl Film for Grey {
    fn picture(&self, t: f64, size: Size) -> anyhow::Result<Vec<u8>> {
        Ok([(t * 200.0) as u8; 4].repeat((size.width * size.height) as usize))
    }

    fn light(&self, t: f64, size: Size) -> anyhow::Result<Vec<u16>> {
        // Halves from 0.5 up to 1.
        Ok([0x3800 + (t * 1000.0) as u16; 4].repeat((size.width * size.height) as usize))
    }

    fn is_bright(&self) -> bool {
        self.bright
    }

    fn has_grain(&self) -> bool {
        true
    }
}

/// What ffprobe says about a video and its first picture.
fn told(file: &std::path::Path) -> String {
    let out = Command::new("ffprobe")
        .args(["-v", "error", "-select_streams", "v", "-show_streams", "-show_frames", "-read_intervals", "%+#1"])
        .arg(file)
        .output()
        .unwrap();
    String::from_utf8(out.stdout).unwrap()
}

/// Needs a Mac with a video chip, and an ffmpeg that can use it.
#[test]
fn scenes_are_encoded_by_the_video_chip() {
    let folder = folder("chip");
    for (bright, wanted) in [
        (false, &["codec_name=h264", "h264_videotoolbox", "pix_fmt=yuv420p", "color_transfer=bt709", "color_range=tv"][..]),
        (
            true,
            &[
                "codec_name=hevc",
                "hevc_videotoolbox",
                "codec_tag_string=hvc1",
                "pix_fmt=yuv420p10le",
                "color_transfer=smpte2084",
                "color_primaries=bt2020",
                "max_luminance=10000000/10000",
                "max_content=1000",
                "max_average=400",
            ],
        ),
    ] {
        let out = folder.join(format!("{bright}.mp4"));
        save(&Grey { bright }, &beeps(&[0.5], 1.0), 1.0, DRAFT, &out, |_, _| {}).unwrap();
        let told = told(&out);
        for fact in wanted {
            assert!(told.contains(fact), "{fact} is missing in\n{told}");
        }
        assert!(told.contains("nb_frames=30"), "{told}");
    }
}
