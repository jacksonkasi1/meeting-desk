//! Puts the audio of a further part where it belongs in its meeting: after
//! everything recorded before. The capture counts from zero each time it
//! starts, and the time between two parts is not part of the meeting.

use md_types::{BlockWriter, PcmBlock, Result};

struct Later {
    writer: Box<dyn BlockWriter>,
    by_us: i64,
}

/// Writers that move every block later by `by_ms`. Whoever listens along
/// hears the same times.
pub fn later(writers: Vec<Box<dyn BlockWriter>>, by_ms: i64) -> Vec<Box<dyn BlockWriter>> {
    if by_ms == 0 {
        return writers;
    }
    let by_us = by_ms.saturating_mul(1000);
    writers
        .into_iter()
        .map(|writer| Box::new(Later { writer, by_us }) as Box<dyn BlockWriter>)
        .collect()
}

impl BlockWriter for Later {
    fn write(&mut self, mut block: PcmBlock) -> Result<()> {
        block.start_us = block.start_us.saturating_add(self.by_us);
        block.end_us = block.end_us.saturating_add(self.by_us);
        self.writer.write(block)
    }

    fn preview(&mut self, start_us: i64, samples: &[i16]) {
        self.writer
            .preview(start_us.saturating_add(self.by_us), samples);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Arc, Mutex};
    use zeroize::Zeroizing;

    #[derive(Default)]
    struct Seen(Arc<Mutex<Vec<(i64, i64)>>>);

    impl BlockWriter for Seen {
        fn write(&mut self, block: PcmBlock) -> Result<()> {
            self.0.lock().unwrap().push((block.start_us, block.end_us));
            Ok(())
        }
        fn preview(&mut self, start_us: i64, _: &[i16]) {
            self.0.lock().unwrap().push((start_us, -1));
        }
    }

    #[test]
    fn a_further_part_begins_where_the_meeting_ended() {
        let seen = Arc::default();
        let mut writers = later(vec![Box::new(Seen(Arc::clone(&seen)))], 90_000);
        let block = PcmBlock {
            start_us: 250_000,
            end_us: 350_000,
            gap_before: false,
            samples: Zeroizing::new(vec![0; 1600]),
        };
        writers[0].write(block).unwrap();
        writers[0].preview(350_000, &[0; 16]);
        assert_eq!(
            *seen.lock().unwrap(),
            [(90_250_000, 90_350_000), (90_350_000, -1)]
        );
    }
}
