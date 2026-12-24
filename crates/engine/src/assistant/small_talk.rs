//! "Hi", "thanks" and "what can you do?" need no model, which would look for
//! a task in them. Only a message that says nothing else counts.

use super::request::Request;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SmallTalk {
    Greeting,
    Thanks,
    Help,
}

/// As people type them. Letters written twice or more count once.
const GREETINGS: &[&str] = &[
    "hi",
    "hy",
    "hai",
    "hey",
    "heya",
    "yo",
    "hello",
    "helo",
    "hallo",
    "hullo",
    "hlo",
    "hola",
    "greetings",
    "gm",
    "morning",
    "good morning",
    "good mrng",
    "good afternoon",
    "good evening",
    "good night",
    "good day",
    "how are you",
    "how are u",
    "how r u",
    "how r you",
    "how are things",
    "how is it going",
    "how s it going",
    "how do you do",
    "sup",
    "wassup",
    "whats up",
    "what s up",
    "vanakkam",
    "vanakam",
    "namaste",
    "namasthe",
    "namaskar",
    "namaskaram",
    "eppadi irukeenga",
    "epdi iruka",
    "epdi irukinga",
    "kaise ho",
    "kaise hain",
    "வணக்கம்",
    "ஹாய்",
    "ஹலோ",
    "காலை வணக்கம்",
    "மாலை வணக்கம்",
    "நலமா",
    "எப்படி இருக்க",
    "எப்படி இருக்கீங்க",
    "எப்படி இருக்கிறீர்கள்",
    "नमस्ते",
    "नमस्कार",
    "हैलो",
    "हेलो",
    "हाय",
    "सुप्रभात",
    "कैसे हो",
    "कैसे हैं",
    "कैसे हैं आप",
    "आप कैसे हैं",
];
const THANKS: &[&str] = &[
    "thanks",
    "thank you",
    "thank u",
    "thankyou",
    "thanku",
    "thank",
    "thx",
    "thnx",
    "thnks",
    "tnx",
    "ty",
    "tq",
    "ok",
    "okay",
    "k",
    "alright",
    "all right",
    "great",
    "good",
    "nice",
    "cool",
    "super",
    "perfect",
    "awesome",
    "wow",
    "got it",
    "understood",
    "well done",
    "good job",
    "good work",
    "bye",
    "bye bye",
    "goodbye",
    "good bye",
    "see you",
    "nandri",
    "romba nandri",
    "dhanyavad",
    "dhanyawad",
    "shukriya",
    "நன்றி",
    "மிக்க நன்றி",
    "ரொம்ப நன்றி",
    "சரி",
    "நல்லது",
    "சூப்பர்",
    "धन्यवाद",
    "बहुत धन्यवाद",
    "शुक्रिया",
    "बहुत शुक्रिया",
    "थैंक यू",
    "ठीक है",
    "अच्छा",
    "बढ़िया",
];
const HELP: &[&str] = &[
    "help",
    "help me",
    "can you help",
    "can you help me",
    "what can you do",
    "what can u do",
    "what do you do",
    "what can i ask",
    "what can i ask you",
    "how do you work",
    "how does this work",
    "who are you",
    "who are u",
    "who r u",
    "what are you",
    "what are u",
    "உதவி",
    "நீ யார்",
    "நீங்கள் யார்",
    "உன்னால் என்ன செய்ய முடியும்",
    "உங்களால் என்ன செய்ய முடியும்",
    "मदद",
    "मदद करो",
    "तुम कौन हो",
    "आप कौन हैं",
    "तुम क्या कर सकते हो",
    "आप क्या कर सकते हैं",
];
/// Says nothing of its own beside one of the others.
const BESIDE: &[&str] = &[
    "there",
    "assistant",
    "sir",
    "madam",
    "bro",
    "buddy",
    "dear",
    "friend",
    "everyone",
    "all",
    "team",
    "so",
    "very",
    "much",
    "a",
    "lot",
    "again",
    "today",
    "and",
    "for",
    "please",
    "the",
];

/// "Hellooo" as "helo".
fn once(word: &str) -> String {
    let mut out = String::with_capacity(word.len());
    for c in word.chars() {
        if !(c.is_ascii_alphabetic() && out.ends_with(c)) {
            out.push(c);
        }
    }
    out
}

/// How many of the words one of the phrases takes at the beginning.
fn takes(words: &[String], phrases: &[&str]) -> Option<usize> {
    let fits = |phrase: &&str| {
        let phrase: Vec<_> = phrase.split(' ').map(once).collect();
        words.starts_with(&phrase).then_some(phrase.len())
    };
    phrases.iter().filter_map(fits).max()
}

pub fn of(request: &Request) -> Option<SmallTalk> {
    let words: Vec<_> = request.words().map(once).collect();
    let mut rest = &words[..];
    let mut found = None;
    while !rest.is_empty() {
        let kinds = [
            (SmallTalk::Help, HELP),
            (SmallTalk::Thanks, THANKS),
            (SmallTalk::Greeting, GREETINGS),
        ];
        let best = kinds
            .iter()
            .filter_map(|(kind, phrases)| Some((takes(rest, phrases)?, *kind)))
            .max_by_key(|(taken, _)| *taken);
        let taken = match best {
            Some((taken, kind)) => {
                // "Hi, what can you do?" is a wish for help.
                if found.is_none() || kind == SmallTalk::Help {
                    found = Some(kind);
                }
                taken
            }
            None => takes(rest, BESIDE)?,
        };
        rest = &rest[taken..];
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;
    use SmallTalk::*;

    #[test]
    fn greetings_thanks_and_help_are_told_from_requests() {
        let cases = [
            ("hi", Some(Greeting)),
            ("Hiii!!", Some(Greeting)),
            ("helo there", Some(Greeting)),
            ("Hellooo assistant", Some(Greeting)),
            ("good morning, how r u?", Some(Greeting)),
            ("vanakam", Some(Greeting)),
            ("வணக்கம்!", Some(Greeting)),
            ("ஹாய், எப்படி இருக்கீங்க?", Some(Greeting)),
            ("नमस्ते", Some(Greeting)),
            ("thx", Some(Thanks)),
            ("Thank you so much", Some(Thanks)),
            ("ok thanks", Some(Thanks)),
            ("ரொம்ப நன்றி", Some(Thanks)),
            ("बहुत धन्यवाद", Some(Thanks)),
            ("hi, what can you do?", Some(Help)),
            ("help", Some(Help)),
            ("hi, what did I miss?", None),
            ("Hello, add this to my notes", None),
            ("Say thanks to Ravi", None),
            ("thanks to whom?", None),
            ("Good morning Ravi, rent is due", None),
            ("Help me write an email", None),
            ("வணக்கம், என்ன முடிவு?", None),
            ("what is this", None),
            ("the team", None),
            ("", None),
        ];
        for (text, kind) in cases {
            assert_eq!(of(&Request::new(text)), kind, "{text}");
        }
    }
}
