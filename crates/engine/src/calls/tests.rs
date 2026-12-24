use super::*;

const ZOOM: &str = "us.zoom.xos";
const CHROME: &str = "com.google.Chrome.helper";
const STRANGER: &str = "com.example.recorder";

struct Desk {
    watch: CallWatch,
    now: Instant,
    recording: Option<&'static str>,
    wishes: CallReminders,
}

impl Desk {
    fn new() -> Self {
        Self {
            watch: CallWatch::default(),
            now: Instant::now(),
            recording: None,
            wishes: CallReminders::default(),
        }
    }

    /// Looks every two seconds, as the app does.
    fn pass(&mut self, seconds: u64, inputs: &[&str]) -> Option<String> {
        let inputs: Vec<_> = inputs.iter().map(|&i| i.to_owned()).collect();
        self.pass_with(seconds, Some(&inputs))
    }

    fn pass_with(&mut self, seconds: u64, inputs: Option<&[String]>) -> Option<String> {
        let mut stopped = None;
        for _ in 0..seconds / 2 {
            self.now += Duration::from_secs(2);
            let stop = self
                .watch
                .look(inputs, self.recording, &self.wishes, self.now);
            stopped = stopped.or(stop);
        }
        stopped
    }

    fn asks(&self) -> Option<(CallQuestion, &str)> {
        self.watch.notice().map(|n| (n.question, n.app.as_str()))
    }

    fn answer(&mut self, yes: bool) -> Option<CallAnswer> {
        let id = self.watch.notice().expect("a notice").id;
        self.watch.answer(id, yes)
    }

    /// A Zoom call that is recorded from its beginning.
    fn recorded() -> Self {
        let mut desk = Self::new();
        desk.pass(12, &[ZOOM]);
        desk.recording = Some("m1");
        desk.pass(60, &[ZOOM]);
        assert_eq!(desk.asks(), None);
        desk
    }
}

const RECORD: CallQuestion = CallQuestion::Record;
const STOP: CallQuestion = CallQuestion::Stop;

#[test]
fn a_call_that_lasts_is_offered_once() {
    let mut desk = Desk::new();
    desk.pass(4, &[ZOOM]);
    assert_eq!(desk.asks(), None);
    desk.pass(2, &[ZOOM]);
    assert_eq!(desk.asks(), Some((RECORD, "Zoom")));
    let id = desk.watch.notice().unwrap().id;
    desk.pass(10, &[ZOOM]);
    assert_eq!(desk.watch.notice().unwrap().id, id);
    assert_eq!(desk.answer(false), None);
    desk.pass(600, &[ZOOM]);
    assert_eq!(desk.asks(), None);
}

#[test]
fn the_next_call_is_offered_again() {
    let mut desk = Desk::new();
    desk.pass(12, &[ZOOM]);
    desk.answer(false);
    desk.pass(20, &[]);
    desk.pass(12, &[ZOOM]);
    assert_eq!(desk.asks(), Some((RECORD, "Zoom")));
    assert_eq!(desk.answer(true), Some(CallAnswer::Record));
}

#[test]
fn listening_briefly_is_not_a_call() {
    let mut desk = Desk::new();
    for _ in 0..10 {
        desk.pass(4, &[ZOOM]);
        assert_eq!(desk.asks(), None);
        desk.pass(6, &[]);
        // A voice message.
        desk.pass(8, &["net.whatsapp.WhatsApp"]);
        assert_eq!(desk.asks(), None);
        desk.pass(6, &[]);
    }
    // A browser has to listen longer.
    desk.pass(10, &[CHROME]);
    assert_eq!(desk.asks(), None);
    desk.pass(4, &[CHROME]);
    assert_eq!(desk.asks(), Some((RECORD, "Chrome")));
}

#[test]
fn other_apps_are_left_alone() {
    let mut desk = Desk::new();
    desk.pass(600, &[STRANGER, "", "com.apple.VoiceMemos"]);
    assert_eq!(desk.asks(), None);
    assert!(desk.watch.calls.is_empty());
}

#[test]
fn an_offer_becomes_quiet_after_seconds_and_goes_with_the_call() {
    let mut desk = Desk::new();
    desk.pass(6, &[ZOOM]);
    assert!(!desk.watch.notice().unwrap().quiet);
    assert_eq!(desk.watch.notice_bundles(), [ZOOM]);
    let id = desk.watch.notice().unwrap().id;
    desk.pass(6, &[ZOOM]);
    assert!(!desk.watch.notice().unwrap().quiet);
    desk.pass(2, &[ZOOM]);
    assert!(desk.watch.notice().unwrap().quiet);
    // It can still be accepted much later, and is never shown anew.
    desk.pass(1800, &[ZOOM]);
    let notice = desk.watch.notice().unwrap();
    assert!(notice.quiet && notice.id == id);
    assert_eq!(desk.answer(true), Some(CallAnswer::Record));

    let mut desk = Desk::new();
    desk.pass(12, &[ZOOM]);
    desk.pass(18, &[]);
    assert_eq!(desk.asks(), None);
}

#[test]
fn nothing_is_offered_while_recording_or_after_stopping_during_the_call() {
    let mut desk = Desk::recorded();
    desk.recording = None;
    desk.pass(120, &[ZOOM]);
    assert_eq!(desk.asks(), None);
}

#[test]
fn starting_to_record_answers_the_offer() {
    let mut desk = Desk::new();
    desk.pass(12, &[ZOOM]);
    let id = desk.watch.notice().unwrap().id;
    desk.recording = Some("m1");
    desk.pass(2, &[ZOOM]);
    assert_eq!(desk.asks(), None);
    // A click that comes too late does nothing.
    assert_eq!(desk.watch.answer(id, true), None);
}

#[test]
fn the_end_of_the_recorded_call_asks_and_never_stops_by_itself() {
    let mut desk = Desk::recorded();
    desk.pass(12, &[]);
    assert_eq!(desk.asks(), None);
    desk.pass(4, &[]);
    assert_eq!(desk.asks(), Some((STOP, "Zoom")));
    assert!(!desk.watch.notice().unwrap().stops_soon);
    assert_eq!(desk.pass(3600, &[]), None);
    assert_eq!(desk.asks(), Some((STOP, "Zoom")));
    assert_eq!(desk.answer(true), Some(CallAnswer::Stop("m1".into())));
}

#[test]
fn going_on_is_not_asked_about_again() {
    let mut desk = Desk::recorded();
    desk.pass(20, &[]);
    assert_eq!(desk.answer(false), None);
    desk.pass(600, &[]);
    assert_eq!(desk.asks(), None);
}

#[test]
fn it_stops_by_itself_only_if_a_person_wants_that() {
    let mut desk = Desk::recorded();
    desk.wishes.stop_unasked = true;
    assert_eq!(desk.pass(16, &[]), None);
    assert!(desk.watch.notice().unwrap().stops_soon);
    assert_eq!(desk.pass(18, &[]), None);
    assert_eq!(desk.pass(2, &[]), Some("m1".into()));
    assert_eq!(desk.asks(), None);
    // Once, even if stopping takes a while.
    assert_eq!(desk.pass(60, &[]), None);
}

#[test]
fn saying_go_on_keeps_it_from_stopping() {
    let mut desk = Desk::recorded();
    desk.wishes.stop_unasked = true;
    desk.pass(20, &[]);
    desk.answer(false);
    assert_eq!(desk.pass(600, &[]), None);
}

#[test]
fn turning_the_switch_on_later_still_leaves_time_to_answer() {
    let mut desk = Desk::recorded();
    desk.pass(600, &[]);
    assert!(desk.asks().is_some());
    desk.wishes.stop_unasked = true;
    assert_eq!(desk.pass(18, &[]), None);
    assert!(desk.pass(6, &[]).is_some());
}

#[test]
fn joining_again_takes_the_question_back() {
    let mut desk = Desk::recorded();
    desk.wishes.stop_unasked = true;
    desk.pass(1800, &[ZOOM]);
    desk.pass(24, &[]);
    assert!(desk.asks().is_some());
    // From the first moment, not only once it is certain.
    desk.pass(2, &[ZOOM]);
    assert_eq!(desk.asks(), None);
    assert_eq!(desk.pass(120, &[ZOOM]), None);
    desk.pass(16, &[]);
    assert_eq!(desk.asks(), Some((STOP, "Zoom")));
}

#[test]
fn a_moment_without_the_microphone_is_not_the_end() {
    let mut desk = Desk::recorded();
    desk.wishes.stop_unasked = true;
    for _ in 0..10 {
        assert_eq!(desk.pass(10, &[]), None);
        assert_eq!(desk.pass(4, &[ZOOM]), None);
        assert_eq!(desk.asks(), None);
    }
}

#[test]
fn moving_the_call_to_another_app_goes_on() {
    let mut desk = Desk::recorded();
    desk.pass(30, &[CHROME]);
    assert_eq!(desk.asks(), None);
    desk.pass(16, &[]);
    assert_eq!(desk.asks(), Some((STOP, "Chrome")));
}

#[test]
fn a_recording_without_a_call_is_never_asked_about() {
    let mut desk = Desk::new();
    desk.wishes.stop_unasked = true;
    desk.recording = Some("room");
    assert_eq!(desk.pass(600, &[STRANGER]), None);
    // A call much later is another matter than the meeting in the room.
    assert_eq!(desk.pass(60, &[ZOOM]), None);
    assert_eq!(desk.pass(600, &[]), None);
    assert_eq!(desk.asks(), None);
}

#[test]
fn a_call_joined_soon_after_starting_counts() {
    let mut desk = Desk::new();
    desk.recording = Some("m1");
    desk.pass(120, &[]);
    desk.pass(60, &[ZOOM]);
    desk.pass(16, &[]);
    assert_eq!(desk.asks(), Some((STOP, "Zoom")));
}

#[test]
fn the_question_belongs_to_one_recording() {
    let mut desk = Desk::recorded();
    desk.pass(20, &[]);
    assert!(desk.asks().is_some());
    desk.recording = Some("m2");
    desk.pass(2, &[]);
    assert_eq!(desk.asks(), None);
}

#[test]
fn switches_turn_each_question_off() {
    let mut desk = Desk::new();
    desk.wishes.offer = false;
    desk.pass(60, &[ZOOM]);
    assert_eq!(desk.asks(), None);

    let mut desk = Desk::recorded();
    desk.wishes.ask_to_stop = false;
    desk.wishes.stop_unasked = true;
    assert_eq!(desk.pass(600, &[]), None);
    assert_eq!(desk.asks(), None);
}

#[test]
fn not_knowing_is_not_the_end_of_a_call() {
    let mut desk = Desk::recorded();
    desk.wishes.stop_unasked = true;
    assert_eq!(desk.pass_with(600, None), None);
    assert_eq!(desk.asks(), None);
    // Nor when macOS answers again.
    desk.pass(2, &[ZOOM]);
    assert_eq!(desk.asks(), None);
}
