use std::{
    sync::atomic::{AtomicBool, AtomicUsize, Ordering},
    thread::sleep,
    time::{Duration, Instant},
};

use super::*;

/// The samples count up to this and start again.
const TURN: usize = 20_000;

/// Every sample says where it is, and is never silence.
fn sample(at: usize) -> i16 {
    (at % TURN) as i16 + 1
}

#[derive(Default)]
struct Marks {
    /// A stretch that cannot be read.
    hole: Option<(usize, usize)>,
    gone: AtomicBool,
    rested: AtomicUsize,
}

struct Counting {
    length: usize,
    marks: Arc<Marks>,
}

impl Sound for Counting {
    fn len(&self) -> usize {
        self.length
    }

    fn read(&mut self, at: usize, out: &mut [i16]) -> Heard {
        let mut heard = Heard::Whole;
        for (i, s) in out.iter_mut().enumerate() {
            let inside = |(from, to): (usize, usize)| (from..to).contains(&(at + i));
            if self.marks.hole.is_some_and(inside) {
                heard = Heard::Holes;
            } else {
                *s = sample(at + i);
            }
        }
        heard
    }

    fn rest(&mut self) {
        self.marks.rested.fetch_add(1, Ordering::Relaxed);
    }

    fn there(&mut self) -> bool {
        !self.marks.gone.load(Ordering::Relaxed)
    }
}

struct Bench {
    player: Player,
    quiet: Quiet,
    marks: Arc<Marks>,
    told: Arc<Mutex<Vec<Option<Playback>>>>,
}

impl Bench {
    fn new(marks: Marks) -> Self {
        let quiet = Quiet::default();
        let told: Arc<Mutex<Vec<Option<Playback>>>> = Arc::default();
        let listener = told.clone();
        let player = Player::with_output(
            Arc::new(quiet.clone()),
            Arc::new(move |p| listener.lock().unwrap().push(p.cloned())),
        );
        Self {
            player,
            quiet,
            marks: Arc::new(marks),
            told,
        }
    }

    fn start(&self, seconds: usize, from_ms: i64, speed: f32) -> Start {
        Start {
            meeting_id: "m1".into(),
            passage_id: None,
            sound: Box::new(Counting {
                length: seconds * 16_000,
                marks: self.marks.clone(),
            }),
            from_ms,
            until_ms: None,
            speed,
        }
    }

    /// The next samples that are sound, as the place each one says it is.
    fn hear(&self, count: usize) -> Vec<usize> {
        let (mut heard, started) = (vec![], Instant::now());
        while heard.len() < count && started.elapsed() < Duration::from_secs(5) {
            let Some(samples) = self.quiet.hear(64) else {
                break;
            };
            let sound = samples.iter().filter(|s| **s != 0.0);
            heard.extend(sound.map(|s| (s * 32_768.0).round() as usize - 1));
            sleep(Duration::from_millis(1));
        }
        heard
    }

    fn state(&self) -> Playback {
        self.wait(|_| true)
    }

    /// Waits until the last thing told is like this.
    fn wait(&self, like: impl Fn(&Playback) -> bool) -> Playback {
        let started = Instant::now();
        loop {
            if let Some(p) = self.player.state().filter(&like) {
                return p;
            }
            assert!(started.elapsed() < Duration::from_secs(5), "never told");
            self.quiet.hear(64);
            sleep(Duration::from_millis(2));
        }
    }

    fn told(&self) -> usize {
        self.told.lock().unwrap().len()
    }
}

fn in_a_row(heard: &[usize]) -> bool {
    heard.windows(2).all(|w| w[1] == (w[0] + 1) % TURN)
}

#[test]
fn plays_from_a_place_and_says_how_far_it_is() {
    let bench = Bench::new(Marks::default());
    let playback = bench.player.play(bench.start(10, 2_000, 1.0)).unwrap();
    assert!(playback.playing && !playback.ended);
    assert_eq!(
        (playback.position_ms, playback.duration_ms),
        (2_000, 10_000)
    );
    let heard = bench.hear(8_000);
    assert_eq!(heard[0], 32_000 % TURN);
    assert!(in_a_row(&heard), "every sample once, in order");
    // Told by itself, without anything being asked.
    let now = bench.wait(|p| p.position_ms >= 2_400);
    assert!(now.playing && now.position_ms < 10_000);
    assert!(bench.player.is_playing());
}

#[test]
fn reads_only_a_little_ahead_of_what_is_heard() {
    let bench = Bench::new(Marks::default());
    bench.player.play(bench.start(60, 0, 2.0)).unwrap();
    sleep(Duration::from_millis(300));
    // Nothing was pulled, so it must have stopped reading.
    let state = bench.state();
    assert_eq!(state.position_ms, 0);
    let first = bench.hear(1)[0];
    assert!(first < 1_000);
    bench.player.pause();
    let paused = bench.wait(|p| !p.playing);
    assert!(paused.position_ms < AHEAD_MS, "{}", paused.position_ms);
}

#[test]
fn a_pause_keeps_the_place_holds_no_sound_and_tells_nothing_more() {
    let bench = Bench::new(Marks::default());
    bench.player.play(bench.start(10, 1_000, 1.0)).unwrap();
    let heard = bench.hear(4_000);
    bench.player.pause();
    let paused = bench.wait(|p| !p.playing);
    assert!(!bench.quiet.is_open(), "the output is closed");
    assert!(
        bench.marks.rested.load(Ordering::Relaxed) > 0,
        "the sound was let go of"
    );
    let place = paused.position_ms;
    assert!(
        (1_000 + heard.len() as i64 / 16 - place).abs() < 30,
        "{place}"
    );
    let told = bench.told();
    sleep(Duration::from_millis(700));
    assert_eq!(bench.told(), told, "nothing is told while paused");

    let again = bench.player.go_on("m1", place, 1.0).unwrap().unwrap();
    assert!(again.playing);
    let next = bench.hear(100);
    assert_eq!(next[0] as i64, place * 16 % TURN as i64);
    assert!(in_a_row(&next));
}

#[test]
fn a_jump_goes_on_from_the_new_place_without_the_old_sound() {
    let bench = Bench::new(Marks::default());
    bench.player.play(bench.start(60, 0, 1.0)).unwrap();
    bench.hear(1_000);
    bench.player.go_on("m1", 30_000, 1.0).unwrap().unwrap();
    let heard = bench.hear(2_000);
    assert_eq!(heard[0], 480_000 % TURN, "nothing from before the jump");
    assert!(in_a_row(&heard));
    assert!(bench.wait(|p| p.position_ms >= 30_000).playing);
    // Back, too.
    bench.player.go_on("m1", 5_000, 1.0).unwrap().unwrap();
    assert_eq!(bench.hear(10)[0], 80_000 % TURN);
    assert!(bench.player.go_on("other", 0, 1.0).is_none());
}

#[test]
fn twice_as_fast_covers_twice_the_sound() {
    let bench = Bench::new(Marks::default());
    let playback = bench.player.play(bench.start(60, 10_000, 2.0)).unwrap();
    assert_eq!(playback.speed, 2.0);
    let mut heard = 0;
    while heard < 16_000 {
        heard += bench
            .quiet
            .hear(160)
            .unwrap()
            .iter()
            .filter(|s| **s != 0.0)
            .count();
        sleep(Duration::from_millis(1));
    }
    bench.player.pause();
    let place = bench.wait(|p| !p.playing).position_ms;
    // One second was heard, so about two seconds have gone by.
    assert!((11_850..12_250).contains(&place), "{place}");

    // Changing it while it plays goes on from where it was.
    bench.player.go_on("m1", place, 2.0).unwrap().unwrap();
    bench.hear(200);
    bench.player.set_speed(1.0);
    assert_eq!(bench.wait(|p| p.speed == 1.0).speed, 1.0);
    let heard = bench.hear(500);
    assert!(in_a_row(&heard));
    let expected = place * 16 % TURN as i64;
    assert!((heard[0] as i64 - expected).abs() < 3_200, "{}", heard[0]);
    bench.player.set_speed(9.0);
    assert_eq!(bench.wait(|p| p.speed != 1.0).speed, FASTEST);
}

#[test]
fn stops_at_the_end_and_starts_again_from_the_beginning() {
    let bench = Bench::new(Marks::default());
    bench.player.play(bench.start(1, 500, 1.0)).unwrap();
    let heard = bench.hear(8_000);
    assert_eq!((heard[0], heard.len()), (8_000, 8_000));
    let done = bench.wait(|p| p.ended);
    assert!(!done.playing);
    assert_eq!(done.position_ms, 1_000);
    assert!(!bench.quiet.is_open());
    assert!(!bench.player.is_playing());

    let again = bench.player.go_on("m1", 1_000, 1.0).unwrap().unwrap();
    assert!(again.playing && !again.ended);
    assert_eq!(bench.hear(10)[0], 0);
}

#[test]
fn one_passage_stops_where_it_ends() {
    let bench = Bench::new(Marks::default());
    let mut start = bench.start(60, 3_000, 1.5);
    (start.passage_id, start.until_ms) = (Some("s1".into()), Some(3_400));
    let playback = bench.player.play(start).unwrap();
    assert_eq!(playback.passage_id.as_deref(), Some("s1"));
    let done = bench.wait(|p| p.ended);
    assert_eq!((done.position_ms, done.duration_ms), (3_400, 60_000));
    // The meeting is not loaded, only the passage.
    assert!(bench.player.go_on("m1", 0, 1.0).is_none());
}

#[test]
fn what_cannot_be_read_is_silence_and_is_told_once() {
    let bench = Bench::new(Marks {
        hole: Some((16_000, 24_000)),
        ..Marks::default()
    });
    bench.player.play(bench.start(3, 0, 1.0)).unwrap();
    let heard = bench.hear(40_000);
    assert_eq!(heard.len(), 40_000, "it plays on to the end");
    assert_eq!((heard[15_999], heard[16_000]), (15_999, 24_000 % TURN));
    let done = bench.wait(|p| p.ended);
    assert!(done.holes);
    let told = bench.told.lock().unwrap();
    let first = told
        .iter()
        .position(|p| p.as_ref().is_some_and(|p| p.holes));
    assert!(told[first.unwrap()].as_ref().unwrap().playing);
}

#[test]
fn sound_that_was_taken_away_ends_it() {
    let bench = Bench::new(Marks::default());
    bench.player.play(bench.start(60, 0, 1.0)).unwrap();
    bench.hear(100);
    bench.marks.gone.store(true, Ordering::Relaxed);
    bench.player.check();
    let started = Instant::now();
    while bench.player.state().is_some() {
        assert!(started.elapsed() < Duration::from_secs(5));
        sleep(Duration::from_millis(2));
    }
    assert!(!bench.quiet.is_open());
    assert_eq!(bench.told.lock().unwrap().last(), Some(&None));
}

#[test]
fn tells_a_few_times_a_second_and_stops_for_one_meeting_only() {
    let bench = Bench::new(Marks::default());
    bench.player.play(bench.start(60, 0, 1.0)).unwrap();
    let before = bench.told();
    let started = Instant::now();
    while started.elapsed() < Duration::from_secs(1) {
        bench.quiet.hear(160);
        sleep(Duration::from_millis(5));
    }
    let told = bench.told() - before;
    assert!((2..=5).contains(&told), "{told} times in a second");

    bench.player.stop_meeting("other");
    assert!(bench.player.is_playing());
    bench.player.stop_meeting("m1");
    assert!(bench.player.state().is_none() && !bench.quiet.is_open());
    assert_eq!(bench.told.lock().unwrap().last(), Some(&None));
    bench.player.stop();
}

struct Tone(usize);

impl Sound for Tone {
    fn len(&self) -> usize {
        self.0
    }

    fn read(&mut self, at: usize, out: &mut [i16]) -> Heard {
        for (i, s) in out.iter_mut().enumerate() {
            *s = (((at + i) as f32 * 0.17).sin() * 1_000.0) as i16;
        }
        Heard::Whole
    }
}

#[test]
#[ignore = "plays a quiet half-second tone on the default output"]
fn plays_to_the_end_and_stops() {
    let player = Player::new(Arc::new(|_| {}));
    let start = || Start {
        meeting_id: "m1".into(),
        passage_id: None,
        sound: Box::new(Tone(8_000)),
        from_ms: 0,
        until_ms: None,
        speed: 1.0,
    };
    player.play(start()).unwrap();
    assert!(player.is_playing());
    sleep(Duration::from_millis(1_500));
    assert!(!player.is_playing());
    player.play(start()).unwrap();
    player.stop();
    assert!(!player.is_playing());
}
