//! Primitive value conversion used by safe `FieldParse` dispatch.

use super::body_transition::parse_body_transition;
use super::{FieldKind, IniValue};

pub(super) fn parse_field(kind: FieldKind, values: &[String]) -> Result<IniValue, String> {
    match kind {
        FieldKind::Bool => {
            let value = one(values)?;
            let parsed = match value.to_ascii_lowercase().as_str() {
                "yes" => true,
                "no" => false,
                _ => return Err(format!("expected boolean, got {value}")),
            };
            Ok(IniValue::Boolean(parsed))
        }
        FieldKind::Int => {
            let value = parse_one(values)?
                .parse::<i64>()
                .map_err(|error| error.to_string())?;
            Ok(IniValue::Signed(value))
        }
        FieldKind::UInt => {
            let value = parse_one(values)?
                .parse::<u64>()
                .map_err(|error| error.to_string())?;
            Ok(IniValue::Unsigned(value))
        }
        FieldKind::UInt8 => {
            let value = parse_one(values)?
                .parse::<u8>()
                .map_err(|error| error.to_string())?;
            Ok(IniValue::Unsigned(u64::from(value)))
        }
        FieldKind::Real | FieldKind::Duration | FieldKind::Velocity | FieldKind::Acceleration => {
            let value = parse_one(values)?
                .parse::<f64>()
                .map_err(|error| error.to_string())?;
            Ok(IniValue::Real(value))
        }
        FieldKind::PositiveReal => {
            let value = parse_one(values)?
                .parse::<f64>()
                .map_err(|error| error.to_string())?;
            if value <= 0.0 {
                return Err("expected a value greater than zero".to_owned());
            }
            Ok(IniValue::Real(value))
        }
        FieldKind::Percent => {
            let token = parse_one(values)?;
            let token = token.strip_suffix('%').unwrap_or(token);
            Ok(IniValue::Real(
                token.parse::<f64>().map_err(|error| error.to_string())? / 100.0,
            ))
        }
        FieldKind::Angle => {
            let degrees = parse_one(values)?
                .parse::<f64>()
                .map_err(|error| error.to_string())?;
            Ok(IniValue::Real(degrees.to_radians()))
        }
        FieldKind::Text => Ok(IniValue::Text(parse_one(values)?.to_owned())),
        FieldKind::List => {
            if values.is_empty() {
                return Err("expected at least one list value".to_owned());
            }
            Ok(IniValue::List(values.to_vec()))
        }
        FieldKind::Rgb => {
            let color = parse_color(values, false)?;
            Ok(IniValue::Rgb([color[0], color[1], color[2]]))
        }
        FieldKind::Rgba => Ok(IniValue::Rgba(parse_color(values, true)?)),
        FieldKind::Coord2 => {
            let coordinate = parse_coordinate(values, 2)?;
            Ok(IniValue::Coord2([coordinate[0], coordinate[1]]))
        }
        FieldKind::Coord3 => Ok(IniValue::Coord3(parse_coordinate(values, 3)?)),
        FieldKind::Tokens => Ok(IniValue::Tokens(values.to_vec())),
        FieldKind::IndexList(names) => parse_index(values, names),
        FieldKind::Transition(target) => {
            parse_body_transition(values, target).map(IniValue::Transition)
        }
    }
}

/// Resolves one symbolic name to its position, case-insensitively (`INI::scanIndexList`).
fn parse_index(values: &[String], names: &[&str]) -> Result<IniValue, String> {
    let value = one(values)?;
    names
        .iter()
        .position(|candidate| candidate.eq_ignore_ascii_case(value))
        .map(IniValue::Index)
        .ok_or_else(|| format!("'{value}' is not a known name"))
}

fn one(values: &[String]) -> Result<&str, String> {
    if values.len() == 1 {
        Ok(&values[0])
    } else {
        Err(format!("expected one value, got {}", values.len()))
    }
}

fn parse_one(values: &[String]) -> Result<&str, String> {
    one(values)
}

fn parse_color(values: &[String], rgba: bool) -> Result<[u8; 4], String> {
    let required = 3;
    let maximum = if rgba { 4 } else { 3 };
    let mut result = [0_u8, 0, 0, 255];
    let mut supplied = [false; 4];
    let mut positional = 0_usize;

    for value in values {
        let (index, component) = if let Some((label, number)) = value.split_once(':') {
            let index = match label.to_ascii_uppercase().as_str() {
                "R" => 0,
                "G" => 1,
                "B" => 2,
                "A" if rgba => 3,
                _ => return Err(format!("unknown color component {label}")),
            };
            (index, number)
        } else {
            if positional >= maximum {
                return Err("too many color components".to_owned());
            }
            let index = positional;
            positional += 1;
            (index, value.as_str())
        };
        if supplied[index] {
            return Err("duplicate color component".to_owned());
        }
        result[index] = component.parse::<u8>().map_err(|error| error.to_string())?;
        supplied[index] = true;
    }

    if !(0..required).all(|index| supplied[index]) {
        return Err("red, green, and blue components are required".to_owned());
    }
    if !rgba && supplied[3] {
        return Err("alpha component is not valid for RGB color".to_owned());
    }
    Ok(result)
}

fn parse_coordinate(values: &[String], dimensions: usize) -> Result<[f64; 3], String> {
    let mut result = [0.0_f64; 3];
    let mut supplied = [false; 3];
    let mut positional = 0_usize;

    for value in values {
        let (index, number) = if let Some((label, number)) = value.split_once(':') {
            let index = match label.to_ascii_uppercase().as_str() {
                "X" => 0,
                "Y" => 1,
                "Z" if dimensions == 3 => 2,
                _ => return Err(format!("unknown coordinate component {label}")),
            };
            (index, number)
        } else {
            if positional >= dimensions {
                return Err("too many coordinate components".to_owned());
            }
            let index = positional;
            positional += 1;
            (index, value.as_str())
        };
        if supplied[index] {
            return Err("duplicate coordinate component".to_owned());
        }
        result[index] = number.parse::<f64>().map_err(|error| error.to_string())?;
        supplied[index] = true;
    }

    if !(0..dimensions).all(|index| supplied[index]) {
        return Err(format!("expected {dimensions} coordinate components"));
    }
    Ok(result)
}
