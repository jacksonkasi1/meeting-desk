//! Whether corrected words still say what was said. Nobody looks at them
//! first, so a correction may change the form of a word, its spelling and the
//! small words of grammar, and nothing else: no other word, no other person,
//! no "not" more or less, and no other order.

use crate::learn::sound::distance;

/// They only carry the grammar, so they may come and go.
const SMALL: &[&str] = &[
    "a", "an", "the", "is", "are", "am", "was", "were", "be", "been", "being", "to", "of", "in",
    "on", "at", "for", "and", "that", "do", "does", "did", "has", "have", "had", "it", "s", "so",
    "with", "by", "as", "there",
];

/// They may only go.
const FILLERS: &[&str] = &[
    "um",
    "umm",
    "uh",
    "uhh",
    "uhm",
    "er",
    "erm",
    "ah",
    "eh",
    "hmm",
    "mm",
    "mhm",
    "like",
    "okay",
    "ok",
    "well",
    "basically",
    "actually",
    "you know",
    "i mean",
];

/// One letter makes another word of these: who, whether, and when.
const EXACT: &[&str] = &[
    "i", "me", "my", "mine", "you", "your", "yours", "he", "him", "his", "she", "her", "hers",
    "we", "us", "our", "ours", "they", "them", "their", "theirs", "this", "these", "those", "not",
    "no", "never", "none", "nothing", "without", "can", "could", "may", "might", "must", "shall",
    "should", "will", "would", "then", "than", "when", "where", "what", "who", "how", "why",
    "more", "most", "less", "last", "late", "all", "any", "some",
];

/// Said while counting the points of a list. The mark says it instead.
const COUNTERS: &[&str] = &[
    "number", "first", "firstly", "second", "secondly", "third", "thirdly", "fourth", "fifth",
    "next", "finally", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine",
    "ten", "point",
];
/// "and then the pile number one"
const LONGEST_COUNT: usize = 6;

const LONG_FORMS: &[(&str, &str)] = &[
    ("can't", "can not"),
    ("cannot", "can not"),
    ("cant", "can not"),
    ("won't", "will not"),
    ("dont", "do not"),
    ("didnt", "did not"),
    ("doesnt", "does not"),
    ("isnt", "is not"),
    ("im", "i am"),
    ("gonna", "going to"),
    ("wanna", "want to"),
];

fn words(text: &str) -> Vec<String> {
    let text = text.to_lowercase().replace('’', "'");
    let mut out = vec![];
    for word in text.split_whitespace() {
        let word = word.trim_matches(|c: char| c != '\'' && c.is_ascii_punctuation());
        let long = LONG_FORMS.iter().find(|(short, _)| *short == word);
        let word = match long {
            Some((_, long)) => (*long).to_owned(),
            None => word
                .replace("n't", " not")
                .replace("'ll", " will")
                .replace("'re", " are")
                .replace("'ve", " have")
                .replace("'m", " am"),
        };
        let parts = word.split(|c: char| c.is_whitespace() || c.is_ascii_punctuation());
        out.extend(parts.filter(|w| !w.is_empty()).map(str::to_owned));
    }
    out
}

/// The same word, or another form or spelling of it.
fn is_same(a: &str, b: &str) -> bool {
    if a == b {
        return true;
    }
    let exact = |w: &str| EXACT.contains(&w) || w.chars().any(char::is_numeric);
    if exact(a) || exact(b) {
        return false;
    }
    let (one, other) = (a.chars().count(), b.chars().count());
    let (short, long) = (one.min(other), one.max(other));
    let shared = a.chars().zip(b.chars()).take_while(|(a, b)| a == b).count();
    let form = short >= 3 && shared + 1 >= short.max(4) && long - short <= 3;
    form || short >= 4 && distance(a, b) <= (long / 4).max(1)
}

fn is_small(word: &str) -> bool {
    SMALL.contains(&word)
}

/// `takes_back` is for a speaker who corrected themself, so that words are
/// rightly missing. `listed` is for a list that was made of what they counted.
pub fn is_faithful(before: &str, after: &str, takes_back: bool, listed: bool) -> bool {
    let (old, new) = (words(before), words(after));
    let mut at = 0;
    for word in &new {
        match old[at..].iter().position(|w| is_same(w, word)) {
            // A small one may stand for one that comes much later.
            Some(n) if n == 0 || !is_small(word) => at += n + 1,
            _ if is_small(word) => {}
            _ => return false,
        }
    }
    takes_back || keeps_all(&old, &new, listed)
}

/// Only fillers, repeated words and the counting of points are missing.
fn keeps_all(old: &[String], new: &[String], listed: bool) -> bool {
    let is_there = |w: &String| new.iter().any(|n| is_same(w, n));
    let mut run: Vec<&str> = vec![];
    let mut fits = true;
    let mut close = |run: &mut Vec<&str>| {
        let counted = listed
            && run.len() <= LONGEST_COUNT
            && run
                .iter()
                .any(|w| COUNTERS.contains(w) || w.parse::<u8>().is_ok());
        let said = run.join(" ");
        let filler =
            FILLERS.contains(&&*said) || run.iter().all(|w| is_small(w) || FILLERS.contains(w));
        fits &= counted || filler;
        run.clear();
    };
    for word in old {
        if is_there(word) {
            close(&mut run);
        } else {
            run.push(word);
        }
    }
    close(&mut run);
    fits
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ok(before: &str, after: &str) -> bool {
        is_faithful(before, after, false, false)
    }

    #[test]
    fn grammar_and_spelling_may_change() {
        for (before, after) in [
            (
                "um the train leave on 3 March",
                "The train leaves on 3 March.",
            ),
            (
                "can you you send me the the file",
                "Can you send me the file?",
            ),
            ("I dont know what he want", "I don't know what he wants."),
            (
                "what I'm trying to say need to be okay",
                "What I am trying to say needs to be okay.",
            ),
            (
                "like we has recieved it yesterday",
                "We have received it yesterday.",
            ),
            ("we are gonna meet", "We are going to meet."),
            ("நாளை கூட்டம் இருக்கு", "நாளை கூட்டம் இருக்கு."),
        ] {
            assert!(ok(before, after), "{before} -> {after}");
        }
    }

    /// Two that were really written, and what else a model likes to do.
    #[test]
    fn what_was_meant_may_not() {
        for (before, after) in [
            (
                "Like could you please tell me that Hindi word in English letters so I can understand what I'm trying to say",
                "Could you please provide the Hindi word in English letters so that I may understand what I am trying to say?",
            ),
            (
                "please that Hindi word give me in English letters",
                "Please provide the Hindi word so that I may give you the English translation.",
            ),
            ("what I'm trying to say need to be okay", "What I am trying to convey needs to be acceptable."),
            ("I will not come", "I will come."),
            ("I will come", "I will not come."),
            ("I can come", "I can't come."),
            ("send me the file", "Send you the file."),
            ("Asha pays Ravi", "Ravi pays Asha."),
            ("call Asha today and buy milk", "Call Asha today."),
            ("what is the capital of France", "The capital of France is Paris."),
            ("we could go there", "We should go there."),
        ] {
            assert!(!ok(before, after), "{before} -> {after}");
        }
    }

    #[test]
    fn a_list_leaves_out_only_the_counting() {
        let said = "The pile number one, I have to call Asha today, and pile number two, I have to send it.";
        let list = "I have to call Asha today.\nI have to send it.";
        assert!(is_faithful(said, list, false, true));
        assert!(!is_faithful(
            said,
            "I have to call Asha today.",
            false,
            true
        ));
        assert!(!is_faithful(said, list, false, false));
        assert!(is_faithful(
            "send it to Ravi no sorry to Asha",
            "Send it to Asha.",
            true,
            false
        ));
    }
}
