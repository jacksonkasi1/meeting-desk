//! Sample conversion and time arithmetic shared by capture and decoding.

use md_types::SAMPLE_RATE;

/// Full-scale float to 16-bit, saturating. A NaN becomes silence.
pub fn to_i16(sample: f32) -> i16 {
    // `as` saturates and maps NaN to 0.
    (sample * 32_768.0).round() as i16
}

/// Nominal duration of `frames` at the pipeline rate.
pub fn frames_to_us(frames: i64) -> i64 {
    frames * 1_000_000 / i64::from(SAMPLE_RATE)
}

/// Frames in `us` at the pipeline rate, rounded down.
pub fn us_to_frames(us: i64) -> i64 {
    us * i64::from(SAMPLE_RATE) / 1_000_000
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn conversion_saturates_and_round_trips() {
        assert_eq!(to_i16(1.0), i16::MAX);
        assert_eq!(to_i16(-1.0), i16::MIN);
        assert_eq!(to_i16(7.0), i16::MAX);
        assert_eq!(to_i16(f32::NAN), 0);
        for v in [-32_768i16, -1, 0, 1, 12_345, 32_767] {
            assert_eq!(to_i16(f32::from(v) / 32_768.0), v);
        }
    }
}
