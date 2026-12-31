//! The title of a song: its letters, when it is seen, and that nothing else in the picture changes.
mod common;
use common::{folder, good, plucks, tool, wav};
use skia_safe::{Canvas, Color, Color4f};
use std::collections::BTreeSet;
use std::path::Path;
use strumline::bright::{Bright, VALUES, half};
use strumline::draw::Scene;
use strumline::film::Film;
use strumline::look::{Look, PALETTES, lightness};
use strumline::title::{Lines, Title, Titled, room, set, times};
use strumline::video::Size;

const SMALL: Size = Size { width: 480, height: 270, fps: 30 };
/// Here the strokes are wide enough to cover whole pixels.
const LARGE: Size = Size { width: 1920, height: 1080, fps: 30 };
const PALE: Color4f = Color4f::new(1.0, 0.8, 0.6, 1.0);

/// The same grey everywhere, from 0 to 1.
struct Plain(f32);

impl Scene for Plain {
    fn draw(&self, canvas: &Canvas, _: f64) {
        canvas.clear(Color::BLACK);
        canvas.clear(Color4f::new(self.0, self.0, self.0, 1.0));
    }
}

/// Light everywhere, in HDR much brighter than white.
struct Light(f32);

impl Film for Light {
    fn picture(&self, _: f64, size: Size) -> anyhow::Result<Vec<u8>> {
        Ok(vec![255; (size.width * size.height * 4) as usize])
    }

    fn light(&self, _: f64, size: Size) -> anyhow::Result<Vec<u16>> {
        Ok(vec![half(self.0); (size.width * size.height * 4) as usize])
    }
}

fn titled<'a>(film: impl Film + 'a, lines: Lines, colour: Color4f) -> Titled<'a> {
    Titled { film: Box::new(film), titles: vec![Title { lines, colour, from: 2.0, until: 9.0 }] }
}

fn lines(text: &str, size: Size) -> Lines {
    set(text, room(size)).unwrap_or_else(|e| panic!("{text}: {e}"))
}

/// The left, top, right and bottom edge of what differs from the first pixel.
fn edges(picture: &[u8], size: Size) -> Option<[i32; 4]> {
    let changed = picture.chunks_exact(4).enumerate().filter(|(_, p)| p[..3] != picture[..3]);
    changed.map(|(i, _)| [i as i32 % size.width, i as i32 / size.width]).fold(None, |all, [x, y]| {
        let [l, t, r, b] = all.unwrap_or([x, y, x, y]);
        Some([l.min(x), t.min(y), r.max(x), b.max(y)])
    })
}

#[test]
fn before_and_after_the_title_every_picture_is_the_same() {
    let film = titled(Plain(0.3), lines("Porch Light", SMALL), PALE);
    for t in [0.0, 1.9, 2.0, 9.0, 9.1, 100.0] {
        assert!(film.picture(t, SMALL).unwrap() == Plain(0.3).picture(t, SMALL).unwrap(), "{t}");
        assert!(film.light(t, SMALL).unwrap() == Plain(0.3).light(t, SMALL).unwrap(), "{t}");
    }
    assert!(film.picture(5.0, SMALL).unwrap() != Plain(0.3).picture(5.0, SMALL).unwrap());
}

#[test]
fn it_fades_in_stays_still_and_fades_out() {
    let film = titled(Plain(0.0), lines("Porch Light", SMALL), PALE);
    let all: Vec<Vec<u8>> = (60..=270).map(|frame| film.picture(frame as f64 / 30.0, SMALL).unwrap()).collect();
    for (i, two) in all.windows(2).enumerate() {
        let pairs = || two[0].iter().zip(&two[1]);
        match i {
            0..30 => assert!(pairs().all(|(a, b)| a <= b) && two[0] != two[1], "{i}"),
            30..180 => assert!(two[0] == two[1], "{i}"),
            _ => assert!(pairs().all(|(a, b)| a >= b) && two[0] != two[1], "{i}"),
        }
    }
    let most = titled(Plain(0.0), lines("Porch Light", LARGE), PALE).picture(5.0, LARGE).unwrap();
    let most = most.chunks_exact(4).max_by_key(|p| p[2]).unwrap();
    assert_eq!(most[..3], [153, 204, 255]);
}

#[test]
fn it_has_the_time_between_the_changes() {
    // The first song has no change, so it waits a second.
    assert_eq!(times(0.0, 200.0), Some((1.0, 8.0)));
    assert_eq!(times(2.0, 200.0), Some((2.0, 9.0)));
    assert_eq!(times(4.0, 9.0), Some((4.0, 9.0)));
    assert_eq!(times(4.0, 4.0), None);
    assert_eq!(times(0.0, 1.0), None);
    // It would only flash.
    assert_eq!(times(4.0, 4.9), None);
    assert_eq!(times(4.0, 5.0), Some((4.0, 5.0)));
    // With less than two seconds the fades are shorter, and still meet at the brightest.
    let short = Title { from: 1.0, until: 2.0, lines: lines("Porch Light", LARGE), colour: PALE };
    let film = Titled { film: Box::new(Plain(0.0)), titles: vec![short] };
    assert_eq!(film.picture(1.5, LARGE).unwrap().chunks_exact(4).map(|p| p[1]).max(), Some(204));
}

#[test]
fn in_hdr_it_is_no_brighter_than_white() {
    let white = Color4f::new(1.0, 1.0, 1.0, 1.0);
    let brightest = |film: Titled| {
        let picture = Bright(Box::new(film)).picture(5.0, LARGE).unwrap();
        let light: Vec<f32> = picture.chunks_exact(8).map(|p| VALUES[u16::from_le_bytes([p[0], p[1]]) as usize]).collect();
        (light.iter().copied().fold(0.0, f32::max), light.iter().copied().fold(9.0, f32::min))
    };
    let (most, _) = brightest(titled(Plain(0.0), lines("MMM", LARGE), white));
    assert!((0.98..=1.001).contains(&most), "{most}");
    // Also where the picture behind it is much brighter.
    let (most, least) = brightest(titled(Light(3.0), lines("MMM", LARGE), white));
    assert!(most > 4.0 && (0.98..=1.001).contains(&least), "{most} {least}");
}

#[test]
fn it_stays_inside_the_picture() {
    let long = "The Very Long Night on the Balcony While It Rained and Nobody Came By to Say Good Night to Us";
    let word = "Donaudampfschifffahrtselektrizitätenhauptbetriebswerkbauunterbeamtengesellschaft";
    let many = "la ".repeat(3000);
    for (width, height) in [(240, 240), (240, 3840), (3840, 240), (1080, 1920), (1920, 1080), (3840, 2160)] {
        let size = Size { width, height, fps: 30 };
        for text in ["Ý", "jÅg", "Midnight Ferry", long, word, &many] {
            let film = titled(Plain(0.0), lines(text, size), PALE);
            let [left, top, right, bottom] = edges(&film.picture(5.0, size).unwrap(), size).expect("a title is seen");
            let near = width.min(height) / 30;
            assert!(
                left >= near && top >= near && right < width - near && bottom < height - near,
                "{text:.20} at {width} x {height}: {left} {top} {right} {bottom}"
            );
        }
    }
}

#[test]
fn long_titles_break_at_spaces() {
    let high = |text: &str| {
        let [_, top, _, bottom] =
            edges(&titled(Plain(0.0), lines(text, SMALL), PALE).picture(5.0, SMALL).unwrap(), SMALL).expect("a title is seen");
        bottom - top
    };
    let one = high("Hall");
    assert!(high(&"Hall ".repeat(40)) > one * 2);
    // Spaces at the end or at a break make no line of their own, and move nothing.
    let picture = |text: &str| titled(Plain(0.0), lines(text, SMALL), PALE).picture(5.0, SMALL).unwrap();
    for halls in 1..30 {
        let text = ["Hall"; 30][..halls].join(" ");
        assert!(picture(&text) == picture(&format!("{text}  ")), "{halls}");
    }
    // A space that does not break keeps its words together, and then they are smaller.
    assert!(high(&["Hall"; 30].join("\u{a0}")) < one);
}

#[test]
fn letters_with_accents_are_shown_and_others_are_named() {
    for text in ["Été à Málaga", "Ærø, Łódź & Dvořák’s “Größe” – 100%!", "I'm #1 (Part 2) / A-B", "", " "] {
        lines(text, SMALL);
    }
    let picture = |text: &str| titled(Plain(0.0), lines(text, SMALL), PALE).picture(5.0, SMALL).unwrap();
    // A Mac may keep the accents in the name of a file as letters of their own.
    assert!(picture("e\u{301}te\u{301}") == picture("été"));
    assert!(picture("été") != picture("ete"));
    let why = |text: &str| set(text, 400.0).err().unwrap_or_else(|| panic!("{text} is shown")).to_string();
    assert_eq!(why("ক é খ ক"), "ক (U+0995), খ (U+0996)");
    // Only the mark is missing, not the letter under it.
    assert_eq!(why("n\u{342}"), "\u{342} (U+0342)");
    assert!(why("No. 5\u{fe0f}\u{20e3}").contains("U+20E3") && !why("No. 5\u{fe0f}\u{20e3}").contains("U+0035"));
    assert_eq!(why("夜"), "夜 (U+591C)");
    assert_eq!(why("a\tb"), "(U+0009)");
}

#[test]
fn it_has_the_palest_colour() {
    for palette in &PALETTES {
        let title = Look::palette(palette.name).unwrap().palest();
        let palest = palette.figure.iter().map(|code| lightness(strumline::draw::colour(*code, 0.0))).fold(0.0, f64::max);
        assert!((lightness(title) - palest).abs() < 1e-3, "{}", palette.name);
    }
    let rgb = |look: Look| {
        let c = look.palest();
        [c.r, c.g, c.b].map(|v| (v * 255.0).round() as u32)
    };
    assert_eq!(rgb(Look::codes(&[0x802010, 0xffc9a8, 0xff5a3c])), [0xff, 0xc9, 0xa8]);
    assert_eq!(rgb(Look::default()), [0xf2, 0xee, 0xe6]);
    // Dark codes still give a title that can be read on black.
    for code in [0x000000, 0x101010, 0x0000ff, 0x0000aa, 0x500000] {
        assert!(lightness(Look::codes(&[code]).palest()) > 0.599, "{code:06x}");
    }
}

fn song(dir: &Path, name: &str, seconds: f64) {
    let times: Vec<f64> = (0..).map(|i| 0.2 + i as f64 * 0.3).take_while(|t| *t < seconds - 0.2).collect();
    wav(&dir.join(name), &plucks(&times, seconds));
}

fn refused(dir: &Path, args: &[&str]) -> String {
    let (worked, said, why) = tool(dir, args);
    assert!(!worked, "{args:?}: {said}");
    why
}

#[test]
fn title_and_filename_are_checked_before_anything_is_heard() {
    let dir = folder("title-checked");
    song(&dir, "Midnight Ferry.wav", 12.0);
    song(&dir, "রাত.wav", 12.0);
    let ferry = "Midnight Ferry.wav";
    assert!(refused(&dir, &[ferry, "filename=yes"]).contains("filename=yes cannot be used. Write filename=on or filename=off"));
    assert!(refused(&dir, &[ferry, "filename="]).contains("Write filename=on or filename=off"));
    assert!(refused(&dir, &[ferry, "title=a\nb"]).contains("title has a line break. Write it on one line."));
    assert!(refused(&dir, &[ferry, "titel=a"]).contains("Did you mean title?"));
    let why = refused(&dir, &[ferry, "title=ক é"]);
    assert!(why.contains("The title of Midnight Ferry.wav has letters that cannot be shown: ক (U+0995)."), "{why}");
    let why = refused(&dir, &["filename=on", ferry, "রাত.wav"]);
    assert!(why.contains("The name of রাত.wav has letters that cannot be shown: র (U+09B0)"), "{why}");
    assert_eq!(common::names(&dir), ["Midnight Ferry.wav", "রাত.wav"], "nothing was heard or drawn");
    // A title of its own helps, and so does leaving the name out.
    let said = good(&dir, &["filename=on", ferry, "রাত.wav", "title=Night", "--check"]);
    assert!(said.contains("filename=on") && said.contains("title=Night"), "{said}");
    good(&dir, &["filename=on", ferry, "রাত.wav", "filename=off", "--check"]);
    good(&dir, &[ferry, "title=", "filename=off", "--check"]);
}

#[test]
fn one_song_shows_its_title_or_its_name() {
    let dir = folder("title-one");
    song(&dir, "Porch Light.wav", 12.0);
    let still = |settings: &[&str]| {
        let all = [&["width=480", "height=270", "Porch Light.wav", "--still", "0:04"], settings].concat();
        let said = good(&dir, &all);
        let file = said.lines().find_map(|line| line.strip_prefix("Picture: ")).unwrap();
        std::fs::read(dir.join(file)).unwrap()
    };
    let none = still(&[]);
    assert!(still(&["title=", "filename=off"]) == none);
    let named = still(&["filename=on"]);
    assert!(named != none);
    assert!(still(&["title=Porch Light"]) == named);
    assert!(still(&["title=Porch Light", "filename=on"]) == named);
    // No word has a meaning of its own.
    let auto = still(&["title=auto", "filename=on"]);
    assert!(auto != named && auto != none);
}

/// The finished pieces in a folder.
fn pieces(parts: &Path) -> BTreeSet<String> {
    common::names(parts).into_iter().filter(|name| name.ends_with(".mp4")).collect()
}

#[test]
fn another_title_redraws_only_where_it_is_seen() {
    let dir = folder("title-list");
    song(&dir, "a.wav", 34.0);
    song(&dir, "b.wav", 12.0);
    song(&dir, "c.wav", 5.0);
    let title = r##"Say "Hi" to #1 \ B"##;
    let given = format!("title={title}");
    let said = good(&dir, &["width=240", "height=240", "fps=30", "a.wav", &given, "b.wav", "filename=on", "c.wav", "title=C", "join=5"]);
    // The song is 5 s long, and the change into it takes 2.5 of them.
    assert!(!said.contains("too short to show"), "{said}");
    let (file, parts) = (dir.join("title-list.playlist"), dir.join("title-list-240x240-30fps.parts"));
    let first = pieces(&parts);
    // The first song in two pieces, two others, and two changes.
    assert_eq!(first.len(), 6);
    let run = |from: &str, to: &str| {
        let text = std::fs::read_to_string(&file).unwrap();
        assert!(text.contains(from), "{from}: {text}");
        std::fs::write(&file, text.replace(from, to)).unwrap();
        let before = pieces(&parts);
        good(&dir, &["title-list.playlist", "--force"]);
        pieces(&parts).difference(&before).count()
    };
    let written = r#"title="Say \"Hi\" to #1 \\ B""#;
    assert_eq!(run(written, written), 0);
    assert_eq!(run(written, "title=A"), 1);
    // The same words, from the name of the file.
    assert_eq!(run("title=A", "title=a"), 1);
    assert_eq!(run("title=a", "filename=on"), 0);
    assert_eq!(run("title=C", ""), 1);
}

#[test]
fn a_song_without_time_for_its_title_is_named() {
    let dir = folder("title-short");
    song(&dir, "a.wav", 12.0);
    song(&dir, "b.wav", 4.0);
    let said = good(&dir, &["filename=on", "a.wav", "b.wav", "a.wav", "--check"]);
    assert!(said.contains("b.wav is too short to show its title. Use a longer part, or a smaller join="), "{said}");
    assert!(!said.contains("a.wav is too short"), "{said}");
}
