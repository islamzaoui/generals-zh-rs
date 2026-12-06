//! Ported from: `Core/Libraries/Source/WWVegas/WW3D2/w3d_file.h` chunk identifiers.
//! W3D chunk type constants shared by the parser and typed decoders.

/// W3D chunk identifiers used by Generals and Zero Hour.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u32)]
pub enum W3dChunkType {
    /// Mesh root chunk.
    Mesh = 0x000,
    /// Mesh vertex array.
    Vertices = 0x002,
    /// Mesh vertex-normal array.
    VertexNormals = 0x003,
    /// Mesh user text string.
    MeshUserText = 0x00c,
    /// Obsolete pre-set per-vertex colors (`w3d_obsolete.h`).
    VertexColors = 0x00d,
    /// Obsolete mesh damage chunk (`w3d_obsolete.h`); skipped upstream.
    Damage = 0x00f,
    /// Obsolete version-3 materials table (`w3d_obsolete.h`).
    Materials3 = 0x015,
    /// Obsolete per-triangle material ids (`w3d_obsolete.h`).
    PerTriMaterials = 0x021,
    /// Per-vertex shade index array.
    VertexShadeIndices = 0x022,
    /// Optional unlit material chunk wrapper.
    PrelitUnlit = 0x023,
    /// Optional vertex-lit material chunk wrapper.
    PrelitVertex = 0x024,
    /// Optional lightmapped multi-pass material chunk wrapper.
    PrelitLightmapMultiPass = 0x025,
    /// Optional lightmapped multi-texture material chunk wrapper.
    PrelitLightmapMultiTexture = 0x026,
    /// Mesh vertex influences.
    VertexInfluences = 0x00e,
    /// Version 3 mesh header.
    MeshHeader3 = 0x01f,
    /// Mesh triangle array.
    Triangles = 0x020,
    /// Mesh vertex tangent array.
    VertexTangents = 0x060,
    /// Mesh vertex binormal array.
    VertexBinormals = 0x061,
    /// Axis-aligned bounding-box tree wrapper.
    AabTree = 0x090,
    /// Axis-aligned bounding-box tree header.
    AabTreeHeader = 0x091,
    /// AAB tree polygon index array.
    AabTreePolygonIndices = 0x092,
    /// AAB tree node array.
    AabTreeNodes = 0x093,
    /// Mesh material pass-count metadata.
    MaterialInfo = 0x028,
    /// Mesh shader table.
    Shaders = 0x029,
    /// FX shader table.
    FxShaders = 0x050,
    /// FX shader record wrapper.
    FxShader = 0x051,
    /// FX shader technique/name info.
    FxShaderInfo = 0x052,
    /// FX shader constant value block.
    FxShaderConstant = 0x053,
    /// Mesh vertex-material table.
    VertexMaterials = 0x02a,
    /// Mesh vertex-material record wrapper.
    VertexMaterial = 0x02b,
    /// Vertex-material name.
    VertexMaterialName = 0x02c,
    /// Fixed-function vertex-material properties.
    VertexMaterialInfo = 0x02d,
    /// First-stage texture mapper arguments.
    VertexMapperArgs0 = 0x02e,
    /// Second-stage texture mapper arguments.
    VertexMapperArgs1 = 0x02f,
    /// Mesh texture table.
    Textures = 0x030,
    /// Mesh texture record wrapper.
    Texture = 0x031,
    /// Texture filename.
    TextureName = 0x032,
    /// Texture animation metadata.
    TextureInfo = 0x033,
    /// Mesh material pass.
    MaterialPass = 0x038,
    /// Per-vertex-material indices.
    VertexMaterialIds = 0x039,
    /// Per-triangle shader IDs.
    ShaderIds = 0x03a,
    /// Per-pass diffuse color array.
    DiffuseColor = 0x03b,
    /// Per-vertex diffuse illumination.
    DiffuseIllumination = 0x03c,
    /// Per-vertex specular color.
    SpecularColor = 0x03e,
    /// Per-triangle FX shader IDs.
    FxShaderIds = 0x03f,
    /// Texture stage wrapper.
    TextureStage = 0x048,
    /// Per-vertex stage texture coordinates.
    StageTexcoords = 0x04a,
    /// Per-face texture-coordinate indices.
    PerFaceTexcoordIds = 0x04b,
    /// Per-face or pass-wide texture indices.
    TextureIds = 0x049,
    /// Hierarchy root chunk.
    Hierarchy = 0x100,
    /// Hierarchy header.
    HierarchyHeader = 0x101,
    /// Hierarchy pivots.
    Pivots = 0x102,
    /// Optional per-pivot exporter fixup matrices.
    PivotFixups = 0x103,
    /// Animation root chunk.
    Animation = 0x200,
    /// Animation header.
    AnimationHeader = 0x201,
    /// Animation channel.
    AnimationChannel = 0x202,
    /// Animation visibility/boolean channel.
    BitChannel = 0x203,
    /// Compressed animation root chunk.
    CompressedAnimation = 0x280,
    /// Compressed animation header.
    CompressedAnimationHeader = 0x281,
    /// Compressed animation channel.
    CompressedAnimationChannel = 0x282,
    /// Compressed animation visibility/boolean channel.
    CompressedBitChannel = 0x283,
    /// Morph animation root chunk.
    MorphAnimation = 0x2c0,
    /// Morph animation header.
    MorphAnimHeader = 0x2c1,
    /// Morph animation channel wrapper.
    MorphAnimChannel = 0x2c2,
    /// Morph channel pose animation name.
    MorphAnimPoseName = 0x2c3,
    /// Morph channel key records.
    MorphAnimKeyData = 0x2c4,
    /// Morph per-pivot channel indices.
    MorphAnimPivotChannelData = 0x2c5,
    /// Particle emitter root chunk.
    Emitter = 0x500,
    /// Particle emitter header.
    EmitterHeader = 0x501,
    /// Application-defined emitter user data.
    EmitterUserData = 0x502,
    /// Base particle parameters.
    EmitterInfo = 0x503,
    /// Extended version-two particle parameters.
    EmitterInfoV2 = 0x504,
    /// Animated emitter properties.
    EmitterProperties = 0x505,
    /// Obsolete standalone emitter color key.
    ObsoleteEmitterColorKey = 0x506,
    /// Obsolete standalone emitter opacity key.
    ObsoleteEmitterOpacityKey = 0x507,
    /// Obsolete standalone emitter size key.
    ObsoleteEmitterSizeKey = 0x508,
    /// Emitter line-rendering properties.
    EmitterLineProperties = 0x509,
    /// Emitter rotation keyframes.
    EmitterRotationKeyframes = 0x50a,
    /// Emitter texture-frame keyframes.
    EmitterFrameKeyframes = 0x50b,
    /// Emitter line blur-time keyframes.
    EmitterBlurTimeKeyframes = 0x50c,
    /// Additional emitter metadata.
    EmitterExtraInfo = 0x50d,
    /// HLOD root chunk.
    Hlod = 0x700,
    /// HLOD root header.
    HlodHeader = 0x701,
    /// HLOD LOD array wrapper.
    HlodLodArray = 0x702,
    /// HLOD sub-object array header.
    HlodSubObjectArrayHeader = 0x703,
    /// HLOD sub-object record.
    HlodSubObject = 0x704,
    /// HLOD aggregate array wrapper.
    HlodAggregateArray = 0x705,
    /// HLOD proxy array wrapper.
    HlodProxyArray = 0x706,
    /// Box render-object chunk.
    Box = 0x740,
    /// Sphere render-object chunk.
    Sphere = 0x741,
    /// Ring render-object chunk.
    Ring = 0x742,
    /// Aggregate root chunk.
    Aggregate = 0x600,
    /// Aggregate header (version + name).
    AggregateHeader = 0x601,
    /// Aggregate info (base model + trailing subobject records).
    AggregateInfo = 0x602,
    /// Aggregate texture-replacer table.
    TextureReplacerInfo = 0x603,
    /// Aggregate class/misc info.
    AggregateClassInfo = 0x604,
    /// Collection root chunk.
    Collection = 0x420,
    /// Collection header.
    CollectionHeader = 0x421,
    /// Collection object-name string.
    CollectionObjName = 0x422,
    /// Collection placeholder (proxy instance) record.
    Placeholder = 0x423,
    /// Collection transform-node record.
    TransformNode = 0x424,
    /// Snap-points array (array of vectors).
    Points = 0x440,
    /// Null-object chunk.
    NullObject = 0x750,
    /// Dazzle (glare) root chunk.
    Dazzle = 0x900,
    /// Dazzle object name string.
    DazzleName = 0x901,
    /// Dazzle type name string.
    DazzleTypeName = 0x902,
    /// Hierarchy-model root chunk.
    Hmodel = 0x300,
    /// Hierarchy-model header.
    HmodelHeader = 0x301,
    /// Hierarchy-model render-object connection.
    HmodelNode = 0x302,
    /// Hierarchy-model collision connection.
    HmodelCollisionNode = 0x303,
    /// Hierarchy-model skin connection.
    HmodelSkinNode = 0x304,
    /// Obsolete hierarchy-model auxiliary data.
    ObsoleteHmodelAuxData = 0x305,
    /// Obsolete hierarchy-model shadow node.
    ObsoleteHmodelShadowNode = 0x306,
    /// LOD-model root chunk.
    LodModel = 0x400,
    /// LOD-model header.
    LodModelHeader = 0x401,
    /// LOD-model level-of-detail entry.
    Lod = 0x402,
}

/// Returns whether `chunk_type` is a known W3D wrapper/container chunk whose
/// payload is itself a sequence of chunks, per the chunk hierarchy in
/// `w3d_file.h` (mesh/prelit/material tables, hierarchy/animation families,
/// HMODEL/LODMODEL/COLLECTION/AGGREGATE/EMITTER/HLOD roots and their array
/// wrappers, plus LIGHT/LIGHTSCAPE/SOUNDROBJ/SHDMESH wrappers).
///
/// Upstream `ChunkLoadClass::Open_Chunk` (`Core/Libraries/Source/WWVegas/WWLib/chunkio.cpp`) navigates by
/// masked size alone and never consults the size high bit, and some writers
/// clear that bit on genuine containers, so the parser recurses into these
/// types regardless of the bit.
pub(crate) const fn is_known_container_type(chunk_type: u32) -> bool {
    matches!(
        chunk_type,
        0x000 // W3D_CHUNK_MESH
            | 0x00f // DAMAGE (obsolete; retained raw, wrapper of 0x10-0x13)
            | 0x015 // MATERIALS3 (obsolete; retained raw)
            | 0x016 // MATERIAL3 (obsolete wrapper)
            | 0x023..=0x026 // PRELIT_UNLIT/VERTEX/LIGHTMAP_MULTI_PASS/LIGHTMAP_MULTI_TEXTURE
            | 0x02a // VERTEX_MATERIALS
            | 0x02b // VERTEX_MATERIAL
            | 0x030 // TEXTURES
            | 0x031 // TEXTURE
            | 0x038 // MATERIAL_PASS
            | 0x048 // TEXTURE_STAGE
            | 0x050 // FX_SHADERS
            | 0x051 // FX_SHADER
            | 0x058..=0x05a // DEFORM/DEFORM_SET/DEFORM_KEYFRAME
            | 0x090 // AABTREE
            | 0x100 // HIERARCHY
            | 0x200 // ANIMATION
            | 0x280 // COMPRESSED_ANIMATION
            | 0x2c0 // MORPH_ANIMATION
            | 0x2c2 // MORPHANIM_CHANNEL
            | 0x300 // HMODEL
            | 0x400 // LODMODEL
            | 0x420 // COLLECTION
            | 0x460 // LIGHT
            | 0x500 // EMITTER
            | 0x600 // AGGREGATE
            | 0x700 // HLOD
            | 0x702 // HLOD_LOD_ARRAY
            | 0x705 // HLOD_AGGREGATE_ARRAY
            | 0x706 // HLOD_PROXY_ARRAY
            | 0x741 // SPHERE (definition + channel sub-chunks)
            | 0x742 // RING (definition + channel sub-chunks)
            | 0x800 // LIGHTSCAPE
            | 0x801 // LIGHTSCAPE_LIGHT
            | 0x900 // DAZZLE
            | 0xa00 // SOUNDROBJ
            | 0xb00 // SHDMESH
            | 0xb20 // SHDSUBMESH
            | 0xb40 // SHDSUBMESH_SHADER
    )
}
