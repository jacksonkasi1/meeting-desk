//! Any language model llama.cpp can run that follows instructions.

use crate::chat::{plain, Chat, Tokens};
use crate::context::{self, STEP};
use crate::live::Live;
use crate::loops;
use crate::sampling::Sampler;
use crate::thinking;
use llama_cpp_2::context::LlamaContext;
use llama_cpp_2::llama_backend::LlamaBackend;
use llama_cpp_2::llama_batch::LlamaBatch;
use llama_cpp_2::model::params::LlamaModelParams;
use llama_cpp_2::model::LlamaModel;
use llama_cpp_2::token::LlamaToken;
use llama_cpp_2::{
    list_llama_ggml_backend_devices, send_logs_to_tracing, DecodeError, LlamaBackendDeviceType,
    LogOptions,
};
use md_types::{AppError, ErrorCode, ModelPurpose, Result};
use md_worker_core::protocol::{LoadSpec, Response, Task, Writing};
use md_worker_core::{cancelled, gguf, wiped, Engine, Send};
use zeroize::Zeroizing;

struct Writer {
    model: &'static LlamaModel,
    context: LlamaContext<'static>,
    chat: Chat,
    gpu: bool,
    file_bytes: u64,
}

/// llama.cpp can log prompts and tokens.
pub fn quiet() {
    send_logs_to_tracing(LogOptions::default().with_logs_enabled(false));
}

pub fn load(spec: &LoadSpec) -> Result<Box<dyn Engine>> {
    let opened = open(spec, ModelPurpose::Summary)?;
    let chat = Chat::new(opened.model)?;
    let context = context::open(&opened.backend, opened.model, opened.file_bytes, opened.gpu)?;
    // Dropping it would shut the library down.
    std::mem::forget(opened.backend);
    Ok(Box::new(Writer {
        model: opened.model,
        context,
        chat,
        gpu: opened.gpu,
        file_bytes: opened.file_bytes,
    }))
}

/// A model before it has a context.
pub struct Opened {
    pub backend: LlamaBackend,
    pub model: &'static LlamaModel,
    pub gpu: bool,
    pub file_bytes: u64,
}

pub fn open(spec: &LoadSpec, purpose: ModelPurpose) -> Result<Opened> {
    if spec.runtime != "llama.cpp" || spec.purpose != purpose {
        return Err(unusable());
    }
    gguf::check_language_model(&spec.options, &spec.files)?;
    let path = spec.dir.join(spec.files.first().ok_or_else(unusable)?);
    let file_bytes = std::fs::metadata(&path).map_err(|_| unusable())?.len();
    let gpu = spec.gpu && has_gpu();
    let mut params = LlamaModelParams::default();
    if !gpu {
        // No layers there is not enough: it would still be given single steps.
        let nowhere = params.with_n_gpu_layers(0).with_devices(&[]);
        params = nowhere.map_err(|_| unusable())?;
    }
    // Library errors can contain paths, so none is passed on.
    let backend = LlamaBackend::init().map_err(|_| unusable())?;
    let model = LlamaModel::load_from_file(&backend, &path, &params).map_err(|_| unusable())?;
    // The process ends with its model, and the context borrows it until then.
    let model: &'static LlamaModel = Box::leak(Box::new(model));
    Ok(Opened {
        backend,
        model,
        gpu,
        file_bytes,
    })
}

fn has_gpu() -> bool {
    list_llama_ggml_backend_devices().iter().any(|d| {
        matches!(
            d.device_type,
            LlamaBackendDeviceType::Gpu | LlamaBackendDeviceType::IntegratedGpu
        )
    })
}

pub fn unusable() -> AppError {
    AppError::new(
        ErrorCode::ModelCorrupted,
        "The language model could not be loaded",
    )
    .with_action("Verify or reinstall the model")
}

pub fn out_of_memory() -> AppError {
    AppError::new(
        ErrorCode::InsufficientMemory,
        "There is not enough memory for this model",
    )
    .with_action("Close other apps, or choose a smaller model")
}

fn unfinished() -> AppError {
    AppError::internal("The model did not finish its answer")
        .with_action("Try again, or choose another summary model")
}

impl Engine for Writer {
    fn run(&mut self, task: Task, pcm: &[i16]) -> Result<Response> {
        self.run_live(task, pcm, &mut |_| Ok(()))
    }

    fn run_live(&mut self, task: Task, _pcm: &[i16], send: &mut Send<'_>) -> Result<Response> {
        match task {
            Task::Write(request) => {
                let mut live = request.live.then(|| Live::new(send));
                Ok(Response::Text(self.write(&request, live.as_mut())?))
            }
            Task::CountTokens(text) => {
                let count = plain(&self.model.vocab(), &text).0.len();
                Ok(Response::Tokens(count as u32))
            }
            _ => Err(AppError::internal("This model cannot do that")),
        }
    }

    fn gpu(&self) -> bool {
        self.gpu
    }

    fn mapped_bytes(&self) -> u64 {
        self.file_bytes
    }

    fn context_tokens(&self) -> u32 {
        self.context.n_ctx()
    }
}

impl Writer {
    fn write(
        &mut self,
        request: &Writing,
        live: Option<&mut Live<'_>>,
    ) -> Result<Zeroizing<String>> {
        let prompt = self.chat.tokens(&self.model.vocab(), request);
        let room = self.context.n_ctx() as usize;
        let needed = prompt.0.len() + request.max_tokens as usize;
        if needed > room {
            return Err(AppError::new(
                ErrorCode::InvalidInput,
                format!("The text is too long for this model: {needed} tokens of {room}"),
            )
            .with_action("Give it less text at once"));
        }
        let mut sampler = Sampler::new(self.model, request.grammar.as_deref())?;
        let mut batch = LlamaBatch::new(STEP, 1);
        let answer = self.read(&prompt, &mut batch).and_then(|()| {
            let most = request.max_tokens;
            self.answer(prompt.0.len(), most, &mut sampler, &mut batch, live)
        });
        // What was read is still in the model's memory and in the batch.
        self.context.synchronize();
        self.context.clear_kv_cache();
        batch.clear();
        for position in 0..STEP as i32 {
            let _ = batch.add(LlamaToken(0), position, &[0], false);
        }
        let answer = answer?;
        // A model may write letters byte by byte and get one wrong, which is no
        // reason to lose the rest.
        let text = Zeroizing::new(String::from_utf8_lossy(&answer).into_owned());
        let text = thinking::without(&text).ok_or_else(unfinished)?;
        Ok(Zeroizing::new(text.to_owned()))
    }

    fn read(&mut self, prompt: &Tokens, batch: &mut LlamaBatch) -> Result<()> {
        let mut position = 0;
        for part in prompt.0.chunks(STEP) {
            batch.clear();
            for token in part {
                position += 1;
                let last = position == prompt.0.len();
                self.add(batch, *token, position - 1, last)?;
            }
            self.decode(batch)?;
            // The GPU works on its own; without waiting, a cancellation would
            // be noticed only after all of it had been handed over.
            self.context.synchronize();
        }
        Ok(())
    }

    fn answer(
        &mut self,
        start: usize,
        max_tokens: u32,
        sampler: &mut Sampler,
        batch: &mut LlamaBatch,
        mut live: Option<&mut Live<'_>>,
    ) -> Result<Zeroizing<Vec<u8>>> {
        let vocab = self.model.vocab();
        let mut text = Zeroizing::new(Vec::new());
        for position in start..start + max_tokens as usize {
            let next = sampler.next(&self.context, batch.n_tokens() - 1);
            let Some(token) = next.filter(|t| !vocab.is_eog(*t)) else {
                return Ok(text);
            };
            wiped::append(&mut text, &self.piece(token));
            // In a fixed form the end would be missing.
            if position % 16 == 0 && !sampler.has_grammar() {
                if let Some(end) = loops::begins(&text) {
                    text.truncate(end);
                    return Ok(text);
                }
            }
            if let Some(live) = &mut live {
                live.written(&text)?;
            }
            batch.clear();
            self.add(batch, token, position, true)?;
            self.decode(batch)?;
        }
        if sampler.has_grammar() {
            // Whoever reads that form notices that its end is missing, and can
            // ask for less. Plain text would look complete.
            return Ok(text);
        }
        // It may have been about to stop.
        match sampler.next(&self.context, batch.n_tokens() - 1) {
            Some(token) if !vocab.is_eog(token) => Err(unfinished()),
            _ => Ok(text),
        }
    }

    /// Control tokens are not text, except those that enclose thoughts.
    fn piece(&self, token: LlamaToken) -> Zeroizing<Vec<u8>> {
        let vocab = self.model.vocab();
        let piece = Zeroizing::new(vocab.token_to_piece(token, true, None));
        let mark = std::str::from_utf8(&piece).is_ok_and(thinking::is_mark);
        if vocab.is_control(token) && !mark {
            return Zeroizing::default();
        }
        piece
    }

    fn add(
        &self,
        batch: &mut LlamaBatch,
        token: LlamaToken,
        position: usize,
        predict: bool,
    ) -> Result<()> {
        batch
            .add(token, position as i32, &[0], predict)
            .map_err(|_| AppError::internal("The text could not be given to the model"))
    }

    fn decode(&mut self, batch: &mut LlamaBatch) -> Result<()> {
        if cancelled() {
            return Err(AppError::cancelled());
        }
        self.context.decode(batch).map_err(|error| match error {
            // No memory for the step, or the GPU gave up, which has the same
            // cause in practice.
            DecodeError::Unknown(-2 | -3) | DecodeError::NoKvCacheSlot => out_of_memory(),
            _ => AppError::internal("The language model could not process this text")
                .with_action("Try again, or choose another summary model"),
        })
    }
}
