//! "Pizza emoji" as 🍕, also where speech recognition heard "moji".

use super::{core, ends_clause, is_among};
use std::collections::HashMap;
use std::sync::LazyLock;

/// Words of the longest name that is looked for.
const LONGEST: usize = 7;
/// What speech recognition writes for the word. They count only after a name.
const MISHEARD: &[&str] = &["moj", "moji", "emoj", "imoji", "emogi", "e-moji"];
/// Short names people use for them, also where the official one means
/// something else.
#[rustfmt::skip]
const ALSO: &[(&str, &str)] = &[
    ("heart", "❤️"), ("love", "❤️"), ("laughing", "😂"), ("laugh", "😂"), ("lol", "😂"),
    ("laughing face", "😂"), ("smile", "😊"), ("smiley", "😊"), ("smiley face", "😊"),
    ("smiling", "😊"), ("happy", "😊"), ("happy face", "😊"), ("sad", "😢"), ("sad face", "😢"),
    ("crying", "😢"), ("angry", "😠"), ("thinking", "🤔"), ("wink", "😉"), ("cool", "😎"),
    ("hug", "🤗"), ("thumbs up", "👍"), ("like", "👍"), ("thumbs down", "👎"), ("ok", "👌"),
    ("okay", "👌"), ("clapping", "👏"), ("clap", "👏"), ("namaste", "🙏"), ("vanakkam", "🙏"),
    ("folded hands", "🙏"), ("praying", "🙏"), ("prayer", "🙏"), ("party", "🎉"),
    ("celebration", "🎉"), ("hundred", "💯"), ("100", "💯"), ("tick", "✅"), ("check mark", "✅"),
    ("cross", "❌"), ("stop", "🛑"), ("star", "⭐"), ("muscle", "💪"), ("strong", "💪"),
    ("wave", "👋"), ("sun", "☀️"), ("moon", "🌙"), ("rain", "🌧️"), ("snow", "❄️"),
    ("flower", "🌸"), ("cake", "🎂"), ("coffee", "☕"), ("tea", "🍵"), ("apple", "🍎"),
    ("grape", "🍇"), ("burger", "🍔"), ("chocolate", "🍫"), ("wine", "🍷"), ("car", "🚗"), ("dog", "🐶"), ("cat", "🐱"),
    ("plane", "✈️"), ("flight", "✈️"), ("ball", "⚽"), ("football", "⚽"), ("cricket", "🏏"),
    ("medal", "🏅"), ("target", "🎯"), ("money", "💰"), ("clock", "🕒"), ("phone", "📱"),
    ("mobile", "📱"), ("mail", "📧"), ("music", "🎵"), ("idea", "💡"), ("photo", "📷"),
    ("indian flag", "🇮🇳"),
];
/// Names that are ordinary words too: "we need new emoji". They count only
/// where a clause begins with them.
#[rustfmt::skip]
const ORDINARY: &[&str] = &[
    "a", "ab", "accept", "add", "b", "back", "cc", "check", "cl", "cook", "cry", "date", "de",
    "end", "es", "find", "five", "fly", "four", "fr", "free", "go", "id", "in", "information",
    "it", "label", "like", "link", "love", "m", "man", "memo", "minus", "mute", "new", "ng", "no",
    "notes", "o", "on", "one", "open", "person", "pick", "plus", "question", "repeat", "sa",
    "secret", "seven", "six", "soon", "sound", "symbols", "test", "text", "three", "tm", "top",
    "tr", "two", "eight", "nine", "ten", "up", "us", "use", "v", "vs", "watch", "women", "x",
    "zero", "stop",
];
/// "The pizza emoji" talks about one.
#[rustfmt::skip]
const ABOUT: &[&str] = &[
    "the", "a", "an", "this", "that", "which", "what", "any", "no", "my", "your", "his", "her",
    "our", "their", "every", "each", "some",
];
/// So does "the best party emoji".
const BETWEEN: &[&str] = &[
    "best",
    "right",
    "same",
    "new",
    "nice",
    "little",
    "big",
    "small",
    "first",
    "last",
    "usual",
    "favourite",
    "favorite",
    "cute",
    "other",
    "only",
];
/// And "heart emoji is".
#[rustfmt::skip]
const TOLD: &[&str] = &[
    "is", "was", "are", "were", "means", "looks", "button", "key", "keyboard", "picker", "icon",
    "list", "menu", "support", "that", "which",
];

static NAMES: LazyLock<HashMap<String, &'static str>> = LazyLock::new(|| {
    let plain = |name: &str| {
        let name = name.to_lowercase().replace([':', '-', '_', ',', '.'], " ");
        name.split_whitespace().collect::<Vec<_>>().join(" ")
    };
    let mut names = HashMap::new();
    for emoji in emojis::iter() {
        let name = plain(emoji.name());
        if let Some(country) = name.strip_prefix("flag ") {
            names.insert(format!("{country} flag"), emoji.as_str());
        }
        names.insert(name, emoji.as_str());
    }
    for emoji in emojis::iter() {
        for code in emoji.shortcodes() {
            names.entry(plain(code)).or_insert(emoji.as_str());
        }
    }
    names.extend(
        ALSO.iter()
            .map(|(name, emoji)| ((*name).to_owned(), *emoji)),
    );
    names
});

/// Puts one in place of its name at the end of `out`. Returns how many words
/// the word "emoji" takes, or None.
pub fn said(out: &mut Vec<String>, rest: &[String]) -> Option<usize> {
    let length = word(rest)?;
    let last = &rest[length - 1];
    if !ends_clause(last) && rest.get(length).is_some_and(|w| is_among(w, TOLD)) {
        return None;
    }
    let (from, emoji) = named(out)?;
    if is_told_about(&out[..from]) {
        return None;
    }
    let sign = last.chars().last().filter(|c| matches!(c, '!' | '?'));
    out.truncate(from);
    out.push(format!(
        "{emoji}{}",
        sign.map(String::from).unwrap_or_default()
    ));
    Some(length)
}

fn word(rest: &[String]) -> Option<usize> {
    let first = core(rest.first()?);
    if first == "emoji" || MISHEARD.contains(&&*first) {
        return Some(1);
    }
    let apart = matches!(&*first, "e" | "a") && !ends_clause(&rest[0]);
    (apart && rest.get(1).is_some_and(|w| core(w) == "moji")).then_some(2)
}

/// The longest name `out` ends with, and where it begins.
fn named(out: &[String]) -> Option<(usize, &'static str)> {
    (1..=out.len().min(LONGEST)).rev().find_map(|length| {
        let from = out.len() - length;
        let name = &out[from..];
        if name.iter().any(|w| ends_clause(w)) {
            return None;
        }
        let name = name.iter().map(|w| core(w)).collect::<Vec<_>>().join(" ");
        let emoji = NAMES.get(&name)?;
        let begins = from == 0 || ends_clause(&out[from - 1]) || is_emoji(&out[from - 1]);
        (begins || !ORDINARY.contains(&&*name)).then_some((from, *emoji))
    })
}

fn is_emoji(word: &str) -> bool {
    emojis::get(word.trim_end_matches(['!', '?'])).is_some()
}

fn is_told_about(before: &[String]) -> bool {
    let clause = before.iter().rev().take_while(|w| !ends_clause(w));
    let mut words = clause.skip_while(|w| is_among(w, BETWEEN));
    words.next().is_some_and(|w| is_among(w, ABOUT))
}
