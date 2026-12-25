//! Whether two spellings are the same name to the ear: "Kartik", "Karthick"
//! and "Karthik". Rules for names in Latin letters as they are written in
//! India and in English.

/// In this order; what has been written is not looked at again.
const SPELLINGS: &[(&str, &str)] = &[
    ("ksh", "ks"),
    ("tch", "ch"),
    ("sch", "sh"),
    ("ph", "f"),
    ("th", "t"),
    ("dh", "d"),
    ("bh", "b"),
    ("gh", "g"),
    ("kh", "k"),
    ("ck", "k"),
    ("ch", "ch"),
    ("sh", "sh"),
    ("ce", "se"),
    ("ci", "si"),
    ("cy", "si"),
    ("ee", "i"),
    ("oo", "u"),
    ("c", "k"),
    ("q", "k"),
    ("x", "ks"),
    ("z", "s"),
    ("w", "v"),
    ("y", "i"),
];

pub fn sound(word: &str) -> String {
    let word = word.to_lowercase();
    let mut out = String::new();
    let mut rest = &*word;
    while let Some(first) = rest.chars().next() {
        let spelled = SPELLINGS.iter().find(|(from, _)| rest.starts_with(from));
        let (sound, length) = match spelled {
            Some((from, to)) => ((*to).to_owned(), from.len()),
            None => (first.to_string(), first.len_utf8()),
        };
        for c in sound.chars() {
            if !out.ends_with(c) {
                out.push(c);
            }
        }
        rest = &rest[length..];
    }
    // Hardly heard at the end: "Sarah" and "Sara".
    if out.len() > 2 && out.ends_with('h') && !out.ends_with("ch") && !out.ends_with("sh") {
        out.pop();
    }
    out
}

/// Close enough that one was heard for the other: they begin with the same
/// sound, and a third of the letters may differ.
pub fn is_alike(a: &str, b: &str) -> bool {
    let (one, other) = (sound(a), sound(b));
    let longest = a.chars().count().max(b.chars().count());
    let apart = distance(a, b).min(distance(&one, &other));
    one.chars().next() == other.chars().next() && apart <= (longest / 3).max(1)
}

/// How far a name is from one that was perhaps meant, or None when it is
/// another one. Looser than `is_alike`: vowels are what people get wrong first,
/// so the other letters may speak for a name ("Vshani", "Varshini").
pub fn apart(a: &str, b: &str) -> Option<usize> {
    let (one, other) = (sound(a), sound(b));
    if one.chars().next() != other.chars().next() {
        return None;
    }
    let longest = a.chars().count().max(b.chars().count());
    let apart = distance(a, b).min(distance(&one, &other));
    // Of short names nearly every letter counts.
    let few = if longest < 5 { 0 } else { (longest / 3).max(1) };
    if apart <= few {
        return Some(2 * apart);
    }
    let (one, other) = (consonants(&one), consonants(&other));
    let telling = one.len().min(other.len()) >= 3;
    let close = telling && distance(&one, &other) <= 1 && apart <= longest / 2;
    close.then_some(2 * apart + 1)
}

fn consonants(sound: &str) -> String {
    let vowel = |c: &char| matches!(c, 'a' | 'e' | 'i' | 'o' | 'u');
    sound.chars().filter(|c| !vowel(c)).collect()
}

pub fn distance(a: &str, b: &str) -> usize {
    let b: Vec<char> = b.to_lowercase().chars().collect();
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, c) in a.to_lowercase().chars().enumerate() {
        let mut corner = row[0];
        row[0] = i + 1;
        for (j, d) in b.iter().enumerate() {
            let change = corner + usize::from(c != *d);
            corner = row[j + 1];
            row[j + 1] = change.min(corner + 1).min(row[j] + 1);
        }
    }
    row[b.len()]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spellings_of_one_name_sound_the_same() {
        for (a, b) in [
            ("Karthik", "Kartik"),
            ("Karthik", "Karthick"),
            ("Karthik", "carthik"),
            ("Priya", "Preeya"),
            ("Lakshmi", "Laxmi"),
            ("Sarah", "Sara"),
            ("Vivek", "Viveck"),
            ("Stephan", "Stefan"),
        ] {
            assert_eq!(sound(a), sound(b), "{a} {b}");
        }
        for (a, b) in [
            ("Karthik", "Kavitha"),
            ("Maria", "Mariam"),
            ("Anita", "Anika"),
            ("Suresh", "Sures"),
            ("Ravi", "Rani"),
        ] {
            assert_ne!(sound(a), sound(b), "{a} {b}");
        }
    }

    #[test]
    fn a_name_is_recognised_by_its_consonants() {
        for (asked, said) in [
            ("vshani", "varshini"),
            ("varsini", "varshini"),
            ("bharshini", "varshini"),
            ("srinath", "shreenath"),
        ] {
            let same_start = sound(asked)[..1] == sound(said)[..1];
            assert_eq!(apart(asked, said).is_some(), same_start, "{asked} {said}");
        }
        for (asked, said) in [
            ("vshani", "dinesh"),
            ("vshani", "nakul"),
            ("ravi", "rani"),
            ("karthik", "kavitha"),
        ] {
            assert_eq!(apart(asked, said), None, "{asked} {said}");
        }
    }

    #[test]
    fn similar_words_differ_in_a_few_letters() {
        assert!(is_alike("kartik", "karthik"));
        assert!(is_alike("kubectel", "kubectl"));
        assert!(is_alike("cavitha", "kavitha"));
        assert!(is_alike("cassie", "kasi"));
        assert!(!is_alike("kartik", "priya"));
        assert!(!is_alike("kartik", "martin"));
        assert!(!is_alike("cat", "kitten"));
        assert_eq!(distance("", "abc"), 3);
    }
}
