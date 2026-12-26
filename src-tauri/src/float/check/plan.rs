//! What to draw for the mistakes of a text field, from where its app says
//! they are. An underline in the wrong place is worse than none, so one
//! doubtful answer turns all of them into a small dot at the field's corner.
//! Pure. Places count from the upper left corner of the first screen.

use crate::float::place::Rect;

/// A line of text is between these heights.
const LINE: std::ops::RangeInclusive<f64> = 6.0..=90.0;
/// A field smaller than this is no place for a dot.
const FIELD: f64 = 16.0;
/// How far a word may stand out of its field, as apps round differently.
const SLACK: f64 = 6.0;
/// The line under a word, and the strip around it that takes a click.
const STRIP: f64 = 5.0;
pub const DOT: f64 = 12.0;
const INSET: f64 = 6.0;

#[derive(Debug, Clone, PartialEq)]
pub enum Shown {
    Nothing,
    /// For each mistake where it is underlined, or None while it is scrolled
    /// out of sight.
    Lines(Vec<Option<Rect>>),
    /// One dot for all of them.
    Dot(Rect),
}

fn overlap(a: Rect, b: Rect) -> bool {
    a.x < b.x + b.w && b.x < a.x + a.w && a.y < b.y + b.h && b.y < a.y + a.h
}

fn inside(word: Rect, field: Rect) -> bool {
    word.x >= field.x - SLACK
        && word.y >= field.y - SLACK
        && word.x + word.w <= field.x + field.w + SLACK
        && word.y + word.h <= field.y + field.h + SLACK
}

fn is_word(place: Rect) -> bool {
    let finite = [place.x, place.y, place.w, place.h]
        .iter()
        .all(|v| v.is_finite());
    finite && place.w >= 2.0 && LINE.contains(&place.h)
}

/// `places` has one entry for each mistake, as the app answered.
pub fn plan(field: Option<Rect>, places: &[Option<Rect>]) -> Shown {
    if places.is_empty() {
        return Shown::Nothing;
    }
    let field =
        field.filter(|f| f.w >= FIELD && f.h >= FIELD && f.w.is_finite() && f.h.is_finite());
    let dot = || {
        field.map_or(Shown::Nothing, |f| {
            Shown::Dot(Rect {
                x: f.x + f.w - DOT - INSET,
                y: f.y + f.h - DOT - INSET,
                w: DOT,
                h: DOT,
            })
        })
    };
    // Without the field nothing can be checked against it.
    let Some(field) = field else {
        return Shown::Nothing;
    };
    let mut lines = vec![];
    for place in places {
        let Some(place) = place.filter(|p| is_word(*p)) else {
            return dot();
        };
        // An app that answers with the field itself for every word.
        if place.w >= field.w && place.h >= field.h {
            return dot();
        }
        lines.push(if inside(place, field) {
            Some(Rect {
                x: place.x,
                y: place.y + place.h - STRIP + 2.0,
                w: place.w,
                h: STRIP,
            })
        } else if overlap(place, field) {
            // Half in sight: the text is being scrolled, or the answer is off.
            return dot();
        } else {
            None
        });
    }
    // Two different words never stand in the same place.
    let seen: Vec<Rect> = lines.iter().flatten().copied().collect();
    let twice = seen
        .iter()
        .enumerate()
        .any(|(i, a)| seen[i + 1..].iter().any(|b| overlap(*a, *b)));
    if twice {
        return dot();
    }
    match seen.is_empty() {
        true => Shown::Nothing,
        false => Shown::Lines(lines),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FIELD: Rect = Rect {
        x: 100.0,
        y: 500.0,
        w: 600.0,
        h: 120.0,
    };

    fn word(x: f64, y: f64) -> Option<Rect> {
        Some(Rect {
            x,
            y,
            w: 40.0,
            h: 18.0,
        })
    }

    #[test]
    fn words_in_their_field_are_underlined() {
        let shown = plan(Some(FIELD), &[word(120.0, 510.0), word(300.0, 530.0)]);
        let Shown::Lines(lines) = shown else {
            panic!("expected lines, got {shown:?}");
        };
        let first = lines[0].unwrap();
        assert_eq!((first.x, first.w), (120.0, 40.0));
        assert!(first.y > 510.0 + 12.0 && first.y + first.h <= 510.0 + 18.0 + 2.0);
        assert_eq!(plan(Some(FIELD), &[]), Shown::Nothing);
    }

    #[test]
    fn a_word_scrolled_out_of_sight_has_no_line() {
        let shown = plan(Some(FIELD), &[word(120.0, 510.0), word(120.0, 900.0)]);
        assert!(matches!(shown, Shown::Lines(lines) if lines[0].is_some() && lines[1].is_none()));
        assert_eq!(plan(Some(FIELD), &[word(120.0, 900.0)]), Shown::Nothing);
    }

    #[test]
    fn a_doubtful_answer_becomes_a_dot_in_the_corner() {
        let dot = Shown::Dot(Rect {
            x: 100.0 + 600.0 - 18.0,
            y: 500.0 + 120.0 - 18.0,
            w: 12.0,
            h: 12.0,
        });
        let empty = Some(Rect::default());
        let whole = Some(FIELD);
        let nan = Some(Rect {
            x: f64::NAN,
            ..word(0.0, 0.0).unwrap()
        });
        let tall = Some(Rect {
            h: 300.0,
            ..word(120.0, 510.0).unwrap()
        });
        for doubtful in [
            None,
            empty,
            whole,
            nan,
            tall,
            word(90.0, 495.0),
            word(680.0, 510.0),
        ] {
            let shown = plan(Some(FIELD), &[word(120.0, 510.0), doubtful]);
            assert_eq!(shown, dot, "{doubtful:?}");
        }
        // The same place for two words.
        assert_eq!(
            plan(Some(FIELD), &[word(120.0, 510.0), word(130.0, 512.0)]),
            dot
        );
    }

    #[test]
    fn nothing_is_drawn_without_knowing_the_field() {
        assert_eq!(plan(None, &[word(120.0, 510.0)]), Shown::Nothing);
        assert_eq!(plan(None, &[None]), Shown::Nothing);
        let tiny = Some(Rect {
            w: 4.0,
            h: 4.0,
            ..FIELD
        });
        assert_eq!(plan(tiny, &[None]), Shown::Nothing);
    }
}
