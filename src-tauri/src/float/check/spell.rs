//! Spelling and grammar by macOS's own checker. It works offline, needs no
//! model and no permission, and is the one every text field of the Mac uses.
//! Nothing that is checked is kept by us.

use super::found::Found;
use md_types::IssueKind;
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2_app_kit::NSSpellChecker;
use objc2_foundation::{
    NSArray, NSDictionary, NSRange, NSString, NSTextCheckingResult, NSTextCheckingType, NSValue,
};

/// Suggestions shown for one word.
const GUESSES: usize = 4;

/// Everything macOS finds in `text`, in the order of the text. Places count
/// UTF-16 units. Call it on the main thread: AppKit's checker is shared.
pub fn mistakes(text: &str, grammar: bool) -> Vec<Found> {
    let checker = NSSpellChecker::sharedSpellChecker();
    // People write in more than one language.
    checker.setAutomaticallyIdentifiesLanguages(true);
    let string = NSString::from_str(text);
    let whole = NSRange::new(0, string.length());
    let mut types = NSTextCheckingType::Spelling;
    if grammar {
        types |= NSTextCheckingType::Grammar;
    }
    // SAFETY: no options, no orthography and no word count are asked for, and
    // the range is that of the string.
    let results = unsafe {
        checker.checkString_range_types_options_inSpellDocumentWithTag_orthography_wordCount(
            &string,
            whole,
            types.0,
            None,
            0,
            None,
            std::ptr::null_mut(),
        )
    };
    let mut found = vec![];
    for result in results.iter() {
        let kind = result.resultType();
        if kind == NSTextCheckingType::Spelling {
            found.extend(misspelled(&checker, &string, &result));
        } else if kind == NSTextCheckingType::Grammar {
            found.extend(ungrammatical(&string, &result));
        }
    }
    found.sort_by_key(|f| f.from);
    found
}

fn part(string: &NSString, range: NSRange) -> Option<String> {
    let inside = range.location.checked_add(range.length)? <= string.length();
    (inside && range.length > 0).then(|| string.substringWithRange(range).to_string())
}

fn misspelled(
    checker: &NSSpellChecker,
    string: &NSString,
    result: &NSTextCheckingResult,
) -> Option<Found> {
    let range = result.range();
    let word = part(string, range)?;
    let guesses = checker
        .guessesForWordRange_inString_language_inSpellDocumentWithTag(range, string, None, 0);
    let suggestions = guesses.map_or_else(Vec::new, |g| words(&g));
    Some(Found {
        kind: IssueKind::Spelling,
        from: range.location,
        length: range.length,
        word,
        suggestions,
        note: None,
    })
}

fn words(array: &NSArray<NSString>) -> Vec<String> {
    array.iter().take(GUESSES).map(|s| s.to_string()).collect()
}

/// One result is a sentence; each of its details is a mistake in it.
fn ungrammatical(string: &NSString, result: &NSTextCheckingResult) -> Vec<Found> {
    let sentence = result.range();
    let Some(details) = result.grammarDetails() else {
        return vec![];
    };
    details
        .iter()
        .filter_map(|detail| {
            let within = value::<NSValue>(&detail, "NSGrammarRange")?;
            // SAFETY: macOS puts a range under this key, and nothing else.
            let within = unsafe { within.rangeValue() };
            let range = NSRange::new(
                sentence.location.checked_add(within.location)?,
                within.length,
            );
            let word = part(string, range)?;
            let corrections = value::<NSArray>(&detail, "NSGrammarCorrections");
            let suggestions = corrections.map_or_else(Vec::new, |all| {
                let texts = all.iter().filter_map(|c| c.downcast::<NSString>().ok());
                texts.take(GUESSES).map(|s| s.to_string()).collect()
            });
            let note = value::<NSString>(&detail, "NSGrammarUserDescription");
            Some(Found {
                kind: IssueKind::Grammar,
                from: range.location,
                length: range.length,
                word,
                suggestions,
                note: note.map(|n| n.to_string()).filter(|n| !n.trim().is_empty()),
            })
        })
        .collect()
}

fn value<T: objc2::DowncastTarget>(
    detail: &NSDictionary<NSString, AnyObject>,
    key: &str,
) -> Option<Retained<T>> {
    detail
        .objectForKey(&NSString::from_str(key))?
        .downcast()
        .ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn knows_english() -> bool {
        let languages = NSSpellChecker::sharedSpellChecker().availableLanguages();
        languages.iter().any(|l| l.to_string().starts_with("en"))
    }

    /// Asks the checker of this Mac. It is no model and needs no network.
    #[test]
    fn macos_finds_misspelled_words_and_says_where() {
        if !knows_english() {
            return;
        }
        let text = "Plese send the reprot to the whole team before Friday evening.";
        let found = mistakes(text, false);
        let words: Vec<&str> = found.iter().map(|f| &*f.word).collect();
        assert_eq!(words, ["Plese", "reprot"]);
        assert_eq!((found[0].from, found[0].length), (0, 5));
        assert_eq!(found[1].from, text.find("reprot").unwrap());
        assert!(found[0].suggestions.contains(&"Please".to_owned()));
        assert!(found[1].suggestions.contains(&"report".to_owned()));
        assert!(found.iter().all(|f| f.kind == IssueKind::Spelling));
    }

    #[test]
    fn a_text_without_mistakes_has_none() {
        if !knows_english() {
            return;
        }
        let text = "Please send the report to the whole team before Friday evening.";
        assert!(mistakes(text, true).is_empty());
        assert!(mistakes("", true).is_empty());
    }

    #[test]
    fn places_count_as_macos_counts_them() {
        if !knows_english() {
            return;
        }
        // An emoji is two units there, and four bytes here.
        let found = mistakes("Great 🎉 news, plese come to the meeting tomorrow.", false);
        assert_eq!(found.len(), 1);
        assert_eq!((found[0].from, found[0].length), (15, 5));
    }
}
