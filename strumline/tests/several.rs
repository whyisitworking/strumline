//! The program with several songs: the playlist file, the kept pieces and the one video.
mod common;
use common::{folder, good, gpu, names, plucks, probe, run, tool, wav};
use std::collections::BTreeSet;
use std::io::BufRead;
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::Duration;
use strumline::audio::{Part, decode, fade_joins};

/// A song with a strum about every third of a second. Songs with another `kind` sound different.
fn song(dir: &Path, name: &str, seconds: f64, kind: usize) {
    let step = 0.3 + kind as f64 * 0.017;
    let times: Vec<f64> = (0..).map(|i| 0.2 + i as f64 * step).take_while(|t| *t < seconds - 0.2).collect();
    wav(&dir.join(name), &plucks(&times, seconds));
}

fn refused(dir: &Path, args: &[&str]) -> String {
    let (worked, said, why) = tool(dir, args);
    assert!(!worked, "{args:?}: {said}");
    why.strip_prefix("Error: ").unwrap_or_else(|| panic!("{args:?}: {why}")).to_owned()
}

/// The finished pieces in a folder.
fn pieces(parts: &Path) -> BTreeSet<String> {
    if !parts.is_dir() {
        return BTreeSet::new();
    }
    names(parts).into_iter().filter(|name| name.ends_with(".mp4") && !name.ends_with(".part.mp4")).collect()
}

/// Runs the tool, and tells how many pieces it drew and how many the folder holds then.
fn drawn(dir: &Path, parts: &str, args: &[&str]) -> (usize, usize) {
    let parts = dir.join(parts);
    let before = pieces(&parts);
    good(dir, args);
    let after = pieces(&parts);
    (after.difference(&before).count(), after.len())
}

fn read(path: &Path) -> String {
    std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

#[test]
fn a_change_redraws_only_what_it_touches() {
    let dir = folder("several-changes");
    let all = ["a.wav", "b.wav", "c.wav", "d.wav"];
    for (kind, name) in all.iter().enumerate() {
        song(&dir, name, 3.0, kind);
    }
    let (file, parts) = (dir.join("several-changes.playlist"), "several-changes-draft.parts");
    let command = ["join=1", "a.wav", "b.wav", "c.wav", "d.wav", "--draft"];
    let said = good(&dir, &command);
    for word in ["figure", "ring", "fern", "curl", "circles", "original", "several-changes-draft.mp4", "can be deleted"] {
        assert!(said.contains(word), "{word} is missing:\n{said}");
    }
    // Four songs and three joins.
    assert_eq!(pieces(&dir.join(parts)).len(), 7);
    let frames = probe(&dir.join("several-changes-draft.mp4"), "packet=pts").lines().count();
    assert_eq!(frames, 360);
    let saved = read(&file);
    assert!(saved.starts_with("join=1\n\na.wav  visual=ring"), "{saved}");
    assert_eq!(saved.matches("colour=").count(), 4, "{saved}");

    // A video is replaced only with --force, and then nothing needs drawing.
    let there = "is already there. Add --force to replace it, or choose another name.";
    assert!(refused(&dir, &command).ends_with(there));
    let again = ["join=1", "a.wav", "b.wav", "c.wav", "d.wav", "--draft", "--force"];
    assert_eq!(drawn(&dir, parts, &again), (0, 7));
    // The saved file gives the same pieces, and stays as it is.
    assert_eq!(drawn(&dir, parts, &["several-changes.playlist", "--draft", "--force"]), (0, 7));
    assert_eq!(read(&file), saved);

    let run = ["several-changes.playlist", "--draft", "--force"];
    // Changes one setting of one song, counted from 0, and tells what was drawn.
    let change = |number: usize, from: &dyn Fn(&str) -> String| {
        let text = read(&file);
        let mut lines: Vec<String> = text.lines().map(String::from).collect();
        lines[number + 2] = from(&lines[number + 2]);
        std::fs::write(&file, lines.join("\n") + "\n").unwrap();
        drawn(&dir, parts, &run)
    };
    let set = |name: &'static str, value: &'static str| {
        move |line: &str| {
            let words = line.split_whitespace().filter(|word| !word.starts_with(&format!("{name}=")));
            words.map(String::from).chain([format!("{name}={value}")]).collect::<Vec<_>>().join("  ")
        }
    };
    // The palette or figure of one song: that song and its joins.
    assert_eq!(change(1, &set("colour", "#2f9dff")), (3, 7));
    assert_eq!(change(3, &set("visual", "unfurl")), (2, 7));
    assert_eq!(change(1, &set("glow", "0.5")), (3, 7));
    assert_eq!(change(1, &set("glow", "0.50")), (0, 7));
    // A song replaced by another of the same length: the same.
    song(&dir, "c.wav", 3.0, 7);
    assert_eq!(drawn(&dir, parts, &run), (3, 7));
    // Of another length: the same, because on black nothing runs on from song to song.
    song(&dir, "b.wav", 3.5, 8);
    assert_eq!(drawn(&dir, parts, &run), (3, 7));
    // Another part of a song.
    assert_eq!(change(1, &set("part", "0:00-0:03")), (3, 7));
    // A longer join: the join, and the two pieces beside it.
    assert_eq!(change(2, &set("join", "1.5")), (3, 7));
    // A new order: only the joins that changed, where the songs stay inside the video.
    let text = read(&file);
    let mut lines: Vec<&str> = text.lines().collect();
    lines.swap(3, 4);
    std::fs::write(&file, lines.join("\n") + "\n").unwrap();
    let (new, all) = drawn(&dir, parts, &run);
    assert!(all == 7 && (3..=5).contains(&new), "{new} of {all}");

    // A command that says otherwise stops, and shows two ways on.
    let kept = read(&file);
    let other = ["join=1", "colour=ember", "a.wav", "c.wav", "b.wav", "d.wav", "--draft"];
    let why = refused(&dir, &other);
    for words in ["the command says colour=ember", "run: strumline \"", "several-changes.playlist", "--force"] {
        assert!(why.contains(words), "{words} is missing: {why}");
    }
    assert_eq!(read(&file), kept);
    good(&dir, &["join=1", "colour=ember", "a.wav", "c.wav", "b.wav", "d.wav", "--draft", "--force"]);
    assert_eq!(read(&dir.join("several-changes.playlist.bak")), kept);
    assert!(read(&file).contains("colour=ember"));
}

/// The red, green and blue of a picture, or of a video at a moment.
fn pixels(file: &Path, at: &str) -> Vec<u8> {
    let end = ["-ss", at, "-frames:v", "1", "-pix_fmt", "rgb24", "-f", "rawvideo", "-"];
    run(Command::new("ffmpeg").args(["-v", "error", "-i"]).arg(file).args(end))
}

#[test]
fn figures_on_black_fit_every_shape() {
    let dir = folder("several-shapes");
    for (kind, name) in ["a.wav", "b.wav", "c.wav"].iter().enumerate() {
        song(&dir, name, 3.0, kind);
    }
    let songs = ["join=1", "colour=original", "a.wav", "visual=ring", "b.wav", "visual=fern", "c.wav", "visual=curl", "--draft"];
    for (width, height) in [(1280, 720), (720, 720)] {
        let shape = [format!("width={width}"), format!("height={height}"), format!("out={width}.mp4")];
        good(&dir, &[&shape.each_ref().map(String::as_str)[..], &songs].concat());
        let video = dir.join(format!("{width}.mp4"));
        assert_eq!(probe(&video, "stream=width,height").trim(), format!("{},{}", width / 2, height / 2));
        // Away from the joins, each figure stands where it does in a video of its song alone.
        for (song, visual, at) in [("a", "ring", "1.5"), ("b", "fern", "4.5"), ("c", "curl", "7.5")] {
            let figure = format!("visual={visual}");
            good(&dir, &[&shape[0], &shape[1], &format!("{song}.wav"), &figure, "--still", "0:01.5", "--draft"]);
            let alone = pixels(&dir.join(format!("{song}-{visual}-{width}x{height}-draft-0m01.500.png")), "0");
            let joined = pixels(&video, at);
            assert_eq!(alone.len(), joined.len());
            let off = alone.iter().zip(&joined).map(|(a, b)| a.abs_diff(*b) as f64).sum::<f64>() / alone.len() as f64;
            let light = alone.iter().map(|v| *v as f64).sum::<f64>() / alone.len() as f64;
            assert!(off < light / 4.0, "{visual} at {width} x {height}: {off:.2} off, of {light:.2}");
            // And that is the middle of the picture, where the ring has its dot of light.
            if visual == "ring" {
                let (wide, high) = (width as usize / 2, height as usize / 2);
                let red = alone[(high / 2 * wide + wide / 2) * 3];
                assert!(red > 100, "no dot in the middle at {width} x {height}: {red}");
            }
        }
    }
}

#[test]
fn the_normal_size_on_black_can_be_written_out() {
    let dir = folder("several-normal");
    song(&dir, "a.wav", 3.0, 0);
    song(&dir, "b.wav", 3.0, 1);
    let list = dir.join("several-normal.playlist");
    std::fs::write(&list, "join=1\n\na.wav\nb.wav\n").unwrap();
    good(&dir, &["width=1080", "height=1920", "a.wav", "b.wav", "--check"]);
    good(&dir, &["glow=1", "a.wav", "b.wav", "--check"]);
    // Also when the file has a scene that no song uses.
    std::fs::write(&list, "scene=lake join=1\n\na.wav  scene=none\nb.wav  scene=none\n").unwrap();
    good(&dir, &["width=1080", "height=1920", "scene=none", "a.wav", "b.wav", "--check"]);
    let said = refused(&dir, &["width=1920", "height=1080", "a.wav", "b.wav", "--check"]);
    assert!(said.contains("width"), "{said}");
}

#[test]
fn light_and_haze_are_for_each_song() {
    let dir = folder("several-mood");
    song(&dir, "a.wav", 3.0, 0);
    song(&dir, "b.wav", 3.0, 1);
    let both = |place: &'static str| [place, "join=1", "a.wav", "light=0.5", "b.wav", "haze=2.0", "glow=0", "--check"];
    let none = "haze does nothing in the star chart, which has none.";
    let said = good(&dir, &both("scene=lake"));
    assert!(
        said.contains("scene=lake light=0.5\n") && said.contains("scene=lake haze=2 glow=0 join=1\n") && !said.contains(none),
        "{said}"
    );
    assert!(good(&dir, &both("scene=star-chart")).contains(none));
    if gpu().is_none() {
        return;
    }
    let parts = "several-mood-240x240-30fps.parts";
    let small = ["width=240", "height=240", "fps=30", "scene=star-chart", "join=1", "a.wav", "b.wav"];
    assert_eq!(drawn(&dir, parts, &small), (3, 3));
    let list = dir.join("several-mood.playlist");
    for (setting, new) in [("light=0.5", 2), ("haze=2", 2), ("haze=2", 0)] {
        let text = read(&list);
        let text = if new > 0 { text.trim_end().to_owned() + &format!("  {setting}\n") } else { text };
        std::fs::write(&list, text).unwrap();
        assert_eq!(drawn(&dir, parts, &["several-mood.playlist", "--force"]), (new, 3), "{setting}");
    }
}

#[test]
fn a_stopped_run_continues() {
    let dir = folder("several-stop");
    for (kind, name) in ["a.wav", "b.wav", "c.wav"].iter().enumerate() {
        song(&dir, name, 5.0, kind);
    }
    let command = ["join=1", "a.wav", "b.wav", "c.wav", "--draft"];
    let parts = dir.join("several-stop-draft.parts");
    let mut child = Command::new(env!("CARGO_BIN_EXE_strumline"))
        .current_dir(&dir)
        .args(command)
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    while pieces(&parts).is_empty() {
        assert!(child.try_wait().unwrap().is_none(), "it ended before the first piece");
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(Command::new("kill").args(["-INT", &child.id().to_string()]).status().unwrap().success());
    let out = child.wait_with_output().unwrap();
    let why = String::from_utf8(out.stderr).unwrap();
    assert!(!out.status.success());
    assert_eq!(why.trim(), "Error: Stopped. Run the same command again to continue.");
    let made = pieces(&parts);
    assert!((1..5).contains(&made.len()), "{made:?}");
    assert!(!dir.join("several-stop-draft.mp4").exists());
    assert!(names(&parts).iter().all(|name| !name.contains(".part.") && name != "join.txt"), "{:?}", names(&parts));
    let times: Vec<_> = made.iter().map(|p| parts.join(p).metadata().unwrap().modified().unwrap()).collect();
    good(&dir, &command);
    assert_eq!(pieces(&parts).len(), 5);
    // What was finished is not drawn again.
    assert_eq!(made.iter().map(|p| parts.join(p).metadata().unwrap().modified().unwrap()).collect::<Vec<_>>(), times);
    assert_eq!(probe(&dir.join("several-stop-draft.mp4"), "packet=pts").lines().count(), 450);
}

#[test]
fn a_file_with_notes_keeps_them() {
    let dir = folder("several-notes");
    std::fs::create_dir(dir.join("songs")).unwrap();
    song(&dir.join("songs"), "my song é.wav", 3.0, 0);
    let text = "# my notes\r\nout=\"my video.mp4\"   join=1\r\n\r\n# twice\r\n\"songs/my song é.wav\"\t \r\n\"songs/my song é.wav\"  visual=auto\r\n";
    std::fs::write(dir.join("mix.playlist"), text).unwrap();
    // --check leaves no video, no folder of pieces and no change.
    let said = good(&dir, &["mix.playlist", "--check", "--draft"]);
    assert!(said.contains("my song é.wav") && said.contains("fern"), "{said}");
    assert_eq!(read(&dir.join("mix.playlist")), text);
    assert_eq!(names(&dir), ["mix.playlist", "songs"]);
    // The same song twice in a row.
    good(&dir, &["mix.playlist", "--draft"]);
    assert_eq!(names(&dir), ["mix-draft.parts", "mix.playlist", "my video.mp4", "songs"]);
    let filled = read(&dir.join("mix.playlist"));
    let colour = filled.lines().last().unwrap().split("colour=").nth(1).unwrap().to_owned();
    let expected = text
        .replace("é.wav\"\t", "é.wav\" visual=ring colour=original\t")
        .replace("visual=auto\r\n", &format!("visual=fern colour={colour}\r\n"));
    assert_eq!(filled, expected);
    // Neighbours that look alike are allowed, and said.
    let twice =
        text.replace("visual=auto", "visual=ring  colour=original").replace("é.wav\"\t \r", "é.wav\"  visual=ring colour=original\r");
    std::fs::write(dir.join("mix.playlist"), twice).unwrap();
    let said = good(&dir, &["mix.playlist", "--draft", "--force"]);
    assert!(said.contains("alike"), "{said}");
    assert_eq!(probe(&dir.join("my video.mp4"), "packet=pts").lines().count(), 180);
}

#[test]
fn check_works_for_a_command_and_for_one_song() {
    let dir = folder("several-check");
    song(&dir, "a.wav", 3.0, 0);
    song(&dir, "b.wav", 3.0, 1);
    std::fs::write(dir.join("several-check.mp4"), "old").unwrap();
    std::fs::write(dir.join("old.mp4"), "old").unwrap();
    let said = good(&dir, &["a.wav", "b.wav", "colour=ember", "--check"]);
    assert!(said.contains("ember") && said.contains("figure"), "{said}");
    good(&dir, &["out=old.mp4", "a.wav", "b.wav", "--check"]);
    let said = good(&dir, &["a.wav", "--check", "--visual", "curl", "--from", "0:01"]);
    assert!(said.contains("curl") && said.contains("part=0:01-end"), "{said}");
    let left = names(&dir);
    assert!(left.iter().all(|n| !n.ends_with(".playlist") && !n.ends_with(".parts")), "{left:?}");
    assert_eq!(left.iter().filter(|n| n.ends_with(".mp4")).count(), 2, "{left:?}");
}

#[test]
fn mistakes_in_playlists_are_refused_before_anything_is_drawn() {
    let dir = folder("several-mistakes");
    song(&dir, "a.wav", 3.0, 0);
    song(&dir, "b.wav", 3.0, 1);
    std::fs::write(dir.join("noise.wav"), "not sound").unwrap();
    std::fs::write(dir.join("old.mp4"), "old").unwrap();
    let file = |text: &str| std::fs::write(dir.join("x.playlist"), text).unwrap();
    let there = |name: &str| format!("{name} is already there. Add --force to replace it, or choose another name.");

    file("a.wav\nb.wav\n");
    let alone = "A .playlist file is given alone. To change something, change it in the file.";
    for args in [&["x.playlist", "a.wav"][..], &["join=2", "x.playlist"], &["x.playlist", "colour=ember"]] {
        assert_eq!(refused(&dir, args), alone, "{args:?}");
    }
    for option in [&["--visual", "ring"][..], &["--colour", "9"], &["--from", "0:01"], &["--preview"], &["--still", "0:01"]] {
        let args: Vec<&str> = ["x.playlist"].iter().chain(option).copied().collect();
        let why = refused(&dir, &args);
        assert_eq!(why, format!("{} is not for a playlist file. Leave it out, and change the file instead.", option[0]));
    }
    assert_eq!(refused(&dir, &["gone.playlist"]), "There is no file called gone.playlist.");
    for (text, words) in [
        ("a.wav\nvisual=ring b.wav\n", "Line 2: this line starts with visual=ring"),
        ("\"size=2\"\n", "Line 1: quotes go round the value"),
        ("# nothing\n", "There are no songs in the playlist"),
        ("a.wav\n\"\"\n", "A song in x.playlist has no name. Write the name of its file between the quotes."),
        ("a.wav\ngone.wav\n", "There is no file called "),
        ("a.wav\nb.wav sise=2\n", "There is no setting called sise. Did you mean size?"),
        ("a.wav\nb.wav join=10\n", "is 3.0 s long, but its joins need 5.0 s. Use a longer part, or a smaller join="),
        ("a.wav\nb.wav visual=one-line\n", "and visual=one-line needs at least 81. Use a longer part, or another visual"),
        ("a.wav\nnoise.wav\n", "Could not read any sound from "),
        ("out=old.mp4\na.wav\nb.wav\n", "old.mp4 is already there. Add --force"),
        ("out=no/v.mp4\na.wav\nb.wav\n", "There is no folder called "),
        ("out=a.mov\na.wav\nb.wav\n", "Write the name of a video that ends in .mp4"),
    ] {
        file(text);
        let why = refused(&dir, &["x.playlist"]);
        assert!(why.contains(words), "{text:?}: {why}");
        assert_eq!(read(&dir.join("x.playlist")), text);
    }
    // The video that would be made by name is looked for too.
    file("a.wav\nb.wav\n");
    std::fs::write(dir.join("x.mp4"), "old").unwrap();
    assert!(refused(&dir, &["x.playlist"]).ends_with(&there("x.mp4")));
    std::fs::write(dir.join("several-mistakes.mp4"), "old").unwrap();
    assert!(refused(&dir, &["a.wav", "b.wav"]).ends_with(&there("several-mistakes.mp4")));
    assert!(refused(&dir, &["a.wav", "noise.wav", "--check"]).starts_with("Could not read any sound from "));
    assert!(refused(&dir, &["a.wav", "b.wav", "visual=one-line", "--check"]).contains("needs at least 81"));
    // A playlist file that cannot be read is not written over, unless asked.
    std::fs::write(dir.join("several-mistakes.playlist"), "a.wav b.wav\n").unwrap();
    let why = refused(&dir, &["a.wav", "b.wav"]);
    assert!(why.contains("Line 1:") && why.contains("--force"), "{why}");
    assert!(names(&dir).iter().all(|n| !n.ends_with(".parts") || pieces(&dir.join(n)).is_empty()), "{:?}", names(&dir));
    assert_eq!(std::fs::read(dir.join("x.mp4")).unwrap(), b"old");
}

/// The mean brightness of every picture of a video.
fn brightness(video: &Path) -> Vec<f64> {
    let out = Command::new("ffmpeg")
        .args(["-v", "error", "-i"])
        .arg(video)
        .args(["-map", "0:v", "-vf", "scale=54:96", "-f", "rawvideo", "-pix_fmt", "gray", "-"])
        .output()
        .unwrap();
    out.stdout.chunks_exact(54 * 96).map(|p| p.iter().map(|v| *v as f64).sum::<f64>() / p.len() as f64).collect()
}

#[test]
fn the_last_song_flashes_and_beeps_together() {
    let dir = folder("several-together");
    song(&dir, "a.wav", 3.0, 0);
    song(&dir, "b.wav", 3.0, 1);
    // Silent, and then loud at once.
    wav(&dir.join("c.wav"), &plucks(&[2.0, 2.3, 2.6], 3.5));
    good(&dir, &["join=1", "a.wav", "b.wav", "c.wav", "visual=ring", "--draft"]);
    let video = dir.join("several-together-draft.mp4");
    // The last song starts after 6 s, and its join is over half a second later.
    let light = brightness(&video);
    assert_eq!(light.len(), 285);
    let at_rest = light[220];
    let flash = (220..light.len()).find(|&i| light[i] > at_rest * 1.5 + 1.0).expect("no flash") as f64 / 30.0;
    let sound = strumline::audio::decode(&video, 48_000, 1, &Default::default()).unwrap();
    let beep = (220 * 1600..sound.len()).find(|&i| sound[i].abs() > 0.02).expect("no sound") as f64 / 48_000.0;
    assert!((beep - 8.0).abs() < 0.05, "the sound starts at {beep:.3} s");
    assert!((flash - beep).abs() <= 0.07, "the flash is at {flash:.3} s and the sound at {beep:.3} s");
    assert!((sound.len() as f64 / 48_000.0 - 9.5).abs() < 0.05, "{}", sound.len());
}

#[test]
fn a_playlist_in_a_scene() {
    if gpu().is_none() {
        return;
    }
    let dir = folder("several-scene");
    song(&dir, "a.wav", 2.0, 0);
    song(&dir, "b.wav", 2.0, 1);
    let command = ["scene=hall", "width=480", "height=272", "fps=30", "join=1", "a.wav", "b.wav"];
    let said = good(&dir, &command);
    assert!(said.contains("Flicker: at worst"), "{said}");
    let parts = "several-scene-480x272-30fps.parts";
    assert_eq!(pieces(&dir.join(parts)).len(), 3);
    assert_eq!(probe(&dir.join("several-scene-hall-480x272-30fps.mp4"), "packet=pts").lines().count(), 120);
    // A figure moved in its scene: its song and its join.
    let file = dir.join("several-scene.playlist");
    let text = read(&file);
    std::fs::write(&file, text.trim_end().to_owned() + " size=1.3\n").unwrap();
    assert_eq!(drawn(&dir, parts, &["several-scene.playlist", "--force"]), (2, 3));
}

#[test]
fn each_song_can_have_its_own_scene() {
    let dir = folder("several-places");
    // More than 20 s together: a shorter video is drawn again whole when its length changes.
    for (kind, name) in ["a.wav", "b.wav", "c.wav", "d.wav"].iter().enumerate() {
        song(&dir, name, 5.5, kind);
    }
    let said = good(&dir, &["scene=hall", "a.wav", "b.wav", "scene=star-chart", "join=1", "--check"]);
    assert!(said.contains("scene=hall\n") && said.contains("scene=star-chart join=1\n"), "{said}");

    // A change of scene takes longer, unless join= is written.
    let songs = ["a.wav", "scene=hall", "b.wav", "scene=star-chart", "c.wav", "scene=star-chart", "--check"];
    for (name, seconds) in [("a.wav", 13.0), ("b.wav", 7.0), ("c.wav", 3.0)] {
        song(&dir, name, seconds, 0);
    }
    let said = good(&dir, &songs);
    assert!(said.contains("scene=star-chart\n") && !said.contains("join="), "{said}");
    // The table shows join= only where it is not the normal one: 4 for the third song, but not for the second.
    let said = good(&dir, &[&["join=4"], &songs[..]].concat());
    assert!(said.contains("scene=star-chart join=4\n") && said.contains("scene=star-chart\n"), "{said}");
    let list = dir.join("several-places.playlist");
    std::fs::write(&list, "a.wav  scene=hall\nb.wav  scene=star-chart\nc.wav  scene=star-chart\n").unwrap();
    let written = |join| ["a.wav", "scene=hall", "b.wav", "scene=star-chart", join, "c.wav", "scene=star-chart", "--check"];
    good(&dir, &written("join=14.5"));
    let why = refused(&dir, &written("join=4"));
    assert!(why.contains("the command says join=4, and the playlist file says join=14.5."), "{why}");
    // Nothing comes before the first song, so a join for all songs is only for the others.
    good(&dir, &["join=14.5", "a.wav", "scene=hall", "b.wav", "scene=star-chart", "c.wav", "scene=star-chart", "join=4", "--check"]);
    for (kind, name) in ["a.wav", "b.wav", "c.wav"].iter().enumerate() {
        song(&dir, name, 5.5, kind);
    }

    // No scene and scene=none are the same place.
    std::fs::write(&list, "a.wav  scene=none\nb.wav\n").unwrap();
    good(&dir, &["a.wav", "b.wav", "join=4", "--check"]);
    assert!(refused(&dir, &["a.wav", "b.wav", "join=14.5", "--check"]).contains("says join=4."));

    // A command that gives a song another scene than the playlist file does.
    std::fs::write(&list, "scene=hall  join=1\n\na.wav\nb.wav  scene=star-chart\n").unwrap();
    good(&dir, &["a.wav", "scene=hall", "b.wav", "scene=star-chart", "--check"]);
    let why = refused(&dir, &["scene=hall", "a.wav", "b.wav", "scene=lake", "--check"]);
    assert!(why.contains("the command says scene=lake, and the playlist file says scene=star-chart."), "{why}");
    if gpu().is_none() {
        return;
    }

    let video = |label: &str| dir.join(format!("several-places-{label}-240x240-30fps.mp4"));
    let command = |scenes: [&'static str; 4]| {
        let [a, b, c, d] = scenes;
        let all = ["width=240", "height=240", "fps=30", "join=1", "--force"];
        [&all[..4], &["a.wav", a, "b.wav", b, "c.wav", c, "d.wav", d], &all[4..]].concat()
    };
    let parts = "several-places-240x240-30fps.parts";
    // Four songs and three changes, one of them within a scene.
    assert_eq!(drawn(&dir, parts, &command(["scene=hall"; 4])), (7, 7));
    assert!(video("hall").is_file(), "{:?}", names(&dir));
    // Another scene for one song: that song, its two changes, the song before, which has a longer way to go, and the song after,
    // which comes sooner. The folder stays, also when the song is the first to differ.
    assert_eq!(drawn(&dir, parts, &command(["scene=hall", "scene=hall", "scene=star-chart", "scene=hall"])), (5, 7));
    // Two changes of scene, and in each both songs share 3 pictures.
    assert_eq!(probe(&video("mix"), "packet=pts").lines().count(), 654);
    let changes = command(["scene=hall", "scene=star-chart", "scene=star-chart", "scene=hall"]);
    assert_eq!(drawn(&dir, parts, &changes), (5, 7));

    // Any piece that is missing is drawn again as it was, whatever the pieces before it left in memory.
    // The video chip never writes quite the same file twice, so the pictures are compared.
    let small = || {
        let mut ffmpeg = Command::new("ffmpeg");
        ffmpeg.args(["-v", "error", "-i"]).arg(video("mix"));
        run(ffmpeg.args(["-map", "0:v", "-vf", "scale=60:60", "-f", "rawvideo", "-pix_fmt", "gray", "-"]))
    };
    let whole = small();
    let all: Vec<String> = pieces(&dir.join(parts)).into_iter().collect();
    for missing in [&all[..1], &all[2..5]] {
        for piece in missing {
            std::fs::remove_file(dir.join(parts).join(piece)).unwrap();
        }
        assert_eq!(drawn(&dir, parts, &changes), (missing.len(), 7));
        let again = small();
        assert_eq!(again.len(), whole.len());
        let most = again.iter().zip(&whole).map(|(a, b)| a.abs_diff(*b)).max().unwrap();
        assert!(most <= 4, "{missing:?}: {most}");
    }
}

#[test]
fn a_much_longer_join_leaves_the_pieces_away_from_it() {
    if gpu().is_none() {
        return;
    }
    let dir = folder("several-longer");
    song(&dir, "a.wav", 40.0, 0);
    song(&dir, "b.wav", 10.0, 1);
    let run = |join| ["scene=star-chart", "width=240", "height=240", "fps=30", join, "a.wav", "b.wav", "--force"];
    let parts = "several-longer-240x240-30fps.parts";
    // The first song is cut at 30 s.
    assert_eq!(drawn(&dir, parts, &run("join=4")), (4, 4));
    // Over 10 s, the figures have to be looked at further from their songs.
    assert_eq!(drawn(&dir, parts, &run("join=12")), (3, 4));
}

#[test]
fn both_songs_are_heard_where_they_overlap() {
    if gpu().is_none() {
        return;
    }
    let dir = folder("several-overlap");
    song(&dir, "a.wav", 5.0, 0);
    song(&dir, "b.wav", 4.0, 1);
    let size = ["width=240", "height=240", "fps=30", "join=2.9"];
    let songs = ["a.wav", "scene=hall", "part=0:00-0:04", "b.wav", "scene=star-chart"];
    good(&dir, &[&size[..], &songs].concat());
    let video = dir.join("several-overlap-mix-240x240-30fps.mp4");
    assert_eq!(probe(&video, "packet=pts").lines().count(), 231);

    // The first song goes over 72 pictures, and the second starts 9 pictures before its end.
    let picture = 48_000 / 30 * 2;
    let part = Part { from: 0.0, to: Some(4.0) };
    let mut wanted = decode(&dir.join("a.wav"), 48_000, 2, &part).unwrap();
    fade_joins(&mut wanted, 48_000, 2, &part, [0, 72 * picture / 2]);
    wanted.resize(231 * picture, 0.0);
    let second = decode(&dir.join("b.wav"), 48_000, 2, &Part::default()).unwrap();
    wanted[111 * picture..].iter_mut().zip(&second).for_each(|(sum, s)| *sum += s);
    let heard = decode(&video, 48_000, 2, &Part::default()).unwrap();
    // Before, during and after the overlap.
    for pictures in [60..111, 111..120, 120..220] {
        let stretch = pictures.start * picture..pictures.end * picture;
        let energy = |samples: &mut dyn Iterator<Item = f32>| samples.map(|s| (s as f64).powi(2)).sum::<f64>();
        let off = energy(&mut heard[stretch.clone()].iter().zip(&wanted[stretch.clone()]).map(|(a, b)| a - b));
        let all = energy(&mut wanted[stretch].iter().copied());
        println!("pictures {pictures:?}: {:.4} of the sound is off", off / all);
        assert!(all > 0.0 && off < all * 0.05, "pictures {pictures:?}: {off} of {all}");
    }
}

#[test]
fn a_short_rest_after_a_change_of_scene_is_drawn_with_it() {
    if gpu().is_none() {
        return;
    }
    let dir = folder("several-rest");
    // Of the second song only half a second is left between its changes.
    for (kind, (name, seconds)) in [("a.wav", 2.0), ("b.wav", 1.5), ("c.wav", 2.0)].into_iter().enumerate() {
        song(&dir, name, seconds, kind);
    }
    let size = ["width=240", "height=240", "fps=30", "join=1"];
    let songs = ["a.wav", "scene=hall", "b.wav", "scene=star-chart", "c.wav", "scene=hall"];
    assert_eq!(drawn(&dir, "several-rest-240x240-30fps.parts", &[&size[..], &songs].concat()), (4, 4));
    assert_eq!(probe(&dir.join("several-rest-mix-240x240-30fps.mp4"), "packet=pts").lines().count(), 159);
}

#[test]
fn edits_and_notes_are_never_lost() {
    let dir = folder("several-edits");
    for (kind, name) in ["a.wav", "b.wav", "c.wav"].iter().enumerate() {
        song(&dir, name, 12.0, kind);
    }
    let file = dir.join("mix.playlist");
    // Changed while the songs are being heard.
    std::fs::write(&file, "join=1\n\na.wav\nb.wav\nc.wav\n").unwrap();
    let mut child = Command::new(env!("CARGO_BIN_EXE_strumline"))
        .current_dir(&dir)
        .args(["mix.playlist", "--draft"])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut said = std::io::BufReader::new(child.stdout.take().unwrap());
    std::io::BufRead::read_line(&mut said, &mut String::new()).unwrap();
    let mine = "join=1\n\n# my note\na.wav  colour=violet\nb.wav\nc.wav\n";
    std::fs::write(&file, mine).unwrap();
    std::io::copy(&mut said, &mut std::io::sink()).unwrap();
    let out = child.wait_with_output().unwrap();
    assert!(!out.status.success());
    assert!(String::from_utf8(out.stderr).unwrap().contains("was changed while the songs were being heard"));
    assert_eq!(read(&file), mine);
    assert!(pieces(&dir.join("mix-draft.parts")).is_empty());

    // With out=, a command that disagrees with the file says so before it speaks of the video.
    song(&dir, "a.wav", 3.0, 0);
    song(&dir, "b.wav", 3.0, 1);
    good(&dir, &["join=1", "out=ev.mp4", "a.wav", "b.wav", "colour=ember", "--draft"]);
    let ev = dir.join("ev.playlist");
    let mine = read(&ev).replace("ember", "moss") + "# my note\n";
    std::fs::write(&ev, &mine).unwrap();
    let why = refused(&dir, &["join=1", "out=ev.mp4", "a.wav", "b.wav", "colour=ember", "--draft"]);
    assert!(why.contains("colour=ember") && why.contains("out="), "{why}");

    // Every backup is kept.
    good(&dir, &["join=2", "out=ev.mp4", "a.wav", "b.wav", "--draft", "--force"]);
    let second = read(&ev);
    good(&dir, &["join=3", "out=ev.mp4", "a.wav", "b.wav", "--draft", "--force"]);
    assert_eq!(read(&dir.join("ev.playlist.bak")), mine);
    assert_eq!(read(&dir.join("ev.playlist.bak2")), second);

    // Another name for the video needs no new pieces, and another size leaves the pieces alone.
    let before = pieces(&dir.join("ev-draft.parts"));
    std::fs::write(&ev, read(&ev).replace("ev.mp4", "new.mp4")).unwrap();
    assert_eq!(drawn(&dir, "ev-draft.parts", &["ev.playlist", "--draft"]), (0, before.len()));
    assert!(dir.join("new.mp4").is_file());
}

#[test]
fn timings_changed_while_the_songs_are_heard_are_drawn_next_time() {
    let dir = folder("several-timings");
    // A length that JSON does not give back to the last digit.
    for (kind, name) in ["a.wav", "b.wav"].iter().enumerate() {
        song(&dir, name, 3.35, kind);
    }
    let (command, parts) = (["join=1", "a.wav", "b.wav", "--draft", "--force"], "several-timings-draft.parts");
    // Timings just heard and timings read back give the same pieces.
    assert_eq!(drawn(&dir, parts, &command), (3, 3));
    assert_eq!(drawn(&dir, parts, &command), (0, 3));

    // The second song takes a while to hear, and the timings of the first are changed meanwhile.
    song(&dir, "b.wav", 12.0, 1);
    let mut child = Command::new(env!("CARGO_BIN_EXE_strumline")).current_dir(&dir).args(command).stdout(Stdio::piped()).spawn().unwrap();
    let mut said = std::io::BufReader::new(child.stdout.take().unwrap()).lines();
    assert!(said.any(|line| line.unwrap().starts_with("Listening to song 2")));
    let file = dir.join("a.timing.json");
    let mut timing: serde_json::Value = serde_json::from_str(&read(&file)).unwrap();
    timing["strums"].as_array_mut().unwrap().truncate(3);
    std::fs::write(&file, timing.to_string()).unwrap();
    said.for_each(drop);
    assert!(child.wait().unwrap().success());
    // The first song and its join.
    assert_eq!(drawn(&dir, parts, &command), (2, 3));
}

#[test]
fn names_that_clash_or_wander() {
    let dir = folder("several-names");
    song(&dir, "a.wav", 3.0, 0);
    song(&dir, "b.wav", 3.0, 1);
    std::fs::create_dir(dir.join("sub")).unwrap();
    good(&dir.join("sub"), &["join=1", "../a.wav", "../b.wav", "--draft"]);
    assert!(dir.join("several-names.playlist").is_file() && dir.join("several-names-draft.mp4").is_file(), "{:?}", names(&dir));
    // Two songs whose timings would be one file.
    std::fs::copy(dir.join("b.wav"), dir.join("a.aif")).unwrap();
    let why = refused(&dir, &["join=1", "a.wav", "a.aif", "--check", "--force"]);
    assert!(why.contains("a.wav and a.aif") && why.contains("Rename"), "{why}");
}
