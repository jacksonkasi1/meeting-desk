//! Where the card goes: under the selected text, or above it where there is
//! no room, and always whole on its screen. Pure.

use crate::float::place::Rect;

/// Between the text and the card.
const GAP: f64 = 8.0;
/// Kept free at the edges of the screen.
const EDGE: f64 = 12.0;

/// What an app says about a place on the screen counts from the upper left
/// corner of the first screen. macOS's windows count from its lower left.
pub fn from_top(place: Rect, first_screen_height: f64) -> Rect {
    Rect {
        y: first_screen_height - place.y - place.h,
        ..place
    }
}

/// Whether an app's answer can be a piece of text on this screen. Some answer
/// with nothing, or with a place far outside.
pub fn is_text(place: Rect, screen: Rect) -> bool {
    place.w > 0.0 && place.h > 0.0 && place.h < screen.h && screen.contains(place.middle())
}

/// The lower left corner of a card of `size`. `text` is the selected text and
/// `free` the screen without its menu bar and Dock, both counted from the
/// lower left. Without a text it goes a little above the middle.
pub fn corner(text: Option<Rect>, size: (f64, f64), free: Rect) -> (f64, f64) {
    let (w, h) = size;
    let within = |value: f64, low: f64, high: f64| value.min(high).max(low);
    let left = free.x + EDGE;
    let right = (free.x + free.w - EDGE - w).max(left);
    let bottom = free.y + EDGE;
    let top = (free.y + free.h - EDGE - h).max(bottom);
    let Some(text) = text else {
        let x = free.x + (free.w - w) / 2.0;
        let y = free.y + (free.h - h) * 0.6;
        return (within(x, left, right), within(y, bottom, top));
    };
    let below = text.y - GAP - h;
    let above = text.y + text.h + GAP;
    let y = if below >= bottom {
        below
    } else if above <= top {
        above
    } else {
        // It covers the text either way; the upper part is read first.
        top
    };
    (within(text.x, left, right), y)
}

#[cfg(test)]
mod tests {
    use super::*;

    const FREE: Rect = Rect {
        x: 0.0,
        y: 70.0,
        w: 1440.0,
        h: 805.0,
    };
    const SIZE: (f64, f64) = (440.0, 340.0);

    fn text(x: f64, y: f64) -> Option<Rect> {
        Some(Rect {
            x,
            y,
            w: 200.0,
            h: 18.0,
        })
    }

    #[test]
    fn the_card_stands_under_the_text_or_above_it() {
        assert_eq!(corner(text(300.0, 600.0), SIZE, FREE), (300.0, 252.0));
        // No room below: above.
        assert_eq!(corner(text(300.0, 200.0), SIZE, FREE), (300.0, 226.0));
    }

    #[test]
    fn it_is_always_whole_on_the_screen() {
        let (x, y) = corner(text(1400.0, 600.0), SIZE, FREE);
        assert_eq!(x, 1440.0 - 12.0 - 440.0);
        assert!(y >= FREE.y);
        let (x, _) = corner(text(-50.0, 600.0), SIZE, FREE);
        assert_eq!(x, 12.0);
        // A text as high as the screen leaves no room on either side.
        let tall = Some(Rect {
            x: 100.0,
            y: 80.0,
            w: 200.0,
            h: 780.0,
        });
        let (_, y) = corner(tall, SIZE, FREE);
        assert_eq!(y, FREE.y + FREE.h - 12.0 - 340.0);
        let small = Rect {
            w: 300.0,
            h: 200.0,
            ..FREE
        };
        let (x, y) = corner(text(100.0, 100.0), SIZE, small);
        assert_eq!((x, y), (12.0, small.y + 12.0), "larger than the screen");
    }

    #[test]
    fn without_a_place_it_is_near_the_middle() {
        let (x, y) = corner(None, SIZE, FREE);
        assert_eq!(x, 500.0);
        assert!(y > FREE.y + 200.0 && y + 340.0 < FREE.y + FREE.h);
    }

    #[test]
    fn an_apps_answer_is_turned_upside_down_and_doubted() {
        let said = Rect {
            x: 100.0,
            y: 100.0,
            w: 200.0,
            h: 18.0,
        };
        let turned = from_top(said, 900.0);
        assert_eq!(turned.y, 782.0);
        let screen = Rect {
            x: 0.0,
            y: 0.0,
            w: 1440.0,
            h: 900.0,
        };
        assert!(is_text(turned, screen));
        for wrong in [
            Rect { w: 0.0, ..turned },
            Rect { h: 0.0, ..turned },
            Rect {
                h: 2000.0,
                ..turned
            },
            Rect {
                x: 5000.0,
                ..turned
            },
        ] {
            assert!(!is_text(wrong, screen));
        }
    }
}
