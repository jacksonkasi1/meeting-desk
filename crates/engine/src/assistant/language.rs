//! Which language a person writes in and which one they ask for.

/// A language and how people call it. Endings may follow the names, as in
/// "தமிழில்".
struct Known {
    name: &'static str,
    called: &'static [&'static str],
}

const fn known(name: &'static str, called: &'static [&'static str]) -> Known {
    Known { name, called }
}

const LANGUAGES: &[Known] = &[
    known(
        "English",
        &["english", "ஆங்கில", "இங்கிலீஷ", "अंग्रेज", "अंग्रेज़", "इंग्लिश"],
    ),
    known("Tamil", &["tamil", "thamizh", "தமிழ", "तमिल"]),
    known("Hindi", &["hindi", "இந்தி", "ஹிந்தி", "हिंदी", "हिन्दी"]),
    known("Telugu", &["telugu", "தெலுங்க", "तेलुगु", "తెలుగు"]),
    known("Kannada", &["kannada", "கன்னட", "कन्नड़", "ಕನ್ನಡ"]),
    known("Malayalam", &["malayalam", "மலையாள", "मलयालम", "മലയാള"]),
    known("Marathi", &["marathi", "மராத்தி", "मराठी"]),
    known("Bengali", &["bengali", "bangla", "வங்காள", "बंगाली", "বাংলা"]),
    known("Gujarati", &["gujarati", "குஜராத்தி", "गुजराती", "ગુજરાતી"]),
    known("Punjabi", &["punjabi", "பஞ்சாபி", "पंजाबी", "ਪੰਜਾਬੀ"]),
    known("Urdu", &["urdu", "உருது", "उर्दू", "اردو"]),
    known("French", &["french", "français", "பிரெஞ்சு", "फ्रेंच"]),
    known("German", &["german", "deutsch", "ஜெர்மன்", "जर्मन"]),
    known("Spanish", &["spanish", "español", "ஸ்பானிஷ்", "स्पेनिश"]),
    known("Portuguese", &["portuguese", "português"]),
    known("Italian", &["italian", "italiano"]),
    known("Dutch", &["dutch"]),
    known("Russian", &["russian"]),
    known("Arabic", &["arabic", "அரபு", "अरबी"]),
    known("Chinese", &["chinese", "mandarin"]),
    known("Japanese", &["japanese"]),
    known("Korean", &["korean"]),
    known("Sinhala", &["sinhala", "சிங்கள"]),
    known("Indonesian", &["indonesian"]),
    known("Malay", &["malay"]),
];

/// The last language that is named, so that "from Hindi to Tamil" is Tamil.
pub fn named(text: &str) -> Option<&'static str> {
    let text = text.to_lowercase();
    let last = |k: &Known| {
        let found = k.called.iter().filter_map(|name| {
            let at = text.rfind(name)?;
            // "Germany" and "Malaysia" are no languages.
            let next = text[at + name.len()..].chars().next();
            let ends = !name.is_ascii() || next.is_none_or(|c| !c.is_ascii_alphabetic());
            ends.then_some(at)
        });
        found.max()
    };
    let found = LANGUAGES.iter().filter_map(|k| Some((last(k)?, k.name)));
    found.max_by_key(|(at, _)| *at).map(|(_, name)| name)
}

/// By the script, which tells the languages of India apart. None for Latin
/// letters, which serve many languages.
pub fn written(text: &str) -> Option<&'static str> {
    const SCRIPTS: &[(u32, u32, &str)] = &[
        (0x0900, 0x097F, "Hindi"),
        (0x0980, 0x09FF, "Bengali"),
        (0x0A00, 0x0A7F, "Punjabi"),
        (0x0A80, 0x0AFF, "Gujarati"),
        (0x0B80, 0x0BFF, "Tamil"),
        (0x0C00, 0x0C7F, "Telugu"),
        (0x0C80, 0x0CFF, "Kannada"),
        (0x0D00, 0x0D7F, "Malayalam"),
        (0x0600, 0x06FF, "Urdu"),
        (0x0400, 0x04FF, "Russian"),
        (0x3040, 0x30FF, "Japanese"),
        (0xAC00, 0xD7AF, "Korean"),
        (0x4E00, 0x9FFF, "Chinese"),
    ];
    let letters = text
        .chars()
        .filter(|c| !c.is_whitespace() && !c.is_ascii_punctuation());
    let all = letters.clone().count();
    let count = |from: u32, to: u32| {
        letters
            .clone()
            .filter(|c| (from..=to).contains(&u32::from(*c)))
            .count()
    };
    let most = SCRIPTS
        .iter()
        .map(|(from, to, name)| (count(*from, *to), *name))
        .max_by_key(|(n, _)| *n)?;
    // English words are common in the middle of Tamil and Hindi, and not the
    // other way round.
    (most.0 * 5 >= all && most.0 > 0).then_some(most.1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_and_scripts_are_recognised() {
        assert_eq!(named("Translate the summary into Tamil."), Some("Tamil"));
        assert_eq!(named("from Hindi to English"), Some("English"));
        assert_eq!(named("சுருக்கத்தை ஆங்கிலத்தில் மொழிபெயர்"), Some("English"));
        assert_eq!(named("இதை தமிழில் சொல்"), Some("Tamil"));
        assert_eq!(named("इसे हिंदी में लिखो"), Some("Hindi"));
        assert_eq!(named("our trip to Germany"), None);
        assert_eq!(written("budget meeting-ல என்ன முடிவு?"), Some("Tamil"));
        assert_eq!(written("क्या तय हुआ?"), Some("Hindi"));
        assert_eq!(written("What did பிரியா say about the launch in May?"), None);
        assert_eq!(written("12?"), None);
    }
}
