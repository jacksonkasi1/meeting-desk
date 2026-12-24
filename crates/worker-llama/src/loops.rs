//! A small model sometimes says the same again and again until it runs out of
//! room. That is noticed here, so that the answer ends where it began to.

/// Times something has to come in a row, and the bytes it all takes.
const TIMES: usize = 4;
const LEAST: usize = 160;
const LONGEST: usize = 600;

/// Letters in what is said again. Less may be the lines of a table.
const LETTERS: usize = 10;

/// The length without the repetitions at the end, if there are any. Numbers
/// do not count: the same line about source 5, 6 and 7 is the same line.
pub fn begins(text: &[u8]) -> Option<usize> {
    let kept: Vec<usize> = (0..text.len())
        .filter(|i| !text[*i].is_ascii_digit())
        .collect();
    let same = |a: usize, b: usize| text[kept[a]] == text[kept[b]];
    for unit in LETTERS..=LONGEST.min(kept.len() / TIMES) {
        let times = TIMES.max(LEAST.div_ceil(unit));
        let Some(start) = kept.len().checked_sub(unit * times) else {
            continue;
        };
        if !(start + unit..kept.len()).all(|i| same(i, i - unit)) {
            continue;
        }
        let letter = |i: &usize| text[kept[*i]].is_ascii_alphabetic() || text[kept[*i]] > 127;
        if (start..start + unit).filter(letter).count() < LETTERS {
            continue;
        }
        let mut first = start;
        while first > 0 && same(first - 1, first - 1 + unit) {
            first -= 1;
        }
        // Once is what it wanted to say. The last line should be whole.
        let end = kept.get(first + unit).copied().unwrap_or(text.len());
        if text.get(end) == Some(&b'\n') {
            return Some(end);
        }
        let line = text[..end].iter().rposition(|b| *b == b'\n');
        return Some(line.filter(|l| *l > 0).unwrap_or(end));
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_an_endless_repetition_is_cut() {
        let start = "The generator arrives on 14 January.\n";
        let again = "* அழைப்பிதழ்களை அனுப்புகிறேன்;\n";
        let text = format!("{start}{}", again.repeat(4));
        let end = begins(text.as_bytes()).unwrap();
        assert_eq!(&text[..end], format!("{start}{again}").trim_end());
        let numbered: String = (5..12)
            .map(|n| format!("- Confirm the date with the landlord [{n}].\n"))
            .collect();
        let end = begins(numbered.as_bytes()).unwrap();
        assert_eq!(
            &numbered[..end],
            "- Confirm the date with the landlord [5]."
        );
        let table: String = (0..90).map(|n| format!("| {n} | {} |\n", n * 7)).collect();
        assert_eq!(begins(table.as_bytes()), None);
        let three = format!("{start}{}", again.repeat(3));
        assert_eq!(begins(three.as_bytes()), None);
        assert_eq!(begins(b"| --- | --- | --- | --- |\nyes yes yes yes"), None);
        assert_eq!(begins(b""), None);
        assert!(begins(" very".repeat(60).as_bytes()).is_some());
    }
}
