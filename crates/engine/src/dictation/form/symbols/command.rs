//! "Slash clear" as "/clear", for the fields of apps that take commands.

use super::{closing, core, ends_clause, is_among};

/// Between a command and the words said after it. "-" would make "slash sdk
/// chart" one command, "/sdk-chart"; now that takes a spoken "dash".
const BEFORE_REST: &str = " ";
/// A longer dictation that begins with "slash" is a sentence.
const MOST: usize = 4;
const BEFORE: &[&str] = &["run", "use", "type", "command", "try", "do"];
/// And what is heard for it.
const SLASH: &[&str] = &["slash", "slas", "slashed", "slach"];
const JOINS: &[&str] = &["dash", "hyphen"];
/// Follow the word in a sentence: "slash the budget" and "use slash or dash".
#[rustfmt::skip]
const NO_COMMAND: &[&str] = &[
    "the", "a", "an", "my", "our", "your", "his", "her", "their", "its", "this", "that", "these",
    "those", "it", "them", "all", "every", "some", "any", "and", "or", "to", "in", "on", "by",
    "for", "from", "with", "at", "as", "is", "was", "then", "instead", "command", "commands",
];
/// What is slashed otherwise.
#[rustfmt::skip]
const OBJECTS: &[&str] = &[
    "price", "prices", "cost", "costs", "budget", "budgets", "job", "jobs", "spending", "rate",
    "rates", "tax", "taxes", "wages", "salary", "salaries", "fee", "fees", "fares", "funding",
    "expenses", "bills", "debt", "hours", "staff", "discounts", "tariffs", "emissions", "tires",
    "tyres", "marks",
];

/// How many words "slash" takes. The caller has made sure that a command is
/// likely here.
fn slash(words: &[String]) -> Option<usize> {
    let first = words.first()?;
    if ends_clause(first) {
        return None;
    }
    if first == "/" || is_among(first, SLASH) {
        return Some(1);
    }
    (core(first) == "forward" && words.get(1).is_some_and(|w| core(w) == "slash")).then_some(2)
}

/// "/deploy", without the signs after it, and how many words it takes.
fn command(words: &[String]) -> Option<(String, usize)> {
    let glued = words.first()?.strip_prefix('/').filter(|w| !w.is_empty());
    let (first, mut used) = match glued {
        Some(name) => (name, 1),
        None => {
            let skip = slash(words)?;
            (&**words.get(skip)?, skip + 1)
        }
    };
    let mut name = core(first);
    let fits = name.starts_with(char::is_alphabetic) && !name.contains('/');
    if !fits || glued.is_none() && (is_among(first, NO_COMMAND) || is_among(first, OBJECTS)) {
        return None;
    }
    while !ends_clause(&words[used - 1]) && words.get(used).is_some_and(|w| is_among(w, JOINS)) {
        let Some(next) = words.get(used + 1).filter(|_| !ends_clause(&words[used])) else {
            break;
        };
        name = format!("{name}-{}", core(next));
        used += 2;
    }
    Some((format!("/{name}"), used))
}

/// A whole dictation that is one command with what belongs to it.
pub fn alone(words: &[String]) -> Option<String> {
    let (command, used) = command(words)?;
    let rest = &words[used..];
    let (last, others) = words.split_last()?;
    let is_sentence = others.iter().any(|w| ends_clause(w)) || rest.len() + 2 > MOST;
    if is_sentence || last.ends_with(['?', '!']) || rest.iter().any(|w| is_among(w, OBJECTS)) {
        return None;
    }
    let mut out = command;
    for word in rest {
        out.push_str(BEFORE_REST);
        out.push_str(word);
    }
    out.truncate(out.trim_end_matches(['.', ',']).len());
    Some(out)
}

/// "Run slash deploy" in a sentence. `begins` if nothing was said before this
/// line.
pub fn asked_for(out: &[String], rest: &[String], begins: bool) -> Option<(String, usize)> {
    let asked = out.last().is_some_and(|w| is_among(w, BEFORE));
    let glued = begins && out.is_empty() && rest[0].len() > 1 && rest[0].starts_with('/');
    let (command, used) = (asked || glued).then(|| command(rest))??;
    // "Slash etc slash hosts" is a path.
    if rest.get(used).is_some_and(|w| core(w) == "slash") {
        return None;
    }
    Some((format!("{command}{}", closing(&rest[used - 1])), used))
}

pub fn is_alone(text: &str) -> bool {
    let words = text.split_whitespace().count();
    text.starts_with('/') && words < MOST && !text.contains('\n') && closing(text).is_empty()
}
