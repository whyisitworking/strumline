use skia_safe::{Canvas, Color, Color4f, Paint, Rect};
use strumline::draw::Scene;
use strumline::stage::gpu::Gpu;
use strumline::stage::layout::Page;
use strumline::stage::survey::{Survey, gain};
use strumline::video::Size;

/// Every test here needs it. Some test machines have none.
fn gpu() -> Option<Gpu> {
    Gpu::new().map_err(|why| println!("skipped: no usable graphics chip ({why})")).ok()
}

fn size(width: i32, height: i32) -> Size {
    Size { width, height, fps: 60 }
}

/// Fills the output with one colour.
const FILL: &str = "
@group(0) @binding(0) var<uniform> colour: vec4f;
@group(0) @binding(1) var result: texture_storage_2d<rgba16float, write>;
@compute @workgroup_size(8, 8) fn main(@builtin(global_invocation_id) at: vec3u) {
    textureStore(result, at.xy, colour);
}";

#[test]
fn a_shader_fills_a_picture() {
    let Some(gpu) = gpu() else { return };
    let fill = gpu.shader("fill", FILL);
    // Rows of 1082 pixels do not fit the steps of 256 bytes that graphics chips like.
    for (width, height) in [(1920, 1080), (1082, 1922), (3840, 2160)] {
        let size = size(width, height);
        let picture = gpu.frame(size, |frame| {
            let all = frame.texture(width as u32, height as u32);
            frame.run(&fill, &[1.0f32, 0.5, 0.0, 1.0], &[], &all);
            frame.show(&all);
        });
        assert_eq!(picture.len(), (width * height * 4) as usize);
        assert!(picture.chunks_exact(4).all(|p| p[..3] == [0, 128, 255]), "{width} x {height}");
    }
}

#[test]
fn many_threads_get_their_own_pictures() {
    let Some(gpu) = gpu() else { return };
    let fill = gpu.shader("fill", FILL);
    let (gpu, fill) = (&gpu, &fill);
    std::thread::scope(|scope| {
        for thread in 0..8u8 {
            scope.spawn(move || {
                for number in 0..20u8 {
                    let grey = thread * 20 + number;
                    let picture = gpu.frame(size(640, 360), |frame| {
                        let all = frame.texture(640, 360);
                        frame.run(fill, &[grey as f32 / 255.0; 4], &[], &all);
                        frame.show(&all);
                    });
                    assert!(picture.chunks_exact(4).all(|p| p[..3] == [grey; 3]), "thread {thread}, picture {number}");
                }
            });
        }
    });
}

/// A white rectangle on black, in the units of the figures, until a moment.
struct Block {
    place: Rect,
    until: f64,
}

impl Scene for Block {
    fn draw(&self, canvas: &Canvas, t: f64) {
        canvas.clear(Color::BLACK);
        if t < self.until - 1e-6 {
            canvas.draw_rect(self.place, &Paint::new(Color4f::new(1.0, 1.0, 1.0, 1.0), None));
        }
    }
}

const HALL: [f64; 4] = [752.0, 39.775, 416.0, 739.556];

fn survey(figure: &dyn Scene, end: f64, fps: u32) -> Survey {
    let page = Page { x: HALL[0], y: HALL[1], width: HALL[2] };
    Survey::of(figure, end, fps, &page, Some(HALL))
}

#[test]
fn light_comes_from_where_the_figure_is() {
    // The page has 5 patches across, each 108 wide, and 8 down, each 120 high.
    let block = Block { place: Rect::from_ltrb(10.0, 10.0, 98.0, 110.0), until: 9.0 };
    let survey = survey(&block, 1.0, 30);
    let share = 88.0 * 100.0 / (108.0 * 120.0);
    for (patch, colour) in survey.colours(0.5).iter().enumerate() {
        for c in colour {
            assert!((c - if patch == 0 { share } else { 0.0 }).abs() < 0.002, "patch {patch}: {colour:?}");
        }
    }
    assert!(survey.bright[0][0] > 0.6 && survey.bright[1..].iter().all(|c| c[0] < 0.01), "{:?}", survey.bright);
    assert_eq!((survey.sides, survey.ends), (0.0, 0.0));
}

#[test]
fn light_at_the_edges_is_noticed() {
    let whole_side = Block { place: Rect::from_ltrb(0.0, 0.0, 50.0, 960.0), until: 9.0 };
    let survey = survey(&whole_side, 0.5, 30);
    assert!((survey.sides - 1.0).abs() < 0.01, "{}", survey.sides);
    assert!((survey.ends - 50.0 / 540.0).abs() < 0.01, "{}", survey.ends);
}

#[test]
fn light_fades_the_same_at_30_and_60() {
    let block = Block { place: Rect::from_ltrb(0.0, 0.0, 540.0, 960.0), until: 1.0 };
    // How much of the light at 1.1 s is left at 1.2 s. A frame takes longer at 30, so the fading starts a little earlier.
    let left = |fps| {
        let survey = survey(&block, 2.0, fps);
        survey.colours(1.2)[20][0] / survey.colours(1.1)[20][0]
    };
    let [slow, fast] = [left(30), left(60)];
    assert!(slow > 0.1 && slow < 0.3 && (slow / fast - 1.0).abs() <= 0.02, "{slow} {fast}");
}

#[test]
fn a_dark_figure_gives_no_light() {
    let survey = survey(&Block { place: Rect::default(), until: 0.0 }, 1.0, 60);
    assert_eq!(survey.colours(0.5), [[0.0; 3]; 40]);
    assert_eq!(survey.bright, [[0.0; 3]; 40]);
    assert_eq!(gain(0.12, 0.0), 0.0);
    assert!((gain(0.12, 0.5) - 0.24).abs() < 1e-6);
}
