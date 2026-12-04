struct CameraBlock {
    view_projection: mat4x4<f32>,
};

struct TransformBlock {
    model: mat4x4<f32>,
};

@group(0) @binding(0)
var<uniform> camera: CameraBlock;

@group(1) @binding(0)
var<uniform> transform: TransformBlock;

@group(2) @binding(0)
var<storage, read> bone_matrices: array<mat4x4<f32>>;

@group(3) @binding(0)
var base_texture: texture_2d<f32>;
@group(3) @binding(1)
var base_sampler: sampler;

struct VertexInput {
    @location(0) position: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) uv: vec2<f32>,
    @location(3) color: vec4<f32>,
    @location(4) splat: vec4<f32>,
    @location(5) bone_index: u32,
};

struct VertexOutput {
    @builtin(position) clip_position: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) color: vec4<f32>,
    @location(2) normal: vec3<f32>,
    @location(3) splat: vec4<f32>,
};

@vertex
fn vs_main(input: VertexInput) -> VertexOutput {
    var output: VertexOutput;
    let skin = bone_matrices[input.bone_index];
    let world_position = skin * vec4<f32>(input.position, 1.0);
    output.clip_position = camera.view_projection * transform.model * world_position;
    output.normal = normalize((skin * vec4<f32>(input.normal, 0.0)).xyz);
    output.uv = input.uv;
    output.color = input.color;
    output.splat = input.splat;
    return output;
}

@fragment
fn fs_main(input: VertexOutput) -> @location(0) vec4<f32> {
    let weights = max(input.splat, vec4<f32>(0.0));
    let total = dot(weights, vec4<f32>(1.0));
    var surface = vec3<f32>(1.0);
    if total > 0.0001 {
        let w = weights / total;
        let sand = vec3<f32>(0.48, 0.39, 0.24);
        let grass = vec3<f32>(0.20, 0.36, 0.12);
        let rock = vec3<f32>(0.38, 0.38, 0.36);
        let snow = vec3<f32>(0.78, 0.82, 0.84);
        surface = sand * w.x + grass * w.y + rock * w.z + snow * w.w;
    }
    let light_direction = normalize(vec3<f32>(0.35, 0.8, 0.45));
    let diffuse = max(dot(normalize(input.normal), light_direction), 0.18);
    return textureSample(base_texture, base_sampler, input.uv)
        * vec4<f32>(surface * diffuse, 1.0) * input.color;
}
