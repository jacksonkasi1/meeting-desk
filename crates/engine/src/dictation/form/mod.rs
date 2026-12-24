//! Gives dictated words the form a person would have typed: no "uh", numbers
//! in digits, and a list where they counted points. Plain rules without a
//! model, so it takes no time and does the same every time. Where they are in
//! doubt, the words stay as they were spoken.

mod lists;
mod numbers;

/// Words that tell English from what else is written in Latin letters: "um" is
/// a word in German and Portuguese.
const ENGLISH: &[&str] = &[
    "the", "is", "and", "have", "you", "we", "to", "of", "my", "this", "that", "it", "are", "with",
];
/// Said twice by mistake. "Had had" and "very very" can be meant.
const TWICE: &[&str] = &[
    "the", "a", "an", "to", "i", "we", "you", "is", "and", "of", "in", "for", "my", "it",
];

pub fn formed(text: &str) -> String {
    let words: Vec<&str> = text.split_whitespace().collect();
    let english = words.iter().any(|w| ENGLISH.contains(&&*core(w)));
    let mut words = without_hesitation(&words, english);
    if english {
        words = numbers::in_digits(&words);
    }
    lists::laid_out(&words)
}

/// A word without the signs around it, in small letters.
fn core(word: &str) -> String {
    word.trim_matches(|c: char| !c.is_alphanumeric() && !is_mark(c))
        .to_lowercase()
}

/// Vowel signs of Indian scripts are no letters to Rust, but belong to a word.
fn is_mark(c: char) -> bool {
    ('\u{900}'..='\u{D7F}').contains(&c) && !matches!(c, '।' | '॥')
}

fn is_sentence_end(word: &str) -> bool {
    word.ends_with(['.', '!', '?', '।'])
}

fn ends_clause(word: &str) -> bool {
    is_sentence_end(word) || word.ends_with([',', ';', ':'])
}

fn capital(word: &str) -> String {
    let mut letters = word.chars();
    match letters.next() {
        Some(first) => first.to_uppercase().chain(letters).collect(),
        None => String::new(),
    }
}

fn without_hesitation(words: &[&str], english: bool) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    // The word left out began a sentence.
    let mut begins = false;
    for word in words {
        let bare = core(word);
        if matches!(&*bare, "uh" | "uhm" | "umm") || english && bare == "um" {
            begins |= out.last().is_none_or(|w| is_sentence_end(w));
            // The end of a sentence stays one.
            if let Some(last) = out.last_mut().filter(|w| !ends_clause(w)) {
                if is_sentence_end(word) {
                    last.push_str(&word[word.len() - 1..]);
                }
            }
            continue;
        }
        let twice = out.last().is_some_and(|w| {
            !ends_clause(w) && core(w) == bare && english && TWICE.contains(&&*bare)
        });
        if twice {
            // The second one may carry a sign.
            if let Some(last) = out.last_mut() {
                last.push_str(word.trim_start_matches(|c: char| c.is_alphanumeric()));
            }
            continue;
        }
        out.push(if begins {
            capital(word)
        } else {
            (*word).into()
        });
        begins = false;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spoken_points_become_a_numbered_list() {
        let said = "Uh, point number one. Today task has to be complete. Then Tomorrow I have to work for uh Exa project. Third, I have to do some other work.";
        assert_eq!(
            formed(said),
            "1. Today task has to be complete.\n2. Tomorrow I have to work for Exa project.\n3. I have to do some other work."
        );
        assert_eq!(
            formed(
                "I have three things, first, buy milk, second, call Asha, and third, pay the rent."
            ),
            "I have three things:\n1. Buy milk\n2. Call Asha\n3. Pay the rent."
        );
        assert_eq!(
            formed("The first thing is the budget. The second thing is the office. Finally, we need a date."),
            "1. The budget.\n2. The office.\n3. We need a date."
        );
        assert_eq!(
            formed("Number one the rent. Number two the salary."),
            "1. The rent.\n2. The salary."
        );
        assert_eq!(
            formed("1. The rent. 2. The salary."),
            "1. The rent.\n2. The salary."
        );
    }

    #[test]
    fn points_without_numbers_and_new_lines_are_heard() {
        assert_eq!(
            formed("Bullet point the rent. Bullet point the salary."),
            "- The rent.\n- The salary."
        );
        assert_eq!(
            formed("Hello Ravi. New paragraph. This is the plan. New line. Thank you."),
            "Hello Ravi.\n\nThis is the plan.\nThank you."
        );
        assert_eq!(
            formed("முதலாவது, வாடகை பற்றி பேசணும். இரண்டாவது, சம்பளம் கொடுக்கணும்."),
            "1. வாடகை பற்றி பேசணும்.\n2. சம்பளம் கொடுக்கணும்."
        );
    }

    #[test]
    fn what_only_sounds_like_a_list_stays_a_sentence() {
        for said in [
            "First, I want to thank you.",
            "First week we plan. Second week we build.",
            "The first, second and third rows are empty.",
            "First, we eat. Third, we sleep.",
            "Second, I like it. First, I have to go.",
            "We need a new line of credit for this.",
            "Then I went home. Then I slept.",
            "Um 9 Uhr beginnt der Kurs.",
            "I had had enough of that, very very much.",
            "One day we will see it.",
        ] {
            assert_eq!(formed(said), said);
        }
    }

    #[test]
    fn hesitation_and_words_said_twice_are_left_out() {
        assert_eq!(
            formed("Um, can you send me the the file?"),
            "Can you send me the file?"
        );
        assert_eq!(
            formed("I think, uh, it is is fine, uh."),
            "I think, it is fine,"
        );
        assert_eq!(formed(""), "");
    }

    #[test]
    fn numbers_are_written_in_digits() {
        let same = |said: &str, written: &str| assert_eq!(formed(said), written);
        same("It is twenty five percent.", "It is 25 percent.");
        same("We have two hundred and five people", "We have 205 people");
        same(
            "The rent is five lakh, and more",
            "The rent is 5 lakh, and more",
        );
        same("It is one thousand two hundred.", "It is 1200.");
        same("It was twenty twenty six", "It was twenty twenty six");
        same("We have two or three people", "We have two or three people");
        same("It is fifty fifty", "It is fifty fifty");
        same(
            "You are one hundred and I am ten",
            "You are 100 and I am 10",
        );
    }
}
