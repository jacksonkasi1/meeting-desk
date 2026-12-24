//! Who a speaker is, and two speakers who are one person.

use super::swap;
use super::{say, Mind, Question, Reply};
use crate::text::{plain, CHAR};
use md_types::*;
use serde::Deserialize;

const LONGEST_NAME: usize = 80;
const MOST: usize = 8;

const INSTRUCTIONS: &str = "\
You read who the speakers of a meeting are, as a person says it, and put it into a fixed form. The request may be in any language.

Between <speakers> and </speakers> are the present names of the speakers. Between <request> and </request> is what the person says.

- \"rename\" gives a speaker the name the person says.
- \"merge\" is for two speakers of the list who are the same person: speaker goes away, into stays.

Examples, when the speakers are Speaker 1, Speaker 2 and Kavita:
\"Speaker 1 is Asha\" gives {\"people\": [{\"do\": \"rename\", \"speaker\": \"Speaker 1\", \"name\": \"Asha\"}]}
\"It is Kavitha, not Kavita\" gives {\"people\": [{\"do\": \"rename\", \"speaker\": \"Kavita\", \"name\": \"Kavitha\"}]}
\"Speaker 2 is also Kavita\" gives {\"people\": [{\"do\": \"merge\", \"speaker\": \"Speaker 2\", \"into\": \"Kavita\"}]}
\"பேச்சாளர் 2 ரவி\" gives {\"people\": [{\"do\": \"rename\", \"speaker\": \"Speaker 2\", \"name\": \"ரவி\"}]}

Give only what the request says. Answer with one JSON object like these.";

#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "do", rename_all = "lowercase")]
enum Person {
    Rename { speaker: String, name: String },
    Merge { speaker: String, into: String },
}

#[derive(Deserialize)]
struct People {
    people: Vec<Person>,
}

pub fn name(mind: &mut Mind, q: &Question) -> Result<Reply> {
    let l = q.language;
    let Some(entry) = q.reach.target(&q.request) else {
        return Ok(Reply::text(say::which_meeting(l)));
    };
    let speakers = mind.store.transcript(&entry.meeting_id)?.speakers;
    if speakers.is_empty() {
        return Ok(Reply::text(say::no_speakers(l)));
    }
    // The first of two with the same name is as good as the other.
    let by_name = |name: &str| speakers.iter().find(|s| plain(&s.name) == name);
    let names: Vec<_> = speakers.iter().map(|s| plain(&s.name)).collect();
    let people = match swap::wanted(&q.request, &names.join("\n")) {
        Some(swap) if by_name(&swap.from).is_some() => Some(vec![Person::Rename {
            speaker: swap.from,
            name: swap.to,
        }]),
        _ => understand(mind, q, &names)?,
    };
    let mut changes: Vec<ProposedChange> = vec![];
    for person in people.unwrap_or_default() {
        let (speaker, other) = match &person {
            Person::Rename { speaker, name } => (speaker, name),
            Person::Merge { speaker, into } => (speaker, into),
        };
        let Some(from) = by_name(speaker) else {
            continue;
        };
        let known = by_name(other).filter(|s| s.id != from.id);
        let change = match known {
            // Two speakers with one name are one person.
            Some(into) => ProposedChange::MergeSpeakers {
                meeting_id: entry.meeting_id.clone(),
                meeting_title: entry.title.clone(),
                from_id: from.id.clone(),
                from_name: from.name.clone(),
                into_id: into.id.clone(),
                into_name: into.name.clone(),
            },
            None if *other != from.name => ProposedChange::Speaker {
                meeting_id: entry.meeting_id.clone(),
                meeting_title: entry.title.clone(),
                speaker_id: from.id.clone(),
                current_name: from.name.clone(),
                new_name: other.clone(),
            },
            None => continue,
        };
        if !changes.contains(&change) {
            changes.push(change);
        }
    }
    Ok(if changes.is_empty() {
        let names: Vec<_> = names.iter().take(12).map(String::as_str).collect();
        Reply::text(say::speakers_unclear(l, &names.join(", ")))
    } else {
        Reply::changes(say::speakers_named(l, changes.len()), changes)
    })
}

fn understand(mind: &mut Mind, q: &Question, names: &[String]) -> Result<Option<Vec<Person>>> {
    let one_of: Vec<_> = names
        .iter()
        .take(40)
        .map(|n| format!("\"{}\"", n.replace(['\\', '"'], "")))
        .collect();
    let grammar = format!(
        "root ::= \"{{\\\"people\\\": [\" person (\", \" person){{0,{}}} \"]}}\"\n\
         person ::= \"{{\\\"do\\\": \" (rename | merge) \"\\\"}}\"\n\
         rename ::= \"\\\"rename\\\", \\\"speaker\\\": \\\"\" speaker \"\\\", \\\"name\\\": \\\"\" char{{1,{LONGEST_NAME}}}\n\
         merge ::= \"\\\"merge\\\", \\\"speaker\\\": \\\"\" speaker \"\\\", \\\"into\\\": \\\"\" speaker\n\
         speaker ::= {}\n{CHAR}\n",
        MOST - 1,
        one_of.join(" | ")
    );
    let material = format!(
        "<speakers>\n{}\n</speakers>\n<request>\n{}\n</request>",
        names.join("\n"),
        q.request.text
    );
    mind.read(INSTRUCTIONS, material, grammar, 300, |p: People| {
        let said = |p: &Person| match p {
            // Never a name that nobody said.
            Person::Rename { name, .. } => q.request.gives(name),
            Person::Merge { speaker, into } => speaker != into,
        };
        p.people.iter().all(said).then_some(p.people)
    })
}
