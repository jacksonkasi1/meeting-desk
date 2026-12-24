#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod commands;
#[cfg(feature = "dev-harness")]
mod driver;
mod drops;
mod links;
mod platform;
mod state;
mod tray;

use state::App;
use tauri::{Emitter, Manager, RunEvent, WindowEvent};

fn main() {
    // The app starts a copy of itself to run AI models in isolation.
    if std::env::args().any(|a| a == "--inference-worker") {
        md_inference::worker_main();
    }
    // A crash dump could contain audio, transcripts or keys.
    platform::disable_core_dumps();
    env_logger::Builder::new()
        .filter_level(log::LevelFilter::Off)
        .filter_module("meeting_desk", log::LevelFilter::Info)
        .filter_module("md_", log::LevelFilter::Info)
        .init();

    let app = tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_autostart::Builder::new().build())
        .setup(|app| {
            // An error returned from here would end the app without a word.
            let state = loop {
                match App::open(app.handle()) {
                    Ok(state) => break state,
                    Err(e) if platform::try_again(&e) => {}
                    Err(_) => std::process::exit(1),
                }
            };
            app.manage(state);
            tray::create(app.handle())?;
            platform::confirm_quit(app.handle());
            #[cfg(feature = "dev-harness")]
            driver::start(app.handle());
            Ok(())
        })
        .on_window_event(|window, event| match event {
            WindowEvent::CloseRequested { api, .. } => {
                let app = window.app_handle();
                // Closing the window never ends a recording.
                api.prevent_close();
                if app.state::<App>().keeps_running() {
                    let _ = window.hide();
                } else {
                    tray::request_quit(app);
                }
            }
            WindowEvent::DragDrop(event) => drops::handle(window.app_handle(), event),
            _ => {}
        })
        .invoke_handler(commands::handler())
        .build(tauri::generate_context!());

    let app = match app {
        Ok(app) => app,
        Err(e) => {
            platform::show_startup_error(&e.to_string());
            std::process::exit(1);
        }
    };
    app.run(|app, event| match event {
        RunEvent::Reopen { .. } => tray::show_window(app),
        RunEvent::ExitRequested { api, code, .. } => {
            // No code means the user or system asked, not `tray::request_quit`.
            if code.is_none() && tray::must_confirm_quit(app) {
                api.prevent_exit();
                tray::request_quit(app);
            }
        }
        RunEvent::Exit => {
            let _ = app.emit("recording-status", ());
            app.state::<App>().engine.shutdown();
        }
        _ => {}
    });
}
