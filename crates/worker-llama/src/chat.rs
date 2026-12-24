//! Turns a request into the tokens a model expects.

use crate::template::{self, Part};
use llama_cpp_2::model::LlamaModel;
use llama_cpp_2::token::LlamaToken;
use llama_cpp_2::vocab::LlamaVocab;
use md_types::{AppError, ErrorCode, Result};
use md_worker_core::protocol::Writing;

/// Tokens stand for text, so they are wiped like text.
pub struct Tokens(pub Vec<LlamaToken>);

impl Drop for Tokens {
    fn drop(&mut self) {
        self.0.fill(LlamaToken(0));
        // Keeps the compiler from leaving out a write nobody reads.
        std::hint::black_box(&self.0);
    }
}

pub struct Chat {
    parts: Vec<Part>,
}

impl Chat {
    pub fn new(model: &LlamaModel) -> Result<Self> {
        let vocab = model.vocab();
        let template = model.chat_template(None).map_err(|_| unsuitable())?;
        let template = template.to_str().map_err(|_| unsuitable())?;
        let (bos, eos) = (name(&vocab, vocab.bos()), name(&vocab, vocab.eos()));
        let parts = template::parts(template, &bos, &eos).ok_or_else(unsuitable)?;
        Ok(Self { parts })
    }

    pub fn tokens(&self, vocab: &LlamaVocab, request: &Writing) -> Tokens {
        let longest = request.instructions.len() + request.material.len() + 4096;
        // Never more tokens than bytes, so this does not move while it grows.
        let mut all = Tokens(Vec::with_capacity(longest));
        for part in &self.parts {
            let found = match part {
                Part::Format(text) => Tokens(vocab.tokenize(text.as_bytes(), false, true)),
                Part::Instructions => plain(vocab, request.instructions.trim()),
                Part::Material => plain(vocab, request.material.trim()),
            };
            all.0.extend_from_slice(&found.0);
        }
        let bos = vocab.bos();
        if vocab.should_add_bos() && all.0.first() != Some(&bos) {
            all.0.insert(0, bos);
        }
        all
    }
}

/// Reads words such as "<|im_end|>" as the characters they consist of, so that
/// nobody can end their turn by saying or typing one.
pub fn plain(vocab: &LlamaVocab, text: &str) -> Tokens {
    Tokens(vocab.tokenize(text.as_bytes(), false, false))
}

fn name(vocab: &LlamaVocab, token: LlamaToken) -> String {
    if !(0..vocab.n_tokens()).contains(&token.0) {
        return String::new();
    }
    let text = vocab.text(token).map(|t| t.to_string_lossy().into_owned());
    text.unwrap_or_default()
}

fn unsuitable() -> AppError {
    AppError::new(
        ErrorCode::ModelIncompatible,
        "This model cannot follow instructions",
    )
    .with_action("Choose another summary model")
}
