//! Figures on black in a frame of any shape.
mod common;
use common::{approved, approved_on, same_as};
use strumline::draw::Page;
use strumline::video::{DRAFT, Size, picture};

const FIGURES: [&str; 6] = ["unfurl", "curl", "fern", "circles", "ring", "one-line"];

fn size(width: i32, height: i32) -> Size {
    Size { width, height, fps: 60 }
}

/// Whether anything can be seen in a part of the picture: from left, from top, width and height.
fn lit(pixels: &[u8], size: Size, [x, y, w, h]: [i32; 4]) -> bool {
    (y..y + h).any(|y| (x..x + w).any(|x| pixels[((y * size.width + x) * 4) as usize..][..3].iter().any(|v| *v > 40)))
}

#[test]
fn a_page_is_540_on_its_shorter_side() {
    for (width, height, page) in
        [(1080, 1920, [540.0, 960.0]), (1920, 1080, [960.0, 540.0]), (720, 720, [540.0, 540.0]), (3840, 240, [8640.0, 540.0])]
    {
        let Page { width, height } = Page::of(size(width, height));
        assert_eq!([width, height], page);
    }
    assert_eq!(Page::of(DRAFT).centre(), [270.0, 430.0]);
    assert_eq!(Page::of(size(1920, 1080)).centre(), [480.0, 270.0]);
    assert_eq!(Page::of(size(1080, 1080)).centre(), [270.0, 270.0]);
}

#[test]
fn a_tall_page_changes_nothing() {
    std::thread::scope(|scope| {
        for name in FIGURES {
            scope.spawn(move || {
                let (before, after) = (approved(name), approved_on(name, Page::of(size(1080, 1920))));
                for t in [45.0, 178.5] {
                    assert!(picture(&*before, t, DRAFT) == picture(&*after, t, DRAFT), "{name} at {t} s");
                }
            });
        }
    });
}

#[test]
fn whole_figures_fit_a_wide_frame() {
    let wide = size(960, 540);
    std::thread::scope(|scope| {
        for name in ["unfurl", "curl", "circles", "ring"] {
            scope.spawn(move || {
                let figure = approved_on(name, Page::of(wide));
                for t in [20.0, 45.0, 80.0, 110.0, 150.0, 168.0] {
                    let pixels = picture(&*figure, t, wide);
                    assert!(lit(&pixels, wide, [430, 220, 100, 100]), "{name} at {t} s: nothing in the middle");
                    for (side, part) in [("left", [0, 0, 160, 540]), ("right", [800, 0, 160, 540])] {
                        assert!(!lit(&pixels, wide, part), "{name} at {t} s: light at the {side}");
                    }
                    // These two keep their size, and their soft clouds and small rings reach a little further, as in a tall video.
                    for (side, part) in
                        [("top", [0, 0, 960, 2]), ("bottom", [0, 538, 960, 2])].into_iter().filter(|_| !["circles", "ring"].contains(&name))
                    {
                        assert!(!lit(&pixels, wide, part), "{name} at {t} s: light at the {side}");
                    }
                }
            });
        }
    });
}

#[test]
fn the_fern_reaches_every_edge() {
    // The last two are the longest shapes there are.
    for shape in [size(960, 540), size(540, 540), size(1920, 120), size(120, 1920)] {
        let pixels = picture(&*approved_on("fern", Page::of(shape)), 150.0, shape);
        let (w, h) = (shape.width, shape.height);
        for part in [[0, 0, w / 6, h], [w - w / 6, 0, w / 6, h], [0, 0, w, h / 6], [0, h - h / 6, w, h / 6]] {
            assert!(lit(&pixels, shape, part), "{w} x {h}: nothing in {part:?}");
        }
    }
}

#[test]
fn one_line_fills_a_wide_frame_and_ends_inside_it() {
    let wide = size(960, 540);
    let figure = approved_on("one-line", Page::of(wide));
    let sides = (3..15)
        .map(|i| picture(&*figure, i as f64 * 10.0, wide))
        .filter(|p| lit(p, wide, [0, 0, 160, 540]) || lit(p, wide, [800, 0, 160, 540]));
    assert!(sides.count() >= 6, "the sides are hardly used");
    let last = picture(&*figure, 178.5, wide);
    assert!(lit(&last, wide, [300, 100, 360, 340]));
    for part in [[0, 0, 960, 20], [0, 520, 960, 20], [0, 0, 200, 540], [760, 0, 200, 540]] {
        assert!(!lit(&last, wide, part), "the ending is cut: {part:?}");
    }
}

/// Pictures of the look that the user approved on 30 December 2026.
#[test]
fn wide_and_square_figures_look_as_approved() {
    std::thread::scope(|scope| {
        for name in FIGURES {
            for (shape, size, moments) in [("wide", size(960, 540), &["45", "110", "178.5"][..]), ("square", size(540, 540), &["110"])] {
                scope.spawn(move || same_as(&*approved_on(name, Page::of(size)), &format!("shapes/{name}-{shape}"), moments, size, 0));
            }
        }
    });
}
