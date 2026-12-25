//! Which words people say anyway. The list is a file of macOS, read only when
//! a word looks like a name, so it takes no memory in between.

use std::collections::HashSet;

const WORDS: &str = "/usr/share/dict/words";

/// Whether this is an English word, also with a usual ending. Without the list
/// every word counts as one, so that none is replaced by mistake.
pub fn is_known(word: &str) -> bool {
    let word = word.to_lowercase();
    if !word.is_ascii() {
        return false;
    }
    let Ok(all) = std::fs::read_to_string(WORDS) else {
        return true;
    };
    is_in(&all, &word)
}

/// Those that are no English words, so probably names. None without the list.
pub fn unknown(mut words: Vec<String>) -> Vec<String> {
    if words.is_empty() {
        return words;
    }
    let Ok(all) = std::fs::read_to_string(WORDS) else {
        return vec![];
    };
    let forms: Vec<Vec<String>> = words.iter().map(|w| forms(&w.to_lowercase())).collect();
    let wanted: HashSet<&str> = forms.iter().flatten().map(String::as_str).collect();
    let there: HashSet<&str> = all.lines().filter(|w| wanted.contains(w)).collect();
    let mut forms = forms.iter();
    words.retain(|_| {
        let mut forms = forms.next().into_iter().flatten();
        !forms.any(|f| there.contains(f.as_str()))
    });
    words
}

fn is_in(all: &str, word: &str) -> bool {
    let forms = forms(word);
    all.lines().any(|known| forms.iter().any(|f| f == known))
}

/// The list has "report", not "reports".
fn forms(word: &str) -> Vec<String> {
    let mut out = vec![word.to_owned()];
    for end in ["s", "es", "d", "ed", "ing", "er", "est", "ly"] {
        let Some(stem) = word.strip_suffix(end).filter(|s| s.len() > 2) else {
            continue;
        };
        out.push(stem.to_owned());
        out.push(format!("{stem}e"));
        // "Stopped" and "tried".
        let letters = stem.as_bytes();
        if letters[letters.len() - 1] == letters[letters.len() - 2] {
            out.push(stem[..stem.len() - 1].to_owned());
        }
        if let Some(stem) = stem.strip_suffix('i') {
            out.push(format!("{stem}y"));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_word_is_known_in_its_usual_forms() {
        let all = "report\nstop\ntry\nmake\nKarthik\n";
        for word in [
            "report", "reports", "reported", "stopped", "tries", "making", "tried",
        ] {
            assert!(is_in(all, word), "{word}");
        }
        for word in ["karthik", "reporta", "st", ""] {
            assert!(!is_in(all, word), "{word}");
        }
    }
}
