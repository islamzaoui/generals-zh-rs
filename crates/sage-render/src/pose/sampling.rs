//! Channel sampling helpers for classic and compressed W3D animation data.

#![allow(
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    clippy::cast_sign_loss
)]

use glam::Quat;
use sage_w3d::{W3dBitChannel, W3dCompressedBitChannel, W3dCompressedChannel};

use super::types::PoseError;

pub(super) fn sample_classic_quaternion(
    values: &[Vec<f32>],
    first: u16,
    last: u16,
    frame: f32,
) -> Result<Quat, PoseError> {
    if values.is_empty() {
        return Ok(Quat::IDENTITY);
    }
    let sample = frame.clamp(f32::from(first), f32::from(last)) - f32::from(first);
    let low = (sample.floor() as usize).min(values.len() - 1);
    let high = (low + 1).min(values.len() - 1);
    sample_quaternion_values(values, low, high, sample.fract())
}

pub(super) fn sample_compressed_quaternion(
    channel: &W3dCompressedChannel,
    frame: f32,
    frame_count: u32,
) -> Result<Quat, PoseError> {
    if channel.values.is_empty() {
        return Ok(Quat::IDENTITY);
    }
    if !channel.time_codes.is_empty() {
        let upper = channel
            .time_codes
            .partition_point(|value| *value as f32 <= frame);
        let low = upper.saturating_sub(1).min(channel.values.len() - 1);
        let high = (low + 1).min(channel.values.len() - 1);
        if low == high || channel.binary_movement.get(low).copied().unwrap_or(false) {
            return sample_quaternion_values(&channel.values, low, low, 0.0);
        }
        let t0 = channel.time_codes[low] as f32;
        let t1 = channel.time_codes[high] as f32;
        let alpha = if t1 > t0 {
            ((frame - t0) / (t1 - t0)).clamp(0.0, 1.0)
        } else {
            0.0
        };
        return sample_quaternion_values(&channel.values, low, high, alpha);
    }
    let position = (frame.clamp(0.0, frame_count.saturating_sub(1) as f32)
        / frame_count.saturating_sub(1).max(1) as f32)
        * channel.values.len().saturating_sub(1) as f32;
    let low = position.floor() as usize;
    let high = (low + 1).min(channel.values.len() - 1);
    sample_quaternion_values(&channel.values, low, high, position.fract())
}

pub(super) fn sample_quaternion_values(
    values: &[Vec<f32>],
    low: usize,
    high: usize,
    alpha: f32,
) -> Result<Quat, PoseError> {
    let read = |index: usize| -> Result<Quat, PoseError> {
        let value = values.get(index).ok_or(PoseError::InvalidQuaternion)?;
        if value.len() < 4 || !value[..4].iter().all(|component| component.is_finite()) {
            return Err(PoseError::InvalidQuaternion);
        }
        let quaternion = Quat::from_xyzw(value[0], value[1], value[2], value[3]);
        if quaternion.length_squared() <= 1.0e-12 {
            return Err(PoseError::InvalidQuaternion);
        }
        Ok(quaternion.normalize())
    };
    let first = read(low)?;
    let second = read(high)?;
    Ok(first.slerp(second, alpha.clamp(0.0, 1.0)).normalize())
}

pub(super) fn sample_classic(values: &[Vec<f32>], first: u16, last: u16, frame: f32) -> Vec<f32> {
    if values.is_empty() {
        return Vec::new();
    }
    let clamped = frame.clamp(f32::from(first), f32::from(last));
    let sample = clamped - f32::from(first);
    let low = (sample.floor() as usize).min(values.len() - 1);
    let high = (low + 1).min(values.len() - 1);
    let alpha = sample.fract();
    values[low]
        .iter()
        .zip(&values[high])
        .map(|(a, b)| a + (b - a) * alpha)
        .collect()
}

pub(super) fn sample_compressed(
    channel: &W3dCompressedChannel,
    frame: f32,
    frame_count: u32,
) -> Vec<f32> {
    if channel.values.is_empty() {
        return Vec::new();
    }
    if !channel.time_codes.is_empty() {
        let time = frame.max(0.0);
        let upper = channel
            .time_codes
            .partition_point(|value| *value as f32 <= time);
        let low = upper.saturating_sub(1).min(channel.values.len() - 1);
        let high = (low + 1).min(channel.values.len() - 1);
        if low == high || channel.binary_movement.get(low).copied().unwrap_or(false) {
            return channel.values[low].clone();
        }
        let t0 = channel.time_codes[low] as f32;
        let t1 = channel.time_codes[high] as f32;
        let alpha = if t1 > t0 {
            ((time - t0) / (t1 - t0)).clamp(0.0, 1.0)
        } else {
            0.0
        };
        return channel.values[low]
            .iter()
            .zip(&channel.values[high])
            .map(|(a, b)| a + (b - a) * alpha)
            .collect();
    }
    let position = (frame.clamp(0.0, frame_count.saturating_sub(1) as f32)
        / frame_count.saturating_sub(1).max(1) as f32)
        * channel.values.len().saturating_sub(1) as f32;
    let low = position.floor() as usize;
    let high = (low + 1).min(channel.values.len() - 1);
    let alpha = position.fract();
    channel.values[low]
        .iter()
        .zip(&channel.values[high])
        .map(|(a, b)| a + (b - a) * alpha)
        .collect()
}

pub(super) fn sample_classic_visibility(channel: &W3dBitChannel, frame: f32) -> bool {
    if frame < f32::from(channel.first_frame) || frame > f32::from(channel.last_frame) {
        return channel.default_value;
    }
    channel
        .values
        .get((frame.floor() as u16 - channel.first_frame) as usize)
        .copied()
        .unwrap_or(channel.default_value)
}

pub(super) fn sample_compressed_visibility(channel: &W3dCompressedBitChannel, frame: f32) -> bool {
    if channel.time_codes.is_empty() {
        return channel.default_value;
    }
    let upper = channel
        .time_codes
        .partition_point(|value| *value as f32 <= frame);
    if upper == 0 {
        channel.default_value
    } else {
        channel
            .values
            .get(upper - 1)
            .copied()
            .unwrap_or(channel.default_value)
    }
}
