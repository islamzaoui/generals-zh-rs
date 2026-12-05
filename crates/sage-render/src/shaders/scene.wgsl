// Ported from WW3D2/mapper.cpp and shader.cpp at the pinned GeneralsGameCode revision.
// mapper codes here are runtime Mapper_ID values; mesh.rs translates the separate W3D wire enum.
struct CameraBlock {
    view_projection: mat4x4<f32>,
    view_position: vec4<f32>,
    world_to_view: mat4x4<f32>,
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
    light_direction: vec4<f32>,
    light_color: vec4<f32>,
    ambient_color: vec4<f32>,
    fog_color: vec4<f32>,
    fog_range: vec4<f32>,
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
    @location(15) mapper_extra_params0: vec4<f32>,
    @location(16) mapper_extra_params1: vec4<f32>,
    @location(17) material_flags: u32,
};

const W3D_ALPHA_TEST_REFERENCE: f32 = 96.0 / 255.0;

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
    @location(13) @interpolate(flat) material_flags: u32,
    @location(14) view_distance: f32,
    @location(15) world_position: vec3<f32>,
    @location(16) shininess: f32,
};

fn environment_uv(direction: vec3<f32>) -> vec2<f32> {
    // WW3D2 environment mapping scales the selected direction by 0.5 and biases it by 0.5.
    return direction.xy * 0.5 + vec2<f32>(0.5);
}

fn environment_uv_axis(direction: vec3<f32>, axis: u32) -> vec2<f32> {
    // WSEnvMapperClass selects the two coordinates orthogonal to its configured axis.
    switch axis {
        case 0u: { return vec2<f32>(direction.y, direction.z) * 0.5 + vec2<f32>(0.5); }
        case 1u: { return vec2<f32>(direction.x, direction.z) * 0.5 + vec2<f32>(0.5); }
        default: { return environment_uv(direction); }
    }
}

fn environment_direction_axis(direction: vec3<f32>, axis: u32) -> vec2<f32> {
    // Grid WSEnv mappers apply a half-cell scale directly to the selected direction.
    switch axis {
        case 0u: { return vec2<f32>(direction.y, direction.z); }
        case 1u: { return vec2<f32>(direction.x, direction.z); }
        default: { return direction.xy; }
    }
}

fn inverse_transpose_3x3(matrix: mat3x3<f32>) -> mat3x3<f32> {
    let column0 = matrix[0];
    let column1 = matrix[1];
    let column2 = matrix[2];
    let cofactor0 = cross(column1, column2);
    let cofactor1 = cross(column2, column0);
    let cofactor2 = cross(column0, column1);
    let determinant = dot(column0, cofactor0);
    if abs(determinant) < 0.0000001 {
        return mat3x3<f32>(
            vec3<f32>(1.0, 0.0, 0.0),
            vec3<f32>(0.0, 1.0, 0.0),
            vec3<f32>(0.0, 0.0, 1.0)
        );
    }
    let inverse_determinant = 1.0 / determinant;
    return mat3x3<f32>(
        cofactor0 * inverse_determinant,
        cofactor1 * inverse_determinant,
        cofactor2 * inverse_determinant
    );
}

fn map_uv(
    mapper: u32,
    uv: vec2<f32>,
    normal: vec3<f32>,
    view_direction: vec3<f32>,
    world_position: vec3<f32>,
    clip_position: vec4<f32>,
    time_seconds: f32,
    params: vec4<f32>,
    extra: vec4<f32>,
    mapper_flags: u32,
) -> vec2<f32> {
    let reflection = reflect(-normalize(view_direction), normalize(normal));
    let camera_normal = normalize((camera.world_to_view * vec4<f32>(normal, 0.0)).xyz);
    let camera_view_direction = normalize((camera.world_to_view * vec4<f32>(view_direction, 0.0)).xyz);
    let camera_reflection = reflect(-camera_view_direction, camera_normal);
    switch mapper {
        // 1: LINEAR_OFFSET.
        case 1u: {
            var offset = -time_seconds * params.zw + extra.xy;
            if extra.z > 0.5 {
                offset = clamp(offset, -params.xy, params.xy);
            } else {
                offset = fract(offset);
            }
            return uv * params.xy + offset;
        }
        // 2: CLASSIC_ENVIRONMENT (camera-space normal in WW3D2).
        // 3: ENVIRONMENT (camera-space reflection vector in WW3D2).
        // 14/15 are their world-space counterparts. The renderer currently
        // carries world-space directions for both environment paths.
        case 2u: { return environment_uv(camera_normal); }
        case 3u: { return environment_uv(camera_reflection); }
        case 14u: { return environment_uv_axis(normalize(normal), u32(extra.z)); }
        case 15u: { return environment_uv_axis(normalize(reflection), u32(extra.z)); }
        // 4: SCREEN, sharing the linear offset parameters with mapper 1.
        case 4u: {
            let ndc = clip_position.xy / max(abs(clip_position.w), 0.00001);
            let screen_uv = vec2<f32>(ndc.x * 0.5 + 0.5, 0.5 - ndc.y * 0.5);
            var offset = -time_seconds * params.zw + extra.xy;
            if extra.z > 0.5 {
                offset = clamp(offset, -params.xy, params.xy);
            } else {
                offset = fract(offset);
            }
            return screen_uv * params.xy + offset;
        }
        // 8: SCALE.
        case 8u: { return uv * params.xy; }
        // 9: GRID; 16/17 are normal/reflection grids and 21/22
        // are their world-space variants.
        case 9u, 16u, 17u, 21u, 22u: {
            let width = max(params.y, 1.0);
            let frame_count = max(params.z, 1.0);
            let raw_frame = floor(time_seconds * abs(params.x)) + params.w;
            let wrapped_frame = raw_frame - floor(raw_frame / frame_count) * frame_count;
            let frame = select(
                wrapped_frame,
                (frame_count - 1.0) - wrapped_frame,
                params.x < 0.0
            );
            let x = frame - floor(frame / width) * width;
            let y = floor(frame / width);
            var base_direction = vec2<f32>(0.0);
            var environment_grid = false;
            if mapper == 16u {
                base_direction = camera_normal.xy;
                environment_grid = true;
            } else if mapper == 17u {
                base_direction = camera_reflection.xy;
                environment_grid = true;
            } else if mapper == 21u {
                base_direction = environment_direction_axis(normalize(normal), u32(extra.z));
                environment_grid = true;
            } else if mapper == 22u {
                base_direction = environment_direction_axis(normalize(reflection), u32(extra.z));
                environment_grid = true;
            }
            if environment_grid {
                // WW3D2 maps the raw normal/reflection into a half-sized tile
                // and biases it to the center of the selected grid cell.
                let half_cell = 0.5 / width;
                return base_direction * half_cell
                    + vec2<f32>(x, y) / width
                    + vec2<f32>(half_cell);
            }
            // GridTextureMapperClass offsets the authored per-cell UVs; it does not scale them.
            return uv + vec2<f32>(x, y) / width;
        }
        // 10: ROTATE.
        case 10u: {
            let angle = 6.28318530718 * time_seconds * params.x;
            let c = cos(angle);
            let s = sin(angle);
            let scale = vec2<f32>(params.w, extra.x);
            let center = params.yz;
            let rotated = vec2<f32>(
                c * uv.x - s * uv.y,
                s * uv.x + c * uv.y
            );
            let offset = vec2<f32>(
                -scale.x * (c * center.x - s * center.y - center.x),
                -scale.y * (s * center.x + c * center.y - center.y)
            );
            return rotated * scale + offset;
        }
        // 11: SINE_LINEAR_OFFSET.
        case 11u: {
            let offset = vec2<f32>(
                params.x * sin(6.28318530718 * params.y * time_seconds + params.z * 3.14159265359),
                params.w * sin(6.28318530718 * extra.x * time_seconds + extra.y * 3.14159265359)
            );
            return uv * extra.zw + offset;
        }
        // 12: STEP_LINEAR_OFFSET.
        case 12u: {
            let steps = floor(time_seconds * params.z);
            let offset = steps * params.xy;
            if extra.z > 0.5 {
                return uv * extra.xy + clamp(offset, -extra.xy, extra.xy);
            }
            return uv * extra.xy + fract(offset);
        }
        // 13: ZIGZAG_LINEAR_OFFSET.
        case 13u: {
            if params.z <= 0.0 { return uv * extra.xy; }
            let period = params.z;
            let remainder = time_seconds - floor(time_seconds / period) * period;
            let offset = min(remainder, period - remainder) * params.xy;
            return uv * extra.xy + offset;
        }
        // 18: RANDOM, rotating and translating once per FPS interval.
        case 18u: {
            let fps = max(params.x, 0.0);
            let frame = floor(time_seconds * fps);
            let remainder = select(
                time_seconds,
                time_seconds - frame / max(fps, 0.00001),
                fps > 0.00001
            );
            let random_u = fract(sin(frame * 12.9898) * 43758.5453);
            let random_v = fract(sin(frame * 78.233) * 12345.6789);
            let angle = fract(sin(frame * 39.3467) * 24634.6345) * 6.28318530718;
            let c = cos(angle);
            let s = sin(angle);
            let rotated = vec2<f32>(
                c * uv.x - s * uv.y,
                s * uv.x + c * uv.y
            );
            return rotated * extra.xy
                + vec2<f32>(random_u, random_v)
                + remainder * params.yz;
        }
        // 19: EDGE.
        case 19u: {
            let edge = select(camera_normal.z, camera_reflection.z, params.z > 0.5);
            return vec2<f32>(
                edge * 0.5 + 0.5,
                fract(params.y + time_seconds * params.x)
            );
        }
        // 20: BUMPENV uses the inherited linear-offset UV matrix; the
        // bump-environment matrix itself is a separate fixed-function stage state.
        case 20u: {
            var offset = -time_seconds * params.zw + extra.zw;
            if (mapper_flags & 1u) != 0u {
                offset = clamp(offset, -extra.xy, extra.xy);
            } else {
                offset = fract(offset);
            }
            return uv * extra.xy + offset;
        }
        // 5/6/7 are legacy mapper IDs with no active WW3D2 implementation.
        default: { return uv; }
    }
}
@vertex
fn vs_main(input: VertexInput) -> VertexOutput {
    var output: VertexOutput;
    let skin = bone_matrices[input.bone_index];
    let world_matrix = transform.model * skin;
    let world_position = world_matrix * vec4<f32>(input.position, 1.0);
    let normal_matrix = inverse_transpose_3x3(mat3x3<f32>(
        world_matrix[0].xyz,
        world_matrix[1].xyz,
        world_matrix[2].xyz
    ));
    let world_normal = normal_matrix * input.normal;
    output.clip_position = camera.view_projection * world_position;
    output.normal = normalize(world_normal);
    let normal = normalize(world_normal);
    let time_seconds = material.mapper_time.x;
    let view_direction = camera.view_position.xyz - world_position.xyz;
    output.uv0 = map_uv(input.mapper_codes.x, input.uv0, normal, view_direction, world_position.xyz,
        output.clip_position, time_seconds, input.mapper_params0, input.mapper_extra_params0,
        input.mapper_codes.z & 1u);
    output.uv1 = map_uv(input.mapper_codes.y, input.uv1, normal, view_direction, world_position.xyz,
        output.clip_position, time_seconds, input.mapper_params1, input.mapper_extra_params1,
        (input.mapper_codes.z >> 1u) & 1u);
    output.uv2 = input.uv2;
    output.uv3 = input.uv3;
    output.mapper_codes = input.mapper_codes;
    output.mapper_params0 = input.mapper_params0;
    output.mapper_params1 = input.mapper_params1;
    output.material_flags = input.material_flags;
    // WW3D2 depth cue is based on camera-space Z depth, not radial eye distance.
    let camera_space_position = camera.world_to_view * world_position;
    output.view_distance = abs(camera_space_position.z);
    output.world_position = world_position.xyz;
    output.shininess = max(bitcast<f32>(input.mapper_codes.w), 1.0);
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

fn apply_w3d_fog(
    fragment: vec3<f32>,
    fog_color: vec3<f32>,
    fog_factor: f32,
    function: u32,
) -> vec3<f32> {
    switch function {
        case 1u: { return mix(fragment, fog_color, fog_factor); }
        case 2u: { return fragment * (1.0 - fog_factor); }
        case 3u: { return mix(fragment, vec3<f32>(1.0), fog_factor); }
        default: { return fragment; }
    }
}

@fragment
fn fs_main(input: VertexOutput) -> @location(0) vec4<f32> {
    let weights = max(input.splat, vec4<f32>(0.0));
    let total = dot(weights, vec4<f32>(1.0));
    let stage_count = material.flags1.x;

    var albedo = vec4<f32>(1.0);
    if total > 0.0001 && material.flags0.y != 0u {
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
                detail_color(albedo, detail, material.flags1.y),
                detail_alpha(albedo.a, detail.a, material.flags1.z)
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
    if material.flags0.y == 0u {
        // With texturing disabled, WW3D2 disables stage zero and the fixed-
        // function cascade falls back to the diffuse vertex/material color.
        color = input.color;
    } else if primary == 1u {
        color = albedo * input.color;
    } else if primary == 2u {
        // WW3D2's additive primary gradient adds RGB and multiplies alpha.
        color = vec4<f32>(albedo.rgb + input.color.rgb, albedo.a * input.color.a);
    } else if primary == 3u || primary == 4u {
        // Stage zero supplies the bump vector; a BUMPENV mapper optionally
        // rotates and scales it before offsetting the environment stage.
        var bump_rotation = 0.0;
        var bump_scale = 1.0;
        if input.mapper_codes.x == 20u {
            bump_rotation = 6.28318530718 * input.mapper_params0.x * material.mapper_time.x;
            bump_scale = input.mapper_params0.y;
        }
        let c = cos(bump_rotation) * bump_scale;
        let s = sin(bump_rotation) * bump_scale;
        let bump = albedo.rg - vec2<f32>(0.5);
        let bump_offset = vec2<f32>(
            c * bump.x - s * bump.y,
            s * bump.x + c * bump.y
        );
        let environment_uv = input.uv1 + bump_offset;
        let environment = textureSample(texture_stage1, sampler_stage1, environment_uv);
        let luminance = dot(albedo.rgb, vec3<f32>(0.299, 0.587, 0.114));
        let environment_light = select(1.0, luminance, primary == 4u);
        color = vec4<f32>(environment.rgb * environment_light * input.color.rgb, environment.a * input.color.a);
    } else if primary == 5u {
        color = vec4<f32>(albedo.rgb * input.color.rgb * 2.0, albedo.a * input.color.a);
    }

    // Water has its own fresnel/reflection/specular path. WaterMesh supplies
    // deterministic wave normals on the CPU; the time term adds a subtle
    // independent ripple so the material remains animated between mesh updates.
    if material.flags2.y == 2u {
        let view_direction = normalize(camera.view_position.xyz - input.world_position);
        let normal = normalize(input.normal + vec3<f32>(
            0.025 * sin(input.world_position.x * 0.08 + material.mapper_time.x * 1.7),
            0.0,
            0.025 * cos(input.world_position.z * 0.09 - material.mapper_time.x * 1.3)
        ));
        let fresnel = pow(1.0 - clamp(abs(dot(normal, view_direction)), 0.0, 1.0), 5.0);
        let reflection_direction = reflect(-view_direction, normal);
        let reflection_uv = environment_uv(reflection_direction);
        let reflection = textureSample(texture_stage1, sampler_stage1, reflection_uv);
        let sun_direction = normalize(material.light_direction.xyz);
        let half_vector = normalize(sun_direction + view_direction);
        let specular = pow(max(dot(normal, half_vector), 0.0), 48.0);
        let base_water = color.rgb * (0.45 + 0.25 * max(dot(normal, sun_direction), 0.0));
        let reflected = mix(base_water, reflection.rgb, 0.25 + 0.6 * fresnel);
        let water_rgb = reflected + material.light_color.rgb * specular * (0.25 + 0.75 * fresnel);
        let water_alpha = clamp(color.a * 0.72 + fresnel * 0.2, 0.12, 0.92);
        var water_color = vec4<f32>(water_rgb, water_alpha);
        if material.fog_range.z > 0.5 && material.flags2.z != 0u {
            let fog_factor = clamp(
                (input.view_distance - material.fog_range.x) /
                    max(material.fog_range.y - material.fog_range.x, 0.0001),
                0.0, 1.0
            );
            water_color = vec4<f32>(
                apply_w3d_fog(water_color.rgb, material.fog_color.rgb, fog_factor, material.flags2.z),
                water_color.a
            );
        }
        if material.flags0.z != 0u && water_color.a < W3D_ALPHA_TEST_REFERENCE {
            discard;
        }
        return water_color;
    }

    // UI sprites and projected shadows retain their authored flat color;
    // they are not world-lit surfaces.
    if material.flags2.y == 3u || material.flags2.y == 4u {
        if material.flags0.z != 0u && color.a < W3D_ALPHA_TEST_REFERENCE {
            discard;
        }
        return color;
    }
    let light_direction = normalize(material.light_direction.xyz);
    let diffuse = max(dot(normalize(input.normal), light_direction), 0.0);
    var lit = color.rgb * material.light_color.rgb * diffuse
        + input.ambient * material.ambient_color.rgb + input.emissive;
    let emissive_only = (input.material_flags & 0x00000002u) != 0u;
    let no_realtime_lighting = (input.material_flags & 0x08000000u) != 0u;
    let copy_specular_to_diffuse = (input.material_flags & 0x00000004u) != 0u;
    if emissive_only || no_realtime_lighting {
        lit = color.rgb + input.emissive;
    }
    if material.flags0.w != 0u {
        let view_direction = normalize(camera.view_position.xyz - input.world_position);
        let half_vector = normalize(light_direction + view_direction);
        let specular_power = pow(
            max(dot(normalize(input.normal), half_vector), 0.0),
            input.shininess
        );
        lit += input.specular * material.light_color.rgb * specular_power;
    }
    if copy_specular_to_diffuse {
        lit += input.specular;
    }
    color = vec4<f32>(lit, color.a);

    let uses_depth_cue = (input.material_flags & 0x00000001u) != 0u;
    let depth_cue_to_alpha = (input.material_flags & 0x00000008u) != 0u;
    if uses_depth_cue && material.fog_range.z > 0.5 && material.flags2.z != 0u {
        let fog_factor = clamp(
            (input.view_distance - material.fog_range.x) /
                max(material.fog_range.y - material.fog_range.x, 0.0001),
            0.0, 1.0
        );
        if depth_cue_to_alpha {
            color.a *= 1.0 - fog_factor;
        } else {
            color = vec4<f32>(
                apply_w3d_fog(color.rgb, material.fog_color.rgb, fog_factor, material.flags2.z),
                color.a
            );
        }
    }
    if material.flags0.z != 0u && color.a < W3D_ALPHA_TEST_REFERENCE {
        discard;
    }
    return color;
}
