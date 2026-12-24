//! Unicode-aware text matching. Stored text is folded once when written, so
//! a query is a plain substring test with no wildcards to escape.

use unicode_normalization::UnicodeNormalization;

/// Characters of context on each side of a match.
const CONTEXT: usize = 48;

/// Lower case, canonical composition, single spaces, and no zero-width
/// joiners: Indic keyboards differ in whether they insert them.
pub(crate) fn fold(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let visible = text
        .chars()
        .filter(|c| !matches!(c, '\u{200b}'..='\u{200d}' | '\u{feff}'));
    for c in visible.nfd().flat_map(char::to_lowercase).nfc() {
        if !c.is_whitespace() {
            out.push(c);
        } else if !out.ends_with(' ') {
            out.push(' ');
        }
    }
    out
}

/// The folded query, or None when it is blank.
pub(crate) fn needle(query: Option<&str>) -> Option<String> {
    let folded = fold(query?.trim());
    (!folded.is_empty()).then_some(folded)
}

/// All of `text` on one line.
pub(crate) fn one_line(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The start of a line, up to so many characters.
pub(crate) fn opening(line: &str, most: usize) -> String {
    if line.chars().count() <= most {
        return line.to_owned();
    }
    let cut: String = line.chars().take(most).collect();
    // Between words, because a letter may be several characters.
    let end = cut.rfind(char::is_whitespace).unwrap_or(cut.len());
    format!("{}…", cut[..end].trim_end())
}

/// A few words of `text` around the first match of `needle`.
pub(crate) fn excerpt(text: &str, needle: &str) -> String {
    let at = fold(text).find(needle).unwrap_or(0);
    let starts: Vec<usize> = text
        .char_indices()
        .map(|(i, _)| i)
        .chain([text.len()])
        .collect();
    // Folding shifts positions unpredictably, so find where the folded
    // prefix grows past the start of the match.
    let first = starts
        .partition_point(|&i| fold(&text[..i]).len() <= at)
        .saturating_sub(1);
    let end = starts.len() - 1;
    let last = (first + needle.chars().count()).min(end);

    let mut from = first.saturating_sub(CONTEXT);
    let mut to = (last + CONTEXT).min(end);
    // Cut at spaces: anywhere else could split a letter from its vowel sign.
    if from > 0 {
        let window = &text[starts[from]..starts[first]];
        from += window
            .chars()
            .position(char::is_whitespace)
            .map_or(0, |i| i + 1);
    }
    if to < end {
        let window = &text[starts[last]..starts[to]];
        to -= window
            .chars()
            .rev()
            .position(char::is_whitespace)
            .map_or(0, |i| i + 1);
    }
    let body = text[starts[from]..starts[to]].trim();
    let before = if from > 0 { "…" } else { "" };
    let after = if to < end { "…" } else { "" };
    format!("{before}{body}{after}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn folding_ignores_case_composition_and_joiners() {
        assert_eq!(fold("ÉCOLE  du\nSoir"), fold("e\u{301}cole du soir"));
        assert_eq!(fold("क\u{93c}लम"), fold("\u{958}लम"));
        assert_eq!(fold("க\u{bca}ள்கை"), fold("க\u{bc6}\u{bbe}ள்கை"));
        assert_eq!(fold("क्\u{200d}ष"), fold("क्ष"));
        assert_eq!(needle(Some("  \n")), None);
    }

    #[test]
    fn excerpt_shows_the_match_in_original_text() {
        assert_eq!(excerpt("Short Budget note", "budget"), "Short Budget note");
        let long = format!(
            "{}Résumé BUDGET here {}",
            "word ".repeat(40),
            "tail ".repeat(40)
        );
        let cut = excerpt(&long, "budget");
        assert!(cut.contains("Résumé BUDGET here"));
        assert!(cut.starts_with('…') && cut.ends_with('…') && cut.chars().count() < 130);
        let hindi = format!(
            "{}बजट की समीक्षा {}",
            "नमस्ते ".repeat(30),
            "धन्यवाद ".repeat(30)
        );
        assert!(excerpt(&hindi, &fold("समीक्षा")).contains("बजट की समीक्षा"));
    }
}
