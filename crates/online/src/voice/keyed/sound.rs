//! Sound as a WAV file, in memory only.

use zeroize::Zeroizing;

const RATE: u32 = 16_000;
/// Services refuse sound that is shorter than a moment, so quiet is added.
const SHORTEST: usize = RATE as usize / 2;
/// The last bits flicker in the silence of some devices.
const QUIET: u16 = 8;

pub fn is_silent(pcm: &[i16]) -> bool {
    pcm.iter().all(|s| s.unsigned_abs() < QUIET)
}

pub fn length_ms(pcm: &[i16]) -> i64 {
    pcm.len() as i64 * 1000 / i64::from(RATE)
}

/// 16 kHz mono, 16 bits. Wiped from memory after use.
pub fn wav(pcm: &[i16]) -> Zeroizing<Vec<u8>> {
    let samples = pcm.len().max(SHORTEST);
    let bytes = samples as u32 * 2;
    // The full size at once, so that no smaller copy is left behind.
    let mut out = Zeroizing::new(Vec::with_capacity(44 + bytes as usize));
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + bytes).to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&RATE.to_le_bytes());
    out.extend_from_slice(&(RATE * 2).to_le_bytes());
    out.extend_from_slice(&2u16.to_le_bytes());
    out.extend_from_slice(&16u16.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&bytes.to_le_bytes());
    for sample in pcm {
        out.extend_from_slice(&sample.to_le_bytes());
    }
    out.resize(44 + bytes as usize, 0);
    out
}
