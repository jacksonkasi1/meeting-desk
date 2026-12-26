//! What can be done with the voice besides dictating: typing the last text
//! again, changing a selected one, and learning a corrected word.

use super::control::Input;
use super::offer::Offer;
use super::{access, apps, last_text, learn, target, Desk, Float, Msg, QUICK};
use crate::state::App;
use md_engine::{changed_word, dictation_again_in, Change};
use md_types::*;
use std::time::Instant;
use tauri::{AppHandle, Emitter, Manager};
use zeroize::Zeroizing;

impl Desk {
    /// Types the last text where the cursor is now.
    pub(super) fn paste_last(&mut self) {
        if self.control.is_busy() {
            return;
        }
        self.check_access();
        self.save_offer();
        self.target = target::now(&self.app);
        self.before = None;
        self.selected = None;
        self.repeats = true;
        self.app_in_front = apps::Known::default();
        self.circle_at = Some(Instant::now() + QUICK);
        // Signs that the app it was written for shows as bold stay there.
        let front = self.target.and_then(|t| t.app(&self.app).id);
        let text = last_text(&self.app).map(|t| dictation_again_in(&t, front.as_deref()));
        self.input_with_own(|own| Input::Again { own, text });
    }

    /// Reads the selected text and listens for what to do with it. The next
    /// press ends it, as with a dictation.
    pub(super) fn rewrite(&mut self) {
        if self.control.is_busy() {
            return self.input(Input::Rewrite);
        }
        self.check_access();
        match self.selection() {
            Ok(text) => {
                self.selected = Some(text);
                self.input(Input::Rewrite);
            }
            Err(error) => {
                let help = match error.code {
                    ErrorCode::PermissionDenied => Some(DictationHelp::AllowTyping),
                    ErrorCode::ModelMissing => Some(DictationHelp::ChooseModel),
                    _ => None,
                };
                self.input(Input::Trouble { error, help });
            }
        }
    }

    fn selection(&self) -> Result<Zeroizing<String>> {
        if !self.allowed {
            let message = "Meeting Desk may not read or change the selected text.";
            return Err(AppError::new(ErrorCode::PermissionDenied, message));
        }
        // Before anything is read, and before anybody speaks in vain.
        self.app.state::<App>().engine.can_change_text()?;
        let none = || {
            AppError::new(ErrorCode::InvalidInput, "No text is selected.")
                .with_action("Select text in a text field of another app, then try again.")
        };
        let target = target::now(&self.app).filter(|t| !t.is_own());
        let target = target.ok_or_else(none)?;
        let kind = apps::kind(target.app(&self.app).id.as_deref());
        if !matches!(kind, apps::Kind::Ordinary | apps::Kind::Editor) {
            let message = "Selected text is not read in this app.";
            return Err(AppError::new(ErrorCode::InvalidInput, message));
        }
        target.selected().map_err(|why| match why {
            access::NotSelected::Password => {
                AppError::new(ErrorCode::InvalidInput, "This is a password field.")
            }
            access::NotSelected::Nothing => none(),
            access::NotSelected::TooLong => AppError::new(
                ErrorCode::InvalidInput,
                format!(
                    "More than {} letters are selected.",
                    target::LONGEST_SELECTION
                ),
            )
            .with_action("Select less text, then try again."),
        })
    }

    pub(super) fn offer_word(&mut self, change: Change) {
        let word = &change.word;
        let pair = (word.heard.to_lowercase(), word.write.to_lowercase());
        if self.learns && !self.control.is_busy() && self.offered.insert(pair) {
            // The one before was not refused.
            self.save_offer();
            self.offer = Some(Offer::new(change, Instant::now()));
        }
    }

    /// Something else is to be shown, and nobody said no.
    pub(super) fn save_offer(&mut self) {
        let Some(offer) = self.offer.take().filter(Offer::saves_itself) else {
            return;
        };
        match add_word(&self.app.state::<App>().engine.store, &offer.word) {
            Ok(()) => {
                let _ = self.app.emit("settings-changed", ());
            }
            Err(e) => log::warn!("a corrected word was not saved: {:?}", e.code),
        }
    }

    pub(super) fn learn(&mut self, answer: LearnAnswer) {
        let Some(offer) = &mut self.offer else {
            return;
        };
        let store = &self.app.state::<App>().engine.store;
        match answer {
            LearnAnswer::Close => self.offer = None,
            LearnAnswer::Add if offer.is_added() => {}
            LearnAnswer::Add => match add_word(store, &offer.word) {
                Ok(()) => {
                    offer.add(Instant::now());
                    let _ = self.app.emit("settings-changed", ());
                }
                Err(error) => {
                    self.offer = None;
                    self.input(Input::Trouble { error, help: None });
                }
            },
            LearnAnswer::Undo => {
                let word = offer.word.clone();
                self.offer = None;
                let changed = store.change_settings(|s| s.dictionary.retain(|w| *w != word));
                match changed {
                    Ok(_) => {
                        let _ = self.app.emit("settings-changed", ());
                    }
                    Err(error) => self.input(Input::Trouble { error, help: None }),
                }
            }
        }
    }
}

/// Looks whether one of the words just typed is corrected. See `learn.rs`.
/// Blocks for at most two minutes.
pub(super) fn watch(
    app: &AppHandle,
    float: &Float,
    target: target::Target,
    typed: &str,
    number: u32,
) {
    let Some(field) = target.watched() else {
        if !target.is_own() {
            float.send(Msg::Looked(CorrectionLook::Unreadable));
        }
        return;
    };
    let next = || {
        std::thread::sleep(learn::EVERY);
        float.is_watching(number) && target.is_in_front(app)
    };
    let rule = |before: &str, after: &str| to_learn(app, before, after);
    let tell = |change| {
        if float.is_watching(number) {
            float.send(Msg::Corrected(change));
        }
    };
    let look = learn::corrected(&field, typed, next, rule, tell);
    float.send(Msg::Looked(look));
}

/// The word that was corrected, if a person wants words to be learned.
pub(super) fn to_learn(app: &AppHandle, before: &str, after: &str) -> Option<Change> {
    let settings = app.state::<App>().engine.store.settings().ok()?;
    if !settings.learn_words {
        return None;
    }
    let taken = |w: &DictionaryWord| {
        // What a voice shortcut waits for must not become another word.
        let is_part = |s: &VoiceShortcut| phrase_words(&s.say).contains(&w.heard.to_lowercase());
        settings.voice_shortcuts.iter().any(is_part)
    };
    changed_word(before, after, &settings.dictionary).filter(|c| !taken(&c.word))
}

/// Refused like a word a person adds in the settings.
fn add_word(store: &md_store::Store, word: &DictionaryWord) -> Result<()> {
    let mut words = store.settings()?.dictionary;
    words.push(word.clone());
    let words = checked_dictionary(words)?;
    store.change_settings(|s| s.dictionary = words.clone())?;
    Ok(())
}
