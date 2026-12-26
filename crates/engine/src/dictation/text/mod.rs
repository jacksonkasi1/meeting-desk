//! From what was heard to what is typed: the voice shortcuts are set aside
//! first, then come the form, the dictionary and the signs, and what a text
//! model may still improve. Pure rules, in one place, so that everything a
//! person can say works together in one dictation.

mod markup;
mod send;
mod shortcuts;
#[cfg(test)]
mod tests;

use super::form::{self, symbols};
use crate::dictionary::Dictionary;
use md_types::*;
use shortcuts::Stored;
use std::fmt;
use zeroize::Zeroizing;

/// A finished dictation.
#[derive(Clone, PartialEq)]
pub struct Dictated {
    pub text: Zeroizing<String>,
    /// As the rules left it, before a text model improved it.
    pub spoken: Zeroizing<String>,
    /// "Send it" was said at the end, or everything is sent, so Return is to follow. Without a text,
    /// it is meant for what is already there.
    pub send: bool,
}

impl fmt::Debug for Dictated {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Dictated({} bytes, {})", self.text.len(), self.send)
    }
}

/// Written by the rules, with a mark in place of every stored text.
pub struct Prepared {
    marked: Zeroizing<String>,
    stored: Stored,
    dictionary: Dictionary,
    send: bool,
    auto_send: bool,
}

pub fn prepared(heard: &str, settings: &Settings) -> Prepared {
    let writing = &settings.writing;
    let send = (writing.send_by_voice || writing.auto_send)
        .then(|| send::without(heard))
        .flatten();
    let words = send.unwrap_or(heard);
    let (marked, stored) = shortcuts::set_aside(words, &settings.voice_shortcuts);
    let dictionary = Dictionary::new(&settings.dictionary);
    let mut text = Zeroizing::new(marked);
    if writing.format {
        text = Zeroizing::new(form::formed(&text));
    }
    text = Zeroizing::new(dictionary.apply_to_speech(&text, settings.match_similar_words));
    if writing.symbols {
        text = Zeroizing::new(symbols::written(&text));
    }
    Prepared {
        marked: text,
        stored,
        dictionary,
        send: send.is_some(),
        auto_send: writing.auto_send,
    }
}

impl Dictated {
    /// As this app shows it: bold only where it is known to be shown.
    pub fn shown_in(mut self, app: Option<&str>) -> Self {
        if markup::is_shown_in(app) {
            self.text = Zeroizing::new(markup::with_bold_names(&self.text));
        }
        self
    }
}

/// A dictation of before, for the app in front now.
pub fn again_in(text: &str, app: Option<&str>) -> Zeroizing<String> {
    Zeroizing::new(match markup::is_shown_in(app) {
        true => text.to_owned(),
        false => markup::without_bold_names(text),
    })
}

impl Prepared {
    /// What a text model may improve. None if there is nothing: signs, a
    /// command and stored texts are right as they are.
    pub fn to_improve(&self) -> Option<&str> {
        let without = self.stored.without_marks(&self.marked);
        (!symbols::is_finished(&without)).then_some(&*self.marked)
    }

    /// `improved` counts only with everything that has to be in it.
    pub fn finished(self, improved: Option<Zeroizing<String>>) -> Dictated {
        let whole = |new: &Zeroizing<String>| {
            self.dictionary.is_kept(&self.marked, new)
                && symbols::are_kept(&self.marked, new)
                && self.stored.are_kept(new)
        };
        let spoken = Zeroizing::new(self.stored.put_back(&self.marked));
        let text = match improved.filter(whole) {
            Some(new) => Zeroizing::new(self.stored.put_back(&new)),
            None => spoken.clone(),
        };
        Dictated {
            // Nothing was said, so nothing is sent.
            send: self.send || self.auto_send && !text.trim().is_empty(),
            text,
            spoken,
        }
    }
}
