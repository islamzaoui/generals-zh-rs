use sage_w3d::{W3dMaterialPass, W3dMesh, W3dVertexMaterialInfo};

use crate::RenderError;

#[derive(Debug, Clone, Copy, Default)]
pub(super) struct MaterialColorUsage {
    pub(super) diffuse: bool,
    pub(super) ambient: bool,
    pub(super) emissive: bool,
}

pub(super) fn material_color_usage(source: &W3dMesh, pass: &W3dMaterialPass) -> MaterialColorUsage {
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
pub(super) struct MaterialVertexColors {
    pub(super) diffuse: [f32; 4],
    pub(super) ambient: [f32; 3],
    pub(super) emissive: [f32; 3],
}

pub(super) fn material_vertex_colors(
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

pub(super) fn validate_skin_palette(
    vertex_bones: &[u32],
    bone_count: usize,
) -> Result<(), RenderError> {
    if vertex_bones.iter().any(|bone| *bone as usize >= bone_count) {
        return Err(RenderError::InvalidMesh(format!(
            "vertex references a bone outside the {bone_count}-entry skinning palette"
        )));
    }
    Ok(())
}

pub(super) fn indices_for_visibility(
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

use crate::mesh::gpu_mesh::GpuMesh;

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

impl GpuMaterialBatch {
    /// Returns a reference to the underlying GPU mesh.
    #[must_use]
    pub fn gpu_mesh(&self) -> &GpuMesh {
        &self.mesh
    }

    /// Returns the index of the W3D material pass.
    #[must_use]
    pub const fn pass_index(&self) -> usize {
        self.pass_index
    }
}

#[cfg(test)]
mod vertex_color_tests {
    use sage_w3d::W3dVertexMaterialInfo;

    use super::{MaterialColorUsage, material_vertex_colors};

    fn info() -> W3dVertexMaterialInfo {
        W3dVertexMaterialInfo {
            attributes: 0,
            ambient: [255, 0, 0],
            diffuse: [0, 255, 0],
            specular: [0; 3],
            emissive: [0, 0, 255],
            shininess: 1.0,
            opacity: 0.5,
            translucency: 0.0,
        }
    }
    fn usage(diffuse: bool, ambient: bool, emissive: bool) -> MaterialColorUsage {
        MaterialColorUsage {
            diffuse,
            ambient,
            emissive,
        }
    }

    #[test]
    fn dcg_and_dig_combinations_follow_post_load_rules() {
        // DIG multiplies into DCG first: (255,128,0)*(128,255,255)/255^2.
        let dcg = Some([255, 128, 0, 255]);
        let dig = Some([128, 255, 255]);
        let combined = [128.0 / 255.0, 128.0 / 255.0, 0.0];

        // Diffuse-only: DCG*DIG * material diffuse (green); opacity scales alpha.
        let result = material_vertex_colors(Some(info()), dcg, dig, usage(true, false, false));
        assert_eq!(result.diffuse, [0.0, combined[1], 0.0, 0.5]);

        // Ambient-only: DCG*DIG feeds ambient scaled by material ambient.
        let result = material_vertex_colors(Some(info()), dcg, dig, usage(false, true, false));
        assert_eq!(result.ambient, [combined[0] * 0.5, 0.0, 0.0]);
        assert_eq!(result.diffuse, [0.0, 1.0, 0.0, 0.5]);

        // Diffuse+ambient: combined array drives both channels.
        let result = material_vertex_colors(Some(info()), dcg, dig, usage(true, true, false));
        assert_eq!(result.diffuse, [0.0, combined[1], 0.0, 0.5]);
        // The ambient copy is taken after the diffuse multiply, so it carries
        // the same diffuse-scaled values as result.diffuse.
        assert_eq!(result.ambient, [0.0, combined[1], 0.0]);

        // Emissive-only: combined array * material emissive (blue).
        let result = material_vertex_colors(Some(info()), dcg, dig, usage(false, false, true));
        assert_eq!(result.diffuse, [0.0, 0.0, 0.0, 0.5]);

        // Other combinations keep the combined array as diffuse only.
        let result = material_vertex_colors(Some(info()), dcg, dig, usage(true, true, true));
        assert_eq!(result.diffuse[..3], combined);
        assert_eq!(result.ambient, [1.0, 0.0, 0.0]);
    }

    #[test]
    fn without_dcg_the_material_channels_are_kept_and_dig_is_ignored() {
        let result = material_vertex_colors(
            Some(info()),
            None,
            Some([255, 255, 255]),
            usage(true, true, true),
        );
        assert_eq!(result.diffuse, [0.0, 1.0, 0.0, 0.5]);
        assert_eq!(result.ambient, [1.0, 0.0, 0.0]);
        assert_eq!(result.emissive, [0.0, 0.0, 1.0]);

        let result = material_vertex_colors(None, None, None, usage(false, false, false));
        assert_eq!(result.diffuse, [1.0, 1.0, 1.0, 1.0]);
        assert_eq!(result.ambient, [1.0; 3]);
        assert_eq!(result.emissive, [0.0; 3]);
    }
}
