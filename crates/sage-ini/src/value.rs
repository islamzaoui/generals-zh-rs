//! Token conversion helpers matching the upstream `INI::scan*` family.
//!
//! Ported from: `Core/GameEngine/Source/Common/INI/INI.cpp` (`INI::scanBool`,
//! `INI::scanInt`, `INI::scanReal`, `INI::scanPercentToReal`, `INI::parseAngleReal`,
//! `INI::parseDurationUnsignedInt`, `INI::parseAsciiString`, `INI::parseIndexList`).

/// Fixed simulation tick rate used to convert `Duration` fields to logic frames
/// (`LOGICFRAMES_PER_SECOND`). `game-logic` re-exports this constant.
pub const LOGIC_FRAMES_PER_SECOND: u32 = 30;

/// One symbolic value that an INI field can name.
///
/// Implementors declare their upstream spelling table; [`parse_symbol`] resolves tokens through it.
pub trait IniEnum: Copy + PartialEq + Default + 'static {
    /// Symbol kind reported in [`FieldError::UnknownName`].
    const KIND: &'static str;

    /// Name/value pairs, in upstream declaration order.
    const NAMES: &'static [(&'static str, Self)];

    /// Resolves a name case-insensitively.
    #[must_use]
    fn from_name(name: &str) -> Option<Self> {
        Self::NAMES
            .iter()
            .find(|(candidate, _)| candidate.eq_ignore_ascii_case(name))
            .map(|(_, value)| *value)
    }

    /// Returns the canonical name of this value, or an empty string when it has none.
    #[must_use]
    fn name(self) -> &'static str {
        Self::NAMES
            .iter()
            .find(|(_, value)| *value == self)
            .map_or("", |(name, _)| *name)
    }
}

/// Failure of one field value conversion.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum FieldError {
    /// A scalar field received zero or several tokens.
    #[error("expected exactly one value, got {0}")]
    Arity(usize),
    /// The token was not a boolean.
    #[error("expected Yes or No, got '{0}'")]
    Boolean(String),
    /// The token was not an integer.
    #[error("expected an integer, got '{0}'")]
    Integer(String),
    /// The token was not a real number.
    #[error("expected a number, got '{0}'")]
    Real(String),
    /// The token was a number outside the field's declared interval.
    #[error("value {value} is outside the {min}..={max} range")]
    Range {
        /// Parsed value.
        value: f64,
        /// Inclusive lower bound.
        min: f64,
        /// Inclusive upper bound.
        max: f64,
    },
    /// A percentage token did not end in `%`.
    #[error("expected a percentage such as 50%, got '{0}'")]
    Percent(String),
    /// A symbolic token did not match any registered name.
    #[error("'{name}' is not a known {kind} name")]
    UnknownName {
        /// Token as written in the INI file.
        name: String,
        /// Symbol kind that was being resolved.
        kind: &'static str,
    },
    /// A coordinate field did not have the expected component count.
    #[error("expected {expected} coordinate components, got '{value}'")]
    Coordinate {
        /// Text as written in the INI file.
        value: String,
        /// Required component count.
        expected: usize,
    },
    /// A color field was malformed or out of the 0-255 range.
    #[error("invalid color: '{0}'")]
    Color(String),
    /// A field is well-formed but breaks a rule of its block, such as an image listed before the
    /// frame count it depends on.
    #[error("{0}")]
    Invalid(String),
}

impl FieldError {
    fn unknown_name<T: IniEnum>(name: &str) -> Self {
        Self::UnknownName {
            name: name.to_owned(),
            kind: T::KIND,
        }
    }
}

/// Returns the single token of a scalar field.
///
/// # Errors
///
/// Returns [`FieldError::Arity`] when the field does not carry exactly one token.
pub fn single(values: &[String]) -> Result<&str, FieldError> {
    match values {
        [value] => Ok(value),
        other => Err(FieldError::Arity(other.len())),
    }
}

/// Parses a boolean, matching `INI::scanBool` (`Yes`/`No`, plus the `True`/`False` and
/// `1`/`0` spellings the shipped data uses).
///
/// # Errors
///
/// Returns [`FieldError::Boolean`] for any other token, or [`FieldError::Arity`] for several.
pub fn parse_bool(values: &[String]) -> Result<bool, FieldError> {
    let value = single(values)?;
    match value.to_ascii_lowercase().as_str() {
        "yes" | "true" | "1" => Ok(true),
        "no" | "false" | "0" => Ok(false),
        _ => Err(FieldError::Boolean(value.to_owned())),
    }
}

/// Parses a signed 32-bit integer, matching `INI::scanInt`.
///
/// # Errors
///
/// Returns [`FieldError::Integer`] for a non-numeric or out-of-range token.
pub fn parse_int(values: &[String]) -> Result<i32, FieldError> {
    let value = single(values)?;
    value
        .parse::<i32>()
        .map_err(|_| FieldError::Integer(value.to_owned()))
}

/// Parses an unsigned 32-bit integer.
///
/// # Errors
///
/// Returns [`FieldError::Integer`] for a non-numeric or out-of-range token.
pub fn parse_uint(values: &[String]) -> Result<u32, FieldError> {
    let value = single(values)?;
    value
        .parse::<u32>()
        .map_err(|_| FieldError::Integer(value.to_owned()))
}

/// Parses a signed integer and clamps it into the inclusive `min..=max` interval.
///
/// # Errors
///
/// Returns [`FieldError::Integer`] for a non-numeric token.
pub fn parse_int_range(values: &[String], min: i32, max: i32) -> Result<i32, FieldError> {
    Ok(parse_int(values)?.clamp(min, max))
}

/// Parses an unsigned integer and clamps it into the inclusive `min..=max` interval.
///
/// # Errors
///
/// Returns [`FieldError::Integer`] for a non-numeric token.
pub fn parse_uint_range(values: &[String], min: u32, max: u32) -> Result<u32, FieldError> {
    Ok(parse_uint(values)?.clamp(min, max))
}

/// Parses a real, matching `INI::scanReal`.
///
/// # Errors
///
/// Returns [`FieldError::Real`] for a non-numeric token.
pub fn parse_real(values: &[String]) -> Result<f32, FieldError> {
    let value = single(values)?;
    value
        .parse::<f32>()
        .map_err(|_| FieldError::Real(value.to_owned()))
}

/// Parses a real and clamps it into the inclusive `min..=max` interval.
///
/// # Errors
///
/// Returns [`FieldError::Real`] for a non-numeric token.
pub fn parse_real_range(values: &[String], min: f32, max: f32) -> Result<f32, FieldError> {
    Ok(parse_real(values)?.clamp(min, max))
}

/// Parses a percentage (`INI::scanPercentToReal`): the token must end in `%` and the result is the
/// fraction in `0.0..=1.0` for in-range input.
///
/// # Errors
///
/// Returns [`FieldError::Percent`] without a trailing `%` and [`FieldError::Real`] for a
/// non-numeric value.
pub fn parse_percent(values: &[String]) -> Result<f32, FieldError> {
    let value = single(values)?;
    let number = value
        .strip_suffix('%')
        .ok_or_else(|| FieldError::Percent(value.to_owned()))?;
    number
        .parse::<f32>()
        .map(|percent| percent / 100.0)
        .map_err(|_| FieldError::Real(value.to_owned()))
}

/// Parses a percentage and clamps the resulting fraction into `min..=max`.
///
/// # Errors
///
/// See [`parse_percent`].
pub fn parse_percent_range(values: &[String], min: f32, max: f32) -> Result<f32, FieldError> {
    Ok(parse_percent(values)?.clamp(min, max))
}

/// Parses an angle in degrees into radians, matching `INI::parseAngleReal`.
///
/// # Errors
///
/// Returns [`FieldError::Real`] for a non-numeric token.
pub fn parse_angle(values: &[String]) -> Result<f32, FieldError> {
    Ok(degrees_to_radians(parse_real(values)?))
}

/// Converts degrees to radians with the same linear scale the engine uses.
#[must_use]
pub fn degrees_to_radians(degrees: f32) -> f32 {
    degrees * (std::f32::consts::PI / 180.0)
}

/// Parses a duration in milliseconds into logic frames, matching
/// `INI::parseDurationUnsignedInt` (`ConvertDurationToFrames`).
///
/// # Errors
///
/// Returns [`FieldError::Integer`] for a non-numeric token.
pub fn parse_duration_frames(values: &[String]) -> Result<u32, FieldError> {
    let milliseconds = parse_uint(values)?;
    Ok(milliseconds * LOGIC_FRAMES_PER_SECOND / 1000)
}

/// Parses exactly two reals, the shape upstream uses for paired X/Y companion rows.
///
/// # Errors
///
/// Returns [`FieldError::Arity`] unless two values are present and [`FieldError::Real`] for a
/// non-numeric value.
pub fn parse_reference_pair(values: &[String]) -> Result<(f32, f32), FieldError> {
    match values {
        [first, second] => Ok((
            parse_real(std::slice::from_ref(first))?,
            parse_real(std::slice::from_ref(second))?,
        )),
        other => Err(FieldError::Arity(other.len())),
    }
}

/// Parses a list of durations in milliseconds into logic frames.
///
/// Upstream `WeaponTemplate::parseShotDelay` reads one duration per barrel, so an empty list is
/// rejected rather than treated as a zero-length interval.
///
/// # Errors
///
/// Returns [`FieldError::Arity`] for an empty list and [`FieldError::Integer`] for a non-numeric
/// entry.
pub fn parse_duration_list(values: &[String]) -> Result<Vec<u32>, FieldError> {
    if values.is_empty() {
        return Err(FieldError::Arity(0));
    }
    values
        .iter()
        .map(|value| parse_duration_frames(std::slice::from_ref(value)))
        .collect()
}

/// Parses an ASCII string, matching `INI::parseAsciiString`.
///
/// # Errors
///
/// Returns [`FieldError::Arity`] when the field does not carry exactly one token.
pub fn parse_text(values: &[String]) -> Result<String, FieldError> {
    // Upstream ASCII-string rows consume the rest of the line, so multi-token values such as
    // `UnicodeFontName = Arial Unicode MS` keep their spaces.
    Ok(values.join(" "))
}

/// Parses an optionally-present ASCII string; `None` and the empty token both mean "absent".
///
/// # Errors
///
/// Returns [`FieldError::Arity`] when the field does not carry exactly one token.
pub fn parse_optional_text(values: &[String]) -> Result<Option<String>, FieldError> {
    let value = single(values)?;
    if value.is_empty() || value.eq_ignore_ascii_case("none") {
        Ok(None)
    } else {
        Ok(Some(value.to_owned()))
    }
}

/// Parses a `parseNameKeyList`/`parseBitString`-style list of symbolic names.
///
/// # Errors
///
/// Returns [`FieldError::Arity`] when the field carries no tokens.
pub fn parse_names(values: &[String]) -> Result<Vec<String>, FieldError> {
    if values.is_empty() {
        return Err(FieldError::Arity(0));
    }
    Ok(values.to_vec())
}

/// Resolves one symbolic name through an [`IniEnum`].
///
/// # Errors
///
/// Returns [`FieldError::UnknownName`] when the name is not registered for the enum.
pub fn parse_symbol<T: IniEnum>(values: &[String]) -> Result<T, FieldError> {
    let value = single(values)?;
    T::from_name(value).ok_or_else(|| FieldError::unknown_name::<T>(value))
}

/// Resolves a multi-word symbolic name, such as `2 Speakers`, through an [`IniEnum`].
///
/// The tokens are rejoined with single spaces, as upstream `INI::getNextToken` callers that expect
/// a phrase do.
///
/// # Errors
///
/// Returns [`FieldError::UnknownName`] when the phrase is not registered for the enum.
pub fn parse_phrase_symbol<T: IniEnum>(values: &[String]) -> Result<T, FieldError> {
    if values.is_empty() {
        return Err(FieldError::Arity(0));
    }
    let phrase = values.join(" ");
    T::from_name(&phrase).ok_or_else(|| FieldError::unknown_name::<T>(&phrase))
}

/// Parses an `ICoord2D` field written as `X:n Y:n` or as two positional integers.
///
/// # Errors
///
/// Returns [`FieldError::Coordinate`] when the token count is wrong and
/// [`FieldError::Integer`] for a non-numeric component.
pub fn parse_icoord2(values: &[String]) -> Result<[i32; 2], FieldError> {
    let parts = coordinate_parts(values, 2)?;
    let x = parts[0]
        .parse::<i32>()
        .map_err(|_| FieldError::Integer(parts[0].to_owned()))?;
    let y = parts[1]
        .parse::<i32>()
        .map_err(|_| FieldError::Integer(parts[1].to_owned()))?;
    Ok([x, y])
}

/// Parses an upstream one-or-two value pair: a single token sets both slots.
///
/// # Errors
///
/// Returns [`FieldError::Real`] for a non-numeric token and [`FieldError::Arity`] for more than
/// two tokens.
pub fn parse_real_pair(values: &[String]) -> Result<[f32; 2], FieldError> {
    match values {
        [only] => {
            let value = parse_real(std::slice::from_ref(only))?;
            Ok([value, value])
        }
        [first, second] => Ok([
            parse_real(std::slice::from_ref(first))?,
            parse_real(std::slice::from_ref(second))?,
        ]),
        other => Err(FieldError::Arity(other.len())),
    }
}

/// Parses a `Coord3D` field written as `X:n Y:n Z:n` or as three positional reals.
///
/// # Errors
///
/// Returns [`FieldError::Coordinate`] when the token count is wrong and
/// [`FieldError::Real`] for a non-numeric component.
pub fn parse_coord3(values: &[String]) -> Result<[f32; 3], FieldError> {
    let parts = coordinate_parts(values, 3)?;
    let mut result = [0.0_f32; 3];
    for (index, part) in parts.iter().enumerate() {
        result[index] = part
            .parse::<f32>()
            .map_err(|_| FieldError::Real((*part).to_owned()))?;
    }
    Ok(result)
}

/// Parses an `RGBAColorInt` field written as `R:n G:n B:n A:n` (alpha optional, default 255).
///
/// # Errors
///
/// Returns [`FieldError::Color`] for an unknown component label, a missing component, or a value
/// outside the 0-255 range.
pub fn parse_rgba(values: &[String]) -> Result<[u8; 4], FieldError> {
    let mut result = [0_u8, 0, 0, 255];
    let mut seen = [false; 4];
    let mut positional = 0_usize;
    for value in values {
        let (index, number) = if let Some((label, number)) = value.split_once(':') {
            let index = match label.to_ascii_uppercase().as_str() {
                "R" => 0,
                "G" => 1,
                "B" => 2,
                "A" => 3,
                _ => return Err(FieldError::Color(value.clone())),
            };
            (index, number)
        } else {
            if positional >= 4 {
                return Err(FieldError::Color(value.clone()));
            }
            let index = positional;
            positional += 1;
            (index, value.as_str())
        };
        if seen[index] {
            return Err(FieldError::Color(value.clone()));
        }
        result[index] = number
            .parse::<u8>()
            .map_err(|_| FieldError::Color(value.clone()))?;
        seen[index] = true;
    }
    if !(0..3).all(|index| seen[index]) {
        return Err(FieldError::Color(values.join(" ")));
    }
    Ok(result)
}

fn coordinate_parts(values: &[String], expected: usize) -> Result<Vec<&str>, FieldError> {
    let labelled: Vec<&str> = values
        .iter()
        .filter_map(|value| value.split_once(':').map(|(_, number)| number))
        .collect();
    if !labelled.is_empty() {
        if labelled.len() != expected {
            return Err(FieldError::Coordinate {
                value: values.join(" "),
                expected,
            });
        }
        return Ok(labelled);
    }
    if values.len() != expected {
        return Err(FieldError::Coordinate {
            value: values.join(" "),
            expected,
        });
    }
    Ok(values.iter().map(String::as_str).collect())
}
