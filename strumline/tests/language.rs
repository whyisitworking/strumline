mod common;
use common::{RATE, folder, good, gpu, names, plucks, tool};
use std::ffi::{OsStr, OsString};
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use strumline::audio::Part;
use strumline::audio::encode_m4a;
use strumline::language::{Colour, Group, Item, arrange, colour, item, nearest, number, part};

fn items(all: &[&str]) -> Vec<OsString> {
    all.iter().map(OsString::from).collect()
}

fn group(all: &[(&str, &str)]) -> Group {
    all.iter().map(|(name, value)| (name.to_string(), value.to_string())).collect()
}

#[test]
fn what_is_a_setting() {
    for (raw, name, value) in [
        ("visual=ring", "visual", "ring"),
        ("title=", "title", ""),
        ("x=a=b", "x", "a=b"),
        ("size=2.wav", "size", "2.wav"),
        ("title=é", "title", "é"),
    ] {
        assert_eq!(item(OsStr::new(raw)).unwrap(), Item::Setting(name.into(), value.into()), "{raw}");
    }
    for raw in ["ring", "./size=2.wav", "Size=2", "my song=1.wav", "é=1", "=", "one-line=2", ""] {
        assert_eq!(item(OsStr::new(raw)).unwrap(), Item::File(raw.into()), "{raw}");
    }
    let odd = OsStr::from_bytes(b"\xff=");
    assert_eq!(item(odd).unwrap(), Item::File(odd.into()));
    let unreadable = item(OsStr::from_bytes(b"title=\xff")).unwrap_err().to_string();
    assert!(unreadable.contains("title"), "{unreadable}");
}

#[test]
fn settings_belong_to_the_song_before_them() {
    let (all, songs) = arrange(&items(&["a=1", "one.wav", "b=2", "c=3", "two.wav", "one.wav"])).unwrap();
    assert_eq!(all, group(&[("a", "1")]));
    let song = |name: &str, settings: &[(&str, &str)]| (PathBuf::from(name), group(settings));
    assert_eq!(songs, [song("one.wav", &[("b", "2"), ("c", "3")]), song("two.wav", &[]), song("one.wav", &[])]);
}

#[test]
fn the_same_setting_twice_is_refused() {
    for twice in [&["size=1", "size=1", "one.wav"][..], &["one.wav", "size=1", "x=0", "size=2"]] {
        let error = arrange(&items(twice)).unwrap_err().to_string();
        assert!(error.contains("size"), "{error}");
    }
    assert!(arrange(&items(&["size=1", "one.wav", "size=2", "two.wav", "size=3"])).is_ok());
}

#[test]
fn no_song_is_refused() {
    assert!(arrange(&items(&["a=1"])).is_err());
    assert!(arrange(&[]).is_err());
}

#[test]
fn colours_have_one_way_to_be_written() {
    assert_eq!(colour("auto").unwrap(), Colour::Auto);
    assert_eq!(colour("original").unwrap(), Colour::Original);
    assert_eq!(colour("ember").unwrap(), Colour::Palette("ember".into()));
    assert_eq!(colour("#ff5a3c").unwrap(), Colour::Codes(vec![0xff5a3c]));
    assert_eq!(colour("#FF5A3C").unwrap(), Colour::Codes(vec![0xff5a3c]));
    assert_eq!(colour("#000001+#000002+#000003+#000004+#000005").unwrap(), Colour::Codes(vec![1, 2, 3, 4, 5]));
    let six = ["#ff5a3c"; 6].join("+");
    for wrong in [
        "",
        "none",
        "Ember",
        "red",
        "#fff",
        "ff5a3c",
        "ember+#ff5a3c",
        "#ff5a3c+ember",
        "#ff5a3c+",
        "+#ff5a3c",
        "#+f5a3c",
        "#ff5a3c,#ffc9a8",
        "#ff5a3c ",
        " ember",
        "#ééé",
        "120",
        &six,
    ] {
        assert!(colour(wrong).is_err(), "{wrong}");
    }
    let said = |value: &str| colour(value).unwrap_err().to_string();
    assert_eq!(said("embr"), "There is no palette called embr. Did you mean ember?");
    assert_eq!(said("Ember"), "There is no palette called Ember. Did you mean ember?");
    assert!(said("red").contains("such as #ff5a3c"), "{}", said("red"));
    assert!(said("#fff").contains("such as #ff5a3c"), "{}", said("#fff"));
    assert!(said(&six).contains("at most 5"), "{}", said(&six));
}

#[test]
fn a_colour_has_a_label_for_the_file_name() {
    let label = |value: &str| colour(value).unwrap().label();
    assert_eq!(["auto", "original", "ember", "#FF5A3C+#ffc9a8"].map(label), ["", "", "ember", "ff5a3c+ffc9a8"]);
}

#[test]
fn the_nearest_name_is_found() {
    let known = ["ring", "curl", "visual", "colour"];
    for (word, near) in [
        ("rng", Some("ring")),
        ("RING", Some("ring")),
        ("visaul", Some("visual")),
        ("color", Some("colour")),
        ("xy", None),
        ("lamp", None),
        ("", None),
    ] {
        assert_eq!(nearest(word, &known), near, "{word}");
    }
}

#[test]
fn any_order_means_the_same() {
    // A small generator with a fixed start, so that a failure can be repeated.
    let mut state = 1u64;
    let mut below = |n: usize| {
        state = state.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (state >> 33) as usize % n
    };
    for _ in 0..10_000 {
        let mut names = vec!["visual", "colour", "size", "x", "y", "title", "join"];
        let mut settings: Vec<String> =
            (0..below(7)).map(|_| format!("{}={}", names.swap_remove(below(names.len())), below(100))).collect();
        let line = |settings: &[String]| {
            let mut all: Vec<OsString> = settings.iter().map(OsString::from).collect();
            all.push("one.wav".into());
            all.extend(settings.iter().map(OsString::from));
            arrange(&all).unwrap()
        };
        let before = line(&settings);
        for i in (1..settings.len()).rev() {
            settings.swap(i, below(i + 1));
        }
        assert_eq!(line(&settings), before, "{settings:?}");
        assert_eq!(before.0.len(), settings.len());
    }
}

/// In place of a message: every setting is accepted, and the run goes on to listen to a file that is not sound.
const ALL_RIGHT: &str = "Could not read any sound from ";

fn check_said(said: &str, says: &str, args: &[&str]) {
    if says == ALL_RIGHT {
        // Which file, and why, ffmpeg says.
        assert!(said.starts_with(&format!("Error: {ALL_RIGHT}")), "{args:?}: {said}");
    } else {
        assert_eq!(said, format!("Error: {says}"), "{args:?}");
    }
}

fn ending(dir: &Path, end: &str) -> Vec<String> {
    names(dir).into_iter().filter(|name| name.ends_with(end)).collect()
}

fn videos(dir: &Path) -> Vec<String> {
    ending(dir, ".mp4")
}

#[test]
fn mistakes_are_explained_before_anything_is_drawn() {
    let dir = folder("mistakes");
    // Not sound at all: every mistake has to be found without listening.
    for name in ["song.mp3", "two.mp3", "size=2.mp3", "visual=ring.mp3", "color=a.mp3", "-a.mp3", "a \"$b\".mp3"] {
        std::fs::write(dir.join(name), "not sound").unwrap();
    }
    let not_both = "Use either options such as --visual or settings such as visual=ring, not both.";
    let with = |line: &str| format!("{not_both} With settings: strumline {line}");
    for (args, says) in [
        (&["song.mp3", "ring"][..], "There is no file called ring. Did you mean visual=ring?".to_owned()),
        (&["ring", "song.mp3"], "There is no file called ring. Did you mean visual=ring?".into()),
        (&["song.mp3", "ember"], "There is no file called ember. Did you mean colour=ember?".into()),
        (&["song.mp3", "#ff5a3c"], "There is no file called #ff5a3c. Did you mean colour=#ff5a3c?".into()),
        (&["nothing.mp3"], "There is no file called nothing.mp3.".into()),
        (&["song.mp3", "sise=2"], "There is no setting called sise. Did you mean size?".into()),
        (&["song.mp3", "visul=ring"], "There is no setting called visul. Did you mean visual?".into()),
        (&["song.mp3", "color=ember"], "There is no setting called color. Did you mean colour?".into()),
        (&["size=2.mp3"], "size=2.mp3 cannot be read. Write a number from 0.1 to 4, for example size=1.2. If you mean the file, write ./size=2.mp3".into()),
        (&["color=a.mp3"], "There is no setting called color. Did you mean colour? If you mean the file, write ./color=a.mp3".into()),
        (
            &["visual=ring.mp3"],
            "There is no figure called ring.mp3. There are unfurl, curl, one-line, fern, circles, ring, auto. If you mean the file, write ./visual=ring.mp3".into(),
        ),
        (&["song.mp3", "visual="], "visual= has no value. Write for example visual=ring".into()),
        (&["song.mp3", "colour="], "colour= has no value. Write for example colour=ember".into()),
        (&["colour=ember", "--visual", "ring", "--", "-a.mp3"], with("\"./-a.mp3\" visual=ring colour=ember")),
        (&["song.mp3", "visual=rng"], "There is no figure called rng. Did you mean ring?".into()),
        (&["song.mp3", "visual=Ring"], "There is no figure called Ring. Did you mean ring?".into()),
        (&["song.mp3", "colour=embr"], "There is no palette called embr. Did you mean ember?".into()),
        // Also where the song's own value would win.
        (&["colour=embr", "song.mp3", "colour=ember"], "There is no palette called embr. Did you mean ember?".into()),
        (&["song.mp3", "lake"], "There is no file called lake. Did you mean scene=lake?".into()),
        (&["song.mp3", "scene="], "scene= has no value. Write for example scene=lake".into()),
        (&["song.mp3", "scene=lakes"], "There is no scene called lakes. Did you mean lake?".into()),
        (
            &["song.mp3", "scene=moon"],
            "There is no scene called moon. There are lake, forest, hall, rain-window, desert, star-chart, none.".into(),
        ),
        (&["song.mp3", "size=1.2"], "size needs a scene. For example: strumline \"song.mp3\" scene=lake size=1.2".into()),
        (&["song.mp3", "scene=none", "x=0.3"], "x needs a scene. For example: strumline \"song.mp3\" scene=lake x=0.3".into()),
        (&["song.mp3", "scene=lake", "size=5"], "size=5 cannot be used. Write a number from 0.1 to 4, for example size=1.2".into()),
        (&["song.mp3", "scene=lake", "x=2"], "x=2 cannot be used. Write a number from 0 to 1, for example x=0.5".into()),
        (&["song.mp3", "scene=lake", "size=.8"], "size=.8 cannot be read. Write a number from 0.1 to 4, for example size=1.2".into()),
        (&["song.mp3", "lihgt=1"], "There is no setting called lihgt. Did you mean light?".into()),
        (&["song.mp3", "light=0.5"], "light needs a scene. For example: strumline \"song.mp3\" scene=lake light=0.5".into()),
        (&["song.mp3", "haze=0"], "haze needs a scene. For example: strumline \"song.mp3\" scene=lake haze=0".into()),
        (&["song.mp3", "scene=lake", "light=0.2"], "light=0.2 cannot be used. Write a number from 0.3 to 2, for example light=0.6".into()),
        (&["song.mp3", "scene=lake", "haze=2.1"], "haze=2.1 cannot be used. Write a number from 0 to 2, for example haze=1.5".into()),
        (&["song.mp3", "glow=-1"], "glow=-1 cannot be read. Write a number from 0 to 1.5, for example glow=0.5".into()),
        (&["song.mp3", "glow=2"], "glow=2 cannot be used. Write a number from 0 to 1.5, for example glow=0.5".into()),
        (&["song.mp3", "glow="], "glow= cannot be read. Write a number from 0 to 1.5, for example glow=0.5".into()),
        // On black it can be used, and then listening is what fails.
        (&["song.mp3", "glow=0"], ALL_RIGHT.into()),
        (&["fps=24", "song.mp3"], "fps=24 cannot be used. Write fps=60 or fps=30".into()),
        (&["song.mp3", "fps=30"], "fps is for the whole video, so it goes before the song: strumline fps=30 \"song.mp3\"".into()),
        (
            &["song.mp3", "scene=lake", "height=1080", "width=1920", "visual=curl"],
            "width is for the whole video, so it goes before the song: strumline width=1920 height=1080 \"song.mp3\" visual=curl scene=lake".into(),
        ),
        (
            &["song.mp3", "scene=lake", "--visual", "curl", "size=2"],
            with("\"song.mp3\" visual=curl scene=lake size=2"),
        ),
        (&["fps=30", "song.mp3", "scene=lake", "--visual", "curl"], with("fps=30 \"song.mp3\" visual=curl scene=lake")),
        (&["width=1920", "song.mp3", "scene=lake"], "width and height go together. For example: width=1920 height=1080".into()),
        (
            &["width=1921", "height=1080", "song.mp3", "scene=lake"],
            "width=1921 cannot be used. Write an even number from 240 to 3840, for example width=1920".into(),
        ),
        (
            &["width=200", "height=200", "song.mp3", "scene=lake"],
            "width=200 cannot be used. Write an even number from 240 to 3840, for example width=1920".into(),
        ),
        (&["height=1080", "song.mp3"], "width and height go together. For example: width=1920 height=1080".into()),
        (&["fps=60", "song.mp3", "--draft"], "--draft is always 30 pictures a second. Leave out fps=60 or --draft.".into()),
        (&["song.mp3", "two.mp3"], ALL_RIGHT.into()),
        (&["song.mp3", "--visual", "ring", "colour=ember"], with("\"song.mp3\" visual=ring colour=ember")),
        (&["colour=rose", "song.mp3", "colour=ember", "--visual", "one-line"], with("\"song.mp3\" visual=one-line colour=ember")),
        (&["a \"$b\".mp3", "--visual", "ring", "colour=ember"], with(r#""a \"\$b\".mp3" visual=ring colour=ember"#)),
        (&["song.mp3", "--visual", "curl", "visual=ring"], not_both.into()),
        (&["song.mp3", "--colour", "120", "visual=ring"], not_both.into()),
        (&["song.mp3", "--colour", "0", "visual=ring"], not_both.into()),
        (&["song.mp3", "--from", "0:01", "visual=ring"], with("\"song.mp3\" visual=ring part=0:01-end")),
        (&["song.mp3", "--to", "0:05", "--visual", "ring", "colour=ember"], with("\"song.mp3\" visual=ring colour=ember part=0:00-0:05")),
        (&["song.mp3", "--strums-from", "two.mp3", "visual=ring"], with("\"song.mp3\" visual=ring strums=two.mp3")),
    ] {
        let (worked, _, said) = tool(&dir, args);
        assert!(!worked, "{args:?}");
        check_said(&said, &says, args);
    }
    assert_eq!(names(&dir).len(), 7, "{:?}", names(&dir));
}

#[test]
fn a_scene_can_be_played_in_a_window() {
    let dir = folder("scene-preview");
    // Not sound, so no window opens. It gets as far as a video does, which is listening to the song.
    std::fs::write(dir.join("song.mp3"), "not sound").unwrap();
    let video = tool(&dir, &["song.mp3", "scene=lake"]);
    assert!(!video.0);
    assert_eq!(tool(&dir, &["song.mp3", "scene=lake", "--preview"]), video);
}

#[test]
fn numbers_have_one_way_to_be_written() {
    for (text, value) in [("1", 1.0), ("1.20", 1.2), ("0.1", 0.1), ("04", 4.0), ("4", 4.0)] {
        assert_eq!(number("size", text).unwrap(), value, "{text}");
    }
    for wrong in ["", ".8", "8.", "+1", "-1", "1e3", "inf", "NaN", "1,2", " 1", "1.2.3", "0.09", "4.1", "１"] {
        assert!(number("size", wrong).is_err(), "{wrong}");
    }
    for (name, low, high) in [("light", 0.3, 2.0), ("haze", 0.0, 2.0), ("glow", 0.0, 1.5)] {
        for value in [low, 1.0, high] {
            assert_eq!(number(name, &value.to_string()).unwrap(), value, "{name}");
        }
        assert!(number(name, &(low - 0.1).to_string()).is_err() && number(name, &(high + 0.01).to_string()).is_err(), "{name}");
    }
    assert_eq!((number("x", "0").unwrap(), number("y", "1").unwrap()), (0.0, 1.0));
    assert_eq!((number("width", "240").unwrap(), number("height", "3840").unwrap()), (240.0, 3840.0));
    for wrong in ["241", "238", "3842", "1080.0"] {
        assert!(number("width", wrong).is_err(), "{wrong}");
    }
}

#[test]
fn scenes_and_stills_get_their_own_names() {
    let dir = folder("scenes");
    let times: Vec<f64> = (0..10).map(|i| 0.3 + i as f64 * 0.25).collect();
    encode_m4a(&plucks(&times, 3.0), RATE as u32, 1, &dir.join("song.m4a")).unwrap();
    let (worked, _, said) = tool(&dir, &["song.m4a", "--still", "9:00"]);
    assert!(!worked && said.contains("9:00 is not in the part that is used"), "{said}");
    assert!(!tool(&dir, &["song.m4a", "--still", "0:01", "--preview"]).0);
    good(&dir, &["song.m4a", "--still", "0:01,0:02.5"]);
    // Times count from the start of the song.
    good(&dir, &["song.m4a", "--from", "0:01", "--still", "0:02"]);
    // The usual size needs no name, a wide one never replaces it.
    good(&dir, &["width=1080", "height=1920", "song.m4a", "--still", "0:01"]);
    good(&dir, &["width=1920", "height=1080", "song.m4a", "--still", "0:01"]);
    good(&dir, &["width=250", "height=250", "song.m4a", "visual=fern", "glow=1", "--still", "0:01", "--draft"]);
    good(&dir, &["song.m4a", "visual=fern", "glow=0.50", "--still", "0:01", "--draft"]);
    assert_eq!(
        ending(&dir, ".png"),
        [
            "song-0m01-end-ring-0m02.png",
            "song-fern-250x250-draft-0m01.png",
            "song-fern-glow0.5-draft-0m01.png",
            "song-ring-0m01.png",
            "song-ring-0m02.500.png",
            "song-ring-1920x1080-0m01.png"
        ]
    );
    let size = |name: &str| {
        let reader = png::Decoder::new(std::io::BufReader::new(std::fs::File::open(dir.join(name)).unwrap())).read_info().unwrap();
        (reader.info().width, reader.info().height)
    };
    assert_eq!((size("song-ring-1920x1080-0m01.png"), size("song-fern-250x250-draft-0m01.png")), ((1920, 1080), (124, 124)));
    if gpu().is_none() {
        return;
    }
    std::thread::scope(|scope| {
        for args in [
            &["width=1920", "height=1080", "song.m4a", "scene=lake", "--still", "0:01"][..],
            &[
                "width=480",
                "height=270",
                "song.m4a",
                "scene=star-chart",
                "colour=ember",
                "haze=2",
                "x=0.30",
                "light=0.5",
                "size=1.2",
                "--still",
                "0:01",
            ],
            &["song.m4a", "scene=star-chart", "--draft"],
            &["width=480", "height=270", "fps=30", "song.m4a", "scene=star-chart", "size=1"],
        ] {
            scope.spawn(|| good(&dir, args));
        }
    });
    assert_eq!(ending(&dir, ".mp4"), ["song-ring-star-chart-480x270-30fps.mp4", "song-ring-star-chart-draft.mp4"]);
    let all = ending(&dir, ".png");
    assert!(all.contains(&"song-ring-lake-0m01.png".into()), "{all:?}");
    assert!(all.contains(&"song-ring-ember-star-chart-size1.2-x0.3-light0.5-haze2-480x270-0m01.png".into()), "{all:?}");
    assert_eq!((size("song-ring-0m01.png"), size("song-ring-lake-0m01.png")), ((1080, 1920), (1920, 1080)));
}

#[test]
fn every_colour_gets_its_own_video() {
    let dir = folder("colours");
    let times: Vec<f64> = (0..30).map(|i| 0.3 + i as f64 * 0.25).collect();
    let song = "my song é.m4a";
    encode_m4a(&plucks(&times, 8.0), RATE as u32, 1, &dir.join(song)).unwrap();
    for args in
        [&[song, "--draft", "colour=ember"][..], &["colour=ember", song, "colour=#2f9dff", "--draft"], &[song, "colour=auto", "--draft"]]
    {
        good(&dir, args);
    }
    assert_eq!(videos(&dir), ["my song é-ring-2f9dff-draft.mp4", "my song é-ring-draft.mp4", "my song é-ring-ember-draft.mp4"]);
    // The older options work as before.
    good(&dir, &[song, "--visual", "circles", "--colour", "-120", "--from", "0:01", "--draft"]);
    assert_eq!(videos(&dir).len(), 4);
    assert_eq!(videos(&dir)[0], "my song é-0m01-end-circles-colour-120-draft.mp4");
}

#[test]
fn a_join_is_from_1_to_20_seconds() {
    for (text, value) in [("1", 1.0), ("4", 4.0), ("2.5", 2.5), ("10", 10.0)] {
        assert_eq!(number("join", text).unwrap(), value, "{text}");
    }
    let write = "Write a number from 1 to 20, for example join=4";
    let said = |value: &str| number("join", value).unwrap_err().to_string();
    assert_eq!(said("0.9"), format!("join=0.9 cannot be used. {write}"));
    assert_eq!(said("20.1"), format!("join=20.1 cannot be used. {write}"));
    assert_eq!(said("4s"), format!("join=4s cannot be read. {write}"));
}

#[test]
fn a_part_has_one_way_to_be_written() {
    for (text, from, to) in [
        ("0:00-end", 0.0, None),
        ("0:20-2:40", 20.0, Some(160.0)),
        ("0:00-0:00.001", 0.0, Some(0.001)),
        ("1:05.5-end", 65.5, None),
        ("59:59-1:00:00", 3599.0, Some(3600.0)),
        ("1:02:03.25-10:00:00", 3723.25, Some(36000.0)),
    ] {
        assert_eq!(part(text).unwrap(), Part { from, to }, "{text}");
    }
    let said = |value: &str| part(value).unwrap_err().to_string();
    assert_eq!(said(""), "part= has no value. Write for example part=0:20-2:40");
    for wrong in [
        "20-160",
        "0:20",
        "1:5-2:00",
        "0:61-end",
        "end-end",
        "0:20 - 1:00",
        "0:20-",
        "-1:00",
        "0:20-End",
        "0:20-1:00-2:00",
        "0:20.-end",
        "0:.5-end",
        "+0:20-end",
        "0:020-end",
        "1:2:00-end",
        "1:60:00-end",
        "1:00:00:00-end",
    ] {
        assert_eq!(
            said(wrong),
            format!(
                "part={wrong} cannot be read. Write the start and the end as m:ss or h:mm:ss, joined with -, for example part=0:20-2:40 or part=0:20-end"
            ),
        );
    }
    for wrong in ["2:00-1:00", "1:00-1:00", "0:00-0:00"] {
        assert_eq!(said(wrong), format!("part={wrong} cannot be used. The end has to be later than the start, for example part=0:20-2:40"));
    }
    // Readable, but there is a shorter way to write it.
    for (wrong, right) in [
        ("00:20-end", "0:20-end"),
        ("0:20-05:00.5", "0:20-5:00.5"),
        ("75:00-end", "1:15:00-end"),
        ("0:00:20-end", "0:20-end"),
        ("0:20-01:00:00", "0:20-1:00:00"),
    ] {
        assert_eq!(said(wrong), format!("part={wrong} cannot be used. Write part={right}"));
    }
}

#[test]
fn new_settings_are_checked_before_anything_is_drawn() {
    let dir = folder("settings");
    for name in ["song.mp3", "two.mp3", "my track.mp3", "old.mp4", "song.mp4"] {
        std::fs::write(dir.join(name), "not sound").unwrap();
    }
    std::fs::create_dir(dir.join("folder.mp4")).unwrap();
    let not_both = "Use either options such as --visual or settings such as visual=ring, not both.";
    let with = |line: &str| format!("{not_both} With settings: strumline {line}");
    let first = "join is the change into a song, and nothing comes before the first one. Put it after a later song, or before all songs.";
    let alone = "join is the change into a song, and one song has nothing to join. Leave out join=4";
    let some = "Some songs have a scene and others have none. Give every song a scene, or put scene= before the first song.";
    let there = |name: &str| format!("{name} is already there. Add --force to replace it, or choose another name.");
    let is_song =
        |name: &str| format!("out={name} cannot be used, because it is one of the songs. Choose another name, such as out=video.mp4");
    let no_track =
        |name: &str| format!("There is no file called {name}. Write strums= with a separate track of the same song, or leave it out.");
    let whole = |name: &str| format!("{name} is for the whole video, so it goes before the first song.");
    let older = "Options such as --visual are for one song. With several songs, write settings such as visual=ring after a song.";
    for (args, says) in [
        (
            &["song.mp3", "zzzz=1"][..],
            "There is no setting called zzzz. There are visual, colour, scene, size, x, y, light, haze, glow, join, part, strums, title, filename, fps, width, height, hdr, out.".to_owned(),
        ),
        (&["join=4", "song.mp3"], alone.into()),
        (&["song.mp3", "join=4"], alone.into()),
        (&["song.mp3", "join=4", "two.mp3"], first.into()),
        (&["join=1", "song.mp3", "join=4", "two.mp3"], first.into()),
        (&["song.mp3", "two.mp3", "join=1"], ALL_RIGHT.into()),
        (&["song.mp3", "two.mp3", "join=20"], ALL_RIGHT.into()),
        (&["join=4", "song.mp3", "two.mp3"], ALL_RIGHT.into()),
        (&["song.mp3", "two.mp3", "join=21"], "join=21 cannot be used. Write a number from 1 to 20, for example join=4".into()),
        (&["song.mp3", "part=2:00-1:00"], "part=2:00-1:00 cannot be used. The end has to be later than the start, for example part=0:20-2:40".into()),
        (&["song.mp3", "strums=gone.mp3"], no_track("gone.mp3")),
        (&["song.mp3", "strums=folder.mp4"], no_track("folder.mp4")),
        (&["song.mp3", "two.mp3", "strums=gone.mp3"], no_track("gone.mp3")),
        (&["out=a.mov", "song.mp3"], "out=a.mov cannot be used. Write the name of a video that ends in .mp4, for example out=video.mp4".into()),
        (&["out=a.MP4", "song.mp3"], "out=a.MP4 cannot be used. Write the name of a video that ends in .mp4, for example out=video.mp4".into()),
        (&["out=.mp4", "song.mp3"], "out=.mp4 cannot be used. Write the name of a video that ends in .mp4, for example out=video.mp4".into()),
        (&["out=no/a.mp4", "song.mp3"], "out=no/a.mp4 cannot be used. There is no folder called no. Make it first, or choose another name.".into()),
        (&["out=folder.mp4", "--force", "song.mp3"], "out=folder.mp4 cannot be used, because it is a folder. Choose another name, such as out=video.mp4".into()),
        (&["out=old.mp4", "song.mp3"], there("old.mp4")),
        (&["out=old.mp4", "song.mp3", "two.mp3"], there(&std::path::absolute(dir.join("old.mp4")).unwrap().display().to_string())),
        (&["out=old.mp4", "--force", "song.mp3", "two.mp3"], ALL_RIGHT.into()),
        (&["out=song.mp4", "--force", "song.mp4"], is_song("song.mp4")),
        (&["out=./song.mp4", "song.mp3", "song.mp4"], is_song("./song.mp4")),
        (
            &["out=old.mp4", "--force", "song.mp3", "strums=old.mp4"],
            "out=old.mp4 cannot be used, because it is a strums track. Choose another name, such as out=video.mp4".into(),
        ),
        (&["song.mp3", "out=a.mp4"], "out is for the whole video, so it goes before the song: strumline out=a.mp4 \"song.mp3\"".into()),
        (
            &["song.mp3", "out=my video.mp4", "part=0:01-end", "strums=my track.mp3"],
            "out is for the whole video, so it goes before the song: strumline out=\"my video.mp4\" \"song.mp3\" part=0:01-end strums=\"my track.mp3\"".into(),
        ),
        (&["song.mp3", "fps=30", "two.mp3"], whole("fps")),
        (&["song.mp3", "two.mp3", "out=a.mp4"], whole("out")),
        (&["song.mp3", "scene=lake", "two.mp3"], some.into()),
        // Also when a setting of the song without one needs a scene.
        (&["song.mp3", "scene=lake", "two.mp3", "size=2"], some.into()),
        (&["scene=lake", "song.mp3", "two.mp3", "scene=hall"], ALL_RIGHT.into()),
        (&["scene=lake", "song.mp3", "two.mp3", "scene=none"], some.into()),
        (&["scene=lake", "song.mp3", "two.mp3", "scene=lake"], ALL_RIGHT.into()),
        (&["song.mp3", "scene=none", "two.mp3"], ALL_RIGHT.into()),
        (&["song.mp3", "two.mp3", "size=2"], "size needs a scene. For example, write scene=lake before the first song.".into()),
        (&["x=0.5", "song.mp3", "two.mp3"], "x needs a scene. For example, write scene=lake before the first song.".into()),
        (&["song.mp3", "two.mp3", "--preview"], "--preview is for one song. Leave it out, or give one song.".into()),
        (&["song.mp3", "two.mp3", "--still", "0:01"], "--still is for one song. Leave it out, or give one song.".into()),
        (&["song.mp3", "two.mp3", "--visual", "ring"], older.into()),
        (&["song.mp3", "two.mp3", "--colour", "90"], older.into()),
        (&["song.mp3", "two.mp3", "--from", "0:01"], older.into()),
        (&["song.mp3", "two.mp3", "--to", "0:01"], older.into()),
        (&["song.mp3", "two.mp3", "--strums-from", "song.mp3"], older.into()),
        (&["song.mp3", "nothing.mp3"], "There is no file called nothing.mp3.".into()),
        (&["song.mp3", "--from", "1:05.3", "--to", "62:03", "scene=lake"], with("\"song.mp3\" scene=lake part=1:05.3-1:02:03")),
        (&["song.mp3", "--from", "0:01", "part=0:02-end"], not_both.into()),
        (&["song.mp3", "--strums-from", "two.mp3", "strums=two.mp3"], not_both.into()),
        (&["song.mp3", "--from", "0:05", "--to", "0:01", "visual=ring"], not_both.into()),
        (&["song.mp3", "--from", "0:01", "--colour", "9", "visual=ring"], not_both.into()),
    ] {
        let (worked, _, said) = tool(&dir, args);
        assert!(!worked, "{args:?}");
        check_said(&said, &says, args);
    }
    assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 6);
    assert_eq!(std::fs::read(dir.join("old.mp4")).unwrap(), b"not sound");
}

#[test]
fn part_and_strums_do_what_the_options_do() {
    let dir = folder("parts-as-settings");
    let times: Vec<f64> = (0..22).map(|i| 0.3 + i as f64 * 0.25).collect();
    for name in ["song.m4a", "lead.m4a"] {
        encode_m4a(&plucks(&times, 6.0), RATE as u32, 1, &dir.join(name)).unwrap();
    }
    let name = "song-0m01-0m05+lead-ring-0m02.png";
    let read = || std::fs::read(dir.join(name)).unwrap();
    good(&dir, &["song.m4a", "--from", "0:01", "--to", "0:05", "--strums-from", "lead.m4a", "--still", "0:02"]);
    let by_options = read();
    std::fs::remove_file(dir.join(name)).unwrap();
    good(&dir, &["song.m4a", "part=0:01-0:05", "strums=lead.m4a", "--still", "0:02"]);
    assert!(read() == by_options, "the pictures differ");
    // Every normal value can be written out, and changes no name.
    good(&dir, &["out=", "song.m4a", "part=0:00-end", "strums=", "visual=auto", "colour=auto", "--still", "0:02"]);
    assert!(dir.join("song-ring-0m02.png").exists());
    // `out` names the video, and only --force replaces one.
    std::fs::create_dir(dir.join("made")).unwrap();
    let args = ["out=made/my video.mp4", "song.m4a", "--draft"];
    good(&dir, &args);
    assert_eq!(videos(&dir.join("made")), ["my video.mp4"]);
    assert!(videos(&dir).is_empty());
    assert!(!tool(&dir, &args).0);
    good(&dir, &["out=made/my video.mp4", "song.m4a", "--draft", "--force"]);
    // Without `out`, one song replaces its video.
    good(&dir, &["song.m4a", "--draft"]);
    good(&dir, &["song.m4a", "--draft"]);
    assert_eq!(videos(&dir), ["song-ring-draft.mp4"]);
}
