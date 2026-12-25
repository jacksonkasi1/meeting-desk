//! Titles and folders, for one meeting or hundreds. The request is first
//! taken apart into one of a few plain wishes; then meetings are looked at in
//! batches, each with a question that has only a few possible answers.

mod choose;
mod sort;
mod titles;

use super::each::{each, Task};
use super::request::{appears, words, Request};
use super::scope::says_this;
use super::{say, Mind, Question, Reply};
use crate::text::{plain, CHAR, FOLDER, TITLE};
use md_store::LibraryEntry;
use md_types::*;
use serde::Deserialize;

/// Folders a model is told about.
const MAX_FOLDERS: usize = 60;

#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Do {
    /// Finds folders for many meetings.
    Sort,
    /// Puts certain meetings into one folder.
    Move,
    Titles,
    CreateFolder,
    RenameFolder,
    DeleteFolder,
}

#[derive(Debug, Clone, Deserialize)]
struct Wish {
    #[serde(rename = "do")]
    what: Do,
    /// The folder it is about, or the one to move to.
    folder: Option<String>,
    /// The new name of a meeting or a folder.
    name: Option<String>,
}

impl Wish {
    fn only(what: Do) -> Self {
        Self {
            what,
            folder: None,
            name: None,
        }
    }
}

const INSTRUCTIONS: &str = "\
You read what a person wants done with the list of their recorded meetings and their folders, and put it into a fixed form. The request may be in any language.

- do: \"sort\" makes several folders or finds the right folder for many meetings. \"move\" puts one or some meetings into one folder. \"titles\" gives one or many meetings a new title. \"create_folder\" only makes an empty folder. \"rename_folder\" gives a folder another name. \"delete_folder\" removes a folder.
- folder: the name of the folder the person gives, spelled as in the request or as in the list of folders. null when none is given.
- name: the new title or the new folder name, only when the person gives it word for word. Otherwise null.

Examples:
\"Sort everything by customer\" is {\"do\": \"sort\", \"folder\": null, \"name\": null}
\"Put my calls with the bank in Finance\" is {\"do\": \"move\", \"folder\": \"Finance\", \"name\": null}
\"Move this to a new folder called Hiring\" is {\"do\": \"move\", \"folder\": \"Hiring\", \"name\": null}
\"Call this one Rent talk\" is {\"do\": \"titles\", \"folder\": null, \"name\": \"Rent talk\"}
\"Give my recordings better names\" is {\"do\": \"titles\", \"folder\": null, \"name\": null}
\"Make a folder Travel\" is {\"do\": \"create_folder\", \"folder\": \"Travel\", \"name\": null}
\"Folder Travel should be called Trips\" is {\"do\": \"rename_folder\", \"folder\": \"Travel\", \"name\": \"Trips\"}
\"Remove the folder Old\" is {\"do\": \"delete_folder\", \"folder\": \"Old\", \"name\": null}
\"ஒவ்வொரு வாடிக்கையாளருக்கும் ஒரு கோப்புறை\" is {\"do\": \"sort\", \"folder\": null, \"name\": null}
\"इसे Finance फ़ोल्डर में डालो\" is {\"do\": \"move\", \"folder\": \"Finance\", \"name\": null}

Answer with one JSON object like these.";

pub fn organise(mind: &mut Mind, q: &Question) -> Result<Reply> {
    let r = &q.request;
    let l = q.language;
    if q.reach.all.is_empty() && q.reach.this.is_none() {
        return Ok(Reply::text(say::no_meetings(l)));
    }
    if r.has(&[
        "out of the folder",
        "out of its folder",
        "from the folder",
        "from its folder",
        "from this folder",
    ]) && r.has(&["remove", "take", "move"])
    {
        return Ok(Reply::text(say::folder_out(l)));
    }
    let folders = mind.store.folders()?;
    let wish = match clearly(r) {
        Some(what) => Wish::only(what),
        None => {
            // The words are a safer guide than an answer of no use.
            let read = understand(mind, r, &folders)?;
            match read.or_else(|| roughly(r).map(Wish::only)) {
                Some(wish) => wish,
                None => return Ok(Reply::text(say::not_understood(l))),
            }
        }
    };
    let folder = wish.folder.as_deref().and_then(|name| usable(name, FOLDER));
    match (wish.what, folder) {
        (Do::Sort, _) => sort::sort(mind, q, &folders),
        (Do::Move, Some(folder)) => move_to(mind, q, &spelled(&folder, &folders)),
        (Do::Move, None) => sort::sort(mind, q, &folders),
        (Do::Titles, _) => titles::titles(mind, q, wish.name.as_deref()),
        (Do::CreateFolder, Some(name)) => Ok(match existing(&name, &folders) {
            Some(folder) => Reply::text(say::folder_exists(l, &folder.name)),
            None => Reply::change(
                say::folder_new(l, &name),
                ProposedChange::CreateFolder { name },
            ),
        }),
        (Do::CreateFolder, None) => sort::sort(mind, q, &folders),
        (Do::RenameFolder | Do::DeleteFolder, name) => {
            Ok(change_folder(q, &wish, name.as_deref(), &folders))
        }
    }
}

/// What even the smallest model need not be asked.
fn clearly(r: &Request) -> Option<Do> {
    let every = r.has(&[
        "each",
        "every",
        "per",
        "by project",
        "by customer",
        "by client",
        "by topic",
        "by team",
        "folders",
        "ஒவ்வொரு",
        "வாரியாக",
        "हर",
        "के हिसाब",
        "के अनुसार",
    ]);
    let makes = r.has(&[
        "make",
        "create",
        "organi*",
        "sort",
        "group",
        "arrange",
        "put",
        "உருவாக்க",
        "பிரி",
        "அமை",
        "बनाओ",
        "बनाएं",
        "बाँट",
        "बांट",
    ]);
    let removes = r.has(super::kind::REMOVE) || r.has(&["rename"]);
    if every && makes && !removes {
        return Some(Do::Sort);
    }
    // "Rename all calls to Rent" and "called Rent" give a name to be read.
    let names = r.quoted().is_some() || r.has(&["to", "as", "called", "named"]);
    let all = r.has(&["every", "each", "all"]);
    (all && r.has(TITLE_WORDS) && !r.has(super::kind::FOLDER) && !names).then_some(Do::Titles)
}

/// The likeliest wish, when a model could not say.
fn roughly(r: &Request) -> Option<Do> {
    if r.has(super::kind::FOLDER) {
        let changes = r.has(super::kind::REMOVE) || r.has(super::kind::TITLE);
        return (!changes && about_many(r)).then_some(Do::Sort);
    }
    r.has(super::kind::TITLE).then_some(Do::Titles)
}

/// Those of `kind::TITLE` in English.
const TITLE_WORDS: &[&str] = &["rename", "retitle", "title*"];

fn understand(mind: &mut Mind, r: &Request, folders: &[Folder]) -> Result<Option<Wish>> {
    let names: Vec<_> = folders
        .iter()
        .take(MAX_FOLDERS)
        .map(|f| plain(&f.name))
        .collect();
    let material = format!(
        "<folders>\n{}\n</folders>\n<request>\n{}\n</request>",
        names.join("\n"),
        r.text
    );
    let grammar = format!(
        "root ::= \"{{\\\"do\\\": \\\"\" do \"\\\", \\\"folder\\\": \" folder \", \\\"name\\\": \" name \"}}\"\n\
         do ::= \"sort\" | \"move\" | \"titles\" | \"create_folder\" | \"rename_folder\" | \"delete_folder\"\n\
         folder ::= \"null\" | \"\\\"\" char{{1,{FOLDER}}} \"\\\"\"\n\
         name ::= \"null\" | \"\\\"\" char{{1,{TITLE}}} \"\\\"\"\n{CHAR}\n"
    );
    let given = |name: Option<String>| {
        name.filter(|n| r.gives(n) || folders.iter().any(|f| same(&f.name, n)))
    };
    mind.read(INSTRUCTIONS, material, grammar, 160, |w: Wish| {
        let folder = given(w.folder.clone());
        // A name that nobody gave was made up. That spoils only what is done
        // with that folder: titles need none, and sorting finds its own.
        let needless = matches!(w.what, Do::Titles | Do::Sort);
        (needless || w.folder.is_none() || folder.is_some()).then_some(Wish {
            what: w.what,
            folder,
            name: given(w.name),
        })
    })
}

fn change_folder(q: &Question, wish: &Wish, name: Option<&str>, folders: &[Folder]) -> Reply {
    let l = q.language;
    if folders.is_empty() {
        return Reply::text(say::no_folders(l));
    }
    let said = folders.iter().filter(|f| q.request.gives(&f.name));
    let folder = name
        .and_then(|n| existing(n, folders))
        .or_else(|| said.max_by_key(|f| f.name.chars().count()));
    let Some(folder) = folder else {
        let names: Vec<_> = folders.iter().take(12).map(|f| f.name.as_str()).collect();
        return Reply::text(say::folder_unknown(l, &names.join(", ")));
    };
    let (folder_id, current) = (folder.id.clone(), folder.name.clone());
    if wish.what == Do::DeleteFolder {
        let text = say::folder_deleted(l, &current);
        return Reply::change(
            text,
            ProposedChange::DeleteFolder {
                folder_id,
                name: current,
            },
        );
    }
    let new = wish
        .name
        .as_deref()
        .and_then(|n| usable(n, FOLDER))
        .filter(|n| *n != current);
    match new {
        Some(new) if existing(&new, folders).is_some_and(|f| f.id != folder_id) => {
            Reply::text(say::folder_exists(l, &new))
        }
        Some(new_name) => Reply::change(
            say::folder_renamed(l, &current, &new_name),
            ProposedChange::RenameFolder {
                folder_id,
                current_name: current,
                new_name,
            },
        ),
        None => Reply::text(say::not_understood(l)),
    }
}

fn about_many(r: &Request) -> bool {
    r.has(&[
        "meetings",
        "calls",
        "recordings",
        "all",
        "every",
        "each",
        "கூட்டங்கள",
        "मीटिंग्स",
        "सभी",
    ])
}

/// Whether the open meeting is meant: "this", or nothing else is named.
fn about_this(q: &Question) -> bool {
    let r = &q.request;
    let many = about_many(r);
    says_this(r)
        || !many && r.has(&["this", "it", "இதை", "இந்த", "இதன்", "इसे", "इस", "इसका"])
        || !many && q.reach.named.is_empty()
}

fn move_to(mind: &mut Mind, q: &Question, folder: &str) -> Result<Reply> {
    if let Some(reply) = nothing_then(q) {
        return Ok(reply);
    }
    let entries = choose::chosen(mind, q)?;
    let changes = entries
        .iter()
        .map(|e| change(e, None, Some(folder.to_owned())))
        .collect();
    propose(mind, q, changes, 0)
}

fn change(entry: &LibraryEntry, title: Option<String>, folder: Option<String>) -> LibraryChange {
    LibraryChange {
        meeting_id: entry.meeting_id.clone(),
        current_title: entry.title.clone(),
        current_folder: entry.folder.clone(),
        new_title: title,
        new_folder: folder,
    }
}

/// `left` meetings were looked at and fit nowhere.
fn propose(
    mind: &mut Mind,
    q: &Question,
    changes: Vec<LibraryChange>,
    left: usize,
) -> Result<Reply> {
    let l = q.language;
    let looked = q.reach.all.len().max(1);
    let found = !changes.is_empty();
    let plan = mind.store.trim_plan(LibraryPlan { changes })?;
    let mut text = match plan.changes.as_slice() {
        [] if found => say::library_already(l),
        [] => say::library_nothing(l, looked),
        [LibraryChange {
            new_title: Some(title),
            new_folder: None,
            ..
        }] => say::title_proposed(l, title),
        many => say::library(l, many.len(), looked.max(many.len())),
    };
    if left > 0 && !plan.changes.is_empty() {
        text.push(' ');
        text.push_str(&say::library_left(l, left));
        if mind.is_small() {
            text.push(' ');
            text.push_str(&say::small_model(l));
        }
    }
    if !q.reach.everything && !about_this(q) {
        text.push(' ');
        text.push_str(&say::only_here(l, looked));
    }
    if plan.changes.is_empty() {
        return Ok(Reply::text(text));
    }
    Ok(Reply::change(text, ProposedChange::Library { plan }))
}

/// The day gives "last week" a meaning.
fn before(r: &Request) -> String {
    format!(
        "Today is {}.\n<request>\n{}\n</request>",
        crate::text::day(crate::retention::now_ms()),
        r.text
    )
}

fn same(a: &str, b: &str) -> bool {
    words(a) == words(b)
}

fn existing<'a>(name: &str, folders: &'a [Folder]) -> Option<&'a Folder> {
    let exact = folders.iter().find(|f| same(&f.name, name));
    exact.or_else(|| {
        // "the finance folder" is "Finance".
        let mut near = folders.iter().filter(|f| appears(&f.name, name));
        near.next().filter(|_| near.next().is_none())
    })
}

/// As the folder is called if there is one already.
fn spelled(name: &str, folders: &[Folder]) -> String {
    let found = folders.iter().find(|f| same(&f.name, name));
    found.map_or_else(|| name.to_owned(), |f| f.name.clone())
}

/// What a model writes when it has no name.
fn is_blank(name: &str) -> bool {
    const BLANK: &[&str] = &[
        "none",
        "n a",
        "unknown",
        "untitled",
        "unnamed",
        "no title",
        "no name",
        "no folder",
        "title",
        "new title",
        "meeting title",
        "folder",
        "folder name",
        "not available",
    ];
    crate::text::is_nothing(name) || BLANK.contains(&words(name).join(" ").as_str())
}

/// A time was named, and there are no meetings of it. Never all of them
/// instead.
fn nothing_then(q: &Question) -> Option<Reply> {
    let r = &q.request;
    let this = says_this(r) || q.reach.this.is_some() && r.has(&["this", "it", "இதை", "इसे"]);
    (q.reach.timed && q.reach.named.is_empty() && !this)
        .then(|| Reply::text(say::nothing_then(q.language)))
}

/// A name that can be given to something.
fn usable(name: &str, most: usize) -> Option<String> {
    let name = name.split_whitespace().collect::<Vec<_>>().join(" ");
    let name = name.trim_matches(|c: char| matches!(c, '"' | '“' | '”' | '.' | '।'));
    let fine = name.chars().any(char::is_alphanumeric)
        && !is_blank(name)
        && name.chars().count() <= most
        && !name.chars().any(char::is_control);
    fine.then(|| name.to_owned())
}
