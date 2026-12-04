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
var texture_sand: texture_2d<f32>;
@group(3) @binding(1)
var sampler_sand: sampler;
@group(3) @binding(2)
var texture_grass: texture_2d<f32>;
@group(3) @binding(3)
var sampler_grass: sampler;
@group(3) @binding(4)
var texture_rock: texture_2d<f32>;
@group(3) @binding(5)
var sampler_rock: sampler;
@group(3) @binding(6)
var texture_snow: texture_2d<f32>;
@group(3) @binding(7)
var sampler_snow: sampler;

struct MaterialBlock {
    primary_gradient: u32,
    texturing: u32,
    alpha_test: u32,
    secondary_gradient: u32,
};

@group(4) @binding(0)
var<uniform> material: MaterialBlock;

struct VertexInput {
    @location(0) position: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) uv: vec2<f32>,
    @location(3) color: vec4<f32>,
    @location(4) specular: vec3<f32>,
    @location(5) splat: vec4<f32>,
    @location(6) bone_index: u32,
};

struct VertexOutput {
    @builtin(position) clip_position: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) color: vec4<f32>,
    @location(2) normal: vec3<f32>,
    @location(3) splat: vec4<f32>,
    @location(4) specular: vec3<f32>,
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
    output.specular = input.specular;
    return output;
}

@fragment
fn fs_main(input: VertexOutput) -> @location(0) vec4<f32> {
    let weights = max(input.splat, vec4<f32>(0.0));
    let total = dot(weights, vec4<f32>(1.0));
    var albedo = vec4<f32>(1.0);
    if total > 0.0001 {
        let w = weights / total;
        albedo = textureSample(texture_sand, sampler_sand, input.uv) * w.x
            + textureSample(texture_grass, sampler_grass, input.uv) * w.y
            + textureSample(texture_rock, sampler_rock, input.uv) * w.z
            + textureSample(texture_snow, sampler_snow, input.uv) * w.w;
    } else if material.texturing != 0u {
        albedo = textureSample(texture_sand, sampler_sand, input.uv);
    }

    var color = albedo * input.color;
    switch material.primary_gradient {
        case 0u: { color = albedo; }
        case 1u: { color = albedo * input.color; }
        case 2u: { color = vec4<f32>(albedo.rgb + input.color.rgb, input.color.a); }
        case 5u: { color = vec4<f32>(albedo.rgb * input.color.rgb * 2.0, albedo.a * input.color.a); }
        default: { color = albedo * input.color; }
    }
    if total > 0.0001 {
        color = albedo * input.color;
    }
    if material.secondary_gradient != 0u {
        color = vec4<f32>(color.rgb + input.specular, color.a);
    }
    if material.alpha_test != 0u && color.a < 0.5 {
        discard;
    }
    let light_direction = normalize(vec3<f32>(0.35, 0.8, 0.45));
    let diffuse = max(dot(normalize(input.normal), light_direction), 0.18);
    return color * vec4<f32>(diffuse, diffuse, diffuse, 1.0);
}
