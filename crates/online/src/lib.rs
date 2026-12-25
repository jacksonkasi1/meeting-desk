//! Asks the online models of AI apps that a person has on this Mac and is
//! signed in to. Everything given to [`provider`] leaves the Mac, so callers
//! make sure first that the person connected that app.
//!
//! Each app is its maker's own unchanged program, run in an empty private
//! folder with every tool off. It signs in by itself: no password or token
//! passes through here. Nothing of a question or an answer is logged.

mod antigravity;
mod child;
mod codex;
mod find;
mod folder;
mod provider;
pub mod voice;
mod wording;

pub use folder::clean_up;

use md_types::*;
use std::path::Path;
use std::time::Duration;

/// How long an app may take to say whether it is ready.
const CHECK: Duration = Duration::from_secs(20);
/// How long a person may take in the browser.
const SIGN_IN: Duration = Duration::from_secs(5 * 60);

/// Which apps are there, and what they offer. Takes some seconds.
pub fn apps() -> Vec<OnlineAppInfo> {
    std::thread::scope(|scope| {
        let asked = OnlineApp::ALL.map(|app| (app, scope.spawn(move || info(app))));
        asked
            .into_iter()
            .map(|(app, info)| info.join().unwrap_or(state(app, OnlineState::Failed)))
            .collect()
    })
}

pub fn info(app: OnlineApp) -> OnlineAppInfo {
    match find::program(app) {
        Some(program) => ask_info(app, &program),
        None => state(app, OnlineState::NotInstalled),
    }
}

fn ask_info(app: OnlineApp, program: &Path) -> OnlineAppInfo {
    let models = match app {
        OnlineApp::Codex => codex::models(program),
        OnlineApp::Antigravity => antigravity::models(program, CHECK),
    };
    match models {
        Ok(Some(models)) if !models.is_empty() => OnlineAppInfo {
            app,
            state: OnlineState::Ready,
            models,
        },
        Ok(None) => state(app, OnlineState::SignedOut),
        Ok(Some(_)) => state(app, OnlineState::Failed),
        Err(e) => {
            log::warn!("{} could not be asked: {:?}", app.name(), e.code);
            state(app, OnlineState::Failed)
        }
    }
}

fn state(app: OnlineApp, state: OnlineState) -> OnlineAppInfo {
    OnlineAppInfo {
        app,
        state,
        models: vec![],
    }
}

/// Has the app open its own sign-in page in the browser. Returns at once.
pub fn sign_in(app: OnlineApp) -> Result<()> {
    let program = find::program(app).ok_or_else(|| not_installed(app))?;
    std::thread::spawn(move || {
        if child::run(&program, &["login"], SIGN_IN).is_err() {
            log::warn!("signing in to {} did not finish", app.name());
        }
    });
    Ok(())
}

/// Starts nothing yet.
pub fn provider(model: &OnlineModel) -> Result<Box<dyn TextProvider>> {
    let program = find::program(model.app).ok_or_else(|| not_installed(model.app))?;
    Ok(Box::new(provider::Online::new(model, program)))
}

fn not_installed(app: OnlineApp) -> AppError {
    let message = format!("{} is no longer on this Mac.", app.name());
    AppError::new(ErrorCode::ModelMissing, message).with_action("Choose another model.")
}

#[cfg(test)]
mod tests;
