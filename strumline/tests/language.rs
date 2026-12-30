mod common;
use common::{RATE, folder, plucks};
use std::ffi::{OsStr, OsString};
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use strumline::audio::encode_m4a;
use strumline::language::{Colour, Group, Item, arrange, colour, item, nearest};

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
        (&["song.mp3", "sise=2"], "There is no setting called sise. There are visual, colour.".into()),
        (&["song.mp3", "visul=ring"], "There is no setting called visul. Did you mean visual?".into()),
        (&["song.mp3", "color=ember"], "There is no setting called color. Did you mean colour?".into()),
        (&["size=2.mp3"], "There is no setting called size. There are visual, colour. If you mean the file, write ./size=2.mp3".into()),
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
