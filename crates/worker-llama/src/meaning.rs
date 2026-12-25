//! Turns texts into vectors that are close when their meanings are.

use crate::chat::{plain, Tokens};
use crate::context::fast_cores;
use crate::engine::{open, out_of_memory, unusable};
use llama_cpp_2::context::params::{LlamaContextParams, LlamaPoolingType};
use llama_cpp_2::context::LlamaContext;
use llama_cpp_2::llama_batch::LlamaBatch;
use llama_cpp_2::model::LlamaModel;
use llama_cpp_2::token::LlamaToken;
use llama_cpp_2::DecodeError;
use md_types::{AppError, ErrorCode, MeaningOf, ModelPurpose, Result, MEANING_SIZE};
use md_worker_core::protocol::{beginning, LoadSpec, Response, Task};
use md_worker_core::{cancelled, Engine};
use std::num::NonZeroU32;
use zeroize::Zeroizing;

/// Tokens read of one text, about 600 words of English. The model could take
/// twice as many, but llama.cpp sets aside 1 MB for each, for a probability of
/// every word it knows, although none is asked for here.
const LONGEST: u32 = 1024;

/// More than a token stands for on average in any language.
const MOST_BYTES: usize = 32;

struct Searcher {
    model: &'static LlamaModel,
    context: LlamaContext<'static>,
    /// Tokens a text may have, its form included.
    room: usize,
    gpu: bool,
    file_bytes: u64,
}

pub fn load(spec: &LoadSpec) -> Result<Box<dyn Engine>> {
    let opened = open(spec, ModelPurpose::Search)?;
    let model = opened.model;
    if model.n_embd_out() < MEANING_SIZE as i32 {
        return Err(unusable());
    }
    let room = model.n_ctx_train().min(LONGEST);
    let mut params = LlamaContextParams::default()
        .with_n_ctx(NonZeroU32::new(room))
        // Each token is read together with all others, so a text cannot be
        // divided into steps.
        .with_n_batch(room)
        .with_n_ubatch(room)
        .with_embeddings(true)
        .with_pooling_type(pooling(model))
        .with_offload_kqv(opened.gpu)
        .with_op_offload(opened.gpu)
        .with_no_perf(true);
    if !opened.gpu {
        let threads = fast_cores();
        params = params.with_n_threads(threads).with_n_threads_batch(threads);
    }
    let context = model.new_context(&opened.backend, params);
    let context = context.map_err(|_| out_of_memory())?;
    // Dropping it would shut the library down.
    std::mem::forget(opened.backend);
    Ok(Box::new(Searcher {
        model,
        context,
        room: room as usize,
        gpu: opened.gpu,
        file_bytes: opened.file_bytes,
    }))
}

/// How the numbers of all tokens become those of the text: as the file says,
/// or else their mean.
fn pooling(model: &LlamaModel) -> LlamaPoolingType {
    let family = model.meta_val_str("general.architecture");
    let own = family.and_then(|f| model.meta_val_str(&format!("{f}.pooling_type")));
    match own.ok().and_then(|p| p.parse::<i32>().ok()).map(Into::into) {
        Some(kind @ (LlamaPoolingType::Cls | LlamaPoolingType::Last)) => kind,
        _ => LlamaPoolingType::Mean,
    }
}

impl Engine for Searcher {
    fn run(&mut self, task: Task, _pcm: &[i16]) -> Result<Response> {
        let Task::Meanings { texts, of } = task else {
            return Err(AppError::internal("This model cannot do that"));
        };
        if texts.is_empty() {
            return Ok(Response::Meanings(vec![]));
        }
        let mut batch = LlamaBatch::new(self.room, 1);
        let mut found = Zeroizing::new(Vec::with_capacity(texts.len()));
        let done = texts.iter().try_for_each(|text| {
            found.push(self.meaning(text, of, &mut batch)?);
            Ok(())
        });
        self.forget(&mut batch);
        done.map(|()| Response::Meanings(std::mem::take(&mut *found)))
    }

    fn gpu(&self) -> bool {
        self.gpu
    }

    fn mapped_bytes(&self) -> u64 {
        self.file_bytes
    }
}

impl Searcher {
    fn meaning(&mut self, text: &str, of: MeaningOf, batch: &mut LlamaBatch) -> Result<Vec<f32>> {
        if cancelled() {
            return Err(AppError::cancelled());
        }
        batch.clear();
        for (position, token) in (0..).zip(&self.tokens(text, of).0) {
            batch
                .add(*token, position, &[0], true)
                .map_err(|_| failed())?;
        }
        self.context.clear_kv_cache();
        self.context.decode(batch).map_err(|error| match error {
            // The GPU giving up has the same cause in practice.
            DecodeError::Unknown(-2 | -3) | DecodeError::NoKvCacheSlot => out_of_memory(),
            _ => failed(),
        })?;
        let values = self.context.embeddings_seq_ith(0).map_err(|_| failed())?;
        direction(values).ok_or_else(failed)
    }

    /// What is too long for the model is cut off at the end.
    fn tokens(&self, text: &str, of: MeaningOf) -> Tokens {
        // Dividing much more text than fits into tokens can take half a minute.
        let text = beginning(text.trim(), self.room * MOST_BYTES);
        // The forms EmbeddingGemma was trained with.
        let form = match of {
            MeaningOf::Question => "task: search result | query: ",
            MeaningOf::Passage => "title: none | text: ",
        };
        // Read as one, because a word's token depends on the space before it.
        let mut whole = Zeroizing::new(String::with_capacity(form.len() + text.len()));
        whole.push_str(form);
        whole.push_str(text);
        let vocab = self.model.vocab();
        let words = plain(&vocab, &whole);
        let start = vocab.should_add_bos().then(|| vocab.bos());
        let end = vocab.should_add_eos().then(|| vocab.eos());
        let room = self.room - usize::from(start.is_some()) - usize::from(end.is_some());
        let mut all = Tokens(Vec::with_capacity(self.room));
        all.0.extend(start);
        all.0.extend(words.0.iter().take(room));
        all.0.extend(end);
        all
    }

    /// Overwrites the tokens and the last vector, which stay in the library
    /// until the next text. That may come much later.
    fn forget(&mut self, batch: &mut LlamaBatch) {
        self.context.synchronize();
        self.context.clear_kv_cache();
        batch.clear();
        for position in 0..self.room as i32 {
            let _ = batch.add(LlamaToken(0), position, &[0], true);
        }
        batch.clear();
        let _ = batch.add(LlamaToken(0), 0, &[0], true);
        let _ = self.context.decode(batch);
        self.context.synchronize();
        self.context.clear_kv_cache();
    }
}

/// The first numbers, made a vector of length 1. None if they mean nothing.
fn direction(values: &[f32]) -> Option<Vec<f32>> {
    let first = values.get(..MEANING_SIZE)?;
    let squares: f64 = first.iter().map(|v| f64::from(*v).powi(2)).sum();
    let length = squares.sqrt();
    let usable = length.is_finite() && length > 0.0;
    usable.then(|| {
        let scaled = first.iter().map(|v| (f64::from(*v) / length) as f32);
        scaled.collect()
    })
}

fn failed() -> AppError {
    AppError::new(
        ErrorCode::Internal,
        "The search model could not read this text",
    )
    .with_action("Try again, or install the search model again")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_real_direction_is_accepted() {
        let mut values = vec![0.0; 3 * MEANING_SIZE];
        assert_eq!(direction(&values), None, "nothing but zeros");
        // Beyond the part that is kept.
        values[MEANING_SIZE] = 9.0;
        assert_eq!(direction(&values), None);
        (values[0], values[1]) = (3.0, -4.0);
        let found = direction(&values).unwrap();
        assert_eq!(found.len(), MEANING_SIZE);
        assert_eq!(found[..3], [0.6, -0.8, 0.0]);
        for wrong in [f32::NAN, f32::INFINITY] {
            values[7] = wrong;
            assert_eq!(direction(&values), None);
        }
        assert_eq!(direction(&[1.0; MEANING_SIZE - 1]), None);
    }
}
