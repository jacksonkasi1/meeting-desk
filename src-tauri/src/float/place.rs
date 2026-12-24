//! Where things stand on a screen, in macOS's coordinates: points, with the
//! origin at the lower left of the first screen and y going up.

use md_types::{FloatForm, FloatPlace};

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

impl Rect {
    pub fn contains(&self, (x, y): (f64, f64)) -> bool {
        x >= self.x && x < self.x + self.w && y >= self.y && y < self.y + self.h
    }

    pub fn middle(&self) -> (f64, f64) {
        (self.x + self.w / 2.0, self.y + self.h / 2.0)
    }

    fn distance(&self, (x, y): (f64, f64)) -> f64 {
        let (cx, cy) = self.middle();
        (cx - x).hypot(cy - y)
    }
}

pub const PLACES: [FloatPlace; 3] = [FloatPlace::Left, FloatPlace::Bottom, FloatPlace::Right];

/// The page draws its own margin of 6 inside the window, so the window itself
/// touches the edge.
const EDGE: f64 = 0.0;
/// The words and the card need at most this much.
const TALLEST: f64 = 260.0;
const LOWEST: f64 = 52.0;

/// Width and height of the window. It is hardly larger than what is drawn,
/// because it takes the clicks.
fn size(form: FloatForm, place: FloatPlace, height: f64) -> (f64, f64) {
    let side = place != FloatPlace::Bottom;
    match form {
        FloatForm::Rest if side => (20.0, 56.0),
        FloatForm::Rest => (56.0, 20.0),
        // Beside or above the buttons is the room of the tooltip.
        FloatForm::Open if side => (232.0, 156.0),
        FloatForm::Open => (176.0, 84.0),
        FloatForm::Live | FloatForm::Card => (404.0, height.clamp(LOWEST, TALLEST)),
        FloatForm::Dragged => (48.0, 48.0),
    }
}

/// `free` is the part of the screen without the menu bar and the Dock.
pub fn frame(form: FloatForm, place: FloatPlace, height: f64, free: Rect) -> Rect {
    let (w, h) = size(form, place, height);
    let (cx, cy) = free.middle();
    // Words grow upwards, so the bar with the buttons stays where it is.
    let beside = match form {
        FloatForm::Live | FloatForm::Card => cy - LOWEST / 2.0,
        _ => cy - h / 2.0,
    };
    let (x, y) = match place {
        FloatPlace::Bottom => (cx - w / 2.0, free.y + EDGE),
        FloatPlace::Left => (free.x + EDGE, beside),
        FloatPlace::Right => (free.x + free.w - EDGE - w, beside),
    };
    Rect {
        x: x.round(),
        y: y.round(),
        w,
        h,
    }
}

/// The small mark that follows the pointer.
pub fn dragged(pointer: (f64, f64)) -> Rect {
    let (w, h) = size(FloatForm::Dragged, FloatPlace::Bottom, 0.0);
    Rect {
        x: pointer.0 - w / 2.0,
        y: pointer.1 - h / 2.0,
        w,
        h,
    }
}

/// The shapes a dragged control can be let go on.
pub fn mark(place: FloatPlace, free: Rect) -> Rect {
    const MARGIN: f64 = 10.0;
    let (w, h) = match place {
        FloatPlace::Bottom => (124.0, 88.0),
        _ => (88.0, 124.0),
    };
    let (cx, cy) = free.middle();
    let (x, y) = match place {
        FloatPlace::Bottom => (cx - w / 2.0, free.y + MARGIN),
        FloatPlace::Left => (free.x + MARGIN, cy - h / 2.0),
        FloatPlace::Right => (free.x + free.w - MARGIN - w, cy - h / 2.0),
    };
    Rect { x, y, w, h }
}

pub fn nearest(pointer: (f64, f64), free: Rect) -> FloatPlace {
    PLACES
        .into_iter()
        .min_by(|a, b| {
            let far = |p: &FloatPlace| mark(*p, free).distance(pointer);
            far(a).total_cmp(&far(b))
        })
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use FloatPlace::*;

    /// A second screen to the left of and below the first.
    const SCREEN: Rect = Rect {
        x: -1920.0,
        y: -300.0,
        w: 1920.0,
        h: 1050.0,
    };

    #[test]
    fn every_form_stays_on_its_screen() {
        let forms = [
            FloatForm::Rest,
            FloatForm::Open,
            FloatForm::Live,
            FloatForm::Card,
        ];
        for form in forms {
            for place in PLACES {
                let f = frame(form, place, 9999.0, SCREEN);
                assert!(SCREEN.contains((f.x, f.y)), "{form:?} {place:?}");
                assert!(
                    f.x + f.w <= SCREEN.x + SCREEN.w && f.y + f.h <= SCREEN.y + SCREEN.h,
                    "{form:?} {place:?}"
                );
            }
        }
    }

    #[test]
    fn the_control_grows_where_it_rests() {
        for place in PLACES {
            let rest = frame(FloatForm::Rest, place, 0.0, SCREEN);
            let live = frame(FloatForm::Live, place, LOWEST, SCREEN);
            let taller = frame(FloatForm::Live, place, 200.0, SCREEN);
            assert_eq!((live.x, live.y), (taller.x, taller.y));
            match place {
                Bottom => assert_eq!((rest.y, rest.middle().0), (live.y, live.middle().0)),
                Left => assert_eq!((rest.x, rest.middle().1), (live.x, live.middle().1)),
                Right => assert_eq!(rest.x + rest.w, live.x + live.w),
            }
        }
    }

    #[test]
    fn it_goes_to_the_nearest_place() {
        assert_eq!(nearest((-1900.0, 700.0), SCREEN), Left);
        assert_eq!(nearest((-10.0, 200.0), SCREEN), Right);
        assert_eq!(nearest((-960.0, 100.0), SCREEN), Bottom);
        for place in PLACES {
            assert_eq!(nearest(mark(place, SCREEN).middle(), SCREEN), place);
        }
    }
}
