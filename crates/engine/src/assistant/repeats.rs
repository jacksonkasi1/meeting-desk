//! A small model that has nothing to say sometimes says it again and again:
//! "I do not know what you want. I do not know what you mean." Noticed here
//! while it writes, so that it can be stopped. The worker ends only what
//! repeats letter by letter.

use super::request::words;
use super::sources::without_numbers;

/// Times the same sentence may stand in an answer.
const SAME: usize = 2;
/// A sentence this short, such as "Not decided yet", may come more often.
const SHORT: usize = 4;
/// Sentences in a row that begin alike, and with how many words.
const ALIKE: [(usize, usize); 2] = [(3, 5), (4, 4)];
/// The items of a list often begin alike: "Ravi will send the ...".
const ALIKE_ITEMS: (usize, usize) = (12, 5);

struct Sentence {
    at: usize,
    words: Vec<String>,
    /// More may still come.
    open: bool,
    item: bool,
}

/// What is worth keeping of `text`, if it goes round in circles. It is empty
/// when nothing came before. `done` tells that no more will be written.
pub fn before(text: &str, done: bool) -> Option<&str> {
    let all = sentences(text, done);
    let cut = |at: usize| text[..at].trim_end();
    for (i, this) in all.iter().enumerate() {
        if !this.open && this.words.len() >= SHORT {
            let mut same = all[..i].iter().filter(|s| s.words == this.words);
            if let Some(second) = same.nth(SAME - 1) {
                return Some(cut(second.at));
            }
        }
        let rows = if this.item {
            &[ALIKE_ITEMS][..]
        } else {
            &ALIKE[..]
        };
        for (times, count) in rows {
            let Some(from) = (i + 1).checked_sub(*times) else {
                continue;
            };
            // The last word may not be complete yet.
            let whole = this.words.len() - usize::from(this.open);
            let begin = this.words.get(..*count).filter(|_| whole >= *count);
            let alike = |s: &Sentence| s.item == this.item && s.words.get(..*count) == begin;
            if begin.is_some() && all[from..i].iter().all(alike) {
                // The first of them may be an answer after other sentences,
                // but alone it is the beginning of the circle.
                let end = if from > 0 || this.item { from + 1 } else { 0 };
                return Some(cut(all[end].at));
            }
        }
    }
    None
}

fn sentences(text: &str, done: bool) -> Vec<Sentence> {
    let mut out = vec![];
    let mut line_at = 0;
    let mut code = false;
    for line in text.split_inclusive('\n') {
        let start = line.trim_start();
        code ^= start.starts_with("```");
        // The rows of a table and lines of code may well be the same.
        if !code && !start.starts_with('|') {
            let digits = start.trim_start_matches(|c: char| c.is_ascii_digit());
            let numbered = digits.len() < start.len() && digits.starts_with(['.', ')']);
            let item = numbered || start.starts_with(['-', '*', '•']) && !start.starts_with("**");
            split(line, line_at, item, &mut out);
        }
        line_at += line.len();
    }
    if let Some(last) = out.last_mut() {
        last.open = !done && !text.ends_with('\n') && !ends(text.trim_end());
    }
    out
}

fn ends(text: &str) -> bool {
    text.ends_with(['.', '!', '?', '।', '。', ']'])
}

fn split(line: &str, line_at: usize, item: bool, out: &mut Vec<Sentence>) {
    let mut from = 0;
    let mut add = |from: usize, to: usize| {
        let words = words(&without_numbers(&line[from..to]));
        if !words.is_empty() {
            out.push(Sentence {
                at: line_at + from,
                words,
                open: false,
                // Later sentences of an item are ordinary ones.
                item: item && from == 0,
            });
        }
    };
    for (at, sign) in line.match_indices(['.', '!', '?', '।', '。']) {
        let end = at + sign.len();
        // Not inside "2.5" and "a.m.", nor after the number of an item.
        let number = line[from..at].trim().chars().all(|c| c.is_ascii_digit());
        if line[end..].starts_with(char::is_whitespace) && !number {
            add(from, end);
            from = end;
        }
    }
    add(from, line.len());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn going_round_in_circles_is_noticed() {
        let cases = [
            // As the smallest model answered "what u this?".
            ("I do not know what you are talking about. I do not know what you are doing. I do not know what you want", ""),
            ("The advance is due on Friday. The advance is due on Friday. The advance is due on Friday.", "The advance is due on Friday."),
            ("Ravi pays. I am not sure what he means. I am not sure what he wants. I am not sure what he said.", "Ravi pays. I am not sure what he means."),
            ("Asha has the key. We should talk about rent. We should talk about power. We should talk about water. We should talk about the roof.", "Asha has the key. We should talk about rent."),
            ("- Confirm the date with him [5].\n- Pay the rent.\n- Confirm the date with him [6].\n- Confirm the date with him [7].", "- Confirm the date with him [5].\n- Pay the rent."),
            ("முன்பணம் வெள்ளிக்கிழமை தர வேண்டும். முன்பணம் வெள்ளிக்கிழமை தர வேண்டும். முன்பணம் வெள்ளிக்கிழமை தர வேண்டும்.", "முன்பணம் வெள்ளிக்கிழமை தர வேண்டும்."),
            ("मुझे नहीं पता कि आप क्या कह रहे हैं। मुझे नहीं पता कि आप क्या चाहते हैं। मुझे नहीं पता कि आप कौन हैं।", ""),
        ];
        for (text, kept) in cases {
            assert_eq!(before(text, true), Some(kept), "{text}");
        }
    }

    #[test]
    fn what_repeats_with_reason_stays() {
        let list: String = ["quote", "invoice", "plan", "photos", "contract"]
            .map(|w| format!("- Ravi will send the {w} on Monday.\n"))
            .concat();
        let table = "| Item | State |\n| --- | --- |\n".to_owned()
            + &"| Rent for the new branch | open |\n".repeat(6);
        let numbered: String = (1..9).map(|n| format!("{n}. Not decided yet\n")).collect();
        for text in [
            list.as_str(),
            &table,
            &numbered,
            "He said yes. He said yes, but later. He said it again.",
            "We need to pay the rent. We need to call Asha. We need to order chairs.",
            "The rent is due on Friday. Meena pays it. The rent is due on Friday.",
            "ரவி நாளை பணம் அனுப்புவார். ரவி நாளை அழைப்பார். ரவி நாளை வருவார்.",
            "- ரவி பில் அனுப்ப வேண்டும்\n- ரவி பில் சரிபார்க்க வேண்டும்\n- ரவி பில் கேட்க வேண்டும்",
            "",
        ] {
            assert_eq!(before(text, true), None, "{text}");
        }
    }

    #[test]
    fn a_sentence_that_goes_on_is_not_judged_yet() {
        let twice = "We agreed on the rent. We agreed on the rent. ";
        let more = format!("{twice}We agreed on the rent");
        assert_eq!(before(&more, false), None);
        assert_eq!(before(&more, true), Some("We agreed on the rent."));
    }
}
