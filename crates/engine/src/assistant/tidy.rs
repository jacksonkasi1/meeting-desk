//! Puts right what small models do to a text in words.

use super::sources::without_numbers;

/// The same line again, whatever source it names this time.
pub fn without_repeats(text: &str) -> String {
    let mut seen: Vec<String> = vec![];
    let mut lines: Vec<&str> = vec![];
    for line in text.lines() {
        let body = without_numbers(line.trim());
        if body.chars().count() > 20 && seen.contains(&body) {
            continue;
        }
        seen.push(body);
        lines.push(line);
    }
    lines.join("\n").trim_end().to_owned()
}

/// Without "[Your Name]" lines, which a person would forget to fill in.
pub fn without_gaps(text: &str) -> String {
    let gap = |l: &&str| {
        let l = l.trim();
        let inside = l.strip_prefix('[').and_then(|l| l.strip_suffix(']'));
        inside.is_some_and(|i| !i.is_empty() && !i.contains(['[', ']']))
    };
    let lines: Vec<_> = text.lines().filter(|l| !gap(l)).collect();
    lines.join("\n").trim().to_owned()
}

const MONTHS: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];

/// "20 January" stays so when nobody said a year. `known` is all that the
/// model read, where the days of the meetings are written as 2026-01-20.
pub fn without_made_up_years(text: &str, known: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find("20") {
        let (before, year) = rest.split_at(at);
        out.push_str(before);
        let digits = year.chars().take_while(char::is_ascii_digit).count();
        let year = &year[..digits];
        if digits == 4 && !known_year(&out, year, known) {
            if let Some(date) = date_before(&out) {
                out.truncate(date);
                rest = &rest[at + digits..];
                continue;
            }
        }
        out.push_str(year);
        rest = &rest[at + digits..];
    }
    out.push_str(rest);
    out
}

/// Said, or the day of a meeting.
fn known_year(before: &str, year: &str, known: &str) -> bool {
    let said = known.match_indices(year).any(|(at, _)| {
        // Not a day of a meeting, which says nothing about other days.
        !known[at + year.len()..].starts_with('-')
    });
    let words: Vec<&str> = before
        .rsplit(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .take(2)
        .collect();
    let month = words
        .iter()
        .find_map(|w| MONTHS.iter().position(|m| m == w));
    let day = words.iter().find_map(|w| day_of(w));
    let written = month
        .zip(day)
        .map(|(m, d)| format!("{year}-{:02}-{d:02}", m + 1));
    said || written.is_some_and(|w| known.contains(&w))
}

fn day_of(word: &str) -> Option<u32> {
    let digits: String = word.chars().take_while(char::is_ascii_digit).collect();
    digits.parse().ok().filter(|d| (1..=31).contains(d))
}

/// Where a date ends that has a day and a month before its year.
fn date_before(text: &str) -> Option<usize> {
    let end = text.trim_end_matches([' ', ',']).len();
    let words: Vec<&str> = text[..end].rsplitn(3, ' ').take(2).collect();
    let [last, first] = words.as_slice() else {
        return None;
    };
    let plain = |w: &str| w.trim_matches(|c: char| !c.is_alphanumeric()).to_owned();
    let month = |w: &str| MONTHS.contains(&plain(w).as_str());
    let day = |w: &str| day_of(&plain(w)).is_some();
    (month(last) && day(first) || day(last) && month(first)).then_some(end)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn years_nobody_said_go_and_others_stay() {
        let known =
            "## Launch (2026-12-24 Thu)\n[1] We open on 20 January. The 2024 budget is 2,50,000.";
        let fixed = |t: &str| without_made_up_years(t, known);
        assert_eq!(
            fixed("Opens on **January 20, 2027**. [1]"),
            "Opens on **January 20**. [1]"
        );
        assert_eq!(fixed("On 20 January 2026."), "On 20 January.");
        assert_eq!(
            fixed("Held on December 24, 2026."),
            "Held on December 24, 2026."
        );
        assert_eq!(
            fixed("The 2024 budget, 2000 rupees"),
            "The 2024 budget, 2000 rupees"
        );
        assert_eq!(fixed("On 3 May 2024"), "On 3 May 2024");
    }

    #[test]
    fn repeated_lines_and_gaps_go() {
        let text = "- Call the landlord by Friday [1].\n- Rent\n- Call the landlord by Friday [2].\n- Rent";
        assert_eq!(
            without_repeats(text),
            "- Call the landlord by Friday [1].\n- Rent\n- Rent"
        );
        assert_eq!(
            without_gaps("Regards,\n[Your Name]\n[1] and [2]"),
            "Regards,\n[1] and [2]"
        );
    }
}
