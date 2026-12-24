//! "Send it" at the end of a dictation. What a person sends cannot be taken
//! back, so it has to stand by itself: "I will send it" is a sentence.

/// Before it they make it a part of the sentence.
#[rustfmt::skip]
const JOINED: &[&str] = &[
    "i", "we", "you", "they", "he", "she", "who", "to", "and", "or", "then", "not", "never",
    "don't", "can", "could", "will", "would", "should", "must", "may", "might", "please", "just",
    "i'll", "we'll", "you'll", "he'll", "she'll", "let's", "didn't", "won't", "can't", "did",
    "does", "do", "me", "us", "him", "her", "them", "when", "if", "before", "after", "until",
    "also", "even", "simply", "once", "but", "so", "say", "said", "says",
];
/// After them it is a point of a list, also in a sentence of its own.
#[rustfmt::skip]
const COUNTED: &[&str] = &[
    "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten", "point", "next",
    "first", "second", "third", "finally", "lastly",
];
/// "When it is ready, send it" asks somebody else.
const CONDITIONS: &[&str] = &[
    "when", "if", "once", "after", "before", "as", "please", "until", "whenever", "can", "could",
];

/// What was said before it, or None if it was not said.
pub fn without(heard: &str) -> Option<&str> {
    let heard = heard.trim();
    let plain = |word: &str| {
        word.trim_matches(|c: char| !c.is_alphanumeric())
            .to_lowercase()
            .replace('’', "'")
    };
    let mut words = heard.split_whitespace().rev();
    let (it, send) = (words.next()?, words.next()?);
    if plain(it) != "it" || plain(send) != "send" || !ends(it) || send.ends_with([',', '.']) {
        return None;
    }
    let from = send.as_ptr() as usize - heard.as_ptr() as usize;
    let before = heard[..from].trim_end();
    let Some(last) = before.split_whitespace().next_back() else {
        return Some("");
    };
    if last.ends_with('?') && send.starts_with(char::is_lowercase) {
        return None;
    }
    let new_sentence = last.ends_with(['.', '!', '?']);
    let last = plain(last);
    if COUNTED.contains(&&*last) || !new_sentence && JOINED.contains(&&*last) {
        return None;
    }
    // A sentence that has ended says nothing about this one.
    let sentence = before.rsplit(['.', '!', '?']).next().unwrap_or_default();
    let first = sentence.split_whitespace().next().map(plain);
    if first.is_some_and(|w| CONDITIONS.contains(&&*w)) {
        return None;
    }
    Some(before.trim_end_matches(','))
}

/// "Send it?" is a question.
fn ends(word: &str) -> bool {
    !word.ends_with(['?', ',', ':', ';', '"'])
}
