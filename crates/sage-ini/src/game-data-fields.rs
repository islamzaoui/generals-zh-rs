//! Complete typed field descriptors extracted in upstream `GlobalData` table order.

use super::{FieldKind, FieldParse};

pub(super) const GAME_DATA_FIELDS: &[FieldParse] = &[
    FieldParse {
        token: "Windowed",
        kind: FieldKind::Bool,
    },
    FieldParse {
        token: "XResolution",
        kind: FieldKind::Int,
    },
    FieldParse {
        token: "YResolution",
        kind: FieldKind::Int,
    },
    FieldParse {
        token: "MapName",
        kind: FieldKind::Text,
    },
    FieldParse {
        token: "MoveHintName",
        kind: FieldKind::Text,
    },
    FieldParse {
        token: "UseTrees",
        kind: FieldKind::Bool,
    },
    FieldParse {
        token: "UseFPSLimit",
        kind: FieldKind::Bool,
    },
    FieldParse {
        token: "DumpAssetUsage",
        kind: FieldKind::Bool,
    },
    FieldParse {
        token: "FramesPerSecondLimit",
        kind: FieldKind::Int,
    },
    FieldParse {
        token: "ChipsetType",
        kind: FieldKind::Int,
    },
    FieldParse {
        token: "MaxShellScreens",
        kind: FieldKind::Int,
    },
    FieldParse {
        token: "UseCloudMap",
        kind: FieldKind::Bool,
    },
    FieldParse {
        token: "UseLightMap",
        kind: FieldKind::Bool,
    },
    FieldParse {
        token: "BilinearTerrainTex",
        kind: FieldKind::Bool,
    },
    FieldParse {
        token: "TrilinearTerrainTex",
        kind: FieldKind::Bool,
    },
    FieldParse {
        token: "MultiPassTerrain",
        kind: FieldKind::Bool,
    },
    FieldParse {
        token: "AdjustCliffTextures",
        kind: FieldKind::Bool,
    },
    FieldParse {
        token: "Use3WayTerrainBlends",
        kind: FieldKind::Int,
    },
    FieldParse {
        token: "StretchTerrain",
        kind: FieldKind::Bool,
    },
    FieldParse {
        token: "UseHalfHeightMap",
        kind: FieldKind::Bool,
    },
    FieldParse {
        token: "DrawEntireTerrain",
        kind: FieldKind::Bool,
    },
    FieldParse {
        token: "TerrainLOD",
        kind: FieldKind::List,
    },
    FieldParse {
        token: "TerrainLODTargetTimeMS",
        kind: FieldKind::Int,
    },
    FieldParse {
        token: "RightMouseAlwaysScrolls",
        kind: FieldKind::Bool,
    },
    FieldParse {
        token: "UseWaterPlane",
        kind: FieldKind::Bool,
    },
    FieldParse {
        token: "UseCloudPlane",
        kind: FieldKind::Bool,
    },
    FieldParse {
        token: "DownwindAngle",
        kind: FieldKind::Real,
    },
    FieldParse {
        token: "UseShadowVolumes",
        kind: FieldKind::Bool,
    },
    FieldParse {
        token: "UseShadowDecals",
        kind: FieldKind::Bool,
    },
    FieldParse {
        token: "TextureReductionFactor",
        kind: FieldKind::Int,
    },
    FieldParse {
        token: "UseBehindBuildingMarker",
        kind: FieldKind::Bool,
    },
    FieldParse {
        token: "WaterPositionX",
        kind: FieldKind::Real,
    },
    FieldParse {
        token: "WaterPositionY",
        kind: FieldKind::Real,
    },
    FieldParse {
        token: "WaterPositionZ",
        kind: FieldKind::Real,
    },
    FieldParse {
        token: "WaterExtentX",
        kind: FieldKind::Real,
    },
    FieldParse {
        token: "WaterExtentY",
        kind: FieldKind::Real,
    },
    FieldParse {
        token: "WaterType",
        kind: FieldKind::Int,
    },
    FieldParse {
        token: "FeatherWater",
        kind: FieldKind::Int,
    },
    FieldParse {
        token: "ShowSoftWaterEdge",
        kind: FieldKind::Bool,
    },
    FieldParse {
        token: "VertexWaterAvailableMaps1",
        kind: FieldKind::Text,
    },
    FieldParse {
        token: "VertexWaterHeightClampLow1",
        kind: FieldKind::Real,
    },
    FieldParse {
        token: "VertexWaterHeightClampHi1",
        kind: FieldKind::Real,
    },
    FieldParse {
        token: "VertexWaterAngle1",
        kind: FieldKind::Angle,
    },
    FieldParse {
        token: "VertexWaterXPosition1",
        kind: FieldKind::Real,
    },
    FieldParse {
        token: "VertexWaterYPosition1",
        kind: FieldKind::Real,
    },
    FieldParse {
        token: "VertexWaterZPosition1",
        kind: FieldKind::Real,
    },
    FieldParse {
        token: "VertexWaterXGridCells1",
        kind: FieldKind::Int,
    },
    FieldParse {
        token: "VertexWaterYGridCells1",
        kind: FieldKind::Int,
    },
    FieldParse {
        token: "VertexWaterGridSize1",
        kind: FieldKind::Real,
    },
    FieldParse {
        token: "VertexWaterAttenuationA1",
        kind: FieldKind::Real,
    },
    FieldParse {
        token: "VertexWaterAttenuationB1",
        kind: FieldKind::Real,
    },
    FieldParse {
        token: "VertexWaterAttenuationC1",
        kind: FieldKind::Real,
    },
    FieldParse {
        token: "VertexWaterAttenuationRange1",
        kind: FieldKind::Real,
    },
    FieldParse {
        token: "VertexWaterAvailableMaps2",
        kind: FieldKind::Text,
    },
    FieldParse {
        token: "VertexWaterHeightClampLow2",
        kind: FieldKind::Real,
    },
    FieldParse {
        token: "VertexWaterHeightClampHi2",
        kind: FieldKind::Real,
    },
    FieldParse {
        token: "VertexWaterAngle2",
        kind: FieldKind::Angle,
    },
    FieldParse {
        token: "VertexWaterXPosition2",
        kind: FieldKind::Real,
    },
    FieldParse {
        token: "VertexWaterYPosition2",
        kind: FieldKind::Real,
    },
    FieldParse {
        token: "VertexWaterZPosition2",
        kind: FieldKind::Real,
    },
    FieldParse {
        token: "VertexWaterXGridCells2",
        kind: FieldKind::Int,
    },
    FieldParse {
        token: "VertexWaterYGridCells2",
        kind: FieldKind::Int,
    },
    FieldParse {
        token: "VertexWaterGridSize2",
        kind: FieldKind::Real,
    },
    FieldParse {
        token: "VertexWaterAttenuationA2",
        kind: FieldKind::Real,
    },
    FieldParse {
        token: "VertexWaterAttenuationB2",
        kind: FieldKind::Real,
    },
    FieldParse {
        token: "VertexWaterAttenuationC2",
        kind: FieldKind::Real,
    },
    FieldParse {
        token: "VertexWaterAttenuationRange2",
        kind: FieldKind::Real,
    },
    FieldParse {
        token: "VertexWaterAvailableMaps3",
        kind: FieldKind::Text,
    },
    FieldParse {
        token: "VertexWaterHeightClampLow3",
        kind: FieldKind::Real,
    },
    FieldParse {
        token: "VertexWaterHeightClampHi3",
        kind: FieldKind::Real,
    },
    FieldParse {
        token: "VertexWaterAngle3",
        kind: FieldKind::Angle,
    },
    FieldParse {
        token: "VertexWaterXPosition3",
        kind: FieldKind::Real,
    },
    FieldParse {
        token: "VertexWaterYPosition3",
        kind: FieldKind::Real,
    },
    FieldParse {
        token: "VertexWaterZPosition3",
        kind: FieldKind::Real,
    },
    FieldParse {
        token: "VertexWaterXGridCells3",
        kind: FieldKind::Int,
    },
    FieldParse {
        token: "VertexWaterYGridCells3",
        kind: FieldKind::Int,
    },
    FieldParse {
        token: "VertexWaterGridSize3",
        kind: FieldKind::Real,
    },
    FieldParse {
        token: "VertexWaterAttenuationA3",
        kind: FieldKind::Real,
    },
    FieldParse {
        token: "VertexWaterAttenuationB3",
        kind: FieldKind::Real,
    },
    FieldParse {
        token: "VertexWaterAttenuationC3",
        kind: FieldKind::Real,
    },
    FieldParse {
        token: "VertexWaterAttenuationRange3",
        kind: FieldKind::Real,
    },
    FieldParse {
        token: "VertexWaterAvailableMaps4",
        kind: FieldKind::Text,
    },
    FieldParse {
        token: "VertexWaterHeightClampLow4",
        kind: FieldKind::Real,
    },
    FieldParse {
        token: "VertexWaterHeightClampHi4",
        kind: FieldKind::Real,
    },
    FieldParse {
        token: "VertexWaterAngle4",
        kind: FieldKind::Angle,
    },
    FieldParse {
        token: "VertexWaterXPosition4",
        kind: FieldKind::Real,
    },
    FieldParse {
        token: "VertexWaterYPosition4",
        kind: FieldKind::Real,
    },
    FieldParse {
        token: "VertexWaterZPosition4",
        kind: FieldKind::Real,
    },
    FieldParse {
        token: "VertexWaterXGridCells4",
        kind: FieldKind::Int,
    },
    FieldParse {
        token: "VertexWaterYGridCells4",
        kind: FieldKind::Int,
    },
    FieldParse {
        token: "VertexWaterGridSize4",
        kind: FieldKind::Real,
    },
    FieldParse {
        token: "VertexWaterAttenuationA4",
        kind: FieldKind::Real,
    },
    FieldParse {
        token: "VertexWaterAttenuationB4",
        kind: FieldKind::Real,
    },
    FieldParse {
        token: "VertexWaterAttenuationC4",
        kind: FieldKind::Real,
    },
    FieldParse {
        token: "VertexWaterAttenuationRange4",
        kind: FieldKind::Real,
    },
    FieldParse {
        token: "SkyBoxPositionZ",
        kind: FieldKind::Real,
    },
    FieldParse {
        token: "SkyBoxScale",
        kind: FieldKind::Real,
    },
    FieldParse {
        token: "DrawSkyBox",
        kind: FieldKind::Bool,
    },
    FieldParse {
        token: "ViewportHeightScale",
        kind: FieldKind::Real,
    },
    FieldParse {
        token: "CameraPitch",
        kind: FieldKind::Real,
    },
    FieldParse {
        token: "CameraYaw",
        kind: FieldKind::Real,
    },
    FieldParse {
        token: "CameraHeight",
        kind: FieldKind::Real,
    },
    FieldParse {
        token: "MaxCameraHeight",
        kind: FieldKind::Real,
    },
    FieldParse {
        token: "MinCameraHeight",
        kind: FieldKind::Real,
    },
    FieldParse {
        token: "TerrainHeightAtEdgeOfMap",
        kind: FieldKind::Real,
    },
    FieldParse {
        token: "UnitDamagedThreshold",
        kind: FieldKind::Real,
    },
    FieldParse {
        token: "UnitReallyDamagedThreshold",
        kind: FieldKind::Real,
    },
    FieldParse {
        token: "GroundStiffness",
        kind: FieldKind::Real,
    },
    FieldParse {
        token: "StructureStiffness",
        kind: FieldKind::Real,
    },
    FieldParse {
        token: "Gravity",
        kind: FieldKind::Acceleration,
    },
    FieldParse {
        token: "StealthFriendlyOpacity",
        kind: FieldKind::Percent,
    },
    FieldParse {
        token: "DefaultOcclusionDelay",
        kind: FieldKind::Duration,
    },
    FieldParse {
        token: "PartitionCellSize",
        kind: FieldKind::Real,
    },
    FieldParse {
        token: "AmmoPipScaleFactor",
        kind: FieldKind::Real,
    },
    FieldParse {
        token: "ContainerPipScaleFactor",
        kind: FieldKind::Real,
    },
    FieldParse {
        token: "AmmoPipWorldOffset",
        kind: FieldKind::Coord3,
    },
    FieldParse {
        token: "ContainerPipWorldOffset",
        kind: FieldKind::Coord3,
    },
    FieldParse {
        token: "AmmoPipScreenOffset",
        kind: FieldKind::Coord2,
    },
    FieldParse {
        token: "ContainerPipScreenOffset",
        kind: FieldKind::Coord2,
    },
    FieldParse {
        token: "HistoricDamageLimit",
        kind: FieldKind::Duration,
    },
    FieldParse {
        token: "MaxTerrainTracks",
        kind: FieldKind::Int,
    },
    FieldParse {
        token: "TimeOfDay",
        kind: FieldKind::List,
    },
    FieldParse {
        token: "Weather",
        kind: FieldKind::List,
    },
    FieldParse {
        token: "MakeTrackMarks",
        kind: FieldKind::Bool,
    },
    FieldParse {
        token: "HideGarrisonFlags",
        kind: FieldKind::Bool,
    },
    FieldParse {
        token: "ForceModelsToFollowTimeOfDay",
        kind: FieldKind::Bool,
    },
    FieldParse {
        token: "ForceModelsToFollowWeather",
        kind: FieldKind::Bool,
    },
    FieldParse {
        token: "LevelGainAnimationName",
        kind: FieldKind::Text,
    },
    FieldParse {
        token: "LevelGainAnimationTime",
        kind: FieldKind::Real,
    },
    FieldParse {
        token: "LevelGainAnimationZRise",
        kind: FieldKind::Real,
    },
    FieldParse {
        token: "GetHealedAnimationName",
        kind: FieldKind::Text,
    },
    FieldParse {
        token: "GetHealedAnimationTime",
        kind: FieldKind::Real,
    },
    FieldParse {
        token: "GetHealedAnimationZRise",
        kind: FieldKind::Real,
    },
    FieldParse {
        token: "TerrainLightingMorningAmbient",
        kind: FieldKind::Rgb,
    },
    FieldParse {
        token: "TerrainLightingMorningDiffuse",
        kind: FieldKind::Rgb,
    },
    FieldParse {
        token: "TerrainLightingMorningLightPos",
        kind: FieldKind::Coord3,
    },
    FieldParse {
        token: "TerrainLightingAfternoonAmbient",
        kind: FieldKind::Rgb,
    },
    FieldParse {
        token: "TerrainLightingAfternoonDiffuse",
        kind: FieldKind::Rgb,
    },
    FieldParse {
        token: "TerrainLightingAfternoonLightPos",
        kind: FieldKind::Coord3,
    },
    FieldParse {
        token: "TerrainLightingEveningAmbient",
        kind: FieldKind::Rgb,
    },
    FieldParse {
        token: "TerrainLightingEveningDiffuse",
        kind: FieldKind::Rgb,
    },
    FieldParse {
        token: "TerrainLightingEveningLightPos",
        kind: FieldKind::Coord3,
    },
    FieldParse {
        token: "TerrainLightingNightAmbient",
        kind: FieldKind::Rgb,
    },
    FieldParse {
        token: "TerrainLightingNightDiffuse",
        kind: FieldKind::Rgb,
    },
    FieldParse {
        token: "TerrainLightingNightLightPos",
        kind: FieldKind::Coord3,
    },
    FieldParse {
        token: "TerrainObjectsLightingMorningAmbient",
        kind: FieldKind::Rgb,
    },
    FieldParse {
        token: "TerrainObjectsLightingMorningDiffuse",
        kind: FieldKind::Rgb,
    },
    FieldParse {
        token: "TerrainObjectsLightingMorningLightPos",
        kind: FieldKind::Coord3,
    },
    FieldParse {
        token: "TerrainObjectsLightingAfternoonAmbient",
        kind: FieldKind::Rgb,
    },
    FieldParse {
        token: "TerrainObjectsLightingAfternoonDiffuse",
        kind: FieldKind::Rgb,
    },
    FieldParse {
        token: "TerrainObjectsLightingAfternoonLightPos",
        kind: FieldKind::Coord3,
    },
    FieldParse {
        token: "TerrainObjectsLightingEveningAmbient",
        kind: FieldKind::Rgb,
    },
    FieldParse {
        token: "TerrainObjectsLightingEveningDiffuse",
        kind: FieldKind::Rgb,
    },
    FieldParse {
        token: "TerrainObjectsLightingEveningLightPos",
        kind: FieldKind::Coord3,
    },
    FieldParse {
        token: "TerrainObjectsLightingNightAmbient",
        kind: FieldKind::Rgb,
    },
    FieldParse {
        token: "TerrainObjectsLightingNightDiffuse",
        kind: FieldKind::Rgb,
    },
    FieldParse {
        token: "TerrainObjectsLightingNightLightPos",
        kind: FieldKind::Coord3,
    },
    FieldParse {
        token: "TerrainLightingMorningAmbient2",
        kind: FieldKind::Rgb,
    },
    FieldParse {
        token: "TerrainLightingMorningDiffuse2",
        kind: FieldKind::Rgb,
    },
    FieldParse {
        token: "TerrainLightingMorningLightPos2",
        kind: FieldKind::Coord3,
    },
    FieldParse {
        token: "TerrainLightingAfternoonAmbient2",
        kind: FieldKind::Rgb,
    },
    FieldParse {
        token: "TerrainLightingAfternoonDiffuse2",
        kind: FieldKind::Rgb,
    },
    FieldParse {
        token: "TerrainLightingAfternoonLightPos2",
        kind: FieldKind::Coord3,
    },
    FieldParse {
        token: "TerrainLightingEveningAmbient2",
        kind: FieldKind::Rgb,
    },
    FieldParse {
        token: "TerrainLightingEveningDiffuse2",
        kind: FieldKind::Rgb,
    },
    FieldParse {
        token: "TerrainLightingEveningLightPos2",
        kind: FieldKind::Coord3,
    },
    FieldParse {
        token: "TerrainLightingNightAmbient2",
        kind: FieldKind::Rgb,
    },
    FieldParse {
        token: "TerrainLightingNightDiffuse2",
        kind: FieldKind::Rgb,
    },
    FieldParse {
        token: "TerrainLightingNightLightPos2",
        kind: FieldKind::Coord3,
    },
    FieldParse {
        token: "TerrainObjectsLightingMorningAmbient2",
        kind: FieldKind::Rgb,
    },
    FieldParse {
        token: "TerrainObjectsLightingMorningDiffuse2",
        kind: FieldKind::Rgb,
    },
    FieldParse {
        token: "TerrainObjectsLightingMorningLightPos2",
        kind: FieldKind::Coord3,
    },
    FieldParse {
        token: "TerrainObjectsLightingAfternoonAmbient2",
        kind: FieldKind::Rgb,
    },
    FieldParse {
        token: "TerrainObjectsLightingAfternoonDiffuse2",
        kind: FieldKind::Rgb,
    },
    FieldParse {
        token: "TerrainObjectsLightingAfternoonLightPos2",
        kind: FieldKind::Coord3,
    },
    FieldParse {
        token: "TerrainObjectsLightingEveningAmbient2",
        kind: FieldKind::Rgb,
    },
    FieldParse {
        token: "TerrainObjectsLightingEveningDiffuse2",
        kind: FieldKind::Rgb,
    },
    FieldParse {
        token: "TerrainObjectsLightingEveningLightPos2",
        kind: FieldKind::Coord3,
    },
    FieldParse {
        token: "TerrainObjectsLightingNightAmbient2",
        kind: FieldKind::Rgb,
    },
    FieldParse {
        token: "TerrainObjectsLightingNightDiffuse2",
        kind: FieldKind::Rgb,
    },
    FieldParse {
        token: "TerrainObjectsLightingNightLightPos2",
        kind: FieldKind::Coord3,
    },
    FieldParse {
        token: "TerrainLightingMorningAmbient3",
        kind: FieldKind::Rgb,
    },
    FieldParse {
        token: "TerrainLightingMorningDiffuse3",
        kind: FieldKind::Rgb,
    },
    FieldParse {
        token: "TerrainLightingMorningLightPos3",
        kind: FieldKind::Coord3,
    },
    FieldParse {
        token: "TerrainLightingAfternoonAmbient3",
        kind: FieldKind::Rgb,
    },
    FieldParse {
        token: "TerrainLightingAfternoonDiffuse3",
        kind: FieldKind::Rgb,
    },
    FieldParse {
        token: "TerrainLightingAfternoonLightPos3",
        kind: FieldKind::Coord3,
    },
    FieldParse {
        token: "TerrainLightingEveningAmbient3",
        kind: FieldKind::Rgb,
    },
    FieldParse {
        token: "TerrainLightingEveningDiffuse3",
        kind: FieldKind::Rgb,
    },
    FieldParse {
        token: "TerrainLightingEveningLightPos3",
        kind: FieldKind::Coord3,
    },
    FieldParse {
        token: "TerrainLightingNightAmbient3",
        kind: FieldKind::Rgb,
    },
    FieldParse {
        token: "TerrainLightingNightDiffuse3",
        kind: FieldKind::Rgb,
    },
    FieldParse {
        token: "TerrainLightingNightLightPos3",
        kind: FieldKind::Coord3,
    },
    FieldParse {
        token: "TerrainObjectsLightingMorningAmbient3",
        kind: FieldKind::Rgb,
    },
    FieldParse {
        token: "TerrainObjectsLightingMorningDiffuse3",
        kind: FieldKind::Rgb,
    },
    FieldParse {
        token: "TerrainObjectsLightingMorningLightPos3",
        kind: FieldKind::Coord3,
    },
    FieldParse {
        token: "TerrainObjectsLightingAfternoonAmbient3",
        kind: FieldKind::Rgb,
    },
    FieldParse {
        token: "TerrainObjectsLightingAfternoonDiffuse3",
        kind: FieldKind::Rgb,
    },
    FieldParse {
        token: "TerrainObjectsLightingAfternoonLightPos3",
        kind: FieldKind::Coord3,
    },
    FieldParse {
        token: "TerrainObjectsLightingEveningAmbient3",
        kind: FieldKind::Rgb,
    },
    FieldParse {
        token: "TerrainObjectsLightingEveningDiffuse3",
        kind: FieldKind::Rgb,
    },
    FieldParse {
        token: "TerrainObjectsLightingEveningLightPos3",
        kind: FieldKind::Coord3,
    },
    FieldParse {
        token: "TerrainObjectsLightingNightAmbient3",
        kind: FieldKind::Rgb,
    },
    FieldParse {
        token: "TerrainObjectsLightingNightDiffuse3",
        kind: FieldKind::Rgb,
    },
    FieldParse {
        token: "TerrainObjectsLightingNightLightPos3",
        kind: FieldKind::Coord3,
    },
    FieldParse {
        token: "NumberGlobalLights",
        kind: FieldKind::Int,
    },
    FieldParse {
        token: "InfantryLightMorningScale",
        kind: FieldKind::Real,
    },
    FieldParse {
        token: "InfantryLightAfternoonScale",
        kind: FieldKind::Real,
    },
    FieldParse {
        token: "InfantryLightEveningScale",
        kind: FieldKind::Real,
    },
    FieldParse {
        token: "InfantryLightNightScale",
        kind: FieldKind::Real,
    },
    FieldParse {
        token: "MaxTranslucentObjects",
        kind: FieldKind::Int,
    },
    FieldParse {
        token: "OccludedColorLuminanceScale",
        kind: FieldKind::Real,
    },
    FieldParse {
        token: "TerrainAmbientRGB",
        kind: FieldKind::Rgb,
    },
    FieldParse {
        token: "TerrainDiffuseRGB",
        kind: FieldKind::Rgb,
    },
    FieldParse {
        token: "TerrainLightPos",
        kind: FieldKind::Coord3,
    },
    FieldParse {
        token: "MaxRoadSegments",
        kind: FieldKind::Int,
    },
    FieldParse {
        token: "MaxRoadVertex",
        kind: FieldKind::Int,
    },
    FieldParse {
        token: "MaxRoadIndex",
        kind: FieldKind::Int,
    },
    FieldParse {
        token: "MaxRoadTypes",
        kind: FieldKind::Int,
    },
    FieldParse {
        token: "ValuePerSupplyBox",
        kind: FieldKind::Int,
    },
    FieldParse {
        token: "AudioOn",
        kind: FieldKind::Bool,
    },
    FieldParse {
        token: "MusicOn",
        kind: FieldKind::Bool,
    },
    FieldParse {
        token: "SoundsOn",
        kind: FieldKind::Bool,
    },
    FieldParse {
        token: "Sounds3DOn",
        kind: FieldKind::Bool,
    },
    FieldParse {
        token: "SpeechOn",
        kind: FieldKind::Bool,
    },
    FieldParse {
        token: "VideoOn",
        kind: FieldKind::Bool,
    },
    FieldParse {
        token: "DisableCameraMovements",
        kind: FieldKind::Bool,
    },
    FieldParse {
        token: "InGame",
        kind: FieldKind::Bool,
    },
    FieldParse {
        token: "DebugAI",
        kind: FieldKind::Bool,
    },
    FieldParse {
        token: "DebugAIObstacles",
        kind: FieldKind::Bool,
    },
    FieldParse {
        token: "ShowClientPhysics",
        kind: FieldKind::Bool,
    },
    FieldParse {
        token: "ShowTerrainNormals",
        kind: FieldKind::Bool,
    },
    FieldParse {
        token: "ShowObjectHealth",
        kind: FieldKind::Bool,
    },
    FieldParse {
        token: "ParticleScale",
        kind: FieldKind::Real,
    },
    FieldParse {
        token: "AutoFireParticleSmallPrefix",
        kind: FieldKind::Text,
    },
    FieldParse {
        token: "AutoFireParticleSmallSystem",
        kind: FieldKind::Text,
    },
    FieldParse {
        token: "AutoFireParticleSmallMax",
        kind: FieldKind::Int,
    },
    FieldParse {
        token: "AutoFireParticleMediumPrefix",
        kind: FieldKind::Text,
    },
    FieldParse {
        token: "AutoFireParticleMediumSystem",
        kind: FieldKind::Text,
    },
    FieldParse {
        token: "AutoFireParticleMediumMax",
        kind: FieldKind::Int,
    },
    FieldParse {
        token: "AutoFireParticleLargePrefix",
        kind: FieldKind::Text,
    },
    FieldParse {
        token: "AutoFireParticleLargeSystem",
        kind: FieldKind::Text,
    },
    FieldParse {
        token: "AutoFireParticleLargeMax",
        kind: FieldKind::Int,
    },
    FieldParse {
        token: "AutoSmokeParticleSmallPrefix",
        kind: FieldKind::Text,
    },
    FieldParse {
        token: "AutoSmokeParticleSmallSystem",
        kind: FieldKind::Text,
    },
    FieldParse {
        token: "AutoSmokeParticleSmallMax",
        kind: FieldKind::Int,
    },
    FieldParse {
        token: "AutoSmokeParticleMediumPrefix",
        kind: FieldKind::Text,
    },
    FieldParse {
        token: "AutoSmokeParticleMediumSystem",
        kind: FieldKind::Text,
    },
    FieldParse {
        token: "AutoSmokeParticleMediumMax",
        kind: FieldKind::Int,
    },
    FieldParse {
        token: "AutoSmokeParticleLargePrefix",
        kind: FieldKind::Text,
    },
    FieldParse {
        token: "AutoSmokeParticleLargeSystem",
        kind: FieldKind::Text,
    },
    FieldParse {
        token: "AutoSmokeParticleLargeMax",
        kind: FieldKind::Int,
    },
    FieldParse {
        token: "AutoAflameParticlePrefix",
        kind: FieldKind::Text,
    },
    FieldParse {
        token: "AutoAflameParticleSystem",
        kind: FieldKind::Text,
    },
    FieldParse {
        token: "AutoAflameParticleMax",
        kind: FieldKind::Int,
    },
    FieldParse {
        token: "LatencyAverage",
        kind: FieldKind::Int,
    },
    FieldParse {
        token: "LatencyAmplitude",
        kind: FieldKind::Int,
    },
    FieldParse {
        token: "LatencyPeriod",
        kind: FieldKind::Int,
    },
    FieldParse {
        token: "LatencyNoise",
        kind: FieldKind::Int,
    },
    FieldParse {
        token: "PacketLoss",
        kind: FieldKind::Int,
    },
    FieldParse {
        token: "BuildSpeed",
        kind: FieldKind::Real,
    },
    FieldParse {
        token: "MinDistFromEdgeOfMapForBuild",
        kind: FieldKind::Real,
    },
    FieldParse {
        token: "SupplyBuildBorder",
        kind: FieldKind::Real,
    },
    FieldParse {
        token: "AllowedHeightVariationForBuilding",
        kind: FieldKind::Real,
    },
    FieldParse {
        token: "MinLowEnergyProductionSpeed",
        kind: FieldKind::Real,
    },
    FieldParse {
        token: "MaxLowEnergyProductionSpeed",
        kind: FieldKind::Real,
    },
    FieldParse {
        token: "LowEnergyPenaltyModifier",
        kind: FieldKind::Real,
    },
    FieldParse {
        token: "MultipleFactory",
        kind: FieldKind::Real,
    },
    FieldParse {
        token: "RefundPercent",
        kind: FieldKind::Percent,
    },
    FieldParse {
        token: "CommandCenterHealRange",
        kind: FieldKind::Real,
    },
    FieldParse {
        token: "CommandCenterHealAmount",
        kind: FieldKind::Real,
    },
    FieldParse {
        token: "StandardMinefieldDensity",
        kind: FieldKind::Real,
    },
    FieldParse {
        token: "StandardMinefieldDistance",
        kind: FieldKind::Real,
    },
    FieldParse {
        token: "MaxLineBuildObjects",
        kind: FieldKind::Int,
    },
    FieldParse {
        token: "MaxTunnelCapacity",
        kind: FieldKind::Int,
    },
    FieldParse {
        token: "MaxParticleCount",
        kind: FieldKind::Int,
    },
    FieldParse {
        token: "MaxFieldParticleCount",
        kind: FieldKind::Int,
    },
    FieldParse {
        token: "HorizontalScrollSpeedFactor",
        kind: FieldKind::Real,
    },
    FieldParse {
        token: "VerticalScrollSpeedFactor",
        kind: FieldKind::Real,
    },
    FieldParse {
        token: "ScrollAmountCutoff",
        kind: FieldKind::Real,
    },
    FieldParse {
        token: "CameraAdjustSpeed",
        kind: FieldKind::Real,
    },
    FieldParse {
        token: "EnforceMaxCameraHeight",
        kind: FieldKind::Bool,
    },
    FieldParse {
        token: "KeyboardScrollSpeedFactor",
        kind: FieldKind::Real,
    },
    FieldParse {
        token: "KeyboardDefaultScrollSpeedFactor",
        kind: FieldKind::Real,
    },
    FieldParse {
        token: "KeyboardCameraRotateSpeed",
        kind: FieldKind::Real,
    },
    FieldParse {
        token: "MovementPenaltyDamageState",
        kind: FieldKind::List,
    },
    FieldParse {
        token: "HealthBonus_Regular",
        kind: FieldKind::Percent,
    },
    FieldParse {
        token: "HealthBonus_Veteran",
        kind: FieldKind::Percent,
    },
    FieldParse {
        token: "HealthBonus_Elite",
        kind: FieldKind::Percent,
    },
    FieldParse {
        token: "HealthBonus_Heroic",
        kind: FieldKind::Percent,
    },
    FieldParse {
        token: "HumanSoloPlayerHealthBonus_Easy",
        kind: FieldKind::Percent,
    },
    FieldParse {
        token: "HumanSoloPlayerHealthBonus_Normal",
        kind: FieldKind::Percent,
    },
    FieldParse {
        token: "HumanSoloPlayerHealthBonus_Hard",
        kind: FieldKind::Percent,
    },
    FieldParse {
        token: "AISoloPlayerHealthBonus_Easy",
        kind: FieldKind::Percent,
    },
    FieldParse {
        token: "AISoloPlayerHealthBonus_Normal",
        kind: FieldKind::Percent,
    },
    FieldParse {
        token: "AISoloPlayerHealthBonus_Hard",
        kind: FieldKind::Percent,
    },
    FieldParse {
        token: "DefaultStructureRubbleHeight",
        kind: FieldKind::Real,
    },
    FieldParse {
        token: "FixedSeed",
        kind: FieldKind::Int,
    },
    FieldParse {
        token: "ShellMapName",
        kind: FieldKind::Text,
    },
    FieldParse {
        token: "ShellMapOn",
        kind: FieldKind::Bool,
    },
    FieldParse {
        token: "PlayIntro",
        kind: FieldKind::Bool,
    },
    FieldParse {
        token: "FirewallBehavior",
        kind: FieldKind::Int,
    },
    FieldParse {
        token: "FirewallPortOverride",
        kind: FieldKind::Int,
    },
    FieldParse {
        token: "FirewallPortAllocationDelta",
        kind: FieldKind::Int,
    },
    FieldParse {
        token: "GroupSelectMinSelectSize",
        kind: FieldKind::Int,
    },
    FieldParse {
        token: "GroupSelectVolumeBase",
        kind: FieldKind::Real,
    },
    FieldParse {
        token: "GroupSelectVolumeIncrement",
        kind: FieldKind::Real,
    },
    FieldParse {
        token: "MaxUnitSelectSounds",
        kind: FieldKind::Int,
    },
    FieldParse {
        token: "SelectionFlashSaturationFactor",
        kind: FieldKind::Real,
    },
    FieldParse {
        token: "SelectionFlashHouseColor",
        kind: FieldKind::Bool,
    },
    FieldParse {
        token: "CameraAudibleRadius",
        kind: FieldKind::Real,
    },
    FieldParse {
        token: "GroupMoveClickToGatherAreaFactor",
        kind: FieldKind::Real,
    },
    FieldParse {
        token: "AllowMoneyPerMinuteForPlayer",
        kind: FieldKind::Bool,
    },
    FieldParse {
        token: "ShakeSubtleIntensity",
        kind: FieldKind::Real,
    },
    FieldParse {
        token: "ShakeNormalIntensity",
        kind: FieldKind::Real,
    },
    FieldParse {
        token: "ShakeStrongIntensity",
        kind: FieldKind::Real,
    },
    FieldParse {
        token: "ShakeSevereIntensity",
        kind: FieldKind::Real,
    },
    FieldParse {
        token: "ShakeCineExtremeIntensity",
        kind: FieldKind::Real,
    },
    FieldParse {
        token: "ShakeCineInsaneIntensity",
        kind: FieldKind::Real,
    },
    FieldParse {
        token: "MaxShakeIntensity",
        kind: FieldKind::Real,
    },
    FieldParse {
        token: "MaxShakeRange",
        kind: FieldKind::Real,
    },
    FieldParse {
        token: "SellPercentage",
        kind: FieldKind::Percent,
    },
    FieldParse {
        token: "BaseRegenHealthPercentPerSecond",
        kind: FieldKind::Percent,
    },
    FieldParse {
        token: "BaseRegenDelay",
        kind: FieldKind::Duration,
    },
    FieldParse {
        token: "PrisonBountyMultiplier",
        kind: FieldKind::Real,
    },
    FieldParse {
        token: "PrisonBountyTextColor",
        kind: FieldKind::Rgba,
    },
    FieldParse {
        token: "SpecialPowerViewObject",
        kind: FieldKind::Text,
    },
    FieldParse {
        token: "ObjectPlacementOpacity",
        kind: FieldKind::Real,
    },
    FieldParse {
        token: "ObjectPlacementShadows",
        kind: FieldKind::Bool,
    },
    FieldParse {
        token: "StandardPublicBone",
        kind: FieldKind::List,
    },
    FieldParse {
        token: "ShowMetrics",
        kind: FieldKind::Bool,
    },
    FieldParse {
        token: "DoubleClickTimeMS",
        kind: FieldKind::UInt,
    },
    FieldParse {
        token: "ShroudColor",
        kind: FieldKind::Rgb,
    },
    FieldParse {
        token: "ClearAlpha",
        kind: FieldKind::UInt8,
    },
    FieldParse {
        token: "FogAlpha",
        kind: FieldKind::UInt8,
    },
    FieldParse {
        token: "ShroudAlpha",
        kind: FieldKind::UInt8,
    },
    FieldParse {
        token: "HotKeyTextColor",
        kind: FieldKind::Rgba,
    },
    FieldParse {
        token: "PowerBarBase",
        kind: FieldKind::Int,
    },
    FieldParse {
        token: "PowerBarIntervals",
        kind: FieldKind::Real,
    },
    FieldParse {
        token: "PowerBarYellowRange",
        kind: FieldKind::Int,
    },
    FieldParse {
        token: "UnlookPersistDuration",
        kind: FieldKind::Duration,
    },
    FieldParse {
        token: "NetworkFPSHistoryLength",
        kind: FieldKind::Int,
    },
    FieldParse {
        token: "NetworkLatencyHistoryLength",
        kind: FieldKind::Int,
    },
    FieldParse {
        token: "NetworkRunAheadMetricsTime",
        kind: FieldKind::Int,
    },
    FieldParse {
        token: "NetworkCushionHistoryLength",
        kind: FieldKind::Int,
    },
    FieldParse {
        token: "NetworkRunAheadSlack",
        kind: FieldKind::Int,
    },
    FieldParse {
        token: "NetworkKeepAliveDelay",
        kind: FieldKind::Int,
    },
    FieldParse {
        token: "NetworkDisconnectTime",
        kind: FieldKind::Int,
    },
    FieldParse {
        token: "NetworkPlayerTimeoutTime",
        kind: FieldKind::Int,
    },
    FieldParse {
        token: "NetworkDisconnectScreenNotifyTime",
        kind: FieldKind::Int,
    },
    FieldParse {
        token: "PlayStats",
        kind: FieldKind::Int,
    },
    FieldParse {
        token: "DisableCameraFade",
        kind: FieldKind::Bool,
    },
    FieldParse {
        token: "DisableScriptedInputDisabling",
        kind: FieldKind::Bool,
    },
    FieldParse {
        token: "DisableMilitaryCaption",
        kind: FieldKind::Bool,
    },
    FieldParse {
        token: "BenchmarkTimer",
        kind: FieldKind::Int,
    },
    FieldParse {
        token: "CheckMemoryLeaks",
        kind: FieldKind::Bool,
    },
    FieldParse {
        token: "Wireframe",
        kind: FieldKind::Bool,
    },
    FieldParse {
        token: "StateMachineDebug",
        kind: FieldKind::Bool,
    },
    FieldParse {
        token: "UseCameraConstraints",
        kind: FieldKind::Bool,
    },
    FieldParse {
        token: "ShroudOn",
        kind: FieldKind::Bool,
    },
    FieldParse {
        token: "FogOfWarOn",
        kind: FieldKind::Bool,
    },
    FieldParse {
        token: "ShowCollisionExtents",
        kind: FieldKind::Bool,
    },
    FieldParse {
        token: "ShowAudioLocations",
        kind: FieldKind::Bool,
    },
    FieldParse {
        token: "DebugProjectileTileWidth",
        kind: FieldKind::Real,
    },
    FieldParse {
        token: "DebugProjectileTileDuration",
        kind: FieldKind::Int,
    },
    FieldParse {
        token: "DebugProjectileTileColor",
        kind: FieldKind::Rgb,
    },
    FieldParse {
        token: "DebugVisibilityTileCount",
        kind: FieldKind::Int,
    },
    FieldParse {
        token: "DebugVisibilityTileWidth",
        kind: FieldKind::Real,
    },
    FieldParse {
        token: "DebugVisibilityTileDuration",
        kind: FieldKind::Int,
    },
    FieldParse {
        token: "DebugVisibilityTileTargettableColor",
        kind: FieldKind::Rgb,
    },
    FieldParse {
        token: "DebugVisibilityTileDeshroudColor",
        kind: FieldKind::Rgb,
    },
    FieldParse {
        token: "DebugVisibilityTileGapColor",
        kind: FieldKind::Rgb,
    },
    FieldParse {
        token: "DebugThreatMapTileDuration",
        kind: FieldKind::Int,
    },
    FieldParse {
        token: "MaxDebugThreatMapValue",
        kind: FieldKind::UInt,
    },
    FieldParse {
        token: "DebugCashValueMapTileDuration",
        kind: FieldKind::Int,
    },
    FieldParse {
        token: "MaxDebugCashValueMapValue",
        kind: FieldKind::UInt,
    },
    FieldParse {
        token: "VTune",
        kind: FieldKind::Bool,
    },
    FieldParse {
        token: "SaveStats",
        kind: FieldKind::Bool,
    },
    FieldParse {
        token: "UseLocalMOTD",
        kind: FieldKind::Bool,
    },
    FieldParse {
        token: "BaseStatsDir",
        kind: FieldKind::Text,
    },
    FieldParse {
        token: "LocalMOTDPath",
        kind: FieldKind::Text,
    },
    FieldParse {
        token: "ExtraLogging",
        kind: FieldKind::Bool,
    },
];
