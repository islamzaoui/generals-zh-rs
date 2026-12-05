//! GPU-ready vertex formats and W3D mesh buffer upload.
//!
//! Vertex-material mapper decoding is ported from
//! `external/generals-game-code/Core/Libraries/Source/WWVegas/WW3D2/vertmaterial.cpp`
//! and mapper parameter semantics from `.../WW3D2/mapper.cpp` at the pinned upstream revision.

use std::collections::BTreeMap;

use bytemuck::{Pod, Zeroable};
use glam::Mat4;
use wgpu::util::DeviceExt;

use sage_w3d::{W3dMaterialPass, W3dMesh, W3dVertexMaterial, W3dVertexMaterialInfo};

use crate::RenderError;

/// Maximum number of bone matrices bound for a single mesh.
pub const MAX_SKIN_BONES: usize = 128;

/// Pinned WW3D2 supports two texture stages in each of its four material passes.
pub const MAX_W3D_TEXTURE_STAGES: usize = 2;

fn validate_w3d_texture_stage_count(count: usize) -> Result<(), RenderError> {
    if count > MAX_W3D_TEXTURE_STAGES {
        return Err(RenderError::InvalidMesh(format!(
            "W3D material pass has {count} texture stages; pinned WW3D2 supports at most {MAX_W3D_TEXTURE_STAGES}"
        )));
    }
    Ok(())
}

/// Interleaved vertex layout shared by 3D meshes and generated render batches.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Pod, Zeroable)]
pub struct RenderVertex {
    /// Object-space position.
    pub position: [f32; 3],
    /// Object-space normal.
    pub normal: [f32; 3],
    /// Texture coordinates.
    pub uv: [f32; 2],
    /// Texture coordinates for W3D texture stage one.
    pub uv1: [f32; 2],
    /// Texture coordinates for W3D texture stage two.
    pub uv2: [f32; 2],
    /// Texture coordinates for W3D texture stage three.
    pub uv3: [f32; 2],
    /// Vertex color and alpha.
    pub color: [f32; 4],
    /// Per-vertex ambient material color.
    pub ambient: [f32; 3],
    /// Per-vertex emissive material color.
    pub emissive: [f32; 3],
    /// Per-vertex specular color for secondary-gradient shading.
    pub specular: [f32; 3],
    /// Four normalized terrain splat weights; zero for ordinary meshes.
    pub splat_weights: [f32; 4],
    /// Single W3D bone index; defaults to identity bone zero.
    pub bone_index: u32,
    /// Runtime mapper IDs for stages zero and one; lane two stores mapper flags and lane three stores shininess bits.
    pub mapper_codes: [u32; 4],
    /// Mapper parameters for texture stage zero.
    pub mapper_params0: [f32; 4],
    /// Mapper parameters for texture stage one.
    pub mapper_params1: [f32; 4],
    /// Extended mapper parameters for texture stage zero.
    pub mapper_extra_params0: [f32; 4],
    /// Extended mapper parameters for texture stage one.
    pub mapper_extra_params1: [f32; 4],
    /// W3D vertex-material attribute bits affecting lighting and color.
    pub material_flags: u32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct MapperConfig {
    code: u32,
    params: [f32; 4],
    extra: [f32; 4],
    flags: u32,
}

impl Default for MapperConfig {
    fn default() -> Self {
        Self {
            code: 0,
            params: [1.0, 1.0, 0.0, 0.0],
            extra: [1.0, 1.0, 0.0, 0.0],
            flags: 0,
        }
    }
}

fn parse_mapper_arguments(arguments: Option<&str>) -> std::collections::BTreeMap<String, f32> {
    let mut parsed = std::collections::BTreeMap::new();
    let Some(arguments) = arguments else {
        return parsed;
    };
    for token in arguments.split(|ch: char| ch.is_whitespace() || ch == ',' || ch == ';') {
        let Some((key, value)) = token.split_once('=') else {
            continue;
        };
        let value = value.trim().trim_end_matches(';');
        let parsed_value = value
            .parse::<f32>()
            .ok()
            .filter(|value| value.is_finite())
            .or_else(|| value.eq_ignore_ascii_case("true").then_some(1.0))
            .or_else(|| value.eq_ignore_ascii_case("false").then_some(0.0));
        if let Some(value) = parsed_value {
            parsed.insert(key.trim().to_ascii_lowercase(), value);
        }
    }
    parsed
}

fn mapper_axis(arguments: Option<&str>) -> f32 {
    let Some(arguments) = arguments else {
        return 2.0;
    };
    for token in arguments.split(|ch: char| ch.is_whitespace() || ch == ',' || ch == ';') {
        let Some((key, value)) = token.split_once('=') else {
            continue;
        };
        if key.trim().eq_ignore_ascii_case("Axis") {
            return match value
                .trim()
                .trim_end_matches(';')
                .to_ascii_uppercase()
                .as_str()
            {
                "X" => 0.0,
                "Y" => 1.0,
                "Z" => 2.0,
                _ => 2.0,
            };
        }
    }
    2.0
}

fn runtime_mapper_code(wire_code: u32) -> Option<u32> {
    // W3DVERTMAT_STAGE*_MAPPING_* values in w3d_file.h are a separate
    // enumeration from TextureMapperClass::MAPPER_ID_* in mapper.h.
    Some(match wire_code {
        0 => 0,   // UV -> unknown/static passthrough
        1 => 3,   // ENVIRONMENT
        2 => 2,   // CHEAP_ENVIRONMENT -> CLASSIC_ENVIRONMENT
        3 => 4,   // SCREEN
        4 => 1,   // LINEAR_OFFSET
        5 => 7,   // SILHOUETTE (obsolete passthrough)
        6 => 8,   // SCALE
        7 => 9,   // GRID
        8 => 10,  // ROTATE
        9 => 11,  // SINE_LINEAR_OFFSET
        10 => 12, // STEP_LINEAR_OFFSET
        11 => 13, // ZIGZAG_LINEAR_OFFSET
        12 => 14, // WS_CLASSIC_ENVIRONMENT
        13 => 15, // WS_ENVIRONMENT
        14 => 16, // GRID_CLASSIC_ENVIRONMENT
        15 => 17, // GRID_ENVIRONMENT
        16 => 18, // RANDOM
        17 => 19, // EDGE
        18 => 20, // BUMPENV
        19 => 21, // GRID_WS_CLASSIC_ENVIRONMENT
        20 => 22, // GRID_WS_ENVIRONMENT
        _ => return None,
    })
}

fn mapper_config(
    material: Option<&W3dVertexMaterial>,
    stage: usize,
) -> Result<MapperConfig, RenderError> {
    let Some(material) = material else {
        return Ok(MapperConfig::default());
    };
    let Some(info) = material.info else {
        return Ok(MapperConfig::default());
    };
    let (wire_code, arguments) = match stage {
        0 => (
            (info.attributes & 0x00ff_0000) >> 16,
            material.mapper_args0.as_deref(),
        ),
        1 => (
            (info.attributes & 0x0000_ff00) >> 8,
            material.mapper_args1.as_deref(),
        ),
        _ => return Ok(MapperConfig::default()),
    };
    let code = runtime_mapper_code(wire_code).ok_or_else(|| {
        RenderError::InvalidMesh(format!(
            "W3D texture stage {stage} uses unknown on-disk mapper type {wire_code}"
        ))
    })?;
    let args = parse_mapper_arguments(arguments);
    let value = |name: &str, default: f32| {
        args.get(&name.to_ascii_lowercase())
            .copied()
            .unwrap_or(default)
    };
    // Numeric IDs match WW3D2 TextureMapperClass::MAPPER_ID_* exactly.
    // The second vec4 carries parameters that do not fit in the first four slots.
    let scale = [value("UScale", 1.0), value("VScale", 1.0)];
    let mut params = [scale[0], scale[1], 0.0, 0.0];
    let mut extra = [1.0, 1.0, 0.0, 0.0];
    let mut flags = 0;
    match code {
        // LINEAR_OFFSET and SCREEN share the linear offset parameters.
        1 | 4 => {
            params = [
                scale[0],
                scale[1],
                value("UPerSec", 0.0),
                value("VPerSec", 0.0),
            ];
            extra = [
                value("UOffset", 0.0),
                value("VOffset", 0.0),
                value("ClampFix", 0.0),
                0.0,
            ];
        }
        // CLASSIC_ENVIRONMENT, ENVIRONMENT, AXIAL, ANIMATING_1D and the
        // obsolete SILHOUETTE mapper have no numeric arguments in WW3D2.
        0 | 2 | 3 | 5 | 6 | 7 => {}
        // World-space environment mappers default to the Z axis and accept Axis=X/Y/Z.
        14 | 15 => {
            extra[2] = mapper_axis(arguments);
        }
        // SCALE.
        8 => {}
        // GRID and the four animated environment-grid variants.
        9 | 16 | 17 | 21 | 22 => {
            let log2_width = value("Log2Width", 1.0).floor().clamp(0.0, 10.0);
            let width = 2.0_f32.powf(log2_width);
            let last = value("Last", 0.0);
            let last = if last <= 0.0 {
                width * width
            } else {
                last.floor()
            };
            params = [
                value("FPS", 1.0),
                width,
                last.max(1.0),
                value("Offset", 0.0).floor(),
            ];
            if matches!(code, 21 | 22) {
                extra[2] = mapper_axis(arguments);
            }
        }
        // ROTATE.
        10 => {
            params = [
                value("Speed", 0.1),
                value("UCenter", 0.0),
                value("VCenter", 0.0),
                scale[0],
            ];
            extra[0] = scale[1];
        }
        // SINE_LINEAR_OFFSET.
        11 => {
            params = [
                value("UAmp", 1.0),
                value("UFreq", 1.0),
                value("UPhase", 0.0),
                value("VAmp", 1.0),
            ];
            extra = [
                value("VFreq", 1.0),
                value("VPhase", 0.0),
                scale[0],
                scale[1],
            ];
        }
        // STEP_LINEAR_OFFSET.
        12 => {
            params = [
                value("UStep", 0.0),
                value("VStep", 0.0),
                value("SPS", 0.0),
                0.0,
            ];
            extra = [scale[0], scale[1], value("ClampFix", 0.0), 0.0];
        }
        // ZIGZAG_LINEAR_OFFSET.
        13 => {
            params = [
                value("UPerSec", 0.0),
                value("VPerSec", 0.0),
                value("Period", 0.0).abs(),
                0.0,
            ];
            extra = [scale[0], scale[1], 0.0, 0.0];
        }
        // RANDOM.
        18 => {
            params = [
                value("FPS", 0.0),
                value("UPerSec", 0.0),
                value("VPerSec", 0.0),
                0.0,
            ];
            extra = [scale[0], scale[1], 0.0, 0.0];
        }
        // EDGE.
        19 => {
            params = [
                value("VPerSec", 0.0),
                value("VStart", 0.0),
                value("UseReflect", 0.0),
                0.0,
            ];
        }
        // BUMPENV inherits LinearOffsetTextureMapperClass for its UV transform.
        20 => {
            params = [
                value("BumpRotation", 0.0),
                value("BumpScale", 1.0),
                value("UPerSec", 0.0),
                value("VPerSec", 0.0),
            ];
            extra = [
                scale[0],
                scale[1],
                value("UOffset", 0.0),
                value("VOffset", 0.0),
            ];
            flags = u32::from(value("ClampFix", 0.0) > 0.5);
        }
        _ => {}
    }
    if !params
        .iter()
        .chain(extra.iter())
        .all(|value| value.is_finite())
    {
        return Err(RenderError::InvalidMesh(format!(
            "W3D texture stage {stage} has non-finite mapper parameters"
        )));
    }
    Ok(MapperConfig {
        code,
        params,
        extra,
        flags,
    })
}

#[derive(Debug, Clone, Copy, Default)]
struct MaterialColorUsage {
    diffuse: bool,
    ambient: bool,
    emissive: bool,
}

fn material_color_usage(source: &W3dMesh, pass: &W3dMaterialPass) -> MaterialColorUsage {
    let mut usage = MaterialColorUsage::default();
    for vertex_index in 0..source.vertices.len() {
        let material_id = if pass.vertex_material_ids.len() == 1 {
            pass.vertex_material_ids.first().copied()
        } else {
            pass.vertex_material_ids.get(vertex_index).copied()
        }
        .unwrap_or(0) as usize;
        let info = source
            .vertex_materials
            .get(material_id)
            .and_then(|material| material.info);
        if let Some(info) = info {
            usage.diffuse |= info.diffuse.iter().any(|channel| *channel != 0);
            usage.ambient |= info.ambient.iter().any(|channel| *channel != 0);
            usage.emissive |= info.emissive.iter().any(|channel| *channel != 0);
        } else {
            // A null/default WW3D2 vertex material has white diffuse and ambient
            // channels and a black emissive channel.
            usage.diffuse = true;
            usage.ambient = true;
        }
    }
    usage
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct MaterialVertexColors {
    diffuse: [f32; 4],
    ambient: [f32; 3],
    emissive: [f32; 3],
}

fn material_vertex_colors(
    material: Option<W3dVertexMaterialInfo>,
    dcg: Option<[u8; 4]>,
    dig: Option<[u8; 3]>,
    usage: MaterialColorUsage,
) -> MaterialVertexColors {
    let (diffuse, ambient, emissive, opacity) =
        material.map_or(([1.0; 3], [1.0; 3], [0.0; 3], 1.0), |info| {
            (
                info.diffuse.map(|value| f32::from(value) / 255.0),
                info.ambient.map(|value| f32::from(value) / 255.0),
                info.emissive.map(|value| f32::from(value) / 255.0),
                info.opacity.clamp(0.0, 1.0),
            )
        });
    let mut result = MaterialVertexColors {
        diffuse: [diffuse[0], diffuse[1], diffuse[2], opacity],
        ambient,
        emissive,
    };
    let Some(dcg) = dcg else {
        // WW3D2 resets the DIG (emissive-source) selection during post-load
        // processing when there is no DCG array to combine it with.
        return result;
    };

    let mut vertex_color = dcg.map(|value| f32::from(value) / 255.0);
    if let Some(dig) = dig {
        // The pinned MeshMatDescClass::Post_Load_Process multiplies DIG into
        // DCG, then uses the combined array as the diffuse color source.
        for channel in 0..3 {
            vertex_color[channel] *= f32::from(dig[channel]) / 255.0;
        }
    }

    if usage.diffuse && !usage.ambient && !usage.emissive {
        for channel in 0..3 {
            vertex_color[channel] *= diffuse[channel];
        }
        vertex_color[3] *= opacity;
        result.diffuse = vertex_color;
    } else if usage.diffuse && usage.ambient && !usage.emissive {
        for channel in 0..3 {
            vertex_color[channel] *= diffuse[channel];
        }
        vertex_color[3] *= opacity;
        result.diffuse = vertex_color;
        // WW3D2 selects COLOR1 for both diffuse and ambient material sources.
        result.ambient = [vertex_color[0], vertex_color[1], vertex_color[2]];
    } else if !usage.diffuse && usage.ambient && !usage.emissive {
        // With ambient-only materials the DCG array feeds ambient; diffuse
        // continues to come from the vertex material itself.
        result.ambient = [
            vertex_color[0] * ambient[0] * opacity,
            vertex_color[1] * ambient[1] * opacity,
            vertex_color[2] * ambient[2] * opacity,
        ];
    } else if !usage.diffuse && !usage.ambient && usage.emissive {
        for channel in 0..3 {
            vertex_color[channel] *= emissive[channel];
        }
        vertex_color[3] *= opacity;
        result.diffuse = vertex_color;
    } else {
        // Other combinations retain the source arrays and material channels
        // independently, as in the WW3D2 post-load fallback.
        result.diffuse = vertex_color;
    }
    result
}

fn validate_skin_palette(vertex_bones: &[u32], bone_count: usize) -> Result<(), RenderError> {
    if vertex_bones.iter().any(|bone| *bone as usize >= bone_count) {
        return Err(RenderError::InvalidMesh(format!(
            "vertex references a bone outside the {bone_count}-entry skinning palette"
        )));
    }
    Ok(())
}

fn indices_for_visibility(
    source_indices: &[u32],
    vertex_bones: &[u32],
    visible: &[bool],
) -> Vec<u32> {
    let mut indices = source_indices.to_vec();
    for triangle in (0..source_indices.len()).step_by(3) {
        let source = &source_indices[triangle..triangle + 3];
        let hidden = source.iter().any(|index| {
            let bone = vertex_bones[*index as usize] as usize;
            visible.get(bone).is_some_and(|is_visible| !*is_visible)
        });
        if hidden {
            indices[triangle + 1] = source[0];
            indices[triangle + 2] = source[0];
        }
    }
    indices
}

impl RenderVertex {
    /// Creates an unskinned white vertex without terrain splat weights.
    #[must_use]
    pub const fn new(position: [f32; 3], normal: [f32; 3], uv: [f32; 2]) -> Self {
        Self {
            position,
            normal,
            uv,
            uv1: uv,
            uv2: uv,
            uv3: uv,
            color: [1.0; 4],
            ambient: [1.0; 3],
            emissive: [0.0; 3],
            specular: [0.0; 3],
            splat_weights: [0.0; 4],
            bone_index: 0,
            mapper_codes: [0; 4],
            mapper_params0: [1.0, 1.0, 0.0, 0.0],
            mapper_params1: [1.0, 1.0, 0.0, 0.0],
            mapper_extra_params0: [1.0, 1.0, 0.0, 0.0],
            mapper_extra_params1: [1.0, 1.0, 0.0, 0.0],
            material_flags: 0,
        }
    }
}

/// A GPU mesh batch corresponding to one W3D material-pass state.
pub struct GpuMaterialBatch {
    /// Index of the W3D material pass.
    pub pass_index: usize,
    /// First-stage shader identifier, when the pass supplies one.
    pub shader_id: Option<u32>,
    /// First texture-stage texture identifier, when supplied.
    pub texture_id: Option<u32>,
    /// FX shader identifier, when the pass supplies one.
    pub fx_shader_id: Option<u32>,
    /// Decoded fixed-function shader state.
    pub shader: Option<sage_w3d::W3dShader>,
    /// Programmable FX shader metadata retained for client effect dispatch.
    pub fx_shader: Option<sage_w3d::W3dFxShader>,
    /// Referenced texture filename, when the texture table contains the ID.
    pub texture_name: Option<String>,
    /// Texture filenames bound to each texture stage in this material pass.
    pub texture_stage_names: Vec<Option<String>>,
    /// Number of texture stages in this material pass.
    pub stage_count: u32,
    /// Uploaded geometry for this material group.
    pub mesh: GpuMesh,
}

/// Vertex and index buffers representing one renderable object.
pub struct GpuMesh {
    vertex_buffer: wgpu::Buffer,
    index_buffer: wgpu::Buffer,
    transform_buffer: wgpu::Buffer,
    transform_bind_group: wgpu::BindGroup,
    bone_buffer: wgpu::Buffer,
    bone_bind_group: wgpu::BindGroup,
    index_count: u32,
    base_indices: Vec<u32>,
    vertex_bones: Vec<u32>,
}

impl GpuMesh {
    /// Uploads decoded W3D positions, normals, triangles, and skin bone indices.
    ///
    /// W3D stage-zero UV coordinates and first-pass vertex colors are expanded
    /// across face vertices, preserving UV seams. Missing normals use an up
    /// vector and missing skin data uses the identity bone.
    ///
    /// # Errors
    /// Returns an error if geometry is missing or bone indices exceed the palette.
    pub fn from_w3d(
        device: &wgpu::Device,
        mesh: &W3dMesh,
        transform_layout: &wgpu::BindGroupLayout,
        bone_layout: &wgpu::BindGroupLayout,
    ) -> Result<Self, RenderError> {
        if mesh.vertices.is_empty() || mesh.triangles.is_empty() {
            return Err(RenderError::InvalidMesh(
                "W3D mesh has no vertex or triangle data".into(),
            ));
        }
        let mut vertices = Vec::with_capacity(mesh.triangles.len() * 3);
        let mut indices = Vec::with_capacity(mesh.triangles.len() * 3);
        for (triangle_index, triangle) in mesh.triangles.iter().enumerate() {
            for corner in 0..3 {
                let source_index = triangle.vertex_indices[corner] as usize;
                let position = mesh.vertices.get(source_index).ok_or_else(|| {
                    RenderError::InvalidMesh("triangle references a missing vertex".into())
                })?;
                let normal = mesh
                    .normals
                    .get(source_index)
                    .map_or([0.0, 1.0, 0.0], |v| v.value);
                let bone = mesh
                    .skin_influences
                    .get(source_index)
                    .map_or(0, |v| u32::from(v.bone_index));
                if bone as usize >= MAX_SKIN_BONES {
                    return Err(RenderError::InvalidMesh(format!(
                        "bone index {bone} exceeds renderer limit"
                    )));
                }
                let uv_index = mesh
                    .triangle_texcoord_indices
                    .get(triangle_index)
                    .map(|indices| indices[corner] as usize)
                    .or_else(|| {
                        (mesh.texcoords.len() == mesh.vertices.len()).then_some(source_index)
                    });
                let uv = uv_index
                    .and_then(|index| mesh.texcoords.get(index).copied())
                    .unwrap_or([0.0, 0.0]);
                let color = mesh
                    .vertex_colors
                    .get(source_index)
                    .map_or([1.0; 4], |rgba| {
                        [
                            f32::from(rgba[0]) / 255.0,
                            f32::from(rgba[1]) / 255.0,
                            f32::from(rgba[2]) / 255.0,
                            f32::from(rgba[3]) / 255.0,
                        ]
                    });
                vertices.push(RenderVertex {
                    position: position.value,
                    normal,
                    uv,
                    uv1: uv,
                    uv2: uv,
                    uv3: uv,
                    color,
                    ambient: [1.0; 3],
                    emissive: [0.0; 3],
                    specular: [0.0; 3],
                    splat_weights: [0.0; 4],
                    bone_index: bone,
                    mapper_codes: [0; 4],
                    mapper_params0: [1.0, 1.0, 0.0, 0.0],
                    mapper_params1: [1.0, 1.0, 0.0, 0.0],
                    mapper_extra_params0: [1.0, 1.0, 0.0, 0.0],
                    mapper_extra_params1: [1.0, 1.0, 0.0, 0.0],
                    material_flags: 0,
                });
                indices.push((vertices.len() - 1) as u32);
            }
        }
        Self::from_vertices(
            device,
            &vertices,
            &indices,
            Mat4::IDENTITY,
            transform_layout,
            bone_layout,
        )
    }

    /// Uploads W3D geometry as one GPU batch per distinct shader/texture selection.
    ///
    /// The first available diffuse-color array takes precedence. When absent,
    /// each vertex uses its bound vertex-material diffuse color and opacity.
    /// Texture-stage UV seams are expanded before grouping, so the resulting
    /// batches do not lose per-face texture coordinates.
    ///
    /// # Errors
    /// Returns an error if the pass/stage is invalid or the geometry cannot be uploaded.
    pub fn from_w3d_material_batches(
        device: &wgpu::Device,
        source: &W3dMesh,
        pass_index: usize,
        stage_index: usize,
        transform_layout: &wgpu::BindGroupLayout,
        bone_layout: &wgpu::BindGroupLayout,
    ) -> Result<Vec<GpuMaterialBatch>, RenderError> {
        if source.vertices.is_empty() || source.triangles.is_empty() {
            return Err(RenderError::InvalidMesh(
                "W3D mesh has no vertex or triangle data".into(),
            ));
        }
        let pass = source.material_passes.get(pass_index).ok_or_else(|| {
            RenderError::InvalidMesh(format!("W3D material pass {pass_index} is absent"))
        })?;
        validate_w3d_texture_stage_count(pass.texture_stages.len())?;
        if stage_index >= MAX_W3D_TEXTURE_STAGES {
            return Err(RenderError::InvalidMesh(format!(
                "W3D texture stage index {stage_index} exceeds the pinned WW3D2 limit"
            )));
        }
        let stage = pass.texture_stages.get(stage_index);
        let color_usage = material_color_usage(source, pass);
        let mut groups: BTreeMap<
            (Option<u32>, Option<u32>, Option<u32>),
            (Vec<RenderVertex>, Vec<u32>),
        > = BTreeMap::new();

        let index_for = |values: &[u32], fallback: usize| -> Option<u32> {
            if values.len() == 1 {
                values.first().copied()
            } else {
                values.get(fallback).copied()
            }
        };
        for (triangle_index, triangle) in source.triangles.iter().enumerate() {
            let shader_id = index_for(&pass.shader_ids, triangle_index);
            let fx_shader_id = index_for(&pass.fx_shader_ids, triangle_index);
            let texture_id = stage.and_then(|stage| index_for(&stage.texture_ids, triangle_index));
            let entry = groups
                .entry((shader_id, texture_id, fx_shader_id))
                .or_insert_with(|| (Vec::new(), Vec::new()));
            let (vertices, indices) = entry;

            for corner in 0..3 {
                let source_index = triangle.vertex_indices[corner] as usize;
                let position = source.vertices.get(source_index).ok_or_else(|| {
                    RenderError::InvalidMesh("triangle references a missing vertex".into())
                })?;
                let normal = source
                    .normals
                    .get(source_index)
                    .map_or([0.0, 1.0, 0.0], |value| value.value);
                let bone = source
                    .skin_influences
                    .get(source_index)
                    .map_or(0, |value| u32::from(value.bone_index));
                if bone as usize >= MAX_SKIN_BONES {
                    return Err(RenderError::InvalidMesh(format!(
                        "bone index {bone} exceeds renderer limit"
                    )));
                }

                let uv_index = stage.and_then(|stage| {
                    stage
                        .triangle_texcoord_indices
                        .get(triangle_index)
                        .map(|indices| indices[corner] as usize)
                        .or_else(|| {
                            (stage.texcoords.len() == source.vertices.len()).then_some(source_index)
                        })
                });
                let uv = uv_index
                    .and_then(|index| stage.and_then(|stage| stage.texcoords.get(index).copied()))
                    .unwrap_or([0.0, 0.0]);

                let vertex_material_id = index_for(&pass.vertex_material_ids, source_index)
                    .map(|value| value as usize)
                    .unwrap_or(0);
                let material_entry = source.vertex_materials.get(vertex_material_id);
                let material = material_entry.and_then(|material| material.info);
                let mapper0 = mapper_config(material_entry, 0)?;
                let mapper1 = mapper_config(material_entry, 1)?;
                let material_colors = material_vertex_colors(
                    material,
                    pass.diffuse_colors.get(source_index).copied(),
                    pass.diffuse_illumination.get(source_index).copied(),
                    color_usage,
                );
                let color = material_colors.diffuse;
                let specular = pass.specular_colors.get(source_index).map_or_else(
                    || material.map_or([0.0; 3], |m| m.specular.map(|v| f32::from(v) / 255.0)),
                    |rgb| rgb.map(|v| f32::from(v) / 255.0),
                );
                let ambient = material_colors.ambient;
                let emissive = material_colors.emissive;
                let mut stage_uvs = [[0.0; 2]; 4];
                stage_uvs[stage_index.min(3)] = uv;
                vertices.push(RenderVertex {
                    position: position.value,
                    normal,
                    uv,
                    uv1: stage_uvs[1],
                    uv2: stage_uvs[2],
                    uv3: stage_uvs[3],
                    color,
                    ambient,
                    emissive,
                    specular,
                    splat_weights: [0.0; 4],
                    bone_index: bone,
                    mapper_codes: [
                        mapper0.code,
                        mapper1.code,
                        mapper0.flags | (mapper1.flags << 1),
                        material
                            .map_or(1.0, |info| {
                                if info.shininess.is_finite() {
                                    info.shininess.max(1.0)
                                } else {
                                    1.0
                                }
                            })
                            .to_bits(),
                    ],
                    mapper_params0: mapper0.params,
                    mapper_params1: mapper1.params,
                    mapper_extra_params0: mapper0.extra,
                    mapper_extra_params1: mapper1.extra,
                    material_flags: material.map_or(0, |info| info.attributes),
                });
                indices.push((vertices.len() - 1) as u32);
            }
        }

        let mut batches = Vec::with_capacity(groups.len());
        for ((shader_id, texture_id, fx_shader_id), (vertices, indices)) in groups {
            let mesh = Self::from_vertices(
                device,
                &vertices,
                &indices,
                Mat4::IDENTITY,
                transform_layout,
                bone_layout,
            )?;
            let shader = shader_id.and_then(|id| source.shaders.get(id as usize).copied());
            let fx_shader = fx_shader_id
                .and_then(|id| source.fx_shaders.get(id as usize))
                .cloned();
            let texture_name = texture_id
                .and_then(|id| source.textures.get(id as usize))
                .map(|texture| texture.name.clone());
            batches.push(GpuMaterialBatch {
                pass_index,
                shader_id,
                texture_id,
                fx_shader_id,
                shader,
                fx_shader,
                texture_name: texture_name.clone(),
                texture_stage_names: vec![texture_name],
                stage_count: u32::from(stage.is_some()),
                mesh,
            });
        }
        Ok(batches)
    }

    /// Uploads every texture stage in one W3D material pass.
    ///
    /// Geometry is split only when a face changes shader, FX shader, or one
    /// of the stage texture IDs. Per-stage UV seams are expanded independently.
    /// A retail WW3D2 material pass binds up to two texture stages; one W3D
    /// mesh may contain up to four separately indexed material passes.
    ///
    /// # Errors
    /// Returns an error for missing geometry, invalid passes, more than two
    /// texture stages, missing vertex references, or a bone index outside the palette.
    pub fn from_w3d_full_material_pass_batches(
        device: &wgpu::Device,
        source: &W3dMesh,
        pass_index: usize,
        transform_layout: &wgpu::BindGroupLayout,
        bone_layout: &wgpu::BindGroupLayout,
    ) -> Result<Vec<GpuMaterialBatch>, RenderError> {
        if source.vertices.is_empty() || source.triangles.is_empty() {
            return Err(RenderError::InvalidMesh(
                "W3D mesh has no vertex or triangle data".into(),
            ));
        }
        let pass = source.material_passes.get(pass_index).ok_or_else(|| {
            RenderError::InvalidMesh(format!("W3D material pass {pass_index} is absent"))
        })?;
        validate_w3d_texture_stage_count(pass.texture_stages.len())?;
        let color_usage = material_color_usage(source, pass);
        let index_for = |values: &[u32], fallback: usize| -> Option<u32> {
            if values.len() == 1 {
                values.first().copied()
            } else {
                values.get(fallback).copied()
            }
        };
        let mut groups: BTreeMap<
            (Option<u32>, Option<u32>, Vec<Option<u32>>),
            (Vec<RenderVertex>, Vec<u32>),
        > = BTreeMap::new();
        for (triangle_index, triangle) in source.triangles.iter().enumerate() {
            let shader_id = index_for(&pass.shader_ids, triangle_index);
            let fx_shader_id = index_for(&pass.fx_shader_ids, triangle_index);
            let texture_ids: Vec<Option<u32>> = pass
                .texture_stages
                .iter()
                .map(|stage| index_for(&stage.texture_ids, triangle_index))
                .collect();
            let entry = groups
                .entry((shader_id, fx_shader_id, texture_ids))
                .or_insert_with(|| (Vec::new(), Vec::new()));
            let (vertices, indices) = entry;
            for corner in 0..3 {
                let source_index = triangle.vertex_indices[corner] as usize;
                let position = source.vertices.get(source_index).ok_or_else(|| {
                    RenderError::InvalidMesh("triangle references a missing vertex".into())
                })?;
                let normal = source
                    .normals
                    .get(source_index)
                    .map_or([0.0, 1.0, 0.0], |v| v.value);
                let bone = source
                    .skin_influences
                    .get(source_index)
                    .map_or(0, |v| u32::from(v.bone_index));
                if bone as usize >= MAX_SKIN_BONES {
                    return Err(RenderError::InvalidMesh(format!(
                        "bone index {bone} exceeds renderer limit"
                    )));
                }
                let mut stage_uvs = [[0.0; 2]; 4];
                for (stage_index, stage) in pass.texture_stages.iter().enumerate() {
                    let uv_index = stage
                        .triangle_texcoord_indices
                        .get(triangle_index)
                        .map(|face| face[corner] as usize)
                        .or_else(|| {
                            (stage.texcoords.len() == source.vertices.len()).then_some(source_index)
                        });
                    if let Some(uv) = uv_index
                        .and_then(|index| stage.texcoords.get(index))
                        .copied()
                    {
                        stage_uvs[stage_index] = uv;
                    }
                }
                let material_id =
                    index_for(&pass.vertex_material_ids, source_index).unwrap_or(0) as usize;
                let material_entry = source.vertex_materials.get(material_id);
                let material = material_entry.and_then(|item| item.info);
                let mapper0 = mapper_config(material_entry, 0)?;
                let mapper1 = mapper_config(material_entry, 1)?;
                let material_colors = material_vertex_colors(
                    material,
                    pass.diffuse_colors.get(source_index).copied(),
                    pass.diffuse_illumination.get(source_index).copied(),
                    color_usage,
                );
                let color = material_colors.diffuse;
                let specular = pass.specular_colors.get(source_index).map_or_else(
                    || material.map_or([0.0; 3], |m| m.specular.map(|v| f32::from(v) / 255.0)),
                    |rgb| rgb.map(|v| f32::from(v) / 255.0),
                );
                let ambient = material_colors.ambient;
                let emissive = material_colors.emissive;
                vertices.push(RenderVertex {
                    position: position.value,
                    normal,
                    uv: stage_uvs[0],
                    uv1: stage_uvs[1],
                    uv2: stage_uvs[2],
                    uv3: stage_uvs[3],
                    color,
                    ambient,
                    emissive,
                    specular,
                    splat_weights: [0.0; 4],
                    bone_index: bone,
                    mapper_codes: [
                        mapper0.code,
                        mapper1.code,
                        mapper0.flags | (mapper1.flags << 1),
                        material
                            .map_or(1.0, |info| {
                                if info.shininess.is_finite() {
                                    info.shininess.max(1.0)
                                } else {
                                    1.0
                                }
                            })
                            .to_bits(),
                    ],
                    mapper_params0: mapper0.params,
                    mapper_params1: mapper1.params,
                    mapper_extra_params0: mapper0.extra,
                    mapper_extra_params1: mapper1.extra,
                    material_flags: material.map_or(0, |info| info.attributes),
                });
                indices.push((vertices.len() - 1) as u32);
            }
        }
        let mut batches = Vec::with_capacity(groups.len());
        for ((shader_id, fx_shader_id, texture_ids), (vertices, indices)) in groups {
            let mesh = Self::from_vertices(
                device,
                &vertices,
                &indices,
                Mat4::IDENTITY,
                transform_layout,
                bone_layout,
            )?;
            let stage_names: Vec<Option<String>> = texture_ids
                .iter()
                .map(|id| {
                    id.and_then(|id| source.textures.get(id as usize))
                        .map(|texture| texture.name.clone())
                })
                .collect();
            let texture_name = stage_names.first().cloned().flatten();
            let texture_id = texture_ids.first().copied().flatten();
            let shader = shader_id.and_then(|id| source.shaders.get(id as usize).copied());
            let fx_shader = fx_shader_id
                .and_then(|id| source.fx_shaders.get(id as usize))
                .cloned();
            batches.push(GpuMaterialBatch {
                pass_index,
                shader_id,
                texture_id,
                fx_shader_id,
                shader,
                fx_shader,
                texture_name,
                texture_stage_names: stage_names,
                stage_count: texture_ids.len() as u32,
                mesh,
            });
        }
        Ok(batches)
    }

    /// Uploads arbitrary render vertices and triangle indices.
    ///
    /// This path is shared by generated terrain, water, shadows, roads, bridges,
    /// and 2D sprite geometry.
    ///
    /// # Errors
    /// Returns an error when a buffer is empty or an index is out of range.
    pub fn from_vertices(
        device: &wgpu::Device,
        vertices: &[RenderVertex],
        indices: &[u32],
        transform: Mat4,
        transform_layout: &wgpu::BindGroupLayout,
        bone_layout: &wgpu::BindGroupLayout,
    ) -> Result<Self, RenderError> {
        if vertices.is_empty() || indices.is_empty() {
            return Err(RenderError::InvalidMesh(
                "render mesh cannot be empty".into(),
            ));
        }
        if indices.len() % 3 != 0 {
            return Err(RenderError::InvalidMesh(
                "triangle-list index count must be divisible by three".into(),
            ));
        }
        if indices
            .iter()
            .any(|index| *index as usize >= vertices.len())
        {
            return Err(RenderError::InvalidMesh(
                "index buffer references a missing vertex".into(),
            ));
        }
        if vertices
            .iter()
            .any(|vertex| vertex.bone_index as usize >= MAX_SKIN_BONES)
        {
            return Err(RenderError::InvalidMesh(
                "vertex bone index exceeds renderer limit".into(),
            ));
        }
        let index_count = u32::try_from(indices.len()).map_err(|_| {
            RenderError::InvalidMesh("index buffer exceeds the 32-bit draw limit".into())
        })?;
        let vertex_bones: Vec<u32> = vertices.iter().map(|vertex| vertex.bone_index).collect();
        let base_indices = indices.to_vec();
        let vertex_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("sage-render-vertices"),
            contents: bytemuck::cast_slice(vertices),
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
        });
        let index_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("sage-render-indices"),
            contents: bytemuck::cast_slice(indices),
            usage: wgpu::BufferUsages::INDEX | wgpu::BufferUsages::COPY_DST,
        });
        let matrix = transform.to_cols_array_2d();
        let transform_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("sage-render-transform"),
            contents: bytemuck::bytes_of(&matrix),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        });
        let transform_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("sage-render-transform-bind-group"),
            layout: transform_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: transform_buffer.as_entire_binding(),
            }],
        });
        let identity = [Mat4::IDENTITY.to_cols_array_2d(); MAX_SKIN_BONES];
        let bone_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("sage-render-bone-matrices"),
            contents: bytemuck::cast_slice(&identity),
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
        });
        let bone_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("sage-render-bone-bind-group"),
            layout: bone_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: bone_buffer.as_entire_binding(),
            }],
        });
        Ok(Self {
            vertex_buffer,
            index_buffer,
            transform_buffer,
            transform_bind_group,
            bone_buffer,
            bone_bind_group,
            index_count,
            base_indices,
            vertex_bones,
        })
    }

    /// Replaces the model-to-world transform associated with this mesh.
    pub fn set_transform(&self, queue: &wgpu::Queue, transform: Mat4) {
        let matrix = transform.to_cols_array_2d();
        queue.write_buffer(&self.transform_buffer, 0, bytemuck::bytes_of(&matrix));
    }

    /// Uploads a skinning palette and resets unspecified entries to identity.
    ///
    /// # Errors
    /// Returns an error when more than 128 bone matrices are supplied.
    pub fn set_skinning_matrices(
        &self,
        queue: &wgpu::Queue,
        matrices: &[Mat4],
    ) -> Result<(), RenderError> {
        self.set_skinning_matrices_with_visibility(queue, matrices, &[])
    }

    /// Uploads a skinning palette and omits triangles whose pivot is hidden.
    ///
    /// An empty visibility slice restores all source triangles. A non-empty
    /// visibility slice must have one entry per supplied bone matrix.
    ///
    /// # Errors
    /// Returns an error when the palette exceeds 128 matrices or the visibility
    /// count differs from the palette count.
    pub fn set_skinning_matrices_with_visibility(
        &self,
        queue: &wgpu::Queue,
        matrices: &[Mat4],
        visible: &[bool],
    ) -> Result<(), RenderError> {
        if matrices.len() > MAX_SKIN_BONES {
            return Err(RenderError::InvalidMesh(format!(
                "{} bone matrices exceed limit {MAX_SKIN_BONES}",
                matrices.len()
            )));
        }
        if !visible.is_empty() && visible.len() != matrices.len() {
            return Err(RenderError::InvalidMesh(format!(
                "{} visibility entries do not match {} bone matrices",
                visible.len(),
                matrices.len()
            )));
        }
        validate_skin_palette(&self.vertex_bones, matrices.len())?;
        let mut palette = [Mat4::IDENTITY.to_cols_array_2d(); MAX_SKIN_BONES];
        for (target, matrix) in palette.iter_mut().zip(matrices) {
            *target = matrix.to_cols_array_2d();
        }
        queue.write_buffer(&self.bone_buffer, 0, bytemuck::cast_slice(&palette));

        if visible.is_empty() {
            queue.write_buffer(
                &self.index_buffer,
                0,
                bytemuck::cast_slice(&self.base_indices),
            );
        } else {
            let indices = indices_for_visibility(&self.base_indices, &self.vertex_bones, visible);
            queue.write_buffer(&self.index_buffer, 0, bytemuck::cast_slice(&indices));
        }
        Ok(())
    }

    /// Replaces vertex data for a dynamic mesh such as water or animated geometry.
    ///
    /// # Errors
    /// Returns an error when the supplied vertex count differs from the allocated buffer.
    pub fn update_vertices(
        &self,
        queue: &wgpu::Queue,
        vertices: &[RenderVertex],
    ) -> Result<(), RenderError> {
        let expected = self.vertex_buffer.size() as usize / std::mem::size_of::<RenderVertex>();
        if vertices.len() != expected {
            return Err(RenderError::InvalidMesh(format!(
                "dynamic vertex update has {} vertices, expected {expected}",
                vertices.len()
            )));
        }
        queue.write_buffer(&self.vertex_buffer, 0, bytemuck::cast_slice(vertices));
        Ok(())
    }

    /// Returns the number of triangle indices in this mesh.
    #[must_use]
    pub const fn index_count(&self) -> u32 {
        self.index_count
    }

    pub(crate) fn vertex_buffer(&self) -> &wgpu::Buffer {
        &self.vertex_buffer
    }
    pub(crate) fn index_buffer(&self) -> &wgpu::Buffer {
        &self.index_buffer
    }
    pub(crate) fn transform_bind_group(&self) -> &wgpu::BindGroup {
        &self.transform_bind_group
    }
    pub(crate) fn bone_bind_group(&self) -> &wgpu::BindGroup {
        &self.bone_bind_group
    }
}

#[cfg(test)]
mod visibility_tests {
    use super::{
        MaterialColorUsage, indices_for_visibility, material_vertex_colors, validate_skin_palette,
    };
    use crate::RenderError;
    use sage_w3d::W3dVertexMaterialInfo;

    #[test]
    fn w3d_material_passes_follow_the_two_stage_ww3d2_limit() {
        use super::{MAX_W3D_TEXTURE_STAGES, validate_w3d_texture_stage_count};

        assert_eq!(MAX_W3D_TEXTURE_STAGES, 2);
        assert!(validate_w3d_texture_stage_count(0).is_ok());
        assert!(validate_w3d_texture_stage_count(1).is_ok());
        assert!(validate_w3d_texture_stage_count(2).is_ok());
        assert!(matches!(
            validate_w3d_texture_stage_count(3),
            Err(RenderError::InvalidMesh(message))
                if message == "W3D material pass has 3 texture stages; pinned WW3D2 supports at most 2"
        ));
    }

    #[test]
    fn hidden_pivots_remove_only_their_triangles_and_restore_source_indices() {
        let indices = [0, 1, 2, 3, 4, 5];
        let vertex_bones = [0, 0, 1, 2, 2, 3];
        let visible = [true, false, true, true];

        assert_eq!(
            indices_for_visibility(&indices, &vertex_bones, &visible),
            vec![0, 0, 0, 3, 4, 5]
        );
        assert_eq!(
            indices_for_visibility(&indices, &vertex_bones, &[true, true, true, true]),
            indices
        );
    }

    #[test]
    fn dcg_and_dig_follow_ww3d2_material_color_source_processing() {
        let material = W3dVertexMaterialInfo {
            attributes: 0,
            ambient: [255, 255, 255],
            diffuse: [128, 255, 64],
            specular: [0; 3],
            emissive: [0; 3],
            shininess: 1.0,
            opacity: 0.5,
            translucency: 0.0,
        };
        let usage = MaterialColorUsage {
            diffuse: true,
            ambient: true,
            emissive: false,
        };
        let colors = material_vertex_colors(
            Some(material),
            Some([128, 64, 255, 200]),
            Some([64, 255, 128]),
            usage,
        );
        let expected_dcg = [
            (128.0 / 255.0) * (64.0 / 255.0) * (128.0 / 255.0),
            (64.0 / 255.0) * (255.0 / 255.0),
            (255.0 / 255.0) * (128.0 / 255.0) * (64.0 / 255.0),
            (200.0 / 255.0) * 0.5,
        ];
        for channel in 0..4 {
            assert!((colors.diffuse[channel] - expected_dcg[channel]).abs() < 0.00001);
        }
        assert_eq!(
            colors.ambient,
            [expected_dcg[0], expected_dcg[1], expected_dcg[2]]
        );
        assert_eq!(colors.emissive, [0.0; 3]);
    }

    #[test]
    fn dig_without_dcg_does_not_tint_material_channels() {
        let material = W3dVertexMaterialInfo {
            attributes: 0,
            ambient: [64, 128, 255],
            diffuse: [128, 192, 255],
            specular: [0; 3],
            emissive: [0; 3],
            shininess: 1.0,
            opacity: 0.75,
            translucency: 0.0,
        };
        let colors = material_vertex_colors(
            Some(material),
            None,
            Some([0, 0, 0]),
            MaterialColorUsage {
                diffuse: true,
                ambient: true,
                emissive: false,
            },
        );
        assert_eq!(colors.diffuse, [128.0 / 255.0, 192.0 / 255.0, 1.0, 0.75,]);
        assert_eq!(colors.ambient, [64.0 / 255.0, 128.0 / 255.0, 1.0]);
    }

    #[test]
    fn dcg_ambient_only_and_emissive_only_materials_use_the_matching_channel() {
        let ambient_material = W3dVertexMaterialInfo {
            attributes: 0,
            ambient: [128, 64, 255],
            diffuse: [0; 3],
            specular: [0; 3],
            emissive: [0; 3],
            shininess: 1.0,
            opacity: 0.5,
            translucency: 0.0,
        };
        let dcg = Some([255, 128, 64, 200]);
        let ambient = material_vertex_colors(
            Some(ambient_material),
            dcg,
            None,
            MaterialColorUsage {
                diffuse: false,
                ambient: true,
                emissive: false,
            },
        );
        assert_eq!(ambient.diffuse, [0.0, 0.0, 0.0, 0.5]);
        assert_eq!(
            ambient.ambient,
            [
                128.0 / 255.0 * 0.5,
                64.0 / 255.0 * (128.0 / 255.0) * 0.5,
                64.0 / 255.0 * 0.5,
            ]
        );

        let emissive_material = W3dVertexMaterialInfo {
            attributes: 0,
            ambient: [0; 3],
            diffuse: [0; 3],
            specular: [0; 3],
            emissive: [128, 64, 32],
            shininess: 1.0,
            opacity: 0.5,
            translucency: 0.0,
        };
        let emissive = material_vertex_colors(
            Some(emissive_material),
            dcg,
            None,
            MaterialColorUsage {
                diffuse: false,
                ambient: false,
                emissive: true,
            },
        );
        assert_eq!(
            emissive.diffuse,
            [
                128.0 / 255.0,
                (128.0 / 255.0) * (64.0 / 255.0),
                (64.0 / 255.0) * (32.0 / 255.0),
                (200.0 / 255.0) * 0.5,
            ]
        );
    }

    #[test]
    fn missing_bone_palette_entries_are_rejected() {
        assert!(validate_skin_palette(&[0, 1], 2).is_ok());
        assert!(matches!(
            validate_skin_palette(&[0, 2], 2),
            Err(RenderError::InvalidMesh(message))
                if message == "vertex references a bone outside the 2-entry skinning palette"
        ));
    }
}

#[cfg(test)]
mod mapper_tests {
    use super::{mapper_config, parse_mapper_arguments};
    use sage_w3d::{W3dVertexMaterial, W3dVertexMaterialInfo};

    fn material(attributes: u32, args0: &str, args1: &str) -> W3dVertexMaterial {
        W3dVertexMaterial {
            name: "mapper-test".into(),
            info: Some(W3dVertexMaterialInfo {
                attributes,
                ambient: [0; 3],
                diffuse: [255; 3],
                specular: [0; 3],
                emissive: [0; 3],
                shininess: 0.0,
                opacity: 1.0,
                translucency: 0.0,
            }),
            mapper_args0: Some(args0.into()),
            mapper_args1: Some(args1.into()),
        }
    }

    #[test]
    fn serialized_mapper_codes_translate_to_ww3d2_runtime_ids() {
        let expected_runtime_codes = [
            0, 3, 2, 4, 1, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22,
        ];
        for (wire_code, runtime_code) in expected_runtime_codes.into_iter().enumerate() {
            let material = material((wire_code as u32) << 16, "", "");
            assert_eq!(
                mapper_config(Some(&material), 0).unwrap().code,
                runtime_code,
                "wrong runtime mapper for W3D wire mapper {wire_code}"
            );
        }
    }

    #[test]
    fn mapper_flags_use_w3d_stage_zero_and_stage_one_wire_ranges() {
        let material = material(
            (4 << 16) | (6 << 8),
            "UScale=2 VScale=3 UPerSec=0.5 VPerSec=0.25 UOffset=0.1 VOffset=0.2 ClampFix=true",
            "UScale=4 VScale=5",
        );
        let stage0 = mapper_config(Some(&material), 0).unwrap();
        let stage1 = mapper_config(Some(&material), 1).unwrap();
        assert_eq!(stage0.code, 1); // W3D LINEAR_OFFSET -> runtime LINEAR_OFFSET
        assert_eq!(stage0.params, [2.0, 3.0, 0.5, 0.25]);
        assert_eq!(stage0.extra, [0.1, 0.2, 1.0, 0.0]);
        assert_eq!(stage1.code, 8); // W3D SCALE -> runtime SCALE
        assert_eq!(stage1.params, [4.0, 5.0, 0.0, 0.0]);
    }

    #[test]
    fn grid_wire_mappers_decode_their_shared_arguments() {
        for (wire_code, runtime_code) in [(7, 9), (14, 16), (15, 17), (19, 21), (20, 22)] {
            let material = material(
                wire_code << 16,
                "FPS=2 Log2Width=2 Last=8 Offset=3 Axis=Y",
                "",
            );
            let config = mapper_config(Some(&material), 0).unwrap();
            assert_eq!(config.code, runtime_code);
            assert_eq!(config.params, [2.0, 4.0, 8.0, 3.0]);
            if wire_code >= 19 {
                assert_eq!(config.extra[2], 1.0);
            }
        }
    }

    #[test]
    fn mapper_codes_outside_the_w3d_wire_format_are_rejected() {
        let material = material(21 << 16, "", "");
        assert!(mapper_config(Some(&material), 0).is_err());
    }

    #[test]
    fn mapper_config_uses_retail_rotate_and_edge_arguments() {
        let rotate = material(
            8 << 16,
            "Speed=0.25 UCenter=0.2 VCenter=0.3 UScale=2 VScale=3",
            "",
        );
        let edge = material(17 << 16, "VPerSec=0.5 VStart=0.25 UseReflect=true", "");
        let rotate_config = mapper_config(Some(&rotate), 0).unwrap();
        let edge_config = mapper_config(Some(&edge), 0).unwrap();

        assert_eq!(rotate_config.code, 10);
        assert_eq!(rotate_config.params, [0.25, 0.2, 0.3, 2.0]);
        assert_eq!(rotate_config.extra[0], 3.0);
        assert_eq!(edge_config.code, 19);
        assert_eq!(edge_config.params, [0.5, 0.25, 1.0, 0.0]);
    }

    #[test]
    fn mapper_config_preserves_world_axes_grid_defaults_and_bump_offsets() {
        let world_x = material(12 << 16, "Axis=X", "");
        let world_y_grid = material(19 << 16, "FPS=2 Log2Width=2 Last=0 Offset=3 Axis=Y", "");
        let bump = material(
            18 << 16,
            "BumpRotation=0.25 BumpScale=0.5 UPerSec=1.5 VPerSec=-2 UOffset=0.3 VOffset=0.4 ClampFix=true",
            "",
        );

        let world_x_config = mapper_config(Some(&world_x), 0).unwrap();
        let grid_config = mapper_config(Some(&world_y_grid), 0).unwrap();
        let bump_config = mapper_config(Some(&bump), 0).unwrap();

        assert_eq!(world_x_config.extra[2], 0.0);
        assert_eq!(grid_config.params, [2.0, 4.0, 16.0, 3.0]);
        assert_eq!(grid_config.extra[2], 1.0);
        assert_eq!(bump_config.params, [0.25, 0.5, 1.5, -2.0]);
        assert_eq!(bump_config.extra, [1.0, 1.0, 0.3, 0.4]);
        assert_eq!(bump_config.flags, 1);
    }

    #[test]
    fn mapper_arguments_accept_comma_and_whitespace_separated_pairs() {
        let args = parse_mapper_arguments(Some("UScale=2,VScale=3; UPerSec=0.5"));
        assert_eq!(args.get("uscale"), Some(&2.0));
        assert_eq!(args.get("vscale"), Some(&3.0));
        assert_eq!(args.get("upersec"), Some(&0.5));
    }

    #[test]
    fn absent_material_defaults_to_static_uv_mapping() {
        assert_eq!(mapper_config(None, 0).unwrap().code, 0);
    }
}
