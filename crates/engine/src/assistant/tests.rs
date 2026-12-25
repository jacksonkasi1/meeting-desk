//! Whole requests with a model that answers from a script.

mod alike;
mod careless;
mod chat;
mod general;
mod injection;
#[path = "../../tests/library/mod.rs"]
mod library;
mod meaning;
mod notes;
mod organise;
mod pictures;
mod rest;
mod running;
mod summary;

use super::*;
use md_store::{MemorySecretStore, Store};
use std::sync::Arc;

/// Words that only the instructions of one step have.
const SORT_REQUEST: &str = "You sort requests";
const ROUTE: &str = "Say what the message is about";
const TALK: &str = "talk with them about anything";
const WORDS: &str = "You help to search";
const ANSWER: &str = "You answer a person's question";
const DRAFT: &str = "You write a text that a person asks for";
const REWORK: &str = "You change a text as";
const REWRITE: &str = "You change texts as";
const EDIT: &str = "You edit the summary";

struct Fake {
    descriptor: ModelDescriptor,
    context: u32,
    /// What is expected to be asked, in order, with the answer to each.
    script: Vec<(&'static str, String)>,
    asked: Vec<(String, String)>,
    /// Times it was asked whether the meetings are meant.
    routed: usize,
    sees: bool,
    /// Names and sizes of the pictures that came with the last question.
    pictures: Vec<(String, usize)>,
}

impl ModelProvider for Fake {
    fn descriptor(&self) -> &ModelDescriptor {
        &self.descriptor
    }
    fn load(&mut self) -> Result<()> {
        Ok(())
    }
    fn unload(&mut self) {}
    fn health(&self) -> Health {
        Health::Loaded
    }
}

impl TextProvider for Fake {
    fn context_tokens(&self) -> u32 {
        self.context
    }
    fn sees_pictures(&self) -> bool {
        self.sees
    }
    fn count_tokens(&mut self, text: &str, _: &CancelToken) -> Result<u32> {
        Ok(text.chars().count().div_ceil(4) as u32)
    }
    fn generate(&mut self, prompt: &Prompt, cancel: &CancelToken) -> Result<String> {
        cancel.check()?;
        let all = self.count_tokens(&prompt.instructions, cancel)?
            + self.count_tokens(&prompt.material, cancel)?
            + prompt.pictures.len() as u32 * PICTURE_TOKENS
            + prompt.max_tokens;
        let pictures = prompt.pictures.iter();
        self.pictures = pictures.map(|p| (p.label.clone(), p.data.len())).collect();
        assert!(all <= self.context, "a prompt beyond the context");
        // Most tests are about meetings. Those about anything else say so.
        let is_scripted = self.script.first().is_some_and(|(step, _)| *step == ROUTE);
        if prompt.instructions.contains(ROUTE) && !is_scripted {
            self.routed += 1;
            return Ok(r#"{"about": "meetings"}"#.into());
        }
        self.asked
            .push((prompt.instructions.clone(), prompt.material.clone()));
        assert!(!self.script.is_empty(), "asked: {}", prompt.instructions);
        let (step, answer) = self.script.remove(0);
        assert!(
            prompt.instructions.contains(step),
            "expected {step}, asked: {}",
            prompt.instructions
        );
        match answer.strip_prefix("error ") {
            None => Ok(answer),
            Some("cancelled") => Err(AppError::cancelled()),
            Some(_) => Err(AppError::new(ErrorCode::Internal, "It did not finish.")),
        }
    }
    fn generate_live(
        &mut self,
        prompt: &Prompt,
        so_far: &mut dyn FnMut(&str),
        cancel: &CancelToken,
    ) -> Result<String> {
        let half = |text: &str| -> String { text.chars().take(text.chars().count() / 2).collect() };
        let text = match self.script.first() {
            Some((_, text)) if text.starts_with("error unfinished ") => {
                so_far(&text["error unfinished ".len()..]);
                return self.generate(prompt, cancel);
            }
            _ => self.generate(prompt, cancel)?,
        };
        so_far(&half(&text));
        so_far(&text);
        Ok(text)
    }
}

struct Bed {
    dir: tempfile::TempDir,
    secrets: Arc<MemorySecretStore>,
    store: Store,
    launch: String,
    rent: String,
    model: Fake,
    earlier: Vec<AssistantMessage>,
    live: Option<LiveWords>,
    /// Texts while an answer was written.
    seen: Vec<String>,
    /// Meetings the model was given words of.
    read: std::collections::BTreeSet<String>,
    /// Whether the person lets the model see pictures.
    may_see: bool,
}

fn bed() -> Bed {
    let dir = tempfile::tempdir().unwrap();
    let secrets = Arc::new(MemorySecretStore::new());
    let store = Store::open(&dir.path().join("data"), secrets.clone()).unwrap();
    let rent = library::add(&store, &library::rent());
    let launch = library::add(&store, &library::launch());
    Bed {
        dir,
        secrets,
        store,
        launch,
        rent,
        model: Fake {
            descriptor: serde_json::from_str(
                r#"{"id": "w", "name": "W", "version": "1", "purpose": "summary", "runtime": "",
                    "languages": [], "platforms": [], "memoryBytes": 0, "gpu": false,
                    "wordTimestamps": false, "license": "", "files": []}"#,
            )
            .unwrap(),
            context: 16_000,
            script: vec![],
            asked: vec![],
            routed: 0,
            sees: false,
            pictures: vec![],
        },
        earlier: vec![],
        live: None,
        seen: vec![],
        read: Default::default(),
        may_see: true,
    }
}

fn message(role: MessageRole, text: &str) -> AssistantMessage {
    AssistantMessage {
        id: String::new(),
        role,
        at_ms: 0,
        text: text.into(),
        state: MessageState::Done,
        sources: vec![],
        changes: vec![],
        selection: None,
        model: None,
    }
}

impl Bed {
    fn expect(&mut self, step: &'static str, answer: &str) {
        self.model.script.push((step, answer.into()));
    }

    fn view(&self, part: MeetingPart) -> AssistantFocus {
        AssistantFocus {
            meeting_id: self.launch.clone(),
            part,
            selection: None,
            notes_block: None,
        }
    }

    fn selected(&self, part: MeetingPart, text: &str, ids: &[String]) -> AssistantFocus {
        AssistantFocus {
            selection: Some(AssistantSelection {
                text: text.into(),
                segment_ids: ids.to_vec(),
            }),
            ..self.view(part)
        }
    }

    /// Asks about all meetings with nothing open.
    fn ask(&mut self, text: &str) -> Reply {
        self.request(text, AssistantScope::All, None).unwrap()
    }

    /// Asks beside the open meeting about the launch.
    fn beside(&mut self, focus: AssistantFocus, text: &str) -> Reply {
        let ids = vec![focus.meeting_id.clone()];
        self.request(text, AssistantScope::Meetings { ids }, Some(focus))
            .unwrap()
    }

    /// The whole script has to be used up.
    fn request(
        &mut self,
        text: &str,
        scope: AssistantScope,
        focus: Option<AssistantFocus>,
    ) -> Result<Reply> {
        self.model.asked.clear();
        self.seen.clear();
        self.read.clear();
        let ask = AssistantAsk {
            conversation_id: None,
            text: text.into(),
            scope,
            focus,
        };
        let earlier = self.earlier.clone();
        let seen = &mut self.seen;
        let read = &mut self.read;
        let reply = answer(
            &mut Mind {
                model: &mut self.model,
                store: &self.store,
                live: self.live.as_ref(),
                cancel: &CancelToken::default(),
                tell: &mut |step| match step {
                    Step::SoFar(text, _) => seen.push(text.into()),
                    Step::Reads(id) => {
                        read.insert(id.to_owned());
                    }
                    Step::Writing => {}
                },
                near: &mut |wish: &Near| {
                    let model = &self.store.settings().unwrap().search_model;
                    let vector = library::meaning(wish.question);
                    let found = self.store.nearest_pieces(
                        model,
                        &vector,
                        wish.meetings,
                        wish.part,
                        wish.limit,
                    );
                    found.unwrap()
                },
                may_see: self.may_see,
            },
            Asked { ask, earlier },
        )?;
        assert!(
            self.model.script.is_empty(),
            "left: {:?}",
            self.model.script
        );
        self.earlier.push(message(MessageRole::Person, text));
        let changes = reply.changes.iter().map(|what| AssistantChange {
            id: String::new(),
            state: ChangeState::Proposed,
            can_undo: false,
            what: what.clone(),
        });
        self.earlier.push(AssistantMessage {
            sources: reply.sources.clone(),
            changes: changes.collect(),
            ..message(MessageRole::Assistant, &reply.text)
        });
        Ok(reply)
    }

    fn plan(reply: &Reply) -> Vec<(&str, Option<&str>, Option<&str>)> {
        match reply.changes.as_slice() {
            [ProposedChange::Library { plan }] => plan
                .changes
                .iter()
                .map(|c| {
                    let new = (c.new_title.as_deref(), c.new_folder.as_deref());
                    (c.current_title.as_str(), new.0, new.1)
                })
                .collect(),
            other => panic!("not a plan: {other:?}, {}", reply.text),
        }
    }
}
