//! One Codex that waits, started and signed in, for the next time somebody
//! speaks: to start it takes over a second, in which words would be late. It
//! is given nothing and has no call, so nothing is sent.

use crate::codex::Codex;
use crate::find;
use std::sync::{Mutex, MutexGuard, PoisonError};

/// Of the whole app, as every voice may take it and the settings decide
/// whether there is one. Only ever locked for a moment.
static SPARE: Mutex<Spare> = Mutex::new(Spare {
    wanted: false,
    starting: false,
    codex: None,
});

struct Spare {
    wanted: bool,
    starting: bool,
    codex: Option<Codex>,
}

fn spare() -> MutexGuard<'static, Spare> {
    SPARE.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Returns at once. Without `wanted` the one that waits is ended.
pub fn keep(wanted: bool) {
    let mut now = spare();
    now.wanted = wanted;
    if !wanted {
        let old = now.codex.take();
        drop(now);
        // Ending it takes a moment.
        drop(old);
        return;
    }
    if now.starting || now.codex.is_some() {
        return;
    }
    now.starting = true;
    drop(now);
    let started = std::thread::Builder::new()
        .name("ready-voice".into())
        .spawn(|| {
            let codex = find::program(super::APP)
                .and_then(|program| Codex::before_plan_is_known(&program).ok());
            spare().starting = false;
            if let Some(codex) = codex {
                put(codex);
            }
        });
    if started.is_err() {
        spare().starting = false;
    }
}

/// For the next one, unless it is not wanted any more.
pub fn put(codex: Codex) {
    let mut now = spare();
    // Dropped after the lock.
    let _old = if now.wanted {
        now.codex.replace(codex)
    } else {
        Some(codex)
    };
    drop(now);
}

/// Whether there is still a plan has to be asked again.
pub fn take() -> Option<Codex> {
    let mut codex = spare().codex.take()?;
    codex.ask_for_plan().ok()?;
    Some(codex)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::voice::codex::tests::{codex, ANSWERS};
    use md_types::CancelToken;

    #[test]
    fn one_waits_only_while_it_is_wanted_and_is_asked_again_for_a_plan() {
        let dir = tempfile::tempdir().unwrap();
        let program = codex(dir.path(), ANSWERS);
        put(Codex::new(&program).unwrap());
        assert!(take().is_none(), "not wanted");

        spare().wanted = true;
        put(Codex::new(&program).unwrap());
        let mut waited = take().expect("it waited");
        assert!(waited.needs_plan(&CancelToken::default()).is_ok());
        let log = std::fs::read_to_string(program.with_extension("log")).unwrap();
        assert_eq!(log.matches("account/read").count(), 3, "asked again");

        put(waited);
        keep(false);
        assert!(take().is_none());
    }
}
