use std::collections::BTreeMap;

use crate::RenderError;
use crate::mesh::vertex::MapperConfig;

pub(super) fn parse_mapper_arguments(arguments: Option<&str>) -> BTreeMap<String, f32> {
    let mut parsed = BTreeMap::new();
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

#[allow(clippy::too_many_lines)]
pub(super) fn mapper_config(
    material: Option<&sage_w3d::W3dVertexMaterial>,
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
        // CLASSIC_ENVIRONMENT, ENVIRONMENT, AXIAL, ANIMATING_1D, the obsolete
        // SILHOUETTE mapper, and SCALE have no numeric arguments in WW3D2.
        // World-space environment mappers default to the Z axis and accept Axis=X/Y/Z.
        14 | 15 => {
            extra[2] = mapper_axis(arguments);
        }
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
