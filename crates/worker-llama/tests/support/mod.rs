//! What the tests share: the worker and models of a few hundred KB.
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
        pictures: vec![],
    }
}

enum Value<'a> {
    Text(&'a str),
    Number(u32),
    Fraction(f32),
    Texts(Vec<String>),
    Fractions(Vec<f32>),
    Kinds(Vec<i32>),
    Flag(bool),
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

/// The marks of the format and a token for every byte.
fn words() -> Vec<(String, i32)> {
    let mut words: Vec<(String, i32)> = vec![
        ("<unk>".into(), UNKNOWN),
        ("<s>".into(), CONTROL),
        ("</s>".into(), CONTROL),
        ("<|user|>".into(), CONTROL),
        ("<|end|>".into(), CONTROL),
        ("the".into(), NORMAL),
    ];
    words.extend((0..256).map(|b| (format!("<0x{b:02X}>"), BYTE)));
    words
}

fn vocabulary(words: &[(String, i32)]) -> [(&'static str, Value<'static>); 6] {
    [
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
    ]
}

/// The same for a search model: the family of EmbeddingGemma, which reads a
/// text as a whole, with `width` numbers for each text.
pub fn search_model(dir: &Path, width: u64) -> PathBuf {
    const HEADS: u64 = 4;
    const EACH: u64 = 16;
    /// Only each sixth sees the whole text, and llama.cpp expects both kinds.
    const LAYERS: u32 = 6;
    let words = words();
    let count = words.len() as u64;
    let mut header = vec![
        ("general.architecture", Value::Text("gemma-embedding")),
        ("general.name", Value::Text("Tiny search")),
        ("gemma-embedding.context_length", Value::Number(2048)),
        (
            "gemma-embedding.embedding_length",
            Value::Number(width as u32),
        ),
        ("gemma-embedding.block_count", Value::Number(LAYERS)),
        (
            "gemma-embedding.feed_forward_length",
            Value::Number(INNER as u32),
        ),
        (
            "gemma-embedding.attention.head_count",
            Value::Number(HEADS as u32),
        ),
        (
            "gemma-embedding.attention.key_length",
            Value::Number(EACH as u32),
        ),
        (
            "gemma-embedding.attention.value_length",
            Value::Number(EACH as u32),
        ),
        (
            "gemma-embedding.attention.sliding_window",
            Value::Number(512),
        ),
        (
            "gemma-embedding.attention.layer_norm_rms_epsilon",
            Value::Fraction(1e-6),
        ),
        ("gemma-embedding.pooling_type", Value::Number(1)),
        ("tokenizer.ggml.add_bos_token", Value::Flag(true)),
        ("tokenizer.ggml.add_eos_token", Value::Flag(true)),
    ];
    header.extend(vocabulary(&words));
    let heads = HEADS * EACH;
    let mut tensors = vec![
        ("token_embd.weight".to_string(), vec![width, count]),
        ("output_norm.weight".to_string(), vec![width]),
    ];
    for layer in 0..LAYERS {
        for (name, shape) in [
            ("attn_norm", vec![width]),
            ("attn_q", vec![width, heads]),
            ("attn_k", vec![width, heads]),
            ("attn_v", vec![width, heads]),
            ("attn_output", vec![heads, width]),
            ("attn_q_norm", vec![EACH]),
            ("attn_k_norm", vec![EACH]),
            ("post_attention_norm", vec![width]),
            ("ffn_norm", vec![width]),
            ("ffn_gate", vec![width, INNER]),
            ("ffn_down", vec![INNER, width]),
            ("ffn_up", vec![width, INNER]),
            ("post_ffw_norm", vec![width]),
        ] {
            tensors.push((format!("blk.{layer}.{name}.weight"), shape));
        }
    }
    write(dir.join("search.gguf"), &header, &tensors)
}

/// Each token takes 16 bytes of context for every unit of `key`.
pub fn model(dir: &Path, key: u32) -> PathBuf {
    let words = words();
    let count = words.len() as u64;
    let template =
        "{{ bos_token }}{% for m in messages %}<|user|>{{ m.content }}<|end|>{% endfor %}<|user|>";
    let mut header = vec![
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
    ];
    header.extend(vocabulary(&words));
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
    write(dir.join("tiny.gguf"), &header, &tensors)
}

fn write(
    path: PathBuf,
    header: &[(&str, Value)],
    tensors: &[(impl AsRef<str>, Vec<u64>)],
) -> PathBuf {
    let mut out = b"GGUF".to_vec();
    out.extend(3u32.to_le_bytes());
    out.extend((tensors.len() as u64).to_le_bytes());
    out.extend((header.len() as u64).to_le_bytes());
    for (key, value) in header {
        text(&mut out, key);
        put(&mut out, value);
    }
    let mut weights: Vec<u8> = Vec::new();
    let mut state = 1u32;
    for (name, shape) in tensors {
        text(&mut out, name.as_ref());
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
        Value::Flag(value) => {
            kind(None, 7);
            out.push(u8::from(*value));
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
