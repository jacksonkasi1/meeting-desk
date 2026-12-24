//! The exact form of every answer, as GBNF. Lengths are bounded, so a model
//! that repeats itself still comes to an end.

pub const OVERVIEW: usize = 700;
pub const LINE: usize = 200;
pub const OWNER: usize = 40;
pub const POINTS: usize = 8;
pub const TITLE: usize = 120;
pub const FOLDER: usize = 60;

/// A list may be written over several lines. Small models insist on that, and
/// put stray marks in the first item when they can't.
const GAP: &str = r#"gap ::= ("\n" " "{0,8})?"#;
pub const CHAR: &str = r#"char ::= [^"\\\x00-\x1F\x7F] | "\\" ["\\/]"#;

fn lists() -> String {
    let more = POINTS - 1;
    format!(
        r#"points ::= "[" gap (line ("," " "? gap line){{0,{more}}} gap)? "]"
actions ::= "[" gap (action ("," " "? gap action){{0,{more}}} gap)? "]"
action ::= "{{\"text\": " line ", \"owner\": " owner "}}"
owner ::= "null" | "\"" char{{1,{OWNER}}} "\""
line ::= "\"" char{{1,{LINE}}} "\""
{GAP}
{CHAR}
"#
    )
}

pub fn summary() -> String {
    format!(
        r#"root ::= "{{\"overview\": " overview ", \"key_points\": " points ", \"decisions\": " points ", \"actions\": " actions ", \"title\": " title "}}"
overview ::= "\"" char{{1,{OVERVIEW}}} "\""
title ::= "\"" word (" " word){{2,7}} "\""
word ::= [^ "\\\x00-\x1F\x7F]{{1,24}}
{}"#,
        lists()
    )
}

pub fn notes() -> String {
    format!(
        r#"root ::= "{{\"key_points\": " points ", \"decisions\": " points ", \"actions\": " actions "}}"
{}"#,
        lists()
    )
}
