//! Answers while a meeting is recorded. The recording and its live words come
//! first: the text model is loaded only beside a speech model that is there
//! already, and only when the Mac has room for both.

use super::*;
use crate::assistant::LiveWords;
use crate::voice::{self, Speech};

/// The words of the running recording, or of the last one until its full
/// transcript is there.
pub(crate) type LiveView = Arc<dyn Fn() -> Option<LiveWords> + Send + Sync>;

/// Long enough for the next question of the same chat.
const KEEP: Duration = Duration::from_secs(120);
/// When macOS asks for memory back. A busy Mac does so for hours, and loading
/// the model for each question would cost it more.
const KEEP_SHORT: Duration = Duration::from_secs(20);

/// The rest of the Mac keeps a third, as in the worker's own rule.
pub(crate) fn fit_together(total: u64, speech: u64, text: u64) -> bool {
    total == 0 || speech + text <= total / 3 * 2
}

pub(super) fn no_room() -> AppError {
    AppError::new(
        ErrorCode::InsufficientMemory,
        "This Mac has too little free memory to answer with this model during a recording.",
    )
    .with_action("Choose a smaller summary model in AI Models, or ask again after the recording.")
}

impl Inner {
    /// Whether both models could ever be loaded together here.
    pub(super) fn has_room_beside(&self, what: Use) -> Result<()> {
        if !self.queue.is_live() {
            return Ok(());
        }
        if self.fits_beside_speech(&self.store.settings()?, what)? {
            Ok(())
        } else {
            Err(no_room())
        }
    }

    pub(super) fn fits_beside_speech(&self, settings: &Settings, what: Use) -> Result<bool> {
        let text = text_model(&*self.providers, settings, what)?;
        let needed = text.descriptor().memory_bytes;
        let speech = self.speech_memory(settings);
        Ok(fit_together(crate::total_memory(), speech, needed))
    }

    pub(super) fn speech_memory(&self, settings: &Settings) -> u64 {
        if let Ok(Some(_)) = voice::chosen(settings, Speech::Live) {
            // It listens elsewhere.
            return 0;
        }
        // Which one listens depends on the language, so the largest counts.
        let speech = self.providers.installed_speech().into_iter();
        let speech = speech
            .filter(|m| m.live || m.id == settings.speech_model)
            .map(|m| m.memory_bytes)
            .max();
        speech.unwrap_or(0)
    }

    /// The live words have their model, so the memory left is really free.
    pub(super) fn speech_is_settled(&self) -> bool {
        !self.queue.is_live()
            || (self.live)().is_some_and(|l| l.running && l.words.state != LiveState::Starting)
    }

    /// None when the answers have to wait a moment.
    pub(super) fn desk_beside(&self) -> Option<Desk> {
        let room = self.speech_is_settled().then(|| self.queue.room_beside())?;
        room.map(|room| Desk {
            beside: true,
            ..Desk::new(room)
        })
    }

    /// Whether an idle model should leave during a recording.
    pub(super) fn leaves_early(&self, idle: Duration) -> bool {
        let keep = match crate::memory_pressure() {
            0 | 1 => KEEP,
            2 | 3 => KEEP_SHORT,
            _ => Duration::ZERO,
        };
        idle >= keep || !self.speech_is_settled()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn two_models_leave_a_third_of_the_mac_to_the_rest() {
        let gb = |n: f64| (n * 1e9) as u64;
        let (small, large) = (16 << 30, 24 << 30);
        let (whisper, qwen, gemma) = (gb(4.3), gb(2.7), gb(10.3));
        assert!(fit_together(small, whisper, qwen));
        assert!(!fit_together(small, whisper, gemma));
        assert!(fit_together(large, whisper, gemma));
        assert!(!fit_together(large, whisper, gb(16.5)));
        assert!(fit_together(0, whisper, gemma), "unknown never blocks");
    }
}
