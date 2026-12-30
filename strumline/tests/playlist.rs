use std::ffi::{OsStr, OsString};
use std::os::unix::ffi::OsStringExt;
use std::path::PathBuf;
use strumline::language::{Group, Item, item};
use strumline::playlist::{Playlist, disagreement, split};

type Arranged = (Group, Vec<(PathBuf, Group)>);

fn group(all: &[(&str, &str)]) -> Group {
    all.iter().map(|(name, value)| (name.to_string(), value.to_string())).collect()
}

fn song(file: &str, settings: &[(&str, &str)]) -> (PathBuf, Group) {
    (file.into(), group(settings))
}

fn setting(name: &str, value: &str) -> Item {
    Item::Setting(name.into(), value.into())
}

fn file(name: &str) -> Item {
    Item::File(name.into())
}

fn arranged(list: &Playlist) -> Arranged {
    (list.all().clone(), list.songs().to_vec())
}

fn refusal(text: &str) -> String {
    match Playlist::read(text) {
        Ok(_) => panic!("read: {text:?}"),
        Err(error) => error.to_string(),
    }
}

#[test]
fn the_example_in_the_design_is_read() {
    let text = r##"scene=lake  join=6  filename=on

"Midnight Ferry.wav"      visual=ring  colour=ember      size=1.2
"Balcony Rain Lull.wav"   visual=fern  colour=moonlight  part=0:20-2:40  light=0.8
"Aisle of Yesterday.wav"  visual=curl  colour=#ff5a3c+#ffc9a8  scene=forest
"##;
    let list = Playlist::read(text).unwrap();
    assert_eq!(list.all(), &group(&[("scene", "lake"), ("join", "6"), ("filename", "on")]));
    assert_eq!(
        list.songs(),
        [
            song("Midnight Ferry.wav", &[("visual", "ring"), ("colour", "ember"), ("size", "1.2")]),
            song("Balcony Rain Lull.wav", &[("visual", "fern"), ("colour", "moonlight"), ("part", "0:20-2:40"), ("light", "0.8")]),
            song("Aisle of Yesterday.wav", &[("visual", "curl"), ("colour", "#ff5a3c+#ffc9a8"), ("scene", "forest")]),
        ]
    );
    assert_eq!(list.text(), text);
}

#[test]
fn quotes_go_round_a_whole_name_or_value() {
    let read = |line: &str| split(line).unwrap();
    let refused = |line: &str| split(line).unwrap_err().to_string();

    assert_eq!(read(r#""my song.wav" title="Porch Light""#), [file("my song.wav"), setting("title", "Porch Light")]);
    assert_eq!(read("\"a\tb\" title=\"\""), [file("a\tb"), setting("title", "")]);
    assert!(refused(r#""my song.wav"#).contains("closing quote"));
    assert!(refused(r#"title="Porch"#).contains("closing quote"));
    assert!(refused(r#"title="ends\""#).contains("closing quote"));

    assert_eq!(read(r#""say \"hi\".wav" title="a\\b""#), [file(r#"say "hi".wav"#), setting("title", r"a\b")]);
    for other in [r#""a\b.wav""#, r#"title="a\n""#, r#""a\"#] {
        assert!(refused(other).contains(r"\\"), "{other}");
    }

    assert_eq!(read("\"a.wav\"\tx=\"1\" "), [file("a.wav"), setting("x", "1")]);
    for glued in [r#""a.wav"x=1"#, r#"title="a"b"#, r#""a""b""#] {
        assert!(refused(glued).contains("space"), "{glued}");
    }

    let inside = [file(r#"a"b"c.wav"#), setting("title", r#"a"b""#), file(r#"Size="x""#)];
    assert_eq!(read(r#"a"b"c.wav title=a"b" Size="x""#), inside);
    assert_eq!(read(r#"a\b.wav title=a\"b"#), [file(r"a\b.wav"), setting("title", r#"a\"b"#)]);

    let whole = refused(r#""size=2""#);
    assert!(whole.contains("write size=2 ") && whole.contains(r#""./size=2""#), "{whole}");
    let spaced = refused(r#""title=Porch Light""#);
    assert!(spaced.contains(r#"title="Porch Light""#), "{spaced}");
    assert_eq!(read(r#""./size=2""#), [file("./size=2")]);
}

#[test]
fn a_line_is_split_at_spaces_and_tabs() {
    assert_eq!(split(" \ta.wav\t\t x=#1  \r\n").unwrap(), [file("a.wav"), setting("x", "#1")]);
    assert_eq!(split("# a \"note").unwrap(), []);
    assert_eq!(split("").unwrap(), []);
    assert_eq!(split(" #1.wav").unwrap(), [file("#1.wav")]);
}

#[test]
fn each_line_is_one_song() {
    let list = Playlist::read("\u{feff}# note\r\na=1\r\n\r\nb=2\r\none.wav x=1\r\n# note\r\n\r\none.wav\r\n").unwrap();
    assert_eq!(list.all(), &group(&[("a", "1"), ("b", "2")]));
    assert_eq!(list.songs(), [song("one.wav", &[("x", "1")]), song("one.wav", &[])]);
    assert_eq!(Playlist::read("\u{feff}a=1\none.wav").unwrap().all(), &group(&[("a", "1")]));

    for (text, line, says) in [
        ("one.wav\ncolour=ember\n", "Line 2", "colour=ember"),
        ("one.wav\n\n# note\n x=1 two.wav\n", "Line 4", "x=1"),
        ("one.wav two.wav\n", "Line 1", "own line"),
        ("a=1\none.wav x=1 two.wav\n", "Line 2", "own line"),
        ("a=1\nb=2 one.wav\n", "Line 2", "file first"),
        ("a=1 a=1\none.wav\n", "Line 1", "a is given twice for all songs"),
        ("a=1\nb=1\na=2\none.wav\n", "Line 3", "a is given twice for all songs"),
        ("one.wav\ntwo.wav x=1 x=2\n", "Line 2", "x is given twice for two.wav"),
        ("one.wav\n\"two.wav\n", "Line 2", "closing quote"),
        ("\n\"a=1\"\n", "Line 2", "./a=1"),
    ] {
        let error = refusal(text);
        assert!(error.starts_with(&format!("{line}: ")) && error.contains(says), "{text:?}: {error}");
    }
    for none in ["", "# one.wav\n\n", "a=1\n"] {
        assert!(refusal(none).contains("no songs"), "{none:?}");
    }
}

#[test]
fn a_new_playlist_is_written_in_columns() {
    let all = group(&[("zoom", "1"), ("colour", "auto"), ("alpha", ""), ("visual", "ring")]);
    let songs = [
        song("one.wav", &[("colour", "ember"), ("title", "Porch Light")]),
        song("é b.wav", &[("visual", "fern"), ("colour", "#ff5a3c")]),
        song("#1.wav", &[]),
        song("size=2.wav", &[("title", "\"q\"")]),
        song("\"q\".wav", &[("title", r#"a"b\"#)]),
    ];
    let text = Playlist::new(&all, &songs).unwrap().text();
    let expected = [
        r#"visual=ring  colour=auto  alpha=""  zoom=1"#,
        "",
        r#"one.wav                    colour=ember    title="Porch Light""#,
        r#""é b.wav"     visual=fern  colour=#ff5a3c"#,
        r##""#1.wav""##,
        r#"./size=2.wav                               title="\"q\"""#,
        r#""\"q\".wav"                                title=a"b\"#,
        "",
    ];
    assert_eq!(text, expected.join("\n"));
    assert_eq!(Playlist::new(&Group::new(), &[song("a.wav", &[])]).unwrap().text(), "a.wav\n");
    let marked = Playlist::new(&Group::new(), &[song("\u{feff}a.wav", &[])]).unwrap();
    assert_eq!(marked.songs(), [song("\u{feff}a.wav", &[])]);
    let odd = Playlist::new(&Group::new(), &[song("a\u{a0}", &[])]).unwrap();
    assert_eq!(odd.songs(), [song("a\u{a0}", &[])]);
}

#[test]
fn what_cannot_be_written_is_refused_by_name() {
    let refused = |all: &Group, songs: &[(PathBuf, Group)]| match Playlist::new(all, songs) {
        Ok(list) => panic!("written: {:?}", list.text()),
        Err(error) => error.to_string(),
    };
    let none = Group::new();
    for broken in ["two\nlines.wav", "two\rlines.wav"] {
        let error = refused(&none, &[song(broken, &[])]);
        assert!(error.contains("lines.wav") && error.contains("line break"), "{error}");
    }
    let error = refused(&none, &[song("a.wav", &[("title", "a\nb")])]);
    assert!(error.contains("title") && error.contains("a.wav"), "{error}");
    let error = refused(&group(&[("title", "a\rb")]), &[song("a.wav", &[])]);
    assert!(error.contains("title") && error.contains("all songs"), "{error}");
    let odd = PathBuf::from(OsString::from_vec(b"odd\xff.wav".to_vec()));
    let error = refused(&none, &[(odd, Group::new())]);
    assert!(error.contains("odd") && error.contains("Rename"), "{error}");
    assert!(refused(&none, &[]).contains("no songs"));
}

#[test]
fn notes_and_spacing_stay() {
    let text = "\u{feff}# mine\r\n  join=6\t\r\n\r\none.wav\tx=1   \r\n# between \"them\r\n  \"two words.wav\"  \r\nlast.wav ";
    let mut list = Playlist::read(text).unwrap();
    assert_eq!(list.text(), text);
    list.fill(0, "visual", "ring");
    list.fill(1, "colour", "ember");
    list.fill(1, "title", "Porch Light");
    list.fill(2, "visual", "fern");
    let filled = "\u{feff}# mine\r\n  join=6\t\r\n\r\none.wav\tx=1 visual=ring   \r\n# between \"them\r\n  \"two words.wav\" colour=ember title=\"Porch Light\"  \r\nlast.wav visual=fern ";
    assert_eq!(list.text(), filled);
    assert_eq!(arranged(&list), arranged(&Playlist::read(filled).unwrap()));

    let mut marked = Playlist::read("\u{feff}one.wav").unwrap();
    marked.fill(0, "x", "1");
    assert_eq!(marked.text(), "\u{feff}one.wav x=1");
}

#[test]
fn auto_is_replaced_in_place() {
    let mut list = Playlist::read("one.wav  colour=auto\tx=1 \ntwo.wav visual=\"auto\"\n").unwrap();
    list.fill(0, "colour", "ember");
    list.fill(1, "visual", "ring");
    assert_eq!(list.text(), "one.wav  colour=ember\tx=1 \ntwo.wav visual=ring\n");
    assert_eq!(list.songs(), [song("one.wav", &[("colour", "ember"), ("x", "1")]), song("two.wav", &[("visual", "ring")])]);
}

#[test]
fn a_value_already_there_stays() {
    let text = "colour=moonlight\none.wav  colour=ember\ntwo.wav\n";
    let mut list = Playlist::read(text).unwrap();
    list.fill(0, "colour", "moonlight");
    assert_eq!(list.text(), text);
    assert_eq!(list.songs()[0], song("one.wav", &[("colour", "ember")]));
    // A value for all songs is not the song's own.
    list.fill(1, "colour", "ember");
    assert_eq!(list.text(), "colour=moonlight\none.wav  colour=ember\ntwo.wav colour=ember\n");
}

/// Xorshift with a fixed seed.
struct Random(u64);

impl Random {
    fn below(&mut self, most: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % most as u64) as usize
    }

    fn of<'a>(&mut self, all: &[&'a str]) -> &'a str {
        all[self.below(all.len())]
    }

    fn text(&mut self) -> String {
        let parts = ["a", "b", "z", "A", ".", " ", "\t", "\"", "\\", "#", "=", "é", "./", "auto"];
        (0..self.below(8)).map(|_| self.of(&parts)).collect()
    }

    fn group(&mut self) -> Group {
        let names = ["visual", "colour", "title", "join", "size", "a"];
        (0..self.below(4)).map(|_| (self.of(&names).to_string(), self.text())).collect()
    }
}

/// The files as text, because paths that differ only in `./` or `//` can be equal.
fn written(songs: &[(PathBuf, Group)]) -> Vec<(&OsStr, &Group)> {
    songs.iter().map(|(file, group)| (file.as_os_str(), group)).collect()
}

#[test]
fn a_playlist_written_and_read_means_the_same() {
    let mut random = Random(0x9e3779b97f4a7c15);
    for _ in 0..5000 {
        let all = random.group();
        let songs: Vec<(PathBuf, Group)> = (0..1 + random.below(4)).map(|_| (random.text().into(), random.group())).collect();
        let text = Playlist::new(&all, &songs).unwrap().text();
        let mut list = Playlist::read(&text).unwrap();
        let mut model: Vec<(PathBuf, Group)> = songs.clone();
        for (file, _) in &mut model {
            if matches!(item(file.as_os_str()).unwrap(), Item::Setting(..)) {
                *file = PathBuf::from(format!("./{}", file.display()));
            }
        }
        let same = |list: &Playlist, model: &[(PathBuf, Group)]| {
            assert_eq!(list.all(), &all, "{text:?}");
            assert_eq!(written(list.songs()), written(model), "{:?}", list.text());
        };
        same(&list, &model);
        for _ in 0..random.below(6) {
            let (at, name, value) = (random.below(model.len()), random.of(&["visual", "colour", "title"]), random.text());
            list.fill(at, name, &value);
            if model[at].1.get(name).is_none_or(|v| v == "auto") {
                model[at].1.insert(name.into(), value);
            }
        }
        same(&list, &model);
        same(&Playlist::read(&list.text()).unwrap(), &model);
    }
}

#[test]
fn what_the_command_leaves_open_is_no_disagreement() {
    let kept: Arranged = (
        group(&[("scene", "lake"), ("colour", "ember")]),
        vec![song("/a.wav", &[("visual", "ring"), ("size", "2")]), song("/b.wav", &[("colour", "moonlight")])],
    );
    let agrees = |all: &[(&str, &str)], songs: &[(PathBuf, Group)]| {
        assert_eq!(disagreement(&(group(all), songs.to_vec()), &kept), None, "{all:?} {songs:?}");
    };
    let plain = [song("/a.wav", &[]), song("/b.wav", &[])];
    agrees(&[], &plain);
    agrees(&[("colour", "auto"), ("visual", "auto")], &plain);
    agrees(&[("scene", "lake")], &plain);
    // The same meaning, said for one song or for all.
    agrees(&[], &[song("/a.wav", &[("colour", "ember"), ("size", "2")]), song("/b.wav", &[("colour", "moonlight")])]);
    // The song's own value wins over the command's value for all songs.
    agrees(&[("colour", "ember")], &[song("/a.wav", &[]), song("/b.wav", &[("colour", "moonlight")])]);
    agrees(&[("colour", "nothing")], &[song("/a.wav", &[("colour", "auto")]), song("/b.wav", &[("colour", "auto")])]);
}

#[test]
fn each_disagreement_is_named() {
    let kept: Arranged = (group(&[("colour", "ember")]), vec![song("/a.wav", &[]), song("/b.wav", &[("size", "2")])]);
    let differs = |all: &[(&str, &str)], songs: &[(PathBuf, Group)], says: &[&str]| {
        let answer = disagreement(&(group(all), songs.to_vec()), &kept).expect("they differ");
        for word in says {
            assert!(answer.contains(word), "{word}: {answer}");
        }
    };
    let (a, b) = (song("/a.wav", &[]), song("/b.wav", &[]));
    differs(&[("colour", "moonlight")], &[a.clone(), b.clone()], &["/a.wav", "colour=moonlight", "colour=ember"]);
    differs(&[], &[a.clone(), song("/b.wav", &[("size", "1")])], &["/b.wav", "size=1", "size=2"]);
    differs(&[("size", "2")], &[a.clone(), b.clone()], &["/a.wav", "size=2", "no size"]);
    differs(&[("size", "2.0")], &[song("/a.wav", &[("size", "auto")]), b.clone()], &["/b.wav", "size=2.0"]);
    differs(&[], std::slice::from_ref(&a), &["/b.wav", "1 song", "2"]);
    differs(&[], &[a.clone(), b.clone(), song("/c.wav", &[])], &["/c.wav", "3", "2"]);
    differs(&[], &[b.clone(), a.clone()], &["/a.wav", "/b.wav", "Song 1"]);
    differs(&[], &[a, song("/c.wav", &[])], &["/c.wav", "/b.wav", "Song 2"]);
}

#[test]
fn a_song_can_be_called_all_songs() {
    let error = Playlist::read("\"all songs\" two.wav\n").err().unwrap().to_string();
    assert!(error.contains("on its own line"), "{error}");
}
