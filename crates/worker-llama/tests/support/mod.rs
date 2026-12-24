//! What the tests share: the worker and a language model of 100 KB.
#![allow(dead_code)] // Each test binary uses its own part.

use md_inference::ModelManager;
use md_types::*;
use std::path::{Path, PathBuf};

pub const WORKER: &str = env!("CARGO_BIN_EXE_md-worker-llama");

/// The manager looks for this worker beside the application.
pub fn manager(dir: &Path) -> ModelManager {
    let application = Path::new(WORKER).with_file_name("md-worker");
    ModelManager::new(dir.join("models"), application).unwrap()
}

pub fn never() -> CancelToken {
    CancelToken::default()
}

pub fn prompt(material: &str, grammar: Option<&str>, max_tokens: u32) -> Prompt {
    Prompt {
        instructions: "Write.".into(),
        material: material.into(),
        grammar: grammar.map(String::from),
        max_tokens,
    }
}

enum Value<'a> {
    Text(&'a str),
    Number(u32),
    Fraction(f32),
    Texts(Vec<String>),
    Fractions(Vec<f32>),
    Kinds(Vec<i32>),
}

const WIDTH: u64 = 64;
const INNER: u64 = 128;
/// llama.cpp's kinds of token.
const NORMAL: i32 = 1;
const UNKNOWN: i32 = 2;
const CONTROL: i32 = 3;
const BYTE: i32 = 6;

/// A complete Llama model with one layer, one token per byte and weights that
/// mean nothing. It writes nonsense, but everything around that is real.
pub fn tiny_model(dir: &Path) -> PathBuf {
    model(dir, 16)
}

/// Each token takes 16 bytes of context for every unit of `key`.
pub fn model(dir: &Path, key: u32) -> PathBuf {
    let mut words: Vec<(String, i32)> = vec![
        ("<unk>".into(), UNKNOWN),
        ("<s>".into(), CONTROL),
        ("</s>".into(), CONTROL),
        ("<|user|>".into(), CONTROL),
        ("<|end|>".into(), CONTROL),
        ("the".into(), NORMAL),
    ];
    words.extend((0..256).map(|b| (format!("<0x{b:02X}>"), BYTE)));
    let count = words.len() as u64;
    let template =
        "{{ bos_token }}{% for m in messages %}<|user|>{{ m.content }}<|end|>{% endfor %}<|user|>";
    let header = [
        ("general.architecture", Value::Text("llama")),
        ("general.name", Value::Text("Tiny")),
        ("general.license", Value::Text("mit")),
        ("tokenizer.chat_template", Value::Text(template)),
        ("llama.context_length", Value::Number(40_960)),
        ("llama.embedding_length", Value::Number(WIDTH as u32)),
        ("llama.block_count", Value::Number(1)),
        ("llama.feed_forward_length", Value::Number(INNER as u32)),
        ("llama.attention.head_count", Value::Number(4)),
        ("llama.attention.key_length", Value::Number(key)),
        ("llama.attention.value_length", Value::Number(key)),
        ("llama.rope.dimension_count", Value::Number(key)),
        (
            "llama.attention.layer_norm_rms_epsilon",
            Value::Fraction(1e-5),
        ),
        ("tokenizer.ggml.model", Value::Text("llama")),
        (
            "tokenizer.ggml.tokens",
            Value::Texts(words.iter().map(|w| w.0.clone()).collect()),
        ),
        (
            "tokenizer.ggml.scores",
            Value::Fractions(vec![0.0; words.len()]),
        ),
        (
            "tokenizer.ggml.token_type",
            Value::Kinds(words.iter().map(|w| w.1).collect()),
        ),
        ("tokenizer.ggml.bos_token_id", Value::Number(1)),
        ("tokenizer.ggml.eos_token_id", Value::Number(2)),
    ];
    let heads = 4 * u64::from(key);
    let tensors = [
        ("token_embd.weight", vec![WIDTH, count]),
        ("blk.0.attn_norm.weight", vec![WIDTH]),
        ("blk.0.attn_q.weight", vec![WIDTH, heads]),
        ("blk.0.attn_k.weight", vec![WIDTH, heads]),
        ("blk.0.attn_v.weight", vec![WIDTH, heads]),
        ("blk.0.attn_output.weight", vec![heads, WIDTH]),
        ("blk.0.ffn_norm.weight", vec![WIDTH]),
        ("blk.0.ffn_gate.weight", vec![WIDTH, INNER]),
        ("blk.0.ffn_down.weight", vec![INNER, WIDTH]),
        ("blk.0.ffn_up.weight", vec![WIDTH, INNER]),
        ("output_norm.weight", vec![WIDTH]),
        ("output.weight", vec![WIDTH, count]),
    ];

    let mut out = b"GGUF".to_vec();
    out.extend(3u32.to_le_bytes());
    out.extend((tensors.len() as u64).to_le_bytes());
    out.extend((header.len() as u64).to_le_bytes());
    for (key, value) in &header {
        text(&mut out, key);
        put(&mut out, value);
    }
    let mut weights: Vec<u8> = Vec::new();
    let mut state = 1u32;
    for (name, shape) in &tensors {
        text(&mut out, name);
        out.extend((shape.len() as u32).to_le_bytes());
        shape.iter().for_each(|n| out.extend(n.to_le_bytes()));
        out.extend(0u32.to_le_bytes());
        out.extend((weights.len() as u64).to_le_bytes());
        for _ in 0..shape.iter().product::<u64>() {
            state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            let value = if shape.len() == 1 {
                1.0
            } else {
                (state >> 16) as f32 / 65_536.0 - 0.5
            };
            weights.extend(value.to_le_bytes());
        }
        weights.resize(weights.len().next_multiple_of(32), 0);
    }
    out.resize(out.len().next_multiple_of(32), 0);
    out.extend(weights);
    let path = dir.join("tiny.gguf");
    std::fs::write(&path, out).unwrap();
    path
}

fn put(out: &mut Vec<u8>, value: &Value) {
    let mut kind = |list: Option<usize>, kind: u32| {
        if let Some(length) = list {
            out.extend(9u32.to_le_bytes());
            out.extend(kind.to_le_bytes());
            out.extend((length as u64).to_le_bytes());
        } else {
            out.extend(kind.to_le_bytes());
        }
    };
    match value {
        Value::Text(value) => {
            kind(None, 8);
            text(out, value);
        }
        Value::Number(value) => {
            kind(None, 4);
            out.extend(value.to_le_bytes());
        }
        Value::Fraction(value) => {
            kind(None, 6);
            out.extend(value.to_le_bytes());
        }
        Value::Texts(values) => {
            kind(Some(values.len()), 8);
            values.iter().for_each(|v| text(out, v));
        }
        Value::Fractions(values) => {
            kind(Some(values.len()), 6);
            values.iter().for_each(|v| out.extend(v.to_le_bytes()));
        }
        Value::Kinds(values) => {
            kind(Some(values.len()), 5);
            values.iter().for_each(|v| out.extend(v.to_le_bytes()));
        }
    }
}

fn text(out: &mut Vec<u8>, text: &str) {
    out.extend((text.len() as u64).to_le_bytes());
    out.extend(text.as_bytes());
}
