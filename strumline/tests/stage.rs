use strumline::stage::gpu::Gpu;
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
