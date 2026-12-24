//! "Write the action items into my notes": the summary has them already, so
//! they are copied, and nothing can go wrong with them.

use super::*;
use crate::assistant::request::Request;

/// None when the request wants something else, or more than a copy.
pub fn copied(q: &Question, summary: &Summary) -> Option<String> {
    let r = &q.request;
    let special = r.has(&[
        "about",
        "only",
        "except",
        "short*",
        "brief*",
        "பற்றி",
        "के बारे",
    ]);
    if special || r.wanted_language().is_some() || r.has(REWORD) {
        return None;
    }
    let names: Vec<&str> = summary
        .actions
        .iter()
        .filter_map(|a| a.owner.as_deref())
        .filter(|name| r.gives(name))
        .collect();
    let of = |a: &&ActionItem| {
        names.is_empty() || a.owner.as_deref().is_some_and(|o| names.contains(&o))
    };
    let actions = summary.actions.iter().filter(of).map(|a| match &a.owner {
        Some(owner) => format!("- [ ] {owner}: {}", a.text),
        None => format!("- [ ] {}", a.text),
    });
    let bullets = |all: &[String]| all.iter().map(|t| format!("- {t}")).collect::<Vec<_>>();
    let mut parts: Vec<(&str, Vec<String>)> = vec![];
    if wants(
        r,
        &["key point*", "main point*", "முக்கிய குறிப்ப", "मुख्य बिंदु"],
    ) {
        parts.push(("Key points", bullets(&summary.key_points)));
    }
    if wants(r, &["decisions", "முடிவுகள", "निर्णय"]) {
        parts.push(("Decisions", bullets(&summary.decisions)));
    }
    if wants(r, &["action*", "to dos", "tasks", "செயல்கள", "कार्य"]) {
        parts.push(("Action items", actions.collect()));
    }
    // What the summary does not have may still be in the transcript.
    if parts.is_empty() || parts.iter().any(|(_, lines)| lines.is_empty()) {
        return None;
    }
    if let [(_, lines)] = parts.as_slice() {
        return Some(lines.join("\n"));
    }
    let parts: Vec<_> = parts
        .iter()
        .map(|(name, lines)| format!("## {name}\n\n{}", lines.join("\n")))
        .collect();
    Some(parts.join("\n\n"))
}

/// "Under Key Points" says where, not what.
fn wants(r: &Request, words: &[&str]) -> bool {
    r.has(words) && !r.has(&["under", "below", "கீழ்", "के नीचे"])
}
