//! A short sound when the microphone listens and when it stops. The two are
//! Handy's (MIT, Copyright (c) 2025 CJ Pais), src-tauri/resources/pop_*.wav.

use objc2::rc::Retained;
use objc2::AllocAnyThread;
use objc2_app_kit::NSSound;
use objc2_foundation::NSData;
use std::cell::RefCell;

#[derive(Debug, Clone, Copy)]
pub enum Sound {
    Start,
    Stop,
}

const VOLUME: f32 = 0.5;

thread_local! {
    /// Kept while it is heard.
    static PLAYING: RefCell<Option<Retained<NSSound>>> = RefCell::default();
}

/// On the main thread.
pub fn play(sound: Sound) {
    if cfg!(feature = "dev-harness") {
        return;
    }
    let bytes: &[u8] = match sound {
        Sound::Start => include_bytes!("../../sounds/start.wav"),
        Sound::Stop => include_bytes!("../../sounds/stop.wav"),
    };
    let data = NSData::with_bytes(bytes);
    if let Some(sound) = NSSound::initWithData(NSSound::alloc(), &data) {
        sound.setVolume(VOLUME);
        sound.play();
        PLAYING.set(Some(sound));
    }
}
