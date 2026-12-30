use strumline::stage::layout::{Home, Page, Window, Wish, page, window};
use strumline::video::Size;

fn size(width: i32, height: i32) -> Size {
    Size { width, height, fps: 60 }
}

fn near(a: f64, b: f64) -> bool {
    (a - b).abs() < 0.01
}

fn hall() -> Home {
    Home::on_plane([752.0, 39.775, 416.0, 739.556])
}

/// Hall, lake, forest and desert.
fn pictures() -> [Home; 4] {
    [
        hall(),
        Home::on_plane([704.889, -111.575, 510.222, 907.062]),
        Home::on_plane([608.0, -143.378, 704.0, 1251.556]),
        Home::on_plane([664.58, -89.168, 590.841, 1050.383]),
    ]
}

fn drawn() -> [Home; 2] {
    [Home::RAIN_WINDOW, Home::STAR_CHART]
}

fn placed(home: &Home, size: Size) -> (Window, Page) {
    let window = window(home, size);
    let page = page(home, &Wish::default(), &window, size);
    (window, page)
}

#[test]
fn sixteen_by_nine_is_the_approved_view() {
    for home in pictures().iter().chain(&drawn()) {
        for (width, height, scale) in [(1920, 1080, 1.0), (3840, 2160, 2.0)] {
            let (window, page) = placed(home, size(width, height));
            assert!(near(window.left, 0.0) && near(window.top, 0.0) && near(window.scale, scale), "{window:?}");
            assert!(near(page.width, home.width * scale) && near(page.x + page.width / 2.0, home.middle[0] * scale), "{page:?}");
            assert!(near(page.y + 0.447 * page.height(), home.middle[1] * scale), "{page:?}");
        }
    }
}

#[test]
fn tall_frames_show_the_middle_of_the_pictures() {
    let (window, _) = placed(&hall(), size(1080, 1920));
    assert!(near(window.scale, 1.7778) && near(window.left, 960.0 - 303.75) && near(window.top, 0.0), "{window:?}");
}

#[test]
fn tall_drawn_scenes_show_the_whole_page() {
    let size = size(1080, 1920);
    let (window, page) = placed(&Home::STAR_CHART, size);
    assert!(near(page.x, 0.0) && near(page.width, 1080.0), "{page:?}");
    assert!((size.height as f64 / window.scale - 1426.8).abs() < 0.1, "{window:?}");
}

#[test]
fn square_drawn_scenes_keep_the_approved_height() {
    let (window, page) = placed(&Home::STAR_CHART, size(1080, 1080));
    assert!(near(window.scale, 1.0) && near(page.width, 802.55), "{window:?} {page:?}");
}

#[test]
fn the_view_never_leaves_the_pictures() {
    for home in pictures() {
        for (width, height) in [(240, 3840), (3840, 240), (1000, 1000)] {
            let (window, _) = placed(&home, size(width, height));
            let (right, bottom) = (window.left + width as f64 / window.scale, window.top + height as f64 / window.scale);
            assert!(window.left >= 0.0 && window.top >= 0.0 && right <= 1920.001 && bottom <= 1080.001, "{width} x {height}: {window:?}");
        }
    }
}

#[test]
fn wishes_move_the_figure() {
    let size = size(1920, 1080);
    let window = window(&hall(), size);
    let usual = page(&hall(), &Wish::default(), &window, size);
    let larger = page(&hall(), &Wish { size: 1.2, ..Wish::default() }, &window, size);
    assert!(near(larger.width, usual.width * 1.2) && near(larger.x + larger.width / 2.0, usual.x + usual.width / 2.0));
    assert!(near(larger.y + 0.447 * larger.height(), usual.y + 0.447 * usual.height()));
    let moved = page(&hall(), &Wish { size: 1.0, x: Some(0.25), y: Some(0.5), ..Wish::default() }, &window, size);
    assert!(near(moved.x + moved.width / 2.0, 480.0) && near(moved.y + 0.447 * moved.height(), 540.0), "{moved:?}");
}
