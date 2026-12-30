use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::OnceLock;
use strumline::audio::decode;
use strumline::parts::{Parts, free, key};

/// A folder of its own for one test, empty at the start.
fn scratch(name: &str) -> PathBuf {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join("parts").join(name);
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    folder
}

fn run(program: &str, command: &mut Command) -> Vec<u8> {
    let out = command.output().unwrap_or_else(|e| panic!("{program}: {e}"));
    assert!(out.status.success(), "{program}: {}", String::from_utf8_lossy(&out.stderr));
    out.stdout
}

/// Encodes a made-up picture the way pictures of a video are encoded.
fn encode(source: &str, out: &Path) {
    run(
        "ffmpeg",
        Command::new("ffmpeg")
            .args(["-v", "error", "-y", "-f", "lavfi", "-i", source])
            .args(["-c:v", "libx264", "-crf", "15", "-preset", "medium", "-aq-mode", "3", "-g", "30", "-flags", "+cgop"])
            .args(["-pix_fmt", "yuv420p", "-colorspace", "bt709", "-color_primaries", "bt709", "-color_trc", "bt709", "-color_range", "tv"])
            .args(["-vf", "setparams=range=tv:colorspace=bt709:color_primaries=bt709:color_trc=bt709", "-f", "mp4"])
            .arg(out),
    );
}

fn testsrc(first: usize, frames: usize) -> String {
    format!("testsrc2=s=320x180:r=60,trim=start_frame={first}:end_frame={},setpts=PTS-STARTPTS", first + frames)
}

/// Makes one piece for each source, all at once, and gives their keys.
fn pieces(parts: &Parts, sources: &[String]) -> Vec<String> {
    let keys: Vec<String> = sources.iter().map(|s| key(s).unwrap()).collect();
    std::thread::scope(|scope| {
        for (key, source) in keys.iter().zip(sources) {
            scope.spawn(move || {
                parts
                    .make(key, |out| {
                        encode(source, out);
                        Ok(())
                    })
                    .unwrap()
            });
        }
    });
    keys
}

/// Silence as long as `frames` pictures.
fn quiet(frames: usize) -> impl FnOnce(&mut dyn Write) -> anyhow::Result<()> {
    move |out| Ok(out.write_all(&vec![0; frames * 800 * 8])?)
}

const LENGTHS: [usize; 4] = [1800, 240, 417, 60];
const ALL: usize = 2517;

/// The long joined video, made once for the tests that look at it.
fn long() -> &'static Path {
    static VIDEO: OnceLock<PathBuf> = OnceLock::new();
    VIDEO.get_or_init(|| {
        let folder = scratch("long");
        let parts = Parts::open(&folder.join("pieces")).unwrap();
        let mut first = 0;
        let sources: Vec<String> = LENGTHS
            .iter()
            .map(|&n| {
                first += n;
                testsrc(first - n, n)
            })
            .collect();
        let keys = pieces(&parts, &sources);
        let out = folder.join("joined.mp4");
        parts.join(false, &keys, &out, quiet(ALL)).unwrap();
        out
    })
}

fn probe(video: &Path, entries: &str) -> String {
    let text = run(
        "ffprobe",
        Command::new("ffprobe").args(["-v", "error", "-select_streams", "v", "-show_entries", entries, "-of", "csv=p=0"]).arg(video),
    );
    String::from_utf8(text).unwrap()
}

#[test]
fn joined_pieces_are_one_even_video() {
    let video = long();
    let mut times: Vec<i64> = probe(video, "packet=pts").lines().map(|l| l.trim_end_matches(',').parse().unwrap()).collect();
    times.sort();
    assert_eq!(times.len(), ALL);
    assert_eq!(times[0], 0);
    let gap = times[1] - times[0];
    assert!(gap > 0 && times.windows(2).all(|p| p[1] - p[0] == gap), "uneven times");
    assert_eq!(probe(video, "stream=start_time").trim().parse::<f64>().unwrap(), 0.0);
    let tags = probe(video, "stream=color_space,color_transfer,color_primaries,color_range");
    assert_eq!(tags.trim(), "tv,bt709,bt709,bt709");
}

#[test]
fn joined_pieces_look_like_one_go() {
    let video = long();
    let whole = video.with_file_name("whole.mp4");
    encode(&testsrc(0, ALL), &whole);
    let out = Command::new("ffmpeg")
        .args(["-v", "info", "-i"])
        .arg(video)
        .arg("-i")
        .arg(&whole)
        .args(["-lavfi", "[0:v][1:v]psnr", "-f", "null", "-"])
        .output()
        .unwrap();
    let said = String::from_utf8_lossy(&out.stderr);
    let psnr = said.split("average:").nth(1).and_then(|s| s.split_whitespace().next()).expect("no PSNR");
    assert!(psnr == "inf" || psnr.parse::<f64>().unwrap() > 40.0, "PSNR {psnr}");
}

#[test]
fn sound_and_picture_stay_together() {
    let folder = scratch("sync");
    let parts = Parts::open(&folder.join("pieces")).unwrap();
    // A white picture in the first, middle and last piece, at these frames of the whole video.
    let (lengths, flashes) = ([120, 90, 150], [45, 160, 330]);
    let mut first = 0;
    let sources: Vec<String> = lengths
        .iter()
        .zip(flashes)
        .map(|(&n, flash)| {
            let at = flash - first;
            first += n;
            format!("color=black:s=320x180:r=60,trim=end_frame={n},drawbox=c=white:t=fill:enable='eq(n,{at})'")
        })
        .collect();
    let keys = pieces(&parts, &sources);
    let out = folder.join("joined.mp4");
    parts
        .join(false, &keys, &out, |pipe| {
            // A beep for as long as each white picture, written a frame at a time.
            for frame in 0..first {
                for i in 0..800 {
                    let s: f32 = if flashes.contains(&frame) { 0.8 * (i as f32 * std::f32::consts::TAU / 48.0).sin() } else { 0.0 };
                    pipe.write_all(&[s.to_le_bytes(), s.to_le_bytes()].concat())?;
                }
            }
            Ok(())
        })
        .unwrap();

    let grey =
        run("ffmpeg", Command::new("ffmpeg").args(["-v", "error", "-i"]).arg(&out).args(["-f", "rawvideo", "-pix_fmt", "gray", "-"]));
    let seen: Vec<f64> = grey
        .chunks(320 * 180)
        .enumerate()
        .filter(|(_, p)| p.iter().map(|&v| v as usize).sum::<usize>() / p.len() > 128)
        .map(|(i, _)| i as f64 / 60.0)
        .collect();
    let samples = decode(&out, 48_000, 1, &Default::default()).unwrap();
    let mut heard: Vec<f64> = vec![];
    for (i, s) in samples.iter().enumerate() {
        let t = i as f64 / 48_000.0;
        if s.abs() > 0.3 && heard.last().is_none_or(|&last| t - last > 0.2) {
            heard.push(t);
        }
    }
    assert_eq!((seen.len(), heard.len()), (3, 3), "seen {seen:?}, heard {heard:?}");
    for (s, h) in seen.iter().zip(&heard) {
        assert!((s - h).abs() <= 1.0 / 60.0, "seen {seen:?}, heard {heard:?}");
    }
}

fn names(folder: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(folder).unwrap().map(|f| f.unwrap().file_name().into_string().unwrap()).collect();
    names.sort();
    names
}

#[test]
fn a_half_piece_is_never_used() {
    let folder = scratch("half");
    let k = "0123456789abcdef";
    std::fs::write(folder.join("fedcba9876543210.part.mp4"), "left by a stopped run").unwrap();
    let parts = Parts::open(&folder).unwrap();
    assert_eq!(names(&folder), ["lock"]);

    let failed = parts.make(k, |out| {
        std::fs::write(out, "half")?;
        assert_ne!(out, parts.file(k));
        anyhow::bail!("the disk is full")
    });
    assert_eq!(failed.unwrap_err().to_string(), "the disk is full");
    assert!(!parts.has(k));
    assert_eq!(names(&folder), ["lock"]);

    // A crash in the drawing, and a drawing that writes nothing.
    let crash = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        parts.make(k, |out| {
            std::fs::write(out, "half")?;
            panic!("crash")
        })
    }));
    assert!(crash.is_err());
    assert!(parts.make(k, |_| Ok(())).is_err());
    assert!(!parts.has(k));
    assert_eq!(names(&folder), ["lock"]);

    parts.make(k, |out| Ok(std::fs::write(out, "whole")?)).unwrap();
    assert!(parts.has(k));
    assert_eq!(std::fs::read(parts.file(k)).unwrap(), b"whole");
    assert_eq!(parts.bytes().unwrap(), 5);
}

#[test]
fn the_folder_has_one_user() {
    let folder = scratch("one-user");
    let first = Parts::open(&folder).unwrap();
    let making = folder.join("0123456789abcdef.part.mp4");
    std::fs::write(&making, "being made").unwrap();
    let why = Parts::open(&folder).err().expect("a second user was let in").to_string();
    assert_eq!(why, format!("{} is being used by another strumline", folder.display()));
    assert!(making.exists(), "the refused run deleted the other one's piece");
    drop(first);
    Parts::open(&folder).unwrap();
    assert!(!making.exists());
}

#[test]
fn only_pieces_are_deleted() {
    let folder = scratch("only-pieces");
    let parts = Parts::open(&folder).unwrap();
    let (kept, dropped) = ("00000000000000aa", "00000000000000bb");
    let others = [
        "notes.txt",
        "song.wav",
        "holiday.mp4",
        "00000000000000BB.mp4",
        "0000000000000bb.mp4",
        "000000000000000bb.mp4",
        "00000000000000bg.mp4",
        "00000000000000bb",
        "00000000000000bb.txt",
        "00000000000000bb.mp4.bak",
        "00000000000000bb.old.mp4",
    ];
    for name in others {
        std::fs::write(folder.join(name), "mine").unwrap();
    }
    std::fs::create_dir(folder.join("00000000000000cc.mp4")).unwrap();
    for k in [kept, dropped] {
        for ending in [".mp4", ".part.mp4", ".json"] {
            std::fs::write(folder.join(format!("{k}{ending}")), "piece").unwrap();
        }
    }
    parts.keep_only(&[kept.to_string()]).unwrap();
    let mut left: Vec<String> = others.iter().map(|s| s.to_string()).collect();
    left.extend([".mp4", ".part.mp4", ".json"].map(|e| format!("{kept}{e}")));
    left.extend(["00000000000000cc.mp4".into(), "lock".into()]);
    left.sort();
    assert_eq!(names(&folder), left);
}

#[test]
fn a_failed_join_says_why_and_leaves_nothing() {
    let folder = scratch("failed");
    let parts = Parts::open(&folder.join("pieces")).unwrap();
    let good = pieces(&parts, &[testsrc(0, 60)]).remove(0);
    let damaged = "0123456789abcdef".to_string();
    std::fs::write(parts.file(&damaged), "not a video").unwrap();
    let out = folder.join("out.mp4");
    std::fs::write(&out, "the video from before").unwrap();
    let untouched = |why: &str| {
        assert!(why.starts_with(&format!("Could not write {}", out.display())), "{why}");
        assert_eq!(std::fs::read(&out).unwrap(), b"the video from before", "{why}");
        assert_eq!(names(&folder), ["out.mp4", "pieces"], "{why}");
        assert_eq!(names(&folder.join("pieces")).len(), 3, "{why}"); // two pieces and the lock
    };
    // Damaged at the start, in the middle, and at the end; with little sound and with much.
    for keys in [[&damaged, &good, &good], [&good, &damaged, &good], [&good, &good, &damaged]] {
        for frames in [180, 3600] {
            let keys = keys.map(String::clone);
            let why = format!("{:#}", parts.join(false, &keys, &out, quiet(frames)).expect_err("a damaged piece was joined"));
            assert!(why.contains("ffmpeg"), "{why}");
            untouched(&why);
        }
    }
    let why = parts.join(false, std::slice::from_ref(&good), &out, |pipe| {
        pipe.write_all(&[0; 8000])?;
        anyhow::bail!("the song is gone")
    });
    let why = format!("{:#}", why.unwrap_err());
    assert!(why.ends_with("the song is gone"), "{why}");
    untouched(&why);
}

#[test]
fn odd_folder_names_work() {
    let folder = scratch("odd").join("it's - \"a\": é").join("-b #1? 50% \\ ");
    std::fs::create_dir_all(&folder).unwrap();
    let parts = Parts::open(&folder.join("c: d.parts")).unwrap();
    let keys = pieces(&parts, &[testsrc(0, 30), testsrc(30, 30)]);
    let out = folder.join("e: f.mp4");
    parts.join(false, &keys, &out, quiet(60)).unwrap();
    assert_eq!(probe(&out, "packet=pts").lines().count(), 60);
    assert!(free(&folder).unwrap() > 1_000_000);
}

#[test]
fn a_key_follows_the_recipe() {
    #[derive(serde::Serialize)]
    struct Recipe<'a> {
        figure: &'a str,
        first: usize,
    }
    let a = key(&Recipe { figure: "ring", first: 1 }).unwrap();
    assert_eq!(a, key(&Recipe { figure: "ring", first: 1 }).unwrap());
    assert_ne!(a, key(&Recipe { figure: "ring", first: 2 }).unwrap());
    assert!(a.len() == 16 && a.bytes().all(|c| matches!(c, b'0'..=b'9' | b'a'..=b'f')), "{a}");
}
