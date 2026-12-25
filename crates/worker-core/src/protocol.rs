//! Messages between the application and a worker: a fixed header, a JSON body
//! and an optional block of 16-bit PCM. Every size is bounded before anything
//! is allocated, and buffers are zeroised because they hold speech or text.

use crate::wiped;
use md_types::{
    AppError, MeaningOf, ModelPurpose, Prompt, Span, SpeakerTurn, SpeechSegment, TranscribeOptions,
};
use serde::{de::DeserializeOwned, Deserialize, Serialize};
use std::io::{self, Read, Write};
use std::path::PathBuf;
use zeroize::Zeroizing;

const MAGIC: [u8; 4] = *b"MDW1";
const HEADER: usize = 12;
pub const MAX_JSON: usize = 4 * 1024 * 1024;
/// 30 minutes of 16 kHz mono audio, 57.6 MB.
pub const MAX_PCM_SAMPLES: usize = 30 * 60 * md_types::SAMPLE_RATE as usize;
/// Bytes of text in one request. JSON may need six times as many, and no
/// context the workers open holds as much.
pub const MAX_TEXT: usize = MAX_JSON / 7;
/// Texts in one [`Task::Meanings`], which together hold at most [`MAX_TEXT`].
/// Their vectors take about 150 KB of JSON, and someone who asks a question
/// meanwhile waits for one such request only.
pub const MAX_MEANINGS: usize = 32;

/// At most so many bytes from the beginning of a text, ending with a letter.
pub fn beginning(text: &str, most: usize) -> &str {
    let mut end = most.min(text.len());
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    &text[..end]
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LoadSpec {
    pub runtime: String,
    pub purpose: ModelPurpose,
    /// The only folder below /Users or /Volumes the worker may read.
    pub dir: PathBuf,
    pub files: Vec<String>,
    pub options: serde_json::Value,
    pub gpu: bool,
}

/// A [`Prompt`] that is wiped on both sides once it has been used.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Writing {
    pub instructions: Zeroizing<String>,
    pub material: Zeroizing<String>,
    pub grammar: Option<String>,
    pub max_tokens: u32,
    /// Whether to send the text while it is written.
    #[serde(default)]
    pub live: bool,
}

impl Writing {
    pub fn new(prompt: &Prompt, live: bool) -> Self {
        Self {
            instructions: Zeroizing::new(prompt.instructions.clone()),
            material: Zeroizing::new(prompt.material.clone()),
            grammar: prompt.grammar.clone(),
            max_tokens: prompt.max_tokens,
            live,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum Task {
    Transcribe(TranscribeOptions),
    /// The sound that follows what was sent for the same line before.
    Listen {
        options: TranscribeOptions,
        new_line: bool,
    },
    /// Language codes to choose among; empty means all.
    DetectLanguage(Vec<String>),
    DetectSpeech,
    Diarize {
        expected_speakers: Option<u32>,
    },
    Embed,
    Write(Writing),
    CountTokens(Zeroizing<String>),
    /// At most [`MAX_MEANINGS`] texts.
    Meanings {
        texts: Vec<Zeroizing<String>>,
        of: MeaningOf,
    },
}

#[derive(Debug, Serialize, Deserialize)]
pub enum Request {
    /// Compiles the GPU code for later starts. Sent instead of `Load`.
    Warm,
    /// First message, exactly once.
    Load(LoadSpec),
    Run(Task),
    /// Stops the request with the same id. Has no reply of its own.
    Cancel,
}

#[derive(Debug, Serialize, Deserialize)]
pub enum Response {
    Warmed,
    Loaded {
        gpu: bool,
        /// Of a language model: what a prompt and its answer may have together.
        #[serde(default)]
        context_tokens: u32,
    },
    Segments(Vec<SpeechSegment>),
    /// The whole line so far, or None if the model cannot follow speech.
    Line(Option<String>),
    /// A code and its share of the probability of all candidates.
    Language(Option<(String, f32)>),
    Spans(Vec<Span>),
    Turns(Vec<SpeakerTurn>),
    Embedding(Option<Vec<f32>>),
    /// One for each text, in order.
    Meanings(Vec<Vec<f32>>),
    /// All of the text so far. More of it, or the reply, follows.
    Partial(Zeroizing<String>),
    Text(Zeroizing<String>),
    Tokens(u32),
    Failed(AppError),
}

#[derive(Debug, Serialize, Deserialize)]
pub struct Envelope<T> {
    pub id: u64,
    pub body: T,
    /// Highest physical footprint of the sender so far; 0 from the host.
    #[serde(default)]
    pub peak_bytes: u64,
}

pub struct Frame<T> {
    pub envelope: Envelope<T>,
    pub pcm: Zeroizing<Vec<i16>>,
}

/// Collects JSON in a buffer that never reallocates without being wiped.
struct WipedJson(Zeroizing<Vec<u8>>);

impl Write for WipedJson {
    fn write(&mut self, data: &[u8]) -> io::Result<usize> {
        if self.0.len() + data.len() > MAX_JSON {
            return Err(invalid("message too large"));
        }
        wiped::append(&mut self.0, data);
        Ok(data.len())
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

pub fn write_frame<T: Serialize>(
    out: &mut impl Write,
    envelope: &Envelope<T>,
    pcm: &[i16],
) -> io::Result<()> {
    if pcm.len() > MAX_PCM_SAMPLES {
        return Err(invalid("audio too long"));
    }
    let mut json = WipedJson(Zeroizing::new(Vec::with_capacity(4096)));
    serde_json::to_writer(&mut json, envelope).map_err(|_| invalid("message not encodable"))?;
    let mut header = [0u8; HEADER];
    header[..4].copy_from_slice(&MAGIC);
    header[4..8].copy_from_slice(&(json.0.len() as u32).to_le_bytes());
    header[8..].copy_from_slice(&(pcm.len() as u32).to_le_bytes());
    out.write_all(&header)?;
    out.write_all(&json.0)?;
    out.write_all(as_bytes(pcm))?;
    out.flush()
}

/// `Ok(None)` when the other side closed the pipe between messages.
pub fn read_frame<T: DeserializeOwned>(input: &mut impl Read) -> io::Result<Option<Frame<T>>> {
    let mut header = [0u8; HEADER];
    if input.read(&mut header[..1])? == 0 {
        return Ok(None);
    }
    input.read_exact(&mut header[1..])?;
    if header[..4] != MAGIC {
        return Err(invalid("bad message header"));
    }
    let json_len = u32::from_le_bytes(header[4..8].try_into().unwrap()) as usize;
    let samples = u32::from_le_bytes(header[8..].try_into().unwrap()) as usize;
    if json_len > MAX_JSON || samples > MAX_PCM_SAMPLES {
        return Err(invalid("message too large"));
    }
    let mut json = Zeroizing::new(vec![0u8; json_len]);
    input.read_exact(&mut json)?;
    let mut pcm = Zeroizing::new(vec![0i16; samples]);
    input.read_exact(as_bytes_mut(&mut pcm))?;
    // The parse error could quote the message, so it is dropped.
    let envelope = serde_json::from_slice(&json).map_err(|_| invalid("message not readable"))?;
    Ok(Some(Frame { envelope, pcm }))
}

fn invalid(what: &'static str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, what)
}

// Both ends are the same executable on the same machine, so native byte order
// is safe and avoids copying speech into another buffer.
fn as_bytes(samples: &[i16]) -> &[u8] {
    // SAFETY: any i16 is two valid bytes and u8 has no alignment requirement.
    unsafe { std::slice::from_raw_parts(samples.as_ptr().cast(), std::mem::size_of_val(samples)) }
}

fn as_bytes_mut(samples: &mut [i16]) -> &mut [u8] {
    let len = std::mem::size_of_val(samples);
    // SAFETY: as above, and every byte pattern is a valid i16.
    unsafe { std::slice::from_raw_parts_mut(samples.as_mut_ptr().cast(), len) }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn envelope(body: Request) -> Envelope<Request> {
        Envelope {
            id: 7,
            body,
            peak_bytes: 0,
        }
    }

    #[test]
    fn round_trips_message_and_audio() {
        let mut wire = Vec::new();
        let task = Task::Diarize {
            expected_speakers: Some(3),
        };
        write_frame(&mut wire, &envelope(Request::Run(task)), &[1, -2, i16::MIN]).unwrap();
        write_frame(&mut wire, &envelope(Request::Cancel), &[]).unwrap();
        let mut input = wire.as_slice();
        let first = read_frame::<Request>(&mut input).unwrap().unwrap();
        assert_eq!(first.envelope.id, 7);
        assert_eq!(*first.pcm, vec![1, -2, i16::MIN]);
        assert!(matches!(
            first.envelope.body,
            Request::Run(Task::Diarize {
                expected_speakers: Some(3)
            })
        ));
        let second = read_frame::<Request>(&mut input).unwrap().unwrap();
        assert!(matches!(second.envelope.body, Request::Cancel));
        assert!(read_frame::<Request>(&mut input).unwrap().is_none());
    }

    #[test]
    fn rejects_bad_truncated_and_oversized_frames() {
        assert!(read_frame::<Request>(&mut &b"hello from a native library"[..]).is_err());

        let mut wire = Vec::new();
        write_frame(&mut wire, &envelope(Request::Cancel), &[5; 100]).unwrap();
        assert!(read_frame::<Request>(&mut &wire[..wire.len() - 1]).is_err());

        let mut huge = MAGIC.to_vec();
        huge.extend(10u32.to_le_bytes());
        huge.extend(u32::MAX.to_le_bytes());
        assert!(read_frame::<Request>(&mut huge.as_slice()).is_err());

        let long = vec![0i16; MAX_PCM_SAMPLES + 1];
        assert!(write_frame(&mut Vec::new(), &envelope(Request::Cancel), &long).is_err());
    }

    #[test]
    fn the_longest_text_fits_whatever_it_holds() {
        let material = Zeroizing::new("\u{1}".repeat(MAX_TEXT));
        let request = envelope(Request::Run(Task::CountTokens(material)));
        let mut wire = Vec::new();
        write_frame(&mut wire, &request, &[]).unwrap();
        let back = read_frame::<Request>(&mut wire.as_slice()).unwrap();
        let Request::Run(Task::CountTokens(text)) = back.unwrap().envelope.body else {
            panic!("another message");
        };
        assert_eq!(text.len(), MAX_TEXT);
    }

    #[test]
    fn the_largest_answer_about_meanings_fits() {
        // As many digits as such a number can have.
        let vectors = vec![vec![-1.234_567_9e-10_f32; md_types::MEANING_SIZE]; MAX_MEANINGS];
        let reply = Envelope {
            id: 1,
            body: Response::Meanings(vectors.clone()),
            peak_bytes: 0,
        };
        let mut wire = Vec::new();
        write_frame(&mut wire, &reply, &[]).unwrap();
        let back = read_frame::<Response>(&mut wire.as_slice()).unwrap();
        let Response::Meanings(found) = back.unwrap().envelope.body else {
            panic!("another message");
        };
        assert_eq!(found, vectors);
    }

    #[test]
    fn a_beginning_ends_with_a_letter() {
        let cut = |most| beginning("aஅb", most);
        assert_eq!(
            [0, 1, 3, 4, 5, 9].map(cut),
            ["", "a", "a", "aஅ", "aஅb", "aஅb"]
        );
    }

    #[test]
    fn unreadable_message_error_does_not_quote_it() {
        let mut wire = MAGIC.to_vec();
        wire.extend(8u32.to_le_bytes());
        wire.extend(0u32.to_le_bytes());
        wire.extend(b"\"secret\"");
        let error = read_frame::<Request>(&mut wire.as_slice()).err().unwrap();
        assert!(!error.to_string().contains("secret"));
    }
}
