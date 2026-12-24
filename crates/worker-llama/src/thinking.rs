//! Some models write down thoughts before the answer, even when asked not to.

/// What such a passage starts and ends with.
const MARKS: [(&str, &str); 3] = [
    ("<think>", "</think>"),
    ("<|channel>", "<channel|>"),
    ("[THINK]", "[/THINK]"),
];

pub fn is_mark(piece: &str) -> bool {
    MARKS.iter().any(|(a, b)| piece == *a || piece == *b)
}

/// The answer alone. `None` when the model never got to it.
pub fn without(text: &str) -> Option<&str> {
    let text = text.trim();
    for (start, end) in MARKS {
        if let Some(thoughts) = text.strip_prefix(start) {
            return thoughts.split_once(end).map(|(_, answer)| answer.trim());
        }
    }
    Some(text)
}

/// What can be shown of an answer that is still being written. `None` while
/// it is, or may still turn out to be, thoughts.
pub fn visible(text: &str) -> Option<&str> {
    let text = text.trim();
    let undecided = MARKS.iter().any(|(start, _)| start.starts_with(text));
    if undecided {
        None
    } else {
        without(text).filter(|answer| !answer.is_empty())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_thoughts_at_the_beginning_are_removed() {
        assert_eq!(without(" plain \n"), Some("plain"));
        assert_eq!(without("<think>\nhm\n</think>\n\nyes"), Some("yes"));
        assert_eq!(without("<|channel>thought\n<channel|>yes"), Some("yes"));
        assert_eq!(without("they said <think>"), Some("they said <think>"));
        assert_eq!(without("<think>still going"), None);
    }

    #[test]
    fn thoughts_are_never_visible() {
        for hidden in [
            "",
            " \n",
            "<",
            "<thi",
            "<think>",
            "<think>hm",
            "<think>hm</think>",
            "[THI",
        ] {
            assert_eq!(visible(hidden), None, "{hidden}");
        }
        assert_eq!(visible("<think>hm</think>\nyes"), Some("yes"));
        assert_eq!(visible("<b> is"), Some("<b> is"));
        assert_eq!(visible("[1] says "), Some("[1] says"));
    }
}
