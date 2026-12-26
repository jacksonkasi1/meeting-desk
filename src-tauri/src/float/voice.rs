//! What can be done with the voice besides dictating: typing the last text
//! again, changing a selected one, and learning a corrected word.

use super::control::Input;
use super::offer::Offer;
use super::{access, apps, last_text, learn, lock, target, Desk, Float, Msg, QUICK};
use crate::state::App;
use md_engine::{changed_words, dictation_again_in, Change};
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

    /// Asks about a corrected word, or lets it wait for its turn behind the
    /// one that is asked about now.
    pub(super) fn offer_word(&mut self, change: Change) {
        if !self.learns || self.control.is_busy() {
            return;
        }
        let word = &change.word;
        let pair = (word.heard.to_lowercase(), word.write.to_lowercase());
        if self.offered.contains(&pair) {
            return;
        }
        // The same words corrected once more: they had not finished, so what
        // was asked or saved for them is not what they meant.
        self.take_back(&change.was);
        self.offered.insert(pair);
        if self.offer.is_none() {
            self.offer = Some(Offer::new(change, Instant::now()));
        } else if self.waiting.len() < MOST_WAITING {
            self.waiting.push_back(change);
        }
    }

    /// Forgets what was made of these words before, also in the dictionary.
    fn take_back(&mut self, was: &str) {
        self.waiting.retain(|change| change.was != was);
        if self.offer.as_ref().is_some_and(|offer| offer.was == was) {
            self.offer = None;
        }
        let mut learned = lock(&self.float.shared.learned);
        let Some(at) = learned.iter().position(|(known, _)| known == was) else {
            return;
        };
        let (_, word) = learned.remove(at);
        drop(learned);
        let store = &self.app.state::<App>().engine.store;
        match store.change_settings(|s| s.dictionary.retain(|w| *w != word)) {
            Ok(_) => {
                let _ = self.app.emit("settings-changed", ());
            }
            Err(e) => log::warn!("a corrected word was not taken back: {:?}", e.code),
        }
    }

    /// The next corrected word, once the one before has had its time.
    pub(super) fn next_offer(&mut self) {
        self.offer = None;
        if let Some(change) = self.waiting.pop_front() {
            self.offer = Some(Offer::new(change, Instant::now()));
        }
    }

    /// Something else is to be shown, and nobody said no: the names that were
    /// misheard are saved, and what would only have been asked about is not.
    pub(super) fn save_offer(&mut self) {
        let offer = self.offer.take().filter(Offer::saves_itself);
        let sure = |change: Change| change.is_sure.then_some((change.word, change.was));
        let waiting = self.waiting.drain(..).filter_map(sure);
        let words: Vec<(DictionaryWord, String)> = offer
            .map(|offer| (offer.word, offer.was))
            .into_iter()
            .chain(waiting)
            .collect();
        if words.is_empty() {
            return;
        }
        let store = &self.app.state::<App>().engine.store;
        for (word, was) in words {
            match add_word(store, &word) {
                Ok(()) => self.learned(was, word),
                Err(e) => log::warn!("a corrected word was not saved: {:?}", e.code),
            }
        }
        let _ = self.app.emit("settings-changed", ());
    }

    /// Remembered until the next dictation, in case they correct it again.
    fn learned(&self, was: String, word: DictionaryWord) {
        let mut learned = lock(&self.float.shared.learned);
        if learned.len() < MOST_LEARNED {
            learned.push((was, word));
        }
    }

    pub(super) fn learn(&mut self, answer: LearnAnswer) {
        let Some(offer) = &mut self.offer else {
            return;
        };
        let store = &self.app.state::<App>().engine.store;
        match answer {
            LearnAnswer::Close => self.next_offer(),
            LearnAnswer::Add if offer.is_added() => {}
            LearnAnswer::Add => match add_word(store, &offer.word) {
                Ok(()) => {
                    offer.add(Instant::now());
                    let (was, word) = (offer.was.clone(), offer.word.clone());
                    self.learned(was, word);
                    let _ = self.app.emit("settings-changed", ());
                }
                Err(error) => {
                    self.next_offer();
                    self.input(Input::Trouble { error, help: None });
                }
            },
            LearnAnswer::Undo => {
                let word = offer.word.clone();
                lock(&self.float.shared.learned).retain(|(_, known)| *known != word);
                let changed = store.change_settings(|s| s.dictionary.retain(|w| *w != word));
                self.next_offer();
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

/// Looks whether words just typed are corrected. See `learn.rs`. Blocks for
/// at most two minutes.
pub(super) fn watch(
    app: &AppHandle,
    float: &Float,
    target: target::Target,
    typed: &str,
    number: u32,
) {
    if target.is_own() {
        return;
    }
    let began = Instant::now();
    let goes_on = || float.is_watching(number) && target.is_in_front(app);
    let Some(field) = field(target, goes_on) else {
        return float.send(Msg::Looked(CorrectionLook::Unreadable));
    };
    let next = || {
        std::thread::sleep(learn::EVERY);
        goes_on().then(|| began.elapsed())
    };
    let rule = |before: &str, after: &str| to_learn(app, float, before, after);
    let tell = |change| {
        if float.is_watching(number) {
            float.send(Msg::Corrected(change));
        }
    };
    let look = learn::corrected(&field, typed, next, rule, tell);
    float.send(Msg::Looked(look));
}

/// How often an app that was just asked to describe its fields is looked at
/// until it does.
const WAKING: usize = 6;

/// The field with the cursor, if it says what it holds. An app built from a
/// web page is asked once to say so, and given a moment.
fn field(target: target::Target, goes_on: impl Fn() -> bool) -> Option<access::Watched> {
    let now = || target.watched().filter(access::Watched::answers);
    if let Some(field) = now() {
        return Some(field);
    }
    target.wake();
    (0..WAKING).find_map(|_| {
        std::thread::sleep(learn::EVERY);
        goes_on().then(now).flatten()
    })
}

/// The words that were corrected, if a person wants words to be learned.
pub(super) fn to_learn(app: &AppHandle, float: &Float, before: &str, after: &str) -> Vec<Change> {
    let Ok(settings) = app.state::<App>().engine.store.settings() else {
        return vec![];
    };
    if !settings.learn_words {
        return vec![];
    }
    let taken = |w: &DictionaryWord| {
        // What a voice shortcut waits for must not become another word.
        let is_part = |s: &VoiceShortcut| phrase_words(&s.say).contains(&w.heard.to_lowercase());
        settings.voice_shortcuts.iter().any(is_part)
    };
    // Without what was learned from this very text: corrected once more, it is
    // compared as if that had not been saved.
    let learned = lock(&float.shared.learned).clone();
    let mut dictionary = settings.dictionary.clone();
    dictionary.retain(|w| learned.iter().all(|(_, known)| known != w));
    let mut all = changed_words(before, after, &dictionary);
    all.retain(|c| !taken(&c.word));
    all
}

/// How many corrected words wait to be asked about, and of how many the
/// dictionary entry is remembered until the next dictation.
const MOST_WAITING: usize = 3;
const MOST_LEARNED: usize = 8;

/// Refused like a word a person adds in the settings.
fn add_word(store: &md_store::Store, word: &DictionaryWord) -> Result<()> {
    let mut words = store.settings()?.dictionary;
    words.push(word.clone());
    let words = checked_dictionary(words)?;
    store.change_settings(|s| s.dictionary = words.clone())?;
    Ok(())
}
