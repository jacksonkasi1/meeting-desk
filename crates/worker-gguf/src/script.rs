//! Tells the languages of India apart by their letters. Some models choose the
//! script by themselves and never say, or say wrongly, which language it was.

/// Block of 128 characters, and the languages written in it, the most spoken
/// first.
const SCRIPTS: [(u32, &[&str]); 9] = [
    (0x900, &["hi", "mr", "ne", "sa", "kok", "mai", "doi", "brx"]),
    (0x980, &["bn", "as", "mni"]),
    (0xA00, &["pa"]),
    (0xA80, &["gu"]),
    (0xB00, &["or"]),
    (0xB80, &["ta"]),
    (0xC00, &["te"]),
    (0xC80, &["kn"]),
    (0xD00, &["ml"]),
];

/// The two full stops of Devanagari are used by its neighbours too.
fn of_char(c: char) -> Option<usize> {
    let shared = matches!(c, '\u{964}' | '\u{965}');
    let block = c as u32 & !0x7F;
    SCRIPTS.iter().position(|s| s.0 == block && !shared)
}

/// The script most letters of `text` are in, apart from Latin.
pub fn main(text: &str) -> Option<usize> {
    let mut counts = [0; SCRIPTS.len()];
    text.chars()
        .filter_map(of_char)
        .for_each(|s| counts[s] += 1);
    let most = (0..counts.len()).max_by_key(|s| counts[*s])?;
    (counts[most] > 0).then_some(most)
}

/// The language `script` stands for: one of the `likely` ones if it is written
/// that way, else the most spoken.
pub fn language<'a>(script: usize, mut likely: impl Iterator<Item = &'a str>) -> String {
    let written = SCRIPTS[script].1;
    let found = likely.find(|l| written.contains(l));
    found.unwrap_or(written[0]).to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn letters_tell_the_language() {
        let named =
            |text: &str, likely: &[&str]| main(text).map(|s| language(s, likely.iter().copied()));
        assert_eq!(
            named("இந்த password reset பண்ணிட்டு", &["en"]).as_deref(),
            Some("ta")
        );
        assert_eq!(named("कल की meeting", &["en"]).as_deref(), Some("hi"));
        assert_eq!(
            named("उद्याची meeting", &["en", "mr"]).as_deref(),
            Some("mr")
        );
        assert_eq!(named("Thank you.", &["ta"]), None);
        assert_eq!(named("।", &[]), None);
    }
}
