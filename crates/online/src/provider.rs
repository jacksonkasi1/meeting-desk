use crate::antigravity::Antigravity;
use crate::codex::Codex;
use crate::wording;
use md_types::*;
use std::path::PathBuf;
use std::time::{Duration, Instant};

/// Much less than these models can read. Whatever is in here is sent, so it
/// is also a limit on that.
const CONTEXT: u32 = 48_000;
/// Between two updates of an answer being written.
const UPDATE: Duration = Duration::from_millis(150);

/// Hands over an answer while it is written, not more often than anyone can
/// read.
pub struct Teller<'a> {
    so_far: &'a mut dyn FnMut(&str),
    last: Option<Instant>,
}

impl Teller<'_> {
    pub fn tell(&mut self, text: &str) {
        if self.last.is_none_or(|last| last.elapsed() >= UPDATE) {
            (self.so_far)(text);
            self.last = Some(Instant::now());
        }
    }
}

enum Session {
    Codex(Codex),
    Antigravity(Antigravity),
}

pub struct Online {
    descriptor: ModelDescriptor,
    model: OnlineModel,
    program: PathBuf,
    session: Option<Session>,
}

impl Online {
    pub fn new(model: &OnlineModel, program: PathBuf) -> Self {
        Self {
            descriptor: ModelDescriptor {
                id: format!("online:{}:{}", model.app.name(), model.id),
                name: model.name.clone(),
                version: String::new(),
                purpose: ModelPurpose::Summary,
                runtime: "online".into(),
                languages: vec!["multilingual".into()],
                platforms: vec![],
                // It takes none of this Mac.
                memory_bytes: 0,
                gpu: false,
                word_timestamps: false,
                license: String::new(),
                files: vec![],
                bundled: false,
                recommended: false,
                maker: model.app.name().into(),
                summary: String::new(),
                speed: None,
                accuracy: Default::default(),
                live: false,
                phrase_by_phrase: false,
            },
            model: model.clone(),
            program,
            session: None,
        }
    }

    fn session(&mut self) -> Result<&mut Session> {
        let session = match self.session.take() {
            Some(session) => session,
            None => match self.model.app {
                OnlineApp::Codex => {
                    let mut codex = Codex::new(&self.program)?;
                    codex.learn_what_sees();
                    Session::Codex(codex)
                }
                OnlineApp::Antigravity => {
                    Session::Antigravity(Antigravity::new(&self.program, &self.model.id)?)
                }
            },
        };
        Ok(self.session.insert(session))
    }

    /// What goes out has a limit, whoever put it together, and a picture is
    /// never dropped without a word.
    fn check(&self, prompt: &Prompt) -> Result<()> {
        let bytes = prompt.pictures.iter().map(|p| p.data.len() as u64);
        let too_much = wording::size(prompt) > CONTEXT
            || prompt.pictures.len() > MOST_PICTURES
            || bytes.sum::<u64>() > MOST_PICTURE_BYTES;
        if too_much {
            return Err(AppError::new(
                ErrorCode::InvalidInput,
                "This is too much for one question to an online model.",
            ));
        }
        if !prompt.pictures.is_empty() && !self.sees_pictures() {
            return Err(
                AppError::new(ErrorCode::InvalidInput, "This model cannot see pictures.")
                    .with_action("Choose another model."),
            );
        }
        Ok(())
    }
}

impl ModelProvider for Online {
    fn descriptor(&self) -> &ModelDescriptor {
        &self.descriptor
    }

    fn load(&mut self) -> Result<()> {
        self.session().map(|_| ())
    }

    fn unload(&mut self) {
        self.session = None;
    }

    fn health(&self) -> Health {
        match self.session {
            Some(_) => Health::Loaded,
            None => Health::Unloaded,
        }
    }
}

impl TextProvider for Online {
    fn context_tokens(&self) -> u32 {
        CONTEXT
    }

    fn sees_pictures(&self) -> bool {
        match &self.session {
            Some(Session::Codex(codex)) => codex.sees_pictures(&self.model.id),
            // Its standard input takes text only, and a file would leave a
            // readable picture on the disk.
            Some(Session::Antigravity(_)) | None => false,
        }
    }

    fn count_tokens(&mut self, text: &str, cancel: &CancelToken) -> Result<u32> {
        cancel.check()?;
        Ok(wording::tokens(text))
    }

    fn generate(&mut self, prompt: &Prompt, cancel: &CancelToken) -> Result<String> {
        self.generate_live(prompt, &mut |_| {}, cancel)
    }

    fn generate_live(
        &mut self,
        prompt: &Prompt,
        so_far: &mut dyn FnMut(&str),
        cancel: &CancelToken,
    ) -> Result<String> {
        cancel.check()?;
        let model = self.model.id.clone();
        let mut teller = Teller { so_far, last: None };
        self.session()?;
        self.check(prompt)?;
        let result = match self.session()? {
            Session::Codex(codex) => codex.ask(&model, prompt, &mut teller, cancel),
            Session::Antigravity(agy) => agy.ask(prompt, &mut teller, cancel),
        };
        // Whatever went wrong or was given up, the next question starts anew.
        let text = result.inspect_err(|_| self.session = None)?;
        let text = wording::answer(&text, prompt).to_owned();
        if text.is_empty() {
            return Err(
                AppError::new(ErrorCode::Network, "The online model gave no answer.")
                    .with_action("Try again, or choose another model."),
            );
        }
        if prompt.grammar.is_none() {
            so_far(&text);
        }
        Ok(text)
    }
}

/// Reasons a person can do something about. What the app itself says is
/// dropped: it could quote the question.
pub fn allowance_used(app: OnlineApp) -> AppError {
    let message = format!("Your {} allowance is used up for now.", app.name());
    AppError::new(ErrorCode::Network, message)
        .with_action("Try again later, or choose the model on this Mac.")
}

pub fn signed_out(app: OnlineApp) -> AppError {
    let message = format!("{} is signed out.", app.name());
    AppError::new(ErrorCode::Network, message).with_action("Open AI Models to sign in again.")
}

pub fn no_answer(app: OnlineApp) -> AppError {
    let message = format!("{} could not answer.", app.name());
    AppError::new(ErrorCode::Network, message)
        .with_action("Check the internet connection, or choose another model.")
}

/// Its tools are off. If it reaches for one all the same, it is ended.
pub fn wanted_more(app: OnlineApp) -> AppError {
    let message = format!("{} tried to use a tool, so it was stopped.", app.name());
    AppError::new(ErrorCode::InvalidState, message)
        .with_action("Ask in other words, or choose another model.")
}
