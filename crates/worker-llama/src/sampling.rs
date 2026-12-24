//! Chooses the next token: close to the most likely one, always the same for
//! the same request, and within the grammar when there is one.

use llama_cpp_2::context::LlamaContext;
use llama_cpp_2::model::LlamaModel;
use llama_cpp_2::sampling::LlamaSampler;
use llama_cpp_2::token::data_array::LlamaTokenDataArray;
use llama_cpp_2::token::LlamaToken;
use md_types::{AppError, Result};

const TEMPERATURE: f32 = 0.2;
const SEED: u32 = 7;

pub struct Sampler {
    choice: LlamaSampler,
    grammar: Option<LlamaSampler>,
}

impl Sampler {
    pub fn new(model: &LlamaModel, grammar: Option<&str>) -> Result<Self> {
        let grammar = grammar
            .map(|text| LlamaSampler::grammar(model, text, "root"))
            .transpose()
            // The library's error could quote the grammar.
            .map_err(|_| AppError::internal("The form of the answer is not valid"))?;
        let steps = [
            LlamaSampler::top_k(40),
            LlamaSampler::top_p(0.95, 1),
            LlamaSampler::min_p(0.05, 1),
            LlamaSampler::temp(TEMPERATURE),
            LlamaSampler::dist(SEED),
        ];
        Ok(Self {
            choice: LlamaSampler::chain_simple(steps),
            grammar,
        })
    }

    pub fn has_grammar(&self) -> bool {
        self.grammar.is_some()
    }

    /// `None` when the grammar allows nothing more.
    pub fn next(&mut self, context: &LlamaContext, index: i32) -> Option<LlamaToken> {
        let mut found = choose(&mut self.choice, context.token_data_array_ith(index));
        if let Some(grammar) = &mut self.grammar {
            // Checking every token of the vocabulary is slow and seldom needed.
            if !found.is_some_and(|token| allows(grammar, token)) {
                let mut all = context.token_data_array_ith(index);
                grammar.apply(&mut all);
                all.data.retain(|t| t.logit().is_finite());
                found = choose(&mut self.choice, all);
            }
            // Accepting a token the grammar refuses would end the process.
            grammar.accept(found?);
        }
        found
    }
}

fn choose(choice: &mut LlamaSampler, mut among: LlamaTokenDataArray) -> Option<LlamaToken> {
    if among.data.is_empty() {
        return None;
    }
    choice.apply(&mut among);
    among.selected_token()
}

fn allows(grammar: &mut LlamaSampler, token: LlamaToken) -> bool {
    let one = llama_cpp_2::token::data::LlamaTokenData::new(token, 1.0, 0.0);
    let mut one = LlamaTokenDataArray::new(vec![one], false);
    grammar.apply(&mut one);
    one.data.first().is_some_and(|t| t.logit().is_finite())
}
