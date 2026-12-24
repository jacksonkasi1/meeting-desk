//! Web addresses in plain text.

const SCHEMES: [&str; 2] = ["http://", "https://"];

fn starts_with(text: &str, prefix: &str) -> bool {
    text.get(..prefix.len())
        .is_some_and(|start| start.eq_ignore_ascii_case(prefix))
}

/// Whether a link in the notes may lead there.
pub(crate) fn is_allowed(address: &str) -> bool {
    let known = SCHEMES
        .iter()
        .chain(&["mailto:"])
        .any(|scheme| starts_with(address, scheme) && address.len() > scheme.len());
    known && !address.chars().any(char::is_control)
}

/// Leaves out what ends a sentence rather than an address.
fn trimmed(found: &str) -> &str {
    let unspoken = |s: &str| {
        s.trim_end_matches(|c: char| ".,;:!?'”’»…".contains(c))
            .len()
    };
    let mut link = &found[..unspoken(found)];
    // A bracket belongs to the address only if it was opened there.
    while link.ends_with([')', ']', '}'])
        && link.matches([')', ']', '}']).count() > link.matches(['(', '[', '{']).count()
    {
        link = &link[..link.len() - 1];
        link = &link[..unspoken(link)];
    }
    link
}

fn has_host(link: &str) -> bool {
    let rest = link.split_once("//").map_or("", |(_, rest)| rest);
    let host = rest.split(['/', '?', '#']).next().unwrap_or_default();
    host.starts_with(|c: char| c.is_alphanumeric() || c == '[')
}

/// The whole text in order. True marks a web address.
pub(crate) fn split(text: &str) -> Vec<(&str, bool)> {
    let mut parts = vec![];
    let mut done = 0;
    let mut at = 0;
    while let Some(next) = text[at..].find(['h', 'H']) {
        let start = at + next;
        at = start + 1;
        // Inside another word it is part of something else, such as
        // "javascript:https://".
        let inside = text[..start]
            .chars()
            .next_back()
            .is_some_and(|c| c.is_alphanumeric() || ":/@.".contains(c));
        if inside || !SCHEMES.iter().any(|s| starts_with(&text[start..], s)) {
            continue;
        }
        let rest = &text[start..];
        let end = rest
            .find(|c: char| c.is_whitespace() || c.is_control() || "<>\"".contains(c))
            .unwrap_or(rest.len());
        let link = trimmed(&rest[..end]);
        if !has_host(link) {
            continue;
        }
        if start > done {
            parts.push((&text[done..start], false));
        }
        parts.push((link, true));
        done = start + link.len();
        at = done;
    }
    if done < text.len() {
        parts.push((&text[done..], false));
    }
    parts
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn addresses_are_found_without_what_surrounds_them() {
        let text = "See (https://a.example/x_(1)), HTTP://b.example! and xhttps://c.example h";
        let links: Vec<&str> = split(text)
            .into_iter()
            .filter_map(|(t, link)| link.then_some(t))
            .collect();
        assert_eq!(links, ["https://a.example/x_(1)", "HTTP://b.example"]);
        for text in [
            text,
            "",
            "https://",
            "hh ஹ https://க.example",
            "http://[::1]/",
        ] {
            let whole: String = split(text).into_iter().map(|p| p.0).collect();
            assert_eq!(whole, text);
        }
    }

    #[test]
    fn only_web_and_mail_addresses_are_allowed() {
        for good in ["https://a.b", "HTTP://a", "mailto:a@b.c"] {
            assert!(is_allowed(good));
        }
        for bad in [
            "javascript:alert(1)",
            " https://a.b",
            "https://",
            "https://a\nb",
            "java\tscript:x",
            "file:///etc/passwd",
            "data:text/html,x",
            "//a.b",
            "",
            "ம",
        ] {
            assert!(!is_allowed(bad), "{bad}");
        }
    }
}
