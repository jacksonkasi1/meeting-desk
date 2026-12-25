//! Antigravity, through `agy` without its interface. One program answers one
//! question, so that no question sees another.
//!
//! It cannot be started without tools. Three things keep it from using them:
//! a hook refuses each one, its sandbox is on, and the first sign of one ends
//! the program.

use crate::child::{self, Child};
use crate::folder::Folder;
use crate::provider::{allowance_used, no_answer, wanted_more, Teller};
use crate::wording;
use md_types::*;
use serde_json::json;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

const APP: OnlineApp = OnlineApp::Antigravity;
const SILENCE: Duration = Duration::from_secs(120);

/// It keeps conversations in files. In here they go with the folder.
const STATE: &str = "state";
const WORK: &str = "work";

const REFUSE: &str = r#"{"refuse":{"PreToolUse":[{"matcher":"*","hooks":[{"type":"command","command":"/bin/echo '{\"decision\":\"deny\",\"reason\":\"Tools are off.\"}'","timeout":10}]}]}}"#;

/// Asks Google not to use the text to improve its products, as far as this
/// setting goes.
const SETTINGS: &str = r#"{"telemetryEnabled":false}"#;

/// None when nobody is signed in.
pub fn models(program: &Path, limit: Duration) -> Result<Option<Vec<OnlineModel>>> {
    let (signed_in, _) = child::run(program, &["login", "--status"], limit)?;
    if !signed_in {
        return Ok(None);
    }
    let (_, list) = child::run(program, &["models"], limit)?;
    let mut models: Vec<_> = list
        .lines()
        .filter_map(|line| line.split_once('\t'))
        .map(|(id, name)| OnlineModel {
            app: APP,
            id: id.trim().into(),
            name: name.trim().into(),
        })
        .filter(|m| !m.id.is_empty() && !m.name.is_empty())
        .collect();
    // It does not say which one it would choose. A middle one is quick enough
    // to wait for.
    if let Some(at) = models.iter().position(|m| m.id.ends_with("-medium")) {
        models[..=at].rotate_right(1);
    }
    Ok(Some(models))
}

pub struct Antigravity {
    program: PathBuf,
    model: String,
    /// It takes seconds to start, so the next one is started ahead.
    ready: Option<Child>,
}

impl Antigravity {
    pub fn new(program: &Path, model: &str) -> Result<Self> {
        let mut new = Self {
            program: program.into(),
            model: model.into(),
            ready: None,
        };
        new.ready = Some(new.start()?);
        Ok(new)
    }

    fn start(&self) -> Result<Child> {
        let folder = Folder::new()?;
        folder.write(&format!("{WORK}/.agents/hooks.json"), REFUSE)?;
        folder.write(&format!("{STATE}/antigravity-cli/settings.json"), SETTINGS)?;
        let state = folder.path().join(STATE);
        let args = [
            format!("--gemini_dir={}", state.display()),
            "--output-format=stream-json".into(),
            "--input-format=stream-json".into(),
            "--sandbox".into(),
            "--disable-slash-commands".into(),
            "--new-project".into(),
            format!("--model={}", self.model),
            // The question comes in a line. Here, other programs could see it.
            "-p=".into(),
        ];
        Child::start(&self.program, &args, folder, WORK)
    }

    pub fn ask(
        &mut self,
        prompt: &Prompt,
        teller: &mut Teller,
        cancel: &CancelToken,
    ) -> Result<String> {
        let question = format!(
            "{}\n\n{}\n\n{}",
            wording::TEXT_ONLY,
            wording::instructions(prompt),
            prompt.material
        );
        let question = json!({
            "event": "user",
            "message": {"role": "user", "content": question},
        });
        // One that waited too long may have ended by itself.
        let mut child = match self.ready.take() {
            Some(mut child) => match child.send(&question) {
                Ok(()) => child,
                Err(_) => self.start_with(&question)?,
            },
            None => self.start_with(&question)?,
        };
        let text = answer(&mut child, prompt.grammar.is_none(), teller, cancel)?;
        drop(child);
        // An answer often takes several questions.
        self.ready = self.start().ok();
        Ok(text)
    }

    fn start_with(&self, question: &serde_json::Value) -> Result<Child> {
        let mut child = self.start()?;
        child.send(question)?;
        Ok(child)
    }
}

fn answer(
    child: &mut Child,
    live: bool,
    teller: &mut Teller,
    cancel: &CancelToken,
) -> Result<String> {
    let mut text = String::new();
    loop {
        let message = child.next(cancel, Instant::now() + SILENCE)?;
        match message["event"].as_str().unwrap_or_default() {
            "step_update" => {
                let step = &message["step_update"];
                match step["step_type"].as_str().unwrap_or_default() {
                    "user_input" => {}
                    "agent_response" => {
                        text.push_str(step["text_delta"].as_str().unwrap_or_default());
                        if live && !text.trim().is_empty() {
                            teller.tell(&text);
                        }
                    }
                    _ => return Err(wanted_more(APP)),
                }
            }
            "result" => {
                let result = &message["result"];
                if result["status"] == "SUCCESS" {
                    return Ok(result["response"].as_str().unwrap_or(&text).into());
                }
                let why = result["error"].as_str().unwrap_or_default().to_lowercase();
                let used = ["quota", "limit", "exhausted"];
                return Err(match used.iter().any(|word| why.contains(word)) {
                    true => allowance_used(APP),
                    false => no_answer(APP),
                });
            }
            _ => {}
        }
    }
}
