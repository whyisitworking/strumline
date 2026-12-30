use strumline::preview::{fitting, window};
use strumline::video::{FULL, Size};

#[test]
fn pictures_fit_the_window_pixel_for_pixel() {
    let size = |w, h| {
        let s = fitting((w, h), FULL);
        (s.width, s.height)
    };
    // A laptop screen has two pixels for each point of the window.
    assert_eq!(size(486, 864), (972, 1728));
    // Black bars, not a stretched picture.
    assert_eq!(size(900, 864), (972, 1728));
    assert_eq!(size(270, 900), (540, 960));
    // Never larger than the video itself, while an ordinary screen still gets every pixel.
    assert_eq!(size(787, 1400), (787, 1399));
    assert_eq!(size(3000, 3000), (1080, 1920));
    // Even with no window at all there is a picture to draw.
    assert_eq!(size(0, 0), (2, 4));
}

#[test]
fn a_window_has_the_shape_of_the_video() {
    let size = |width, height| Size { width, height, fps: 60 };
    for (width, height, points, drawn) in [
        (1080, 1920, (486, 864), (972, 1728)),
        (1920, 1080, (960, 540), (1920, 1080)),
        (3840, 2160, (960, 540), (1920, 1080)),
        (1080, 1080, (864, 864), (864, 864)),
        (3840, 240, (960, 60), (1920, 120)),
        (240, 3840, (54, 864), (108, 1728)),
    ] {
        let video = size(width, height);
        assert_eq!(window(video), points, "{width} x {height}");
        let picture = fitting(points, video);
        assert_eq!((picture.width, picture.height), drawn, "{width} x {height}");
    }
}
