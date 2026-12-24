//! A summary as a list of lines, each with a short name a model can point to.

use md_types::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum List {
    Overview,
    Points,
    Decisions,
    Actions,
}

impl List {
    pub const fn letter(self) -> char {
        match self {
            Self::Overview => 'O',
            Self::Points => 'K',
            Self::Decisions => 'D',
            Self::Actions => 'A',
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Line {
    /// "K2" is the second key point.
    pub name: String,
    pub list: List,
    /// Empty once it is removed.
    pub text: String,
    pub owner: Option<String>,
}

pub fn content(summary: &Summary) -> SummaryContent {
    SummaryContent {
        overview: summary.overview.clone(),
        key_points: summary.key_points.clone(),
        decisions: summary.decisions.clone(),
        actions: summary.actions.clone(),
    }
}

pub fn flat(content: &SummaryContent) -> Vec<Line> {
    let line = |list: List, i: usize, text: &str, owner: Option<String>| Line {
        name: format!("{}{}", list.letter(), i + 1),
        list,
        text: text.into(),
        owner,
    };
    let texts = |list, all: &[String]| -> Vec<Line> {
        let all = all.iter().enumerate();
        all.map(|(i, t)| line(list, i, t, None)).collect()
    };
    let mut out = vec![line(List::Overview, 0, &content.overview, None)];
    out.extend(texts(List::Points, &content.key_points));
    out.extend(texts(List::Decisions, &content.decisions));
    let actions = content.actions.iter().enumerate();
    out.extend(actions.map(|(i, a)| line(List::Actions, i, &a.text, a.owner.clone())));
    out
}

pub fn joined(lines: &[Line]) -> SummaryContent {
    let of = |list: List| {
        lines
            .iter()
            .filter(move |l| l.list == list && !l.text.trim().is_empty())
    };
    let texts = |list| of(list).map(|l| l.text.clone()).collect::<Vec<_>>();
    SummaryContent {
        overview: texts(List::Overview).join(" "),
        key_points: texts(List::Points),
        decisions: texts(List::Decisions),
        actions: of(List::Actions)
            .map(|l| ActionItem {
                text: l.text.clone(),
                owner: l.owner.clone(),
            })
            .collect(),
    }
}

/// Lines that are new or differ, and lines that are gone.
pub fn changed(before: &SummaryContent, after: &SummaryContent) -> usize {
    let key = |l: &Line| (l.list.letter(), l.text.clone(), l.owner.clone());
    let old: Vec<_> = flat(before).iter().map(key).collect();
    let new: Vec<_> = flat(after).iter().map(key).collect();
    let fresh = new.iter().filter(|l| !old.contains(l)).count();
    let gone = old.iter().filter(|l| !new.contains(l)).count();
    fresh.max(gone)
}
