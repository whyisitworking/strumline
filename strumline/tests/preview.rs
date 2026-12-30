use strumline::preview::fitting;

#[test]
fn pictures_fit_the_window_pixel_for_pixel() {
    let size = |w, h| {
        let s = fitting((w, h));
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
