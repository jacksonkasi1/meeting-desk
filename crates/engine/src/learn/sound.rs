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
