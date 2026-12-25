//! Questions to the Assistant. They wait here and not in the database, where
//! an unfinished answer counts as stopped after a restart.

use super::index::{Beside, Known};
use super::*;
use crate::assistant::{self, Asked, Mind, Near, Step};
use md_store::FinishedAnswer;
use std::collections::{BTreeSet, VecDeque};

/// Each conversation has at most one, so this is out of anyone's reach.
const MOST: usize = 100;

#[derive(Default)]
pub(super) struct Questions(VecDeque<Question>);

struct Question {
    /// The answer to be written.
    answer: String,
    conversation: String,
    /// While it is being answered.
    cancel: Option<CancelToken>,
    text: String,
    sources: Vec<AssistantSource>,
    /// Meetings the model was given words of.
    read: BTreeSet<String>,
}

impl Questions {
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn next(&self) -> Option<String> {
        self.0.front().map(|q| q.answer.clone())
    }

    fn find(&mut self, answer: &str) -> Option<&mut Question> {
        self.0.iter_mut().find(|q| q.answer == answer)
    }

    fn take(&mut self, is_it: impl Fn(&Question) -> bool) -> Option<Question> {
        let at = self.0.iter().position(is_it)?;
        self.0.remove(at)
    }
}

fn finished(state: MessageState) -> FinishedAnswer {
    FinishedAnswer {
        text: String::new(),
        state,
        sources: vec![],
        changes: vec![],
        model: None,
        read: vec![],
    }
}

fn failed(error: AppError) -> FinishedAnswer {
    finished(MessageState::Failed { error })
}

fn stopped(question: Question) -> FinishedAnswer {
    FinishedAnswer {
        text: question.text,
        sources: question.sources,
        read: question.read.into_iter().collect(),
        ..finished(MessageState::Stopped)
    }
}

impl Writer {
    /// Saves the question and has it answered, ahead of all summaries.
    pub fn ask_assistant(&self, ask: &AssistantAsk) -> Result<Conversation> {
        let inner = &self.0;
        inner.can_answer()?;
        let (conversation, answer) = inner.store.ask_question(ask)?;
        inner.enqueue(conversation, answer)
    }

    pub fn retry_assistant(&self, answer: &str) -> Result<Conversation> {
        let inner = &self.0;
        inner.can_answer()?;
        let conversation = inner.store.reset_answer(answer)?;
        inner.enqueue(conversation, answer.to_owned())
    }

    /// What was written so far stays.
    pub fn stop_assistant(&self, conversation: &str) -> Result<()> {
        let inner = &self.0;
        let question = lock(&inner.questions).take(|q| q.conversation == conversation);
        let Some(question) = question else {
            return Ok(());
        };
        if let Some(cancel) = &question.cancel {
            cancel.cancel();
        }
        let answer = question.answer.clone();
        let saved = inner.store.finish_answer(&answer, stopped(question));
        inner.assistant_changed(conversation);
        saved.map(|_| ())
    }

    /// Begins the present answer anew, because what it reads has changed.
    pub fn read_again(&self) {
        for question in &lock(&self.0.questions).0 {
            if let Some(cancel) = &question.cancel {
                cancel.cancel();
            }
        }
    }
}

impl Inner {
    fn assistant_changed(&self, conversation: &str) {
        (self.events)(Event::AssistantChanged(conversation.into()));
    }

    /// Without a model a person keeps what they typed and hears what to do.
    fn can_answer(&self) -> Result<()> {
        if lock(&self.questions).0.len() >= MOST {
            return Err(
                AppError::new(ErrorCode::InvalidState, "Too many questions are waiting.")
                    .with_action("Try again when some have been answered."),
            );
        }
        text_model(&*self.providers, &self.store.settings()?, Use::Answer).map(|_| ())
    }

    fn enqueue(&self, conversation: Conversation, answer: String) -> Result<Conversation> {
        let id = conversation.info.id.clone();
        lock(&self.questions).0.push_back(Question {
            answer,
            conversation: id.clone(),
            cancel: None,
            text: String::new(),
            sources: vec![],
            read: BTreeSet::new(),
        });
        // The summary keeps its place and starts again afterwards. One that is
        // just beginning sees the question itself.
        if let Some(summary) = lock(&self.writing).as_ref() {
            summary.cancel.cancel();
        }
        self.pause_indexing();
        self.assistant_changed(&id);
        self.queue.wake();
        Ok(conversation)
    }

    pub(super) fn refuse_questions(&self, error: &AppError) {
        while let Some(question) = lock(&self.questions).take(|_| true) {
            self.finish(&question, failed(error.clone()));
        }
    }

    /// When the application quits.
    pub(super) fn keep_unfinished(&self) {
        while let Some(question) = lock(&self.questions).take(|_| true) {
            let _ = self
                .store
                .finish_answer(&question.answer.clone(), stopped(question));
        }
    }

    fn finish(&self, question: &Question, answer: FinishedAnswer) {
        if let Err(e) = self.store.finish_answer(&question.answer, answer) {
            log::warn!("an answer could not be saved: {:?}", e.code);
            let notice = AppError::new(e.code, "The Assistant's answer could not be saved.")
                .with_action("Check that the disk has free space, then ask again.");
            (self.events)(Event::Notice(notice));
        }
        self.assistant_changed(&question.conversation);
    }

    /// Returns whether to go on with this desk.
    pub(super) fn run_question(&self, id: &str, desk: &mut Desk) -> bool {
        let result = guarded(|| self.answer(id, desk));
        let loaded = !matches!(result, Err(Failure::Model(_)));
        let answer = match result.map_err(AppError::from) {
            Ok(answer) => answer,
            Err(e) if e.code == ErrorCode::Cancelled => {
                // Stopped by a person, or else it has to begin again: something
                // more urgent came, or what it had read is gone.
                self.wait_again(id);
                return loaded;
            }
            Err(e) => {
                log::warn!("a question could not be answered: {:?}", e.code);
                // Closing other apps is not what a person does meanwhile.
                let short = desk.beside && e.code == ErrorCode::InsufficientMemory;
                failed(if short { beside::no_room() } else { e })
            }
        };
        let question = lock(&self.questions).take(|q| q.answer == id);
        if let Some(question) = question {
            let read = question.read.iter().cloned().collect();
            self.finish(&question, FinishedAnswer { read, ..answer });
        }
        loaded
    }

    fn wait_again(&self, id: &str) {
        let conversation = {
            let mut questions = lock(&self.questions);
            // On quitting, what was written is still to be saved.
            let Some(question) = questions.find(id).filter(|_| !self.queue.is_stopping()) else {
                return;
            };
            question.cancel = None;
            question.text.clear();
            question.sources.clear();
            question.read.clear();
            question.conversation.clone()
        };
        let _ = self.store.set_answer_state(id, &MessageState::Waiting);
        self.assistant_changed(&conversation);
    }

    fn answer(&self, id: &str, desk: &mut Desk) -> Result<FinishedAnswer, Failure> {
        let cancel = desk.room.begin().ok_or_else(AppError::cancelled)?;
        let conversation = match lock(&self.questions).find(id) {
            Some(question) => {
                question.cancel = Some(cancel.clone());
                question.conversation.clone()
            }
            None => return Err(AppError::cancelled().into()),
        };
        let state = |state: MessageState| {
            // An error shows again when the answer is saved.
            let wanted = self.store.set_answer_state(id, &state);
            if wanted.is_ok_and(|wanted| !wanted) {
                cancel.cancel();
            }
            self.assistant_changed(&conversation);
        };
        state(MessageState::Reading);
        let ask = self.store.question_of(id)?;
        let mut earlier = self.store.conversation(&conversation)?.messages;
        // Without the question itself, which is right before its answer.
        let at = earlier.iter().position(|m| m.id == id).unwrap_or(0);
        earlier.truncate(at.saturating_sub(1));
        let settings = self.store.settings()?;
        let speech = desk.beside || desk.shared;
        let model = self.model(&mut desk.model, &settings, Use::Answer, &cancel)?;
        let used = used_model(model);
        let beside = Beside {
            text: model.descriptor().memory_bytes,
            speech,
        };
        let (search, mut known) = (&mut desk.search, Known::new());
        let mut near = |wish: &Near| self.near(wish, search, &mut known, beside, &cancel);
        let mut tell = |step: Step| match step {
            Step::Reads(meeting) => {
                if let Some(question) = lock(&self.questions).find(id) {
                    question.read.insert(meeting.to_owned());
                }
            }
            Step::Writing => state(MessageState::Writing),
            Step::SoFar(text, sources) => {
                match lock(&self.questions).find(id) {
                    Some(question) => {
                        text.clone_into(&mut question.text);
                        sources.clone_into(&mut question.sources);
                    }
                    None => return,
                }
                (self.events)(Event::AssistantWriting(AssistantWriting {
                    conversation_id: conversation.clone(),
                    message_id: id.to_owned(),
                    text: text.to_owned(),
                }));
            }
        };
        let live = (self.live)();
        let mut mind = Mind {
            model,
            store: &self.store,
            live: live.as_ref(),
            cancel: &cancel,
            tell: &mut tell,
            near: &mut near,
            may_see: may_see(&settings, Use::Answer),
        };
        let reply = assistant::answer(&mut mind, Asked { ask, earlier })?;
        Ok(FinishedAnswer {
            text: reply.text,
            state: MessageState::Done,
            sources: reply.sources,
            changes: reply.changes,
            model: Some(used),
            read: vec![],
        })
    }
}
