//! Bold for what each of several questions is about: "- **Dashboard:** What
//! changed?" Only in apps that are known to show such signs as bold. Anywhere
//! else they would stand in the text as they are, so the words stay plain.

/// By bundle id: chats and notes that show "**…**" as bold where it is typed.
const SHOWN_IN: &[&str] = &[
    "com.hnc.Discord",
    "ru.keepcoder.Telegram",
    "md.obsidian",
    "notion.id",
    "com.linear",
];
const LONGEST_NAME: usize = 4;
const FEWEST: usize = 2;

pub fn is_shown_in(app: Option<&str>) -> bool {
    app.is_some_and(|app| SHOWN_IN.iter().any(|a| a.eq_ignore_ascii_case(app)))
}

/// The text with every such name in bold. As it was, unless there are
/// several.
pub fn with_bold_names(text: &str) -> String {
    let lines: Vec<String> = text.lines().map(|l| bold(l).unwrap_or(l.into())).collect();
    let changed = lines.iter().zip(text.lines()).filter(|(a, b)| a != b);
    if changed.count() < FEWEST {
        return text.to_owned();
    }
    lines.join("\n")
}

/// Without the signs, for an app that would show them as they are.
pub fn without_bold_names(text: &str) -> String {
    let plain = |line: &str| {
        let (sign, rest) = point(line)?;
        let rest = rest.strip_prefix("**")?;
        let (name, asked) = rest.split_once(":** ")?;
        Some(format!("{sign}{name}: {asked}"))
    };
    let lines: Vec<String> = text.lines().map(|l| plain(l).unwrap_or(l.into())).collect();
    lines.join("\n")
}

/// The sign of a point of a list, and what stands after it.
fn point(line: &str) -> Option<(&str, &str)> {
    let digits = line.trim_start_matches(|c: char| c.is_ascii_digit());
    let sign = match digits.len() < line.len() {
        true => line.len() - digits.len() + digits.strip_prefix(". ").map(|_| 2)?,
        false => line.strip_prefix("- ").map(|_| 2)?,
    };
    Some(line.split_at(sign))
}

/// A point that names in a few words what its question is about.
fn bold(line: &str) -> Option<String> {
    let (sign, rest) = point(line)?;
    let (name, asked) = rest.split_once(": ")?;
    let short = name.split_whitespace().count() <= LONGEST_NAME;
    let whole = !name.contains(['.', '!', '?', ',', ';', '*']) && !name.is_empty();
    (short && whole && asked.contains('?')).then(|| format!("{sign}**{name}:** {asked}"))
}
