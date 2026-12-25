//! Online models of other AI apps. Each decision has its own command, so that
//! a page with old settings can never connect one again.

use super::blocking;
use crate::app_icon;
use crate::float::{on_main, Msg};
use crate::state::App;
use md_types::*;
use std::collections::HashMap;
use tauri::{AppHandle, Emitter, Manager};

/// Takes some seconds: the apps are asked.
#[tauri::command]
pub async fn online_apps() -> Result<Vec<OnlineAppInfo>> {
    blocking(|| Ok(md_online::apps())).await
}

/// The apps' own icons. One that is not found is left out.
#[tauri::command]
pub async fn online_app_icons(handle: AppHandle) -> Result<HashMap<OnlineApp, String>> {
    blocking(move || {
        let icons = on_main(&handle, |_| {
            let icon = |app: &OnlineApp| Some((*app, app_icon::of(bundles(*app))?));
            OnlineApp::ALL.iter().filter_map(icon).collect()
        });
        Ok(icons.unwrap_or_default())
    })
    .await
}

fn bundles(app: OnlineApp) -> &'static [&'static str] {
    match app {
        OnlineApp::Codex => &["com.openai.codex", "com.openai.chat"],
        OnlineApp::Antigravity => &["com.google.antigravity"],
    }
}

pub(super) fn change(handle: &AppHandle, how: impl Fn(&mut OnlineSettings)) -> Result<Settings> {
    let state = handle.state::<App>();
    let saved = state.engine.store.change_settings(|settings| {
        let mut online = std::mem::take(&mut settings.online);
        how(&mut online);
        settings.online = online.checked();
    })?;
    state.engine.online_changed();
    // It shows where dictated sound goes.
    state.float.send(Msg::Settings);
    let _ = handle.emit("settings-changed", ());
    Ok(saved)
}

/// Fails while the person blocks the internet.
pub(super) fn check_internet(handle: &AppHandle) -> Result<()> {
    if handle.state::<App>().engine.store.settings()?.block_network {
        return Err(
            AppError::new(ErrorCode::Network, "Internet access is blocked.")
                .with_action("Allow it in Settings, under Privacy."),
        );
    }
    Ok(())
}

/// The person was told what is sent, and agreed.
#[tauri::command]
pub async fn connect_online_app(handle: AppHandle, app: OnlineApp) -> Result<Settings> {
    blocking(move || {
        check_internet(&handle)?;
        let info = md_online::info(app);
        let first = match (info.state, info.models.into_iter().next()) {
            (OnlineState::Ready, Some(first)) => first,
            (OnlineState::NotInstalled, _) => {
                return Err(not_ready(app, "is not on this Mac"));
            }
            (OnlineState::SignedOut, _) => return Err(not_ready(app, "is signed out")),
            _ => return Err(not_ready(app, "did not answer")),
        };
        change(&handle, |settings| {
            if !settings.connected.contains(&app) {
                settings.connected.push(app);
            }
            // The dialog named this app and these uses of it.
            settings.summaries = true;
            settings.pictures = true;
            settings.assistant = Some(first.clone());
        })
    })
    .await
}

fn not_ready(app: OnlineApp, why: &str) -> AppError {
    let message = format!("{} {why}.", app.name());
    AppError::new(ErrorCode::InvalidState, message)
        .with_action("Open that app, make sure you are signed in, then try again.")
}

#[tauri::command]
pub async fn disconnect_online_app(handle: AppHandle, app: OnlineApp) -> Result<Settings> {
    blocking(move || change(&handle, |s| s.connected.retain(|c| *c != app))).await
}

/// None is the model on this Mac.
#[tauri::command]
pub async fn choose_online_model(
    handle: AppHandle,
    model: Option<OnlineModel>,
) -> Result<Settings> {
    blocking(move || {
        // Another model may be sent to another company, so the consent for
        // summaries and pictures does not go along.
        change(&handle, |s| {
            let same_app = match (&s.assistant, &model) {
                (Some(old), Some(new)) => old.app == new.app,
                _ => false,
            };
            s.summaries &= same_app;
            s.pictures &= same_app;
            s.assistant.clone_from(&model);
        })
    })
    .await
}

#[tauri::command]
pub async fn set_online_summaries(handle: AppHandle, on: bool) -> Result<Settings> {
    blocking(move || change(&handle, |s| s.summaries = on)).await
}

/// The pictures in the notes of the meetings it is asked about.
#[tauri::command]
pub async fn set_online_pictures(handle: AppHandle, on: bool) -> Result<Settings> {
    blocking(move || change(&handle, |s| s.pictures = on)).await
}

/// Opens the app's own sign-in page in the browser.
#[tauri::command]
pub async fn open_online_app(app: OnlineApp) -> Result<()> {
    blocking(move || md_online::sign_in(app)).await
}
