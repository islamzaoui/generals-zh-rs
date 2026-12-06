//! Ported from: `Core/Libraries/Source/WWVegas/WW3D2/w3d_file.h` mesh and material records.
//! Public mesh, geometry, AAB tree, and material types.

use crate::W3dChunk;

/// Mesh inventory and bounding-volume metadata.
#[derive(Debug, Clone, PartialEq)]
pub struct W3dMesh {
    /// File format version.
    pub version: u32,
    /// Attribute flags.
    pub attributes: u32,
    /// Selected prelit material wrapper chunk type (`0x23`-`0x26`), when the
    /// mesh-header prelit bits selected a wrapper present in the file.
    pub prelit_chunk_type: Option<u32>,
    /// Mesh name.
    pub name: String,
    /// Owning container name.
    pub container_name: String,
    /// Declared triangle count.
    pub triangle_count: u32,
    /// Declared vertex count.
    pub vertex_count: u32,
    /// Declared material count.
    pub material_count: u32,
    /// Declared damage-stage count.
    pub damage_stage_count: u32,
    /// Static sort level.
    pub sort_level: i32,
    /// Prelighting tool version.
    pub prelit_version: u32,
    /// Per-vertex channel flags.
    pub vertex_channels: u32,
    /// Per-face channel flags.
    pub face_channels: u32,
    /// Minimum bounding-box corner.
    pub bounds_min: [f32; 3],
    /// Maximum bounding-box corner.
    pub bounds_max: [f32; 3],
    /// Bounding-sphere center.
    pub sphere_center: [f32; 3],
    /// Bounding-sphere radius.
    pub sphere_radius: f32,
    /// Decoded object-space vertex positions.
    pub vertices: Vec<W3dVertex>,
    /// Decoded object-space vertex normals.
    pub normals: Vec<W3dVertex>,
    /// Decoded object-space vertex tangents.
    pub tangents: Vec<W3dVertex>,
    /// Decoded object-space vertex binormals.
    pub binormals: Vec<W3dVertex>,
    /// Per-vertex shade indices.
    pub vertex_shade_indices: Vec<u32>,
    /// Optional original mesh user text.
    pub user_text: Option<String>,
    /// Optional snap points (`W3D_CHUNK_POINTS`) attached to the mesh.
    pub points: Vec<[f32; 3]>,
    /// Decoded triangle records and face planes.
    pub triangles: Vec<W3dTriangle>,
    /// Optional axis-aligned collision/culling tree.
    pub aab_tree: Option<W3dAabTree>,
    /// First texture-stage UV coordinates, with V converted to runtime convention.
    pub texcoords: Vec<[f32; 2]>,
    /// Per-triangle texture-coordinate indices where explicitly present.
    pub triangle_texcoord_indices: Vec<[u32; 3]>,
    /// First material-pass diffuse color values as RGBA bytes.
    pub vertex_colors: Vec<[u8; 4]>,
    /// Pre-set per-vertex RGB colors from the obsolete
    /// `W3D_CHUNK_VERTEX_COLORS` (`0x0d`, `w3d_obsolete.h`), retained as
    /// stored. Upstream `read_vertex_colors` loads these only into the
    /// first color array when no pass color array exists yet; the renderer
    /// consumes material-pass diffuse colors, so this is kept for fidelity.
    pub preset_vertex_colors: Vec<[u8; 3]>,
    /// Per-triangle material ids from the obsolete
    /// `W3D_CHUNK_PER_TRI_MATERIALS` (`0x21`), when present and the mesh
    /// declares more than one material (upstream ignores the chunk for
    /// single-material meshes).
    pub per_triangle_material_ids: Vec<u16>,
    /// Optional per-vertex skin bone indices.
    pub skin_influences: Vec<W3dSkinInfluence>,
    /// Declared material/pass inventory, when present.
    pub material_info: Option<W3dMaterialInfo>,
    /// Decoded fixed-function shader records.
    pub shaders: Vec<W3dShader>,
    /// Decoded programmable FX shader names and opaque constants.
    pub fx_shaders: Vec<W3dFxShader>,
    /// Decoded vertex materials and fixed-function properties.
    pub vertex_materials: Vec<W3dVertexMaterial>,
    /// Decoded material passes and their stage bindings.
    pub material_passes: Vec<W3dMaterialPass>,
    /// Texture filenames declared in the material table.
    pub textures: Vec<W3dTexture>,
    /// Vertex-material names declared in the material table.
    pub vertex_material_names: Vec<String>,
    /// Original child chunks, including unsupported materials and extensions.
    pub chunks: Vec<W3dChunk>,
}

/// One node in a W3D axis-aligned bounding-box collision tree.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct W3dAabTreeNode {
    /// Minimum corner of the node bounds.
    pub min: [f32; 3],
    /// Maximum corner of the node bounds.
    pub max: [f32; 3],
    /// Child index for internal nodes, or first polygon index with the high bit set.
    pub front_or_poly0: u32,
    /// Back child index for internal nodes, or polygon count for leaf nodes.
    pub back_or_poly_count: u32,
}

impl W3dAabTreeNode {
    /// Returns whether this node is a leaf containing polygon references.
    #[must_use]
    pub const fn is_leaf(self) -> bool {
        self.front_or_poly0 & 0x8000_0000 != 0
    }
}

/// Axis-aligned collision/culling tree attached to a W3D mesh.
#[derive(Debug, Clone, PartialEq)]
pub struct W3dAabTree {
    /// Number of tree nodes.
    pub node_count: u32,
    /// Number of source mesh polygons.
    pub polygon_count: u32,
    /// Reordered triangle indices referenced by leaf nodes.
    pub polygon_indices: Vec<u32>,
    /// Tree nodes in file order.
    pub nodes: Vec<W3dAabTreeNode>,
}

/// Material counts declared by the material inventory chunk.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct W3dMaterialInfo {
    /// Number of material passes.
    pub pass_count: u32,
    /// Number of vertex materials.
    pub vertex_material_count: u32,
    /// Number of shader records.
    pub shader_count: u32,
    /// Number of texture records.
    pub texture_count: u32,
}

/// One programmable W3D FX shader definition.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct W3dFxShader {
    /// FX shader name.
    pub name: String,
    /// Technique index selected by the W3D asset.
    pub technique: u8,
    /// Raw FX shader constant (`0x53`) payloads retained without
    /// interpretation; upstream defines the constant types in `w3d_file.h`
    /// but ships no reader for this chunk in WW3D2.
    pub raw_constants: Vec<Vec<u8>>,
}

/// One 16-byte fixed-function W3D shader record.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct W3dShader {
    /// Depth comparison enum value.
    pub depth_compare: u8,
    /// Depth write enable flag.
    pub depth_mask: u8,
    /// Legacy color mask byte.
    pub color_mask: u8,
    /// Destination blend function.
    pub destination_blend: u8,
    /// Legacy fog function byte.
    pub fog_function: u8,
    /// Primary gradient operation.
    pub primary_gradient: u8,
    /// Secondary gradient operation.
    pub secondary_gradient: u8,
    /// Source blend function.
    pub source_blend: u8,
    /// Whether texturing is enabled.
    pub texturing: u8,
    /// Detail color operation.
    pub detail_color_function: u8,
    /// Detail alpha operation.
    pub detail_alpha_function: u8,
    /// Legacy shader preset.
    pub shader_preset: u8,
    /// Whether alpha testing is enabled.
    pub alpha_test: u8,
    /// Post-detail color operation.
    pub post_detail_color_function: u8,
    /// Post-detail alpha operation.
    pub post_detail_alpha_function: u8,
    /// Reserved byte.
    pub reserved: u8,
}

/// Fixed-function material properties stored in a W3D vertex-material record.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct W3dVertexMaterialInfo {
    /// Material flags and texture-coordinate mapper flags.
    pub attributes: u32,
    /// Ambient RGB color.
    pub ambient: [u8; 3],
    /// Diffuse RGB color.
    pub diffuse: [u8; 3],
    /// Specular RGB color.
    pub specular: [u8; 3],
    /// Emissive RGB color.
    pub emissive: [u8; 3],
    /// Specular shininess.
    pub shininess: f32,
    /// Material opacity.
    pub opacity: f32,
    /// Material translucency.
    pub translucency: f32,
}

/// A named W3D vertex material and its optional mapper arguments.
#[derive(Debug, Clone, PartialEq)]
pub struct W3dVertexMaterial {
    /// Vertex-material name.
    pub name: String,
    /// Decoded fixed-function properties.
    pub info: Option<W3dVertexMaterialInfo>,
    /// First-stage texture mapper arguments.
    pub mapper_args0: Option<String>,
    /// Second-stage texture mapper arguments.
    pub mapper_args1: Option<String>,
}

/// One texture stage inside a W3D material pass.
#[derive(Debug, Clone, PartialEq)]
pub struct W3dTextureStage {
    /// One texture ID shared by the pass or one ID per triangle.
    pub texture_ids: Vec<u32>,
    /// Stage UV coordinates, with V converted to runtime convention.
    pub texcoords: Vec<[f32; 2]>,
    /// Per-triangle indices into the decoded stage UV array.
    pub triangle_texcoord_indices: Vec<[u32; 3]>,
}

/// One material pass and its vertex, face, and texture-stage bindings.
#[derive(Debug, Clone, PartialEq)]
pub struct W3dMaterialPass {
    /// Vertex-material IDs, either one ID or one per vertex.
    pub vertex_material_ids: Vec<u32>,
    /// Shader IDs, either one ID or one per triangle.
    pub shader_ids: Vec<u32>,
    /// Optional FX shader IDs.
    pub fx_shader_ids: Vec<u32>,
    /// Per-vertex diffuse color values (RGBA).
    pub diffuse_colors: Vec<[u8; 4]>,
    /// Per-vertex diffuse illumination values (RGB).
    pub diffuse_illumination: Vec<[u8; 3]>,
    /// Per-vertex specular color values (RGB).
    pub specular_colors: Vec<[u8; 3]>,
    /// Texture stages in this pass.
    pub texture_stages: Vec<W3dTextureStage>,
}

/// A decoded W3D vertex position or normal.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct W3dVertex {
    /// XYZ components in file coordinate order.
    pub value: [f32; 3],
}

/// A decoded W3D triangle, including its face plane.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct W3dTriangle {
    /// Three indices into the mesh vertex array.
    pub vertex_indices: [u32; 3],
    /// Westwood face flags, including the surface type.
    pub attributes: u32,
    /// Face-plane normal.
    pub normal: [f32; 3],
    /// Face-plane distance.
    pub distance: f32,
}

/// One W3D skin influence, stored per vertex.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct W3dSkinInfluence {
    /// Index of the hierarchy pivot controlling this vertex.
    pub bone_index: u16,
}

/// A W3D texture reference declared by a mesh.
#[derive(Debug, Clone, PartialEq)]
pub struct W3dTexture {
    /// Texture filename as stored in the W3D material table.
    pub name: String,
    /// Optional texture flags.
    pub attributes: Option<u16>,
    /// Optional texture animation type.
    pub animation_type: Option<u16>,
    /// Optional texture animation frame count.
    pub frame_count: Option<u32>,
    /// Optional texture animation rate.
    pub frame_rate: Option<f32>,
}
