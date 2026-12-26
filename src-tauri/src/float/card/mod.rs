//! The card with a new version of a text that is selected in another app.
//! See docs/writing.md.
//!
//! The selected text is read when a person presses the shortcut, and once
//! more right before it is replaced. It is kept in memory while the card is
//! open and nowhere else, never logged, and sent nowhere unless they chose
//! an online model for exactly this.

pub mod place;

use super::check::found::{corrected, worth_showing, Found, Known};
use super::check::spell;
use super::control::Outcome;
use super::target::{self, Target, Way};
use super::{access, apps, clipboard, on_main, panel, windows};
use crate::state::App;
use md_types::*;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager};
use zeroize::Zeroizing;

/// Until the app in front has the keyboard again.
const HANDED_BACK: Duration = Duration::from_millis(150);

/// What the one card holds. Shared by the commands of its page.
#[derive(Default)]
pub struct Cards(Mutex<Card>);

#[derive(Default)]
struct Card {
    /// Another number for every selection.
    id: u32,
    target: Option<Target>,
    selected: Option<Zeroizing<String>>,
    /// What the card shows now: the selection, or a new version of it.
    text: Option<Zeroizing<String>>,
    found: Vec<Found>,
    /// Words a person does not want marked on this card.
    dismissed: Vec<String>,
    trouble: Option<(AppError, Option<DictationHelp>)>,
    was_allowed: bool,
}

impl Cards {
    fn lock(&self) -> MutexGuard<'_, Card> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

fn cards(app: &AppHandle) -> &Cards {
    app.state::<Cards>().inner()
}

fn gone() -> AppError {
    AppError::new(ErrorCode::InvalidState, "This text is no longer open.")
        .with_action("Select the text again.")
}

/// Reads the selected text and shows its card. Returns at once.
pub fn open(app: &AppHandle) {
    let app = app.clone();
    let started = std::thread::Builder::new()
        .name("rewrite-card".into())
        .spawn(move || show(&app));
    if started.is_err() {
        log::warn!("the card for selected text could not open");
    }
}

fn show(app: &AppHandle) {
    let engine = &app.state::<App>().engine;
    engine.cancel_revision();
    let settings = engine.store.settings().unwrap_or_default();
    let read = selection(app);
    let place = read
        .as_ref()
        .ok()
        .and_then(|(target, _)| target.selected_place());
    let mut card = Card {
        was_allowed: settings.floating.accessibility_was_allowed,
        ..Card::default()
    };
    match read {
        Ok((target, text)) => {
            card.target = Some(target);
            card.found = check(app, &text, &settings, &[]);
            card.selected = Some(text.clone());
            card.text = Some(text);
        }
        Err(error) => {
            let help =
                (error.code == ErrorCode::PermissionDenied).then_some(DictationHelp::AllowTyping);
            card.trouble = Some((error, help));
        }
    }
    {
        let mut open = cards(app).lock();
        card.id = open.id.wrapping_add(1);
        *open = card;
    }
    on_main(app, move |app| {
        windows::open(app, windows::REWRITE);
        if let Some(window) = app.get_webview_window(windows::REWRITE) {
            panel::place_card(&window, place);
        }
    });
    let _ = app.emit_to(windows::REWRITE, "rewrite-card", ());
}

/// The text that is selected in the app in front, and that app.
fn selection(app: &AppHandle) -> Result<(Target, Zeroizing<String>)> {
    if !access::allowed() {
        let message = "Meeting Desk may not read or change the selected text.";
        return Err(AppError::new(ErrorCode::PermissionDenied, message)
            .with_action("Allow Accessibility for Meeting Desk, then try again."));
    }
    let none = || {
        AppError::new(ErrorCode::InvalidInput, "No text is selected.")
            .with_action("Select text in a text field of another app, then try again.")
    };
    let target = target::now(app).filter(|t| !t.is_own()).ok_or_else(none)?;
    let kind = apps::kind(target.app(app).id.as_deref());
    if !matches!(kind, apps::Kind::Ordinary | apps::Kind::Editor) {
        let message = "Selected text is not read in this app.";
        return Err(AppError::new(ErrorCode::InvalidInput, message));
    }
    let text = target.selected().map_err(|why| match why {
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
    })?;
    Ok((target, text))
}

/// The mistakes worth showing. Blocks for a moment: macOS checks on the main
/// thread.
fn check(app: &AppHandle, text: &str, settings: &Settings, dismissed: &[String]) -> Vec<Found> {
    let known = known(settings, dismissed);
    let checked = Zeroizing::new(text.to_owned());
    let found = on_main(app, move |_| spell::mistakes(&checked, true));
    worth_showing(text, found.unwrap_or_default(), &known)
}

/// A person's own words: those they added here, and the names of their
/// dictionary for dictation.
pub fn known(settings: &Settings, dismissed: &[String]) -> Known {
    let own = settings.typing_check.words.iter().map(String::as_str);
    let names = settings.dictionary.iter().map(|w| &*w.write);
    Known::new(own.chain(names).chain(dismissed.iter().map(String::as_str)))
}

impl Card {
    fn shown(&self) -> Option<RewriteText> {
        let text = self.text.as_ref()?;
        Some(RewriteText {
            text: text.to_string(),
            issues: self.found.iter().map(Found::issue).collect(),
            changed: self.selected.as_ref() != Some(text),
        })
    }

    fn of(&self, id: u32) -> Result<(&Zeroizing<String>, &Zeroizing<String>)> {
        match (&self.selected, &self.text) {
            (Some(selected), Some(text)) if self.id == id => Ok((selected, text)),
            _ => Err(gone()),
        }
    }
}

/// All the page shows.
pub fn card(app: &AppHandle) -> RewriteCard {
    let engine = &app.state::<App>().engine;
    let settings = engine.store.settings().unwrap_or_default();
    let remembers = settings.writing_memory.on;
    let (model, no_model) = match engine.reviser() {
        Ok(model) => (Some(model), None),
        Err(error) => (None, Some(error)),
    };
    let card = cards(app).lock();
    let (trouble, help) = card.trouble.clone().unzip();
    RewriteCard {
        id: card.id,
        text: card.shown(),
        trouble,
        help: help.flatten(),
        model,
        no_model,
        remembers,
        appearance: settings.appearance,
    }
}

/// Puts `text` on the card, with its mistakes, if the card is still the same.
fn put(app: &AppHandle, id: u32, text: Zeroizing<String>) -> Result<RewriteText> {
    let settings = app.state::<App>().engine.store.settings()?;
    let dismissed = cards(app).lock().dismissed.clone();
    let found = check(app, &text, &settings, &dismissed);
    let mut card = cards(app).lock();
    card.of(id)?;
    card.text = Some(text);
    card.found = found;
    card.shown().ok_or_else(gone)
}

/// A new version of the selected text. Blocks until it is written.
pub fn run(app: &AppHandle, id: u32, request: &RewriteRequest) -> Result<RewriteText> {
    let selected = cards(app).lock().of(id)?.0.clone();
    let new = app.state::<App>().engine.revise(&selected, request)?;
    put(app, id, new)
}

/// Back to the text as it was selected.
pub fn reset(app: &AppHandle, id: u32) -> Result<RewriteText> {
    app.state::<App>().engine.cancel_revision();
    let selected = cards(app).lock().of(id)?.0.clone();
    put(app, id, selected)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Deserialize)]
#[serde(rename_all = "snake_case", tag = "kind")]
pub enum Answer {
    /// Take this suggestion.
    Fix { suggestion: usize },
    /// The word is right, from now on and everywhere.
    Know,
    /// Not on this card.
    Dismiss,
}

/// What a person does with one of the marked mistakes.
pub fn answer(app: &AppHandle, id: u32, issue: usize, answer: Answer) -> Result<RewriteText> {
    let (text, found) = {
        let card = cards(app).lock();
        let (_, text) = card.of(id)?;
        let found = card.found.get(issue).cloned().ok_or_else(gone)?;
        (text.clone(), found)
    };
    let text = match answer {
        Answer::Fix { suggestion } => {
            let new = found.suggestions.get(suggestion);
            let new = new.and_then(|new| corrected(&text, &found, new));
            Zeroizing::new(new.ok_or_else(gone)?)
        }
        Answer::Know => {
            let store = &app.state::<App>().engine.store;
            store.change_settings(|s| {
                s.typing_check.add(&found.word);
            })?;
            let _ = app.emit("settings-changed", ());
            super::check::settings_changed(app);
            text
        }
        Answer::Dismiss => {
            cards(app).lock().dismissed.push(found.word.clone());
            text
        }
    };
    put(app, id, text)
}

/// Writes the text of the card in place of the selection. Blocks while it is
/// typed.
pub fn insert(app: &AppHandle, id: u32) -> Result<RewriteInserted> {
    let (target, selected, text, was_allowed) = {
        let card = cards(app).lock();
        let (selected, text) = card.of(id)?;
        (
            card.target,
            selected.clone(),
            text.clone(),
            card.was_allowed,
        )
    };
    // Its own window has the keyboard, and the text must go to the other one.
    on_main(app, |app| {
        if let Some(window) = app.get_webview_window(windows::REWRITE) {
            let _ = window.hide();
        }
    });
    std::thread::sleep(HANDED_BACK);
    let way = Way {
        target,
        was_allowed,
        before: None,
        replaces: Some(selected),
    };
    let (outcome, _) = target::insert(app, &way, &text);
    let inserted = match outcome {
        Outcome::Typed => RewriteInserted::Replaced,
        Outcome::Copied(_) => RewriteInserted::Copied,
        Outcome::Kept(_) => RewriteInserted::Kept,
    };
    if inserted == RewriteInserted::Replaced {
        remember(app, &text);
        close(app);
    } else {
        // It says what happened instead.
        on_main(app, |app| {
            if let Some(window) = app.get_webview_window(windows::REWRITE) {
                panel::show(&window);
            }
        });
    }
    Ok(inserted)
}

/// An accepted text is an example of how this person writes, if they turned
/// the writing memory on.
fn remember(app: &AppHandle, text: &str) {
    let store = &app.state::<App>().engine.store;
    if !store.settings().is_ok_and(|s| s.writing_memory.on) {
        return;
    }
    let learned = std::cell::Cell::new(false);
    let changed = store.change_settings(|s| learned.set(s.writing_memory.learn(text)));
    match changed {
        Ok(_) if learned.get() => {
            let _ = app.emit("settings-changed", ());
        }
        Ok(_) => {}
        Err(e) => log::warn!("an accepted text was not remembered: {:?}", e.code),
    }
}

pub fn copy(app: &AppHandle, id: u32) -> Result<()> {
    let text = cards(app).lock().of(id)?.1.clone();
    match clipboard::write(&text) {
        true => Ok(()),
        false => Err(AppError::internal("The text could not be copied.")),
    }
}

/// Forgets the text and hides the card.
pub fn close(app: &AppHandle) {
    app.state::<App>().engine.cancel_revision();
    {
        let mut card = cards(app).lock();
        *card = Card {
            id: card.id,
            ..Card::default()
        };
    }
    on_main(app, |app| {
        if let Some(window) = app.get_webview_window(windows::REWRITE) {
            windows::close(&window);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_card_answers_only_for_the_text_it_shows() {
        let mut card = Card {
            id: 3,
            ..Card::default()
        };
        assert!(card.of(3).is_err(), "nothing was read");
        assert!(card.shown().is_none());
        card.selected = Some(Zeroizing::new("old".into()));
        card.text = card.selected.clone();
        assert!(card.of(3).is_ok());
        assert_eq!(card.of(2).unwrap_err().code, ErrorCode::InvalidState);
        assert!(!card.shown().unwrap().changed);
        card.text = Some(Zeroizing::new("new".into()));
        assert!(card.shown().unwrap().changed);
    }

    #[test]
    fn a_persons_own_words_are_known_to_the_check() {
        let mut settings = Settings::default();
        settings.typing_check.words = vec!["Kotak".into()];
        settings.dictionary = vec![DictionaryWord {
            heard: "car thick".into(),
            write: "Karthik".into(),
        }];
        let text = "Karthik and Kotak and Asha and recieve the long file today.";
        let found = |word: &str| Found {
            kind: IssueKind::Spelling,
            from: text.find(word).unwrap(),
            length: word.len(),
            word: word.into(),
            suggestions: vec![],
            note: None,
        };
        let all = || {
            vec![
                found("Karthik"),
                found("Kotak"),
                found("Asha"),
                found("recieve"),
            ]
        };
        let known = known(&settings, &["Asha".into()]);
        let shown = worth_showing(text, all(), &known);
        assert_eq!(shown.len(), 1);
        assert_eq!(shown[0].word, "recieve");
    }
}
