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
/// Makes a run of tokens less likely that was already written in this answer,
/// the more so the longer it is. Mild and only from this many tokens on: names,
/// dates and the beginnings of list items have to come again.
const AGAIN: f32 = 0.3;
const AGAIN_GROWS: f32 = 1.5;
const AGAIN_FROM: i32 = 6;
const LOOKS_BACK: i32 = 512;
/// Where a run ends. Rows of a table and lines of a list begin alike.
const BREAKS: [&str; 4] = ["\n", ":", "|", "["];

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
        let mut steps = vec![];
        // A fixed form repeats its own signs.
        if grammar.is_none() {
            steps.push(LlamaSampler::dry(
                model,
                AGAIN,
                AGAIN_GROWS,
                AGAIN_FROM,
                LOOKS_BACK,
                BREAKS,
            ));
        }
        steps.extend([
            LlamaSampler::top_k(40),
            LlamaSampler::top_p(0.95, 1),
            LlamaSampler::min_p(0.05, 1),
            LlamaSampler::temp(TEMPERATURE),
            LlamaSampler::dist(SEED),
        ]);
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
        } else if let Some(token) = found {
            // So that it notices when something comes again.
            self.choice.accept(token);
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
