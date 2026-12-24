//! Whisper through the C interface. The Rust crate does not pass on how sure
//! the model is of a text, and without that, invented sentences and wrong
//! languages look like any other result.

use md_types::{AppError, ErrorCode, Result};
use md_worker_core::{cancelled, hints};
use std::ffi::{c_char, c_void, CStr, CString};
use std::mem::zeroed;
use std::path::Path;
use std::ptr::{from_ref, null, null_mut};
use transcribe_cpp_sys as sys;

use crate::engine::unusable;

/// One way of reading a stretch of sound.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Reading {
    /// Set when the model recognised the language itself.
    pub language: Option<String>,
    pub rows: Vec<Row>,
    /// Mean log probability of the text: 0 is certain, below -1 is a guess.
    pub sure: f32,
    pub no_speech: f32,
    /// How well the text compresses. Above 2.4 it repeats itself.
    pub repetition: f32,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Row {
    pub start_ms: i64,
    pub end_ms: i64,
    pub text: String,
}

pub struct Session {
    model: *mut sys::transcribe_model,
    session: *mut sys::transcribe_session,
}

unsafe extern "C" fn stop(_: *mut c_void) -> bool {
    cancelled()
}

impl Session {
    pub fn open(path: &Path, gpu: bool) -> Result<Self> {
        let path = path.to_str().and_then(|p| CString::new(p).ok());
        let path = path.ok_or_else(unusable)?;
        let mut opened = Self {
            model: null_mut(),
            session: null_mut(),
        };
        // SAFETY: every struct is initialised by the library before use, and
        // the results are owned by `opened`, which frees them.
        unsafe {
            let mut load: sys::transcribe_model_load_params = zeroed();
            sys::transcribe_model_load_params_init(&mut load);
            if !gpu {
                load.backend = sys::transcribe_backend_request::TRANSCRIBE_BACKEND_CPU;
            }
            let status = sys::transcribe_model_load_file(path.as_ptr(), &load, &mut opened.model);
            if status != sys::transcribe_status::TRANSCRIBE_OK || opened.model.is_null() {
                return Err(unusable());
            }
            let mut options: sys::transcribe_session_params = zeroed();
            sys::transcribe_session_params_init(&mut options);
            let status = sys::transcribe_session_init(opened.model, &options, &mut opened.session);
            if status != sys::transcribe_status::TRANSCRIBE_OK || opened.session.is_null() {
                return Err(unusable());
            }
            sys::transcribe_set_abort_callback(opened.session, Some(stop), null_mut());
        }
        Ok(opened)
    }

    pub fn gpu(&self) -> bool {
        // SAFETY: the model lives as long as self.
        let name = unsafe { text(sys::transcribe_model_backend(self.model)) };
        !name.to_lowercase().contains("cpu")
    }

    /// Reads at most 30 s, in one language or in the one it recognises.
    pub fn read(
        &mut self,
        samples: &[f32],
        language: Option<&str>,
        hints: &[String],
    ) -> Result<Reading> {
        if cancelled() {
            return Err(AppError::cancelled());
        }
        let language = language.and_then(|l| CString::new(l).ok());
        let hints = hints::usable(hints).into_iter().map(CString::new);
        let hints: Vec<CString> = hints.filter_map(|h| h.ok()).collect();
        let terms: Vec<*const c_char> = hints.iter().map(|h| h.as_ptr()).collect();
        let length = i32::try_from(samples.len()).map_err(|_| failed())?;
        // SAFETY: the structs are initialised by the library and, like the
        // strings and samples, outlive the call that reads them.
        let status = unsafe {
            let mut whisper: sys::transcribe_whisper_run_ext = zeroed();
            sys::transcribe_whisper_run_ext_init(&mut whisper);
            // The same sound gives the same text every time.
            whisper.seed = 1;
            let mut run: sys::transcribe_run_params = zeroed();
            sys::transcribe_run_params_init(&mut run);
            run.timestamps = sys::transcribe_timestamp_kind::TRANSCRIBE_TIMESTAMPS_SEGMENT;
            run.language = language.as_ref().map_or(null(), |l| l.as_ptr());
            if !terms.is_empty() {
                run.vocabulary = terms.as_ptr();
                run.n_vocabulary = terms.len() as i32;
            }
            run.family = from_ref(&whisper).cast();
            sys::transcribe_run(self.session, samples.as_ptr(), length, &run)
        };
        use sys::transcribe_status as S;
        match status {
            // What came before a loop or the length limit is still right.
            S::TRANSCRIBE_OK
            | S::TRANSCRIBE_ERR_OUTPUT_TRUNCATED
            | S::TRANSCRIBE_ERR_OUTPUT_REPETITION => Ok(self.result()),
            S::TRANSCRIBE_ERR_INPUT_TOO_SHORT => Ok(Reading::default()),
            _ if cancelled() => Err(AppError::cancelled()),
            S::TRANSCRIBE_ERR_OOM => Err(AppError::new(
                ErrorCode::InsufficientMemory,
                "There is not enough memory for this model",
            )
            .with_action("Close other apps, or choose a smaller model")),
            _ => Err(failed()),
        }
    }

    fn result(&self) -> Reading {
        // SAFETY: only reads what the last run left in the session, and copies
        // every string before the next run replaces it.
        unsafe {
            let rows = (0..sys::transcribe_n_segments(self.session)).map(|i| {
                let mut row: sys::transcribe_segment = zeroed();
                sys::transcribe_segment_init(&mut row);
                sys::transcribe_get_segment(self.session, i, &mut row);
                Row {
                    start_ms: row.t0_ms,
                    end_ms: row.t1_ms,
                    text: text(row.text),
                }
            });
            let mut chunk: sys::transcribe_whisper_chunk_trace = zeroed();
            sys::transcribe_whisper_chunk_trace_init(&mut chunk);
            sys::transcribe_get_whisper_chunk_trace(self.session, 0, &mut chunk);
            Reading {
                language: Some(text(sys::transcribe_detected_language(self.session)))
                    .filter(|l| !l.is_empty()),
                rows: rows.filter(|r| !r.text.trim().is_empty()).collect(),
                sure: chunk.avg_logprob,
                no_speech: chunk.no_speech_prob,
                repetition: chunk.compression_ratio,
            }
        }
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        // SAFETY: both accept null, and nothing uses them afterwards.
        unsafe {
            sys::transcribe_session_free(self.session);
            sys::transcribe_model_free(self.model);
        }
    }
}

/// # Safety
/// `raw` is null or a string that ends with a zero byte.
unsafe fn text(raw: *const c_char) -> String {
    if raw.is_null() {
        return String::new();
    }
    CStr::from_ptr(raw).to_string_lossy().into_owned()
}

fn failed() -> AppError {
    AppError::internal("The speech model could not transcribe this part")
        .with_action("Try again, or choose another model")
}
