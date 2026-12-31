use strumline::preview::{Song, fitting, window};
use strumline::video::{FULL, Size};

#[test]
fn pictures_fit_the_window_pixel_for_pixel() {
    let size = |w, h| {
        let s = fitting((w, h), FULL);
        (s.width, s.height)
    };
    assert_eq!(size(972, 1728), (972, 1728));
    // Black bars, not a stretched picture.
    assert_eq!(size(1800, 1728), (972, 1728));
    assert_eq!(size(540, 1800), (540, 960));
    // Never larger than the video itself, which is then enlarged smoothly.
    assert_eq!(size(787, 1400), (787, 1399));
    assert_eq!(size(3000, 3000), (1080, 1920));
    // Even with no window at all there is a picture to draw.
    assert_eq!(size(0, 0), (1, 2));
}

#[test]
fn a_window_has_the_shape_of_the_video() {
    let size = |width, height| Size { width, height, fps: 60 };
    for (width, height, points, drawn) in [
        (1080, 1920, (486, 864), (972, 1728)),
        (1920, 1080, (960, 540), (1920, 1080)),
        (3840, 2160, (960, 540), (1920, 1080)),
        (1080, 1080, (864, 864), (1080, 1080)),
        (3840, 240, (960, 60), (1920, 120)),
        (240, 3840, (54, 864), (108, 1728)),
    ] {
        let video = size(width, height);
        assert_eq!(window(video), points, "{width} x {height}");
        let picture = fitting((points.0 * 2, points.1 * 2), video);
        assert_eq!((picture.width, picture.height), drawn, "{width} x {height}");
    }
}

#[test]
fn the_position_is_told_as_in_the_file() {
    let whole = Song { end: 165.3, start: 70.0, before: 0.0 };
    assert_eq!(whole.position(70.0, true), "Playing: 1:10 of 2:45");
    assert_eq!(whole.position(72.99, false), "Paused: 1:12 of 2:45");
    assert_eq!(whole.position(165.3, false), "Paused: 2:45 of 2:45");
    // A part from 0:40 to 1:20.
    let part = Song { end: 40.0, start: 0.0, before: 40.0 };
    assert_eq!(part.position(0.0, true), "Playing: 0:40 of 1:20");
}
