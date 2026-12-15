// Previz mesh pass: per-draw world matrix and base colour, ambient + directional lighting
// in linear space. The target is an sRGB format, so the output stays linear.

struct Globals {
    view_proj: mat4x4<f32>,
    // Linear ambient colour in xyz.
    ambient: vec4<f32>,
    // x = number of directional lights.
    counts: vec4<u32>,
}

struct Light {
    // Direction the light travels, normalised, in xyz.
    direction: vec4<f32>,
    // Light colour already multiplied by its intensity.
    color: vec4<f32>,
}

struct Draw {
    world: mat4x4<f32>,
    // Cofactor matrix of the world matrix's upper 3x3 (rotates normals; zero if singular).
    normal: mat4x4<f32>,
    // Linear base colour in xyz.
    color: vec4<f32>,
}

@group(0) @binding(0) var<uniform> globals: Globals;
@group(0) @binding(1) var<storage, read> lights: array<Light>;
@group(0) @binding(2) var<storage, read> draws: array<Draw>;

struct VertexInput {
    @builtin(instance_index) draw_index: u32,
    @location(0) position: vec3<f32>,
    @location(1) normal: vec3<f32>,
}

struct VertexOutput {
    @builtin(position) clip: vec4<f32>,
    @location(0) normal: vec3<f32>,
    @location(1) @interpolate(flat) color: vec3<f32>,
}

@vertex
fn vs_main(in: VertexInput) -> VertexOutput {
    let draw = draws[in.draw_index];
    var out: VertexOutput;
    out.clip = globals.view_proj * draw.world * vec4<f32>(in.position, 1.0);
    out.normal = (draw.normal * vec4<f32>(in.normal, 0.0)).xyz;
    out.color = draw.color.xyz;
    return out;
}

@fragment
fn fs_main(in: VertexOutput, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
    // Assets are not reliably closed: light back faces as seen from the camera.
    // A zero normal (degenerate transform) falls back to +Y in world space.
    var n = vec3<f32>(0.0, 1.0, 0.0);
    if (dot(in.normal, in.normal) > 0.0) {
        n = normalize(in.normal);
    }
    if (!front) {
        n = -n;
    }
    var light = globals.ambient.xyz;
    for (var i = 0u; i < globals.counts.x; i = i + 1u) {
        let l = lights[i];
        light = light + max(0.0, dot(n, -l.direction.xyz)) * l.color.xyz;
    }
    return vec4<f32>(clamp(in.color * light, vec3<f32>(0.0), vec3<f32>(1.0)), 1.0);
}
