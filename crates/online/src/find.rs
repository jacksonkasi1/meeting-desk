//! Where the makers' programs are. An app started from the Dock does not get
//! the PATH of a terminal, so the usual places are looked at one by one.

use md_types::OnlineApp;
use std::path::PathBuf;

const CODEX: &[&str] = &[
    "/Applications/ChatGPT.app/Contents/Resources/codex-cli/bin/codex",
    "~/Applications/ChatGPT.app/Contents/Resources/codex-cli/bin/codex",
    "/Applications/Codex.app/Contents/Resources/codex",
    "/opt/homebrew/bin/codex",
    "/usr/local/bin/codex",
    "~/.local/bin/codex",
];

const ANTIGRAVITY: &[&str] = &[
    "~/.local/bin/agy",
    "/opt/homebrew/bin/agy",
    "/usr/local/bin/agy",
];

pub fn program(app: OnlineApp) -> Option<PathBuf> {
    let places = match app {
        OnlineApp::Codex => CODEX,
        OnlineApp::Antigravity => ANTIGRAVITY,
    };
    let home = std::env::home_dir()?;
    places
        .iter()
        .map(|place| match place.strip_prefix("~/") {
            Some(rest) => home.join(rest),
            None => PathBuf::from(place),
        })
        .find(|path| path.is_file())
}
