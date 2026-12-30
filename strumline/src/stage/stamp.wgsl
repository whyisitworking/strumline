// The last step of work that makes no picture, see `Gpu::finish`.
@group(0) @binding(1) var<storage, read_write> done: array<u32>;
@group(0) @binding(2) var<uniform> stamp: vec4u;

@compute @workgroup_size(8, 8) fn main(@builtin(global_invocation_id) at: vec3u) {
    if (all(at.xy == vec2u(0))) { done[0] = stamp.x; }
}
