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

@group(3) @binding(0) var texture_stage0: texture_2d<f32>;
@group(3) @binding(1) var sampler_stage0: sampler;
@group(3) @binding(2) var texture_stage1: texture_2d<f32>;
@group(3) @binding(3) var sampler_stage1: sampler;
@group(3) @binding(4) var texture_stage2: texture_2d<f32>;
@group(3) @binding(5) var sampler_stage2: sampler;
@group(3) @binding(6) var texture_stage3: texture_2d<f32>;
@group(3) @binding(7) var sampler_stage3: sampler;

struct MaterialBlock {
    flags0: vec4<u32>,
    flags1: vec4<u32>,
    flags2: vec4<u32>,
    mapper_time: vec4<f32>,
};

@group(4) @binding(0)
var<uniform> material: MaterialBlock;

struct VertexInput {
    @location(0) position: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) uv0: vec2<f32>,
    @location(3) uv1: vec2<f32>,
    @location(4) uv2: vec2<f32>,
    @location(5) uv3: vec2<f32>,
    @location(6) color: vec4<f32>,
    @location(7) ambient: vec3<f32>,
    @location(8) emissive: vec3<f32>,
    @location(9) specular: vec3<f32>,
    @location(10) splat: vec4<f32>,
    @location(11) bone_index: u32,
    @location(12) mapper_codes: vec4<u32>,
    @location(13) mapper_params0: vec4<f32>,
    @location(14) mapper_params1: vec4<f32>,
};

struct VertexOutput {
    @builtin(position) clip_position: vec4<f32>,
    @location(0) uv0: vec2<f32>,
    @location(1) uv1: vec2<f32>,
    @location(2) uv2: vec2<f32>,
    @location(3) uv3: vec2<f32>,
    @location(4) color: vec4<f32>,
    @location(5) normal: vec3<f32>,
    @location(6) ambient: vec3<f32>,
    @location(7) emissive: vec3<f32>,
    @location(8) specular: vec3<f32>,
    @location(9) splat: vec4<f32>,
    @location(10) @interpolate(flat) mapper_codes: vec4<u32>,
    @location(11) mapper_params0: vec4<f32>,
    @location(12) mapper_params1: vec4<f32>,
};

fn map_uv(
    mapper: u32,
    uv: vec2<f32>,
    normal: vec3<f32>,
    clip_position: vec4<f32>,
    time_seconds: f32,
    params: vec4<f32>,
) -> vec2<f32> {
    switch mapper {
        case 1u, 2u, 12u, 13u: {
            return normalize(normal).xy * 0.5 + vec2<f32>(0.5);
        }
        case 3u: {
            let ndc = clip_position.xy / max(abs(clip_position.w), 0.00001);
            return vec2<f32>(ndc.x * 0.5 + 0.5, 0.5 - ndc.y * 0.5) * params.xy;
        }
        case 4u: {
            return uv * params.xy + vec2<f32>(time_seconds * params.z, time_seconds * params.w);
        }
        case 6u: {
            return uv * params.xy;
        }
        case 7u, 14u, 15u, 19u, 20u: {
            let width = max(params.y, 1.0);
            let last_frame = max(params.z, 0.0);
            let frame = min(floor(time_seconds * params.x + params.w), last_frame);
            let cell = vec2<f32>(frame - floor(frame / width) * width, floor(frame / width));
            let base_uv = select(uv, normalize(normal).xy * 0.5 + vec2<f32>(0.5), mapper != 7u);
            return (base_uv + cell) / width;
        }
        case 8u: {
            let angle = 6.28318530718 * time_seconds * params.x;
            let c = cos(angle);
            let s = sin(angle);
            let centered = (uv - params.yz) * vec2<f32>(params.w, params.w);
            return vec2<f32>(centered.x * c - centered.y * s, centered.x * s + centered.y * c) + params.yz;
        }
        case 9u: {
            return uv + vec2<f32>(
                params.x * sin(6.28318530718 * params.y * time_seconds),
                params.z * sin(6.28318530718 * params.w * time_seconds)
            );
        }
        case 10u: {
            return uv + floor(time_seconds * params.z) * params.xy;
        }
        case 11u: {
            let period = max(params.z, 0.001);
            let phase = fract(time_seconds / period);
            let triangle = 1.0 - abs(phase * 2.0 - 1.0);
            return uv + params.xy * (period * triangle);
        }
        case 16u: {
            let frame = floor(time_seconds * max(params.x, 0.0));
            let random_u = fract(sin(frame * 12.9898) * 43758.5453);
            let random_v = fract(sin(frame * 78.233) * 12345.6789);
            return uv + vec2<f32>(time_seconds * params.y + random_u, time_seconds * params.z + random_v);
        }
        case 17u: {
            return vec2<f32>(normalize(normal).z * 0.5 + 0.5, uv.y + time_seconds * params.x + params.y);
        }
        case 18u: {
            let angle = 6.28318530718 * time_seconds * params.x;
            let n = normalize(normal).xy;
            let c = cos(angle);
            let s = sin(angle);
            let rotated = vec2<f32>(n.x * c - n.y * s, n.x * s + n.y * c);
            return rotated * params.y + uv + vec2<f32>(time_seconds * params.z, time_seconds * params.w);
        }
        default: {
            return uv;
        }
    }
}

@vertex
fn vs_main(input: VertexInput) -> VertexOutput {
    var output: VertexOutput;
    let skin = bone_matrices[input.bone_index];
    let world_position = transform.model * skin * vec4<f32>(input.position, 1.0);
    let normal_matrix = transpose(inverse(transform.model * skin));
    let world_normal = normal_matrix * vec4<f32>(input.normal, 0.0);
    output.clip_position = camera.view_projection * world_position;
    output.normal = normalize(world_normal.xyz);
    let normal = normalize(world_normal.xyz);
    let time_seconds = material.mapper_time.x;
    output.uv0 = map_uv(input.mapper_codes.x, input.uv0, normal, output.clip_position, time_seconds, input.mapper_params0);
    output.uv1 = map_uv(input.mapper_codes.y, input.uv1, normal, output.clip_position, time_seconds, input.mapper_params1);
    output.uv2 = input.uv2;
    output.uv3 = input.uv3;
    output.mapper_codes = input.mapper_codes;
    output.mapper_params0 = input.mapper_params0;
    output.mapper_params1 = input.mapper_params1;
    output.color = input.color;
    output.ambient = input.ambient;
    output.emissive = input.emissive;
    output.specular = input.specular;
    output.splat = input.splat;
    return output;
}

fn detail_color(local: vec4<f32>, other: vec4<f32>, operation: u32) -> vec3<f32> {
    switch operation {
        case 0u: { return local.rgb; }
        case 1u: { return other.rgb; }
        case 2u: { return local.rgb * other.rgb; }
        case 3u: { return local.rgb + (vec3<f32>(1.0) - local.rgb) * other.rgb; }
        case 4u: { return local.rgb + other.rgb; }
        case 5u: { return local.rgb - other.rgb; }
        case 6u: { return other.rgb - local.rgb; }
        case 7u: { return mix(other.rgb, local.rgb, local.a); }
        case 8u: { return mix(other.rgb, local.rgb, other.a); }
        case 9u: { return local.rgb + other.rgb - vec3<f32>(0.5); }
        case 10u: { return (local.rgb + other.rgb - vec3<f32>(0.5)) * 2.0; }
        case 11u: { return local.rgb * other.rgb * 2.0; }
        case 12u: { return local.rgb + local.a * other.rgb; }
        default: { return local.rgb; }
    }
}

fn detail_alpha(local: f32, other: f32, operation: u32) -> f32 {
    switch operation {
        case 0u: { return local; }
        case 1u: { return other; }
        case 2u: { return local * other; }
        case 3u: { return local + (1.0 - local) * other; }
        default: { return local; }
    }
}

@fragment
fn fs_main(input: VertexOutput) -> @location(0) vec4<f32> {
    let weights = max(input.splat, vec4<f32>(0.0));
    let total = dot(weights, vec4<f32>(1.0));
    let stage_count = material.flags1.x;

    var albedo = vec4<f32>(1.0);
    if total > 0.0001 {
        let w = weights / total;
        albedo = textureSample(texture_stage0, sampler_stage0, input.uv0) * w.x
            + textureSample(texture_stage1, sampler_stage1, input.uv0) * w.y
            + textureSample(texture_stage2, sampler_stage2, input.uv0) * w.z
            + textureSample(texture_stage3, sampler_stage3, input.uv0) * w.w;
    } else if material.flags0.y != 0u && stage_count > 0u {
        albedo = textureSample(texture_stage0, sampler_stage0, input.uv0);
        if stage_count > 1u {
            let detail = textureSample(texture_stage1, sampler_stage1, input.uv1);
            albedo = vec4<f32>(
                detail_color(albedo, detail, material.flags1.w),
                detail_alpha(albedo.a, detail.a, material.flags2.x)
            );
        }
        if stage_count > 2u {
            let detail = textureSample(texture_stage2, sampler_stage2, input.uv2);
            albedo = vec4<f32>(
                detail_color(albedo, detail, material.flags1.w),
                detail_alpha(albedo.a, detail.a, material.flags2.x)
            );
        }
        if stage_count > 3u {
            let detail = textureSample(texture_stage3, sampler_stage3, input.uv3);
            albedo = vec4<f32>(
                detail_color(albedo, detail, material.flags1.w),
                detail_alpha(albedo.a, detail.a, material.flags2.x)
            );
        }
    }

    var color = albedo;
    let primary = material.flags0.x;
    if primary == 1u {
        color = albedo * input.color;
    } else if primary == 2u {
        color = vec4<f32>(albedo.rgb + input.color.rgb, input.color.a);
    } else if primary == 3u || primary == 4u {
        let env_uv = normalize(input.normal).xy * 0.5 + vec2<f32>(0.5);
        let bump_offset = (albedo.rg - vec2<f32>(0.5)) * 0.08;
        let environment_uv = input.uv1 + bump_offset;
        let environment = textureSample(texture_stage1, sampler_stage1, environment_uv);
        let luminance = dot(albedo.rgb, vec3<f32>(0.299, 0.587, 0.114));
        let environment_light = select(1.0, luminance, primary == 4u);
        color = vec4<f32>(environment.rgb * environment_light * input.color.rgb, environment.a * input.color.a);
    } else if primary == 5u {
        color = vec4<f32>(albedo.rgb * input.color.rgb * 2.0, albedo.a * input.color.a);
    }

    if total > 0.0001 {
        color = albedo;
    }

    // UI sprites and projected shadows retain their authored flat color;
    // they are not world-lit surfaces.
    if material.flags2.y == 3u || material.flags2.y == 4u {
        if material.flags0.z != 0u && color.a < 0.5 {
            discard;
        }
        return color;
    }
    let light_direction = normalize(vec3<f32>(0.35, 0.8, 0.45));
    let diffuse = max(dot(normalize(input.normal), light_direction), 0.18);
    var lit = color.rgb * diffuse + input.ambient * 0.18 + input.emissive;
    if material.flags0.w != 0u {
        lit += input.specular;
    }
    color = vec4<f32>(lit, color.a);
    if material.flags0.z != 0u && color.a < 0.5 {
        discard;
    }
    return color;
}
