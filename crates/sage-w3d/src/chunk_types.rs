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
    /// Per-vertex shade index array.
    VertexShadeIndices = 0x022,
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
}
