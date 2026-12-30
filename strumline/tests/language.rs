mod common;
use common::{RATE, folder, plucks};
use std::ffi::{OsStr, OsString};
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use strumline::audio::encode_m4a;
use strumline::language::{Colour, Group, Item, arrange, colour, item, nearest, number};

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

/// Runs the tool in a folder. Gives whether it worked, and what it said.
fn tool(dir: &Path, args: &[&str]) -> (bool, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_strumline")).current_dir(dir).args(args).output().unwrap();
    (out.status.success(), String::from_utf8(out.stderr).unwrap().trim().to_owned())
}

fn videos(dir: &Path) -> Vec<String> {
    let mut all: Vec<_> = std::fs::read_dir(dir).unwrap().map(|f| f.unwrap().file_name().into_string().unwrap()).collect();
    all.retain(|f| f.ends_with(".mp4"));
    all.sort();
    all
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
        (&["song.mp3", "two.mp3"], "Playlists are not ready yet. Give one song.".into()),
        (&["song.mp3", "--visual", "ring", "colour=ember"], with("\"song.mp3\" visual=ring colour=ember")),
        (&["colour=rose", "song.mp3", "colour=ember", "--visual", "one-line"], with("\"song.mp3\" visual=one-line colour=ember")),
        (&["a \"$b\".mp3", "--visual", "ring", "colour=ember"], with(r#""a \"\$b\".mp3" visual=ring colour=ember"#)),
        (&["song.mp3", "--visual", "curl", "visual=ring"], not_both.into()),
        (&["song.mp3", "--colour", "120", "visual=ring"], not_both.into()),
        (&["song.mp3", "--colour", "0", "visual=ring"], not_both.into()),
        (&["song.mp3", "--from", "0:01", "visual=ring"], not_both.into()),
        (&["song.mp3", "--to", "0:05", "--visual", "ring", "colour=ember"], not_both.into()),
        (&["song.mp3", "--strums-from", "two.mp3", "visual=ring"], not_both.into()),
    ] {
        let (worked, said) = tool(&dir, args);
        assert!(!worked, "{args:?}");
        assert_eq!(said, format!("Error: {says}"), "{args:?}");
    }
    let mut left: Vec<_> = std::fs::read_dir(&dir).unwrap().map(|f| f.unwrap().file_name()).collect();
    left.sort();
    assert_eq!(left.len(), 7, "{left:?}");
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
    let good = |args: &[&str]| {
        let (worked, said) = tool(&dir, args);
        assert!(worked, "{args:?}: {said}");
    };
    let files = |ending: &str| {
        let mut all: Vec<_> = std::fs::read_dir(&dir).unwrap().map(|f| f.unwrap().file_name().into_string().unwrap()).collect();
        all.retain(|f| f.ends_with(ending));
        all.sort();
        all
    };
    let (worked, said) = tool(&dir, &["song.m4a", "--still", "9:00"]);
    assert!(!worked && said.contains("9:00 is not in the part that is used"), "{said}");
    assert!(!tool(&dir, &["song.m4a", "--still", "0:01", "--preview"]).0);
    good(&["song.m4a", "--still", "0:01,0:02.5"]);
    // Times count from the start of the song.
    good(&["song.m4a", "--from", "0:01", "--still", "0:02"]);
    // The usual size needs no name, a wide one never replaces it.
    good(&["width=1080", "height=1920", "song.m4a", "--still", "0:01"]);
    good(&["width=1920", "height=1080", "song.m4a", "--still", "0:01"]);
    good(&["width=250", "height=250", "song.m4a", "visual=fern", "--still", "0:01", "--draft"]);
    assert_eq!(
        files(".png"),
        [
            "song-0m01-end-ring-0m02.png",
            "song-fern-250x250-draft-0m01.png",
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
    if strumline::stage::gpu::Gpu::new().is_err() {
        return;
    }
    std::thread::scope(|scope| {
        for args in [
            &["width=1920", "height=1080", "song.m4a", "scene=lake", "--still", "0:01"][..],
            &["width=480", "height=270", "song.m4a", "scene=star-chart", "colour=ember", "x=0.30", "size=1.2", "--still", "0:01"],
            &["song.m4a", "scene=star-chart", "--draft"],
            &["width=480", "height=270", "fps=30", "song.m4a", "scene=star-chart", "size=1"],
        ] {
            scope.spawn(|| good(args));
        }
    });
    assert_eq!(files(".mp4"), ["song-ring-star-chart-480x270-30fps.mp4", "song-ring-star-chart-draft.mp4"]);
    let all = files(".png");
    assert!(all.contains(&"song-ring-lake-0m01.png".into()), "{all:?}");
    assert!(all.contains(&"song-ring-ember-star-chart-size1.2-x0.3-480x270-0m01.png".into()), "{all:?}");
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
        let (worked, said) = tool(&dir, args);
        assert!(worked, "{args:?}: {said}");
    }
    assert_eq!(videos(&dir), ["my song é-ring-2f9dff-draft.mp4", "my song é-ring-draft.mp4", "my song é-ring-ember-draft.mp4"]);
    // The older options work as before.
    let (worked, said) = tool(&dir, &[song, "--visual", "circles", "--colour", "-120", "--from", "0:01", "--draft"]);
    assert!(worked, "{said}");
    assert_eq!(videos(&dir).len(), 4);
    assert_eq!(videos(&dir)[0], "my song é-0m01-end-circles-colour-120-draft.mp4");
}
