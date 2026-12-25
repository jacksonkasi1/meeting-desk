//! Speech in the form the connection carries it (Opus), by the Mac's own
//! encoder.

use md_types::*;
use objc2_audio_toolbox::{
    AudioConverterDispose, AudioConverterFillComplexBuffer, AudioConverterNew, AudioConverterRef,
};
use objc2_core_audio_types::{
    kAudioFormatFlagIsPacked, kAudioFormatFlagIsSignedInteger, kAudioFormatLinearPCM,
    kAudioFormatOpus, AudioBuffer, AudioBufferList, AudioStreamBasicDescription,
    AudioStreamPacketDescription,
};
use std::ffi::c_void;
use std::ptr::NonNull;

/// 20 ms, as every receiver expects it.
pub const FRAME: usize = SAMPLE_RATE as usize / 50;
/// The same 20 ms in the clock of the format, which is always 48 kHz.
pub const FRAME_TICKS: u64 = 960;
const LARGEST: usize = 1500;
/// Tells ourselves that there is no more sound for now. Any value but 0 works.
const WAITING: i32 = 1;

pub struct Encoder(AudioConverterRef);

// SAFETY: the converter is only used through `&mut self`, by one thread at a
// time, and is not tied to the thread that made it.
unsafe impl Send for Encoder {}

fn format(rate: u32) -> AudioStreamBasicDescription {
    AudioStreamBasicDescription {
        mSampleRate: rate.into(),
        mFormatID: kAudioFormatLinearPCM,
        mFormatFlags: kAudioFormatFlagIsSignedInteger | kAudioFormatFlagIsPacked,
        mBytesPerPacket: 2,
        mFramesPerPacket: 1,
        mBytesPerFrame: 2,
        mChannelsPerFrame: 1,
        mBitsPerChannel: 16,
        mReserved: 0,
    }
}

fn opus() -> AudioStreamBasicDescription {
    AudioStreamBasicDescription {
        mFormatID: kAudioFormatOpus,
        mFormatFlags: 0,
        mBytesPerPacket: 0,
        mFramesPerPacket: FRAME_TICKS as u32,
        mBytesPerFrame: 0,
        mBitsPerChannel: 0,
        ..format(48_000)
    }
}

/// What the converter may read during one call.
struct Input<'a> {
    pcm: &'a [i16],
    given: bool,
}

unsafe extern "C-unwind" fn read(
    _: AudioConverterRef,
    packets: NonNull<u32>,
    data: NonNull<AudioBufferList>,
    _: *mut *mut AudioStreamPacketDescription,
    input: *mut c_void,
) -> i32 {
    // SAFETY: `input` is the `Input` of the running call, and the converter
    // passes valid places for its answer. It only reads the sound.
    unsafe {
        let input = &mut *input.cast::<Input>();
        if std::mem::replace(&mut input.given, true) {
            *packets.as_ptr() = 0;
            return WAITING;
        }
        let buffer = &mut (*data.as_ptr()).mBuffers[0];
        buffer.mNumberChannels = 1;
        buffer.mData = input.pcm.as_ptr().cast_mut().cast();
        buffer.mDataByteSize = std::mem::size_of_val(input.pcm) as u32;
        *packets.as_ptr() = input.pcm.len() as u32;
    }
    0
}

impl Encoder {
    pub fn new() -> Result<Self> {
        let (from, to) = (format(SAMPLE_RATE), opus());
        let mut converter: AudioConverterRef = std::ptr::null_mut();
        // SAFETY: all three places are valid for the length of the call.
        let status = unsafe {
            AudioConverterNew(
                NonNull::from(&from),
                NonNull::from(&to),
                NonNull::from(&mut converter),
            )
        };
        if status != 0 || converter.is_null() {
            return Err(AppError::internal("The sound could not be prepared."));
        }
        Ok(Self(converter))
    }

    /// None while the encoder still collects its first sound.
    pub fn encode(&mut self, pcm: &[i16; FRAME]) -> Result<Option<Vec<u8>>> {
        let mut input = Input { pcm, given: false };
        let mut packet = vec![0u8; LARGEST];
        let mut list = AudioBufferList {
            mNumberBuffers: 1,
            mBuffers: [AudioBuffer {
                mNumberChannels: 1,
                mDataByteSize: LARGEST as u32,
                mData: packet.as_mut_ptr().cast(),
            }],
        };
        let mut packets = 1u32;
        let mut about = AudioStreamPacketDescription {
            mStartOffset: 0,
            mVariableFramesInPacket: 0,
            mDataByteSize: 0,
        };
        // SAFETY: the converter is alive, `input` and `packet` outlive the
        // call, and `read` treats `input` as what it is.
        let status = unsafe {
            AudioConverterFillComplexBuffer(
                self.0,
                Some(read),
                (&raw mut input).cast(),
                NonNull::from(&mut packets),
                NonNull::from(&mut list),
                &mut about,
            )
        };
        if status != 0 && status != WAITING {
            return Err(AppError::internal("The sound could not be prepared."));
        }
        packet.truncate(about.mDataByteSize as usize);
        Ok((packets == 1 && !packet.is_empty()).then_some(packet))
    }
}

impl Drop for Encoder {
    fn drop(&mut self) {
        // SAFETY: made by `new` and disposed of only here.
        unsafe { AudioConverterDispose(self.0) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_20_ms_become_one_small_packet() {
        let mut encoder = Encoder::new().unwrap();
        let mut sizes = vec![];
        for frame in 0..100 {
            let tone = std::array::from_fn(|i| {
                let t = (frame * FRAME + i) as f32 / SAMPLE_RATE as f32;
                ((t * 440.0 * std::f32::consts::TAU).sin() * 8000.0) as i16
            });
            if let Some(packet) = encoder.encode(&tone).unwrap() {
                // Mono, one frame of 20 ms: configurations ending in 3 (SILK)
                // or in 3 of the later groups (hybrid, CELT).
                assert_eq!(packet[0] & 0b11, 0, "one frame in a packet");
                sizes.push(packet.len());
            }
        }
        assert!((95..=100).contains(&sizes.len()), "{}", sizes.len());
        assert!(sizes.iter().all(|s| *s < 600), "{sizes:?}");
    }
}
