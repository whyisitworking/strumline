use strumline::look::hue;
use strumline::pick::{alike, colours, visuals};

fn all_auto(songs: usize) -> (Vec<String>, Vec<String>) {
    let figures = visuals(&vec![None; songs], &vec![500; songs]);
    let colours = colours(&vec![Some("auto"); songs], &figures);
    (figures, colours)
}

#[test]
fn neighbours_never_look_alike() {
    for songs in [1, 2, 12, 200] {
        let (figures, colours) = all_auto(songs);
        assert_eq!((figures.len(), colours.len()), (songs, songs));
        assert_eq!((figures[0].as_str(), colours[0].as_str()), ("ring", "original"));
        assert!(figures.windows(2).all(|w| w[0] != w[1]), "{figures:?}");
        assert!(alike(&colours, &figures).is_empty(), "{colours:?}");
        assert!(!colours.iter().skip(1).any(|c| c == "original" || c == "auto"));
    }
}

#[test]
fn given_choices_stay() {
    let figures = visuals(&[Some("fern"), Some("fern"), None, Some("curl")], &[500; 4]);
    assert_eq!([&figures[0], &figures[1], &figures[3]], ["fern", "fern", "curl"]);
    // Unlike the song before, and the given one after.
    assert_eq!(figures[2], "ring");

    let given = [Some("ember"), Some("#ff5a3c+#000000"), None, Some("moss"), Some("original")];
    let figures = ["ring", "ring", "ring", "ring", "ring"].map(String::from);
    let picked = colours(&given, &figures);
    assert_eq!([&picked[0], &picked[1], &picked[3], &picked[4]], ["ember", "#ff5a3c+#000000", "moss", "original"]);
    assert_eq!(alike(&picked, &figures), [1]);
}

#[test]
fn the_next_given_one_is_avoided() {
    let figures = visuals(&[None, None, Some("fern")], &[500; 3]);
    assert_eq!(figures, ["ring", "curl", "fern"]);
    let picked = colours(&[None, None, Some("moonlight")], &figures);
    assert_eq!(picked[2], "moonlight");
    assert!(alike(&picked, &figures).is_empty(), "{picked:?}");
}

#[test]
fn the_figures_own_colours_are_compared() {
    let colours = ["original", "original"].map(String::from);
    let ring = ["ring", "ring"].map(String::from);
    assert_eq!(alike(&colours, &ring), [1]);
    let other = ["ring", "curl"].map(String::from);
    assert!(alike(&colours, &other).is_empty());
}

#[test]
fn one_line_needs_enough_strums() {
    // By the sixth song the other five have each been used once, so one-line is used least.
    assert_eq!(visuals(&[None; 6], &[81; 6])[5], "one-line");
    assert_eq!(visuals(&[None; 6], &[80; 6])[5], "ring");
    assert!(!visuals(&[None; 200], &[80; 200]).iter().any(|v| v == "one-line"));
    // A given one stays.
    assert_eq!(visuals(&[Some("one-line")], &[10]), ["one-line"]);
}

#[test]
fn picks_are_always_the_same() {
    assert_eq!(all_auto(12), all_auto(12));
    let (figures, colours) = all_auto(7);
    assert_eq!(figures, ["ring", "fern", "curl", "circles", "unfurl", "one-line", "ring"]);
    assert_eq!(colours[..4], ["original", "moonlight", "ember", "moss"]);
}

#[test]
fn hues() {
    for (code, degrees) in [(0xff0000, 29.0), (0x00ff00, 142.0), (0x0000ff, 264.0)] {
        assert!((hue(code) - degrees).abs() < 1.0, "{code:06x}: {}", hue(code));
    }
}
