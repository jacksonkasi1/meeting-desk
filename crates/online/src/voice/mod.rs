//! Speech turned into words by a service that is not on this Mac. Everything
//! given to these leaves the Mac, so callers make sure first that the person
//! chose that service.

mod codex;
mod keyed;

pub use keyed::check_key;

use md_types::*;
use zeroize::Zeroizing;

/// Keeps Codex started for the next time somebody speaks, or ends the one that
/// waits. Nothing is sent by it. Returns at once.
pub fn keep_ready(wanted: bool) {
    codex::keep_ready(wanted);
}

/// Starts nothing yet. `key` is the person's own, for a service that needs one.
pub fn provider(
    service: VoiceService,
    key: Option<Zeroizing<String>>,
) -> Result<Box<dyn SpeechToTextProvider>> {
    match service {
        VoiceService::Codex => codex::provider(),
        VoiceService::Deepgram | VoiceService::OpenAi => {
            let key = key.ok_or_else(|| keyed::no_key(service))?;
            keyed::provider(service, key)
        }
    }
}
