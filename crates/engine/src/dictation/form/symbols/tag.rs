//! "Tag Karthik", "at the rate Karthik" and "tag main dot ts" with an "@".

use super::{bare, core, ends_clause, is_among, is_sentence_end};

/// Before a tag. After other words, "mention" and "tag" are verbs.
const BEFORE: &[&str] = &["hi", "hey", "hello", "thanks", "ask", "cc", "with"];
/// "Tag Priya in the photo" is something to do.
#[rustfmt::skip]
const AFTER_VERB: &[&str] = &[
    "in", "on", "at", "to", "as", "that", "when", "for", "by", "from", "so", "if", "because",
    "before", "after", "under", "during", "too", "also",
];
/// "At the rate Karthik is going".
const GOES_ON: &[&str] = &[
    "is", "was", "has", "had", "are", "were", "goes", "works", "grows",
];
/// "The price tag main.ts" and "an at sign".
const NOUN: &[&str] = &[
    "the", "a", "an", "this", "that", "no", "my", "your", "price", "name",
];
/// Written with a capital, but nobody to tag. In German, "Tag" is a greeting.
#[rustfmt::skip]
const NOBODY: &[&str] = &[
    "i", "i'm", "i’m", "i'll", "i’ll", "i've", "i’ve", "monday", "tuesday", "wednesday",
    "thursday", "friday", "saturday", "sunday", "january", "february", "march", "april", "may",
    "june", "july", "august", "september", "october", "november", "december", "rs", "inr", "usd",
    "herr", "frau", "heuer", "the", "this", "that", "it", "we", "you", "my", "a",
];
#[rustfmt::skip]
const FILES: &[&str] = &[
    "ts", "tsx", "js", "jsx", "mjs", "json", "py", "rs", "go", "java", "kt", "swift", "c", "h",
    "cpp", "cs", "rb", "php", "html", "css", "scss", "sql", "sh", "md", "txt", "csv", "pdf",
    "doc", "docx", "xls", "xlsx", "ppt", "pptx", "png", "jpg", "svg", "xml", "yml", "yaml",
    "toml", "env", "lock", "vue",
];

#[derive(Clone, Copy, PartialEq)]
enum Said {
    /// "At the rate": hardly ever anything else before a name.
    Sign,
    Tag,
    Mention,
}

/// The tag, and how many words it takes.
pub fn said(out: &[String], rest: &[String]) -> Option<(String, usize)> {
    let is = |said: &[&str]| {
        said.len() < rest.len() && said.iter().zip(rest).all(|(a, b)| *a == core(b))
    };
    let (how, skip) = [
        (Said::Sign, &["at", "the", "rate"][..]),
        (Said::Sign, &["at", "sign"]),
        (Said::Tag, &["tag"]),
        (Said::Mention, &["mention"]),
    ]
    .into_iter()
    .find_map(|(how, said)| is(said).then_some((how, said.len())))?;
    // "Look at this, tag main.ts" begins anew after the comma.
    let is_noun = out
        .last()
        .is_some_and(|w| !ends_clause(w) && is_among(w, NOUN));
    if is_noun || rest[..skip].iter().any(|w| ends_clause(w)) {
        return None;
    }
    let named = &rest[skip..];
    let after_file = usize::from(core(&named[0]) == "file");
    if let Some((file, length)) = file(&named[after_file..]) {
        let used = after_file + length;
        let told = how == Said::Mention && is_followed(&file, &named[used..], AFTER_VERB);
        return (!told).then(|| (format!("@{file}"), skip + used));
    }
    somebody(how, out, named).map(|(name, length)| (name, skip + length))
}

fn somebody(how: Said, out: &[String], named: &[String]) -> Option<(String, usize)> {
    let name = named.first().filter(|w| is_name(w))?;
    let second = named.get(1).filter(|w| !ends_clause(name) && is_name(w));
    let length = 1 + usize::from(second.is_some());
    let last = &named[length - 1];
    if how == Said::Sign {
        if is_followed(last, &named[length..], GOES_ON) {
            return None;
        }
    } else if !addresses(how, out, last) || is_followed("", after_all(named), AFTER_VERB) {
        return None;
    }
    Some(match second {
        Some(second) => (format!("@{name} {second}"), 2),
        // "Tag Karthik, can you look" needs no comma.
        None => (format!("@{}", name.trim_end_matches(',')), 1),
    })
}

/// Whether somebody is spoken to, and not of.
fn addresses(how: Said, out: &[String], name: &str) -> bool {
    let clear = how == Said::Tag || name.ends_with(',');
    let Some(before) = out.last() else {
        return clear;
    };
    let thanks = out.len() > 1 && core(before) == "you" && core(&out[out.len() - 2]) == "thank";
    thanks || is_among(before, BEFORE) || ends_clause(before) && clear
}

/// What comes after "Karthik, Priya and Asha": all of them are tagged in the
/// photo. Nothing if the clause ends there.
fn after_all(named: &[String]) -> &[String] {
    let mut at = 1;
    while let Some(word) = named.get(at) {
        let joins = core(word) == "and" && named.get(at + 1).is_some_and(|w| is_name(w));
        if is_sentence_end(&named[at - 1]) || !(joins || is_name(word)) {
            break;
        }
        at += 1 + usize::from(joins);
    }
    match ends_clause(&named[at - 1]) {
        true => &[],
        false => &named[at..],
    }
}

fn is_followed(word: &str, after: &[String], by: &[&str]) -> bool {
    !ends_clause(word) && after.first().is_some_and(|w| is_among(w, by))
}

fn is_name(word: &str) -> bool {
    let bare = core(word);
    let has_capital = word.chars().next().is_some_and(char::is_uppercase);
    has_capital && !bare.ends_with("'s") && !bare.ends_with("’s") && !NOBODY.contains(&&*bare)
}

/// "main.ts" or "main dot ts".
fn file(words: &[String]) -> Option<(String, usize)> {
    let first = words.first()?;
    let known = |ending: &str| FILES.contains(&&*ending.to_lowercase());
    let split = bare(first).rsplit_once('.');
    if split.is_some_and(|(name, ending)| !name.is_empty() && known(ending)) {
        return Some((first.clone(), 1));
    }
    let [_, dot, ending, ..] = words else {
        return None;
    };
    let fits = !ends_clause(first) && core(dot) == "dot" && known(&core(ending));
    fits.then(|| (format!("{first}.{}", ending.to_lowercase()), 3))
}
