//! Apps by their bundle id: which one is in front, which ones run, and those
//! in which some things must not happen.

use super::on_main;
use crate::app_icon;
use md_types::RunningApp;
use objc2_app_kit::{NSApplicationActivationPolicy, NSRunningApplication, NSWorkspace};
use tauri::AppHandle;

/// Return runs what stands there.
#[rustfmt::skip]
const TERMINALS: &[&str] = &[
    "com.apple.Terminal", "com.googlecode.iterm2", "dev.warp.Warp-Stable", "com.mitchellh.ghostty",
    "net.kovidgoyal.kitty", "org.alacritty", "io.alacritty", "co.zeit.hyper", "com.github.wez.wezterm",
    "org.tabby", "com.raphaelamorim.rio", "dev.commandline.waveterm", "com.termius-dmg.mac",
];
#[rustfmt::skip]
const PASSWORD_MANAGERS: &[&str] = &[
    "com.1password.1password", "com.agilebits.onepassword7", "com.agilebits.onepassword-osx",
    "com.bitwarden.desktop", "com.lastpass.LastPass", "com.lastpass.lastpassmacdesktop",
    "com.dashlane.Dashlane", "com.dashlane.dashlanephonefinal", "org.keepassxc.keepassxc",
    "com.markmcguill.strongbox.mac", "com.apple.Passwords", "com.apple.keychainaccess",
    "in.sinew.Enpass-Desktop", "com.nordsec.nordpass", "me.proton.pass.electron",
];

/// They have a terminal in one of their panes, which cannot be told apart.
#[rustfmt::skip]
const EDITORS: &[&str] = &[
    "com.microsoft.VSCode", "com.microsoft.VSCodeInsiders", "com.vscodium",
    "com.todesktop.230313mzl4w4u92", "com.exafunction.windsurf", "dev.zed.Zed",
    "dev.zed.Zed-Preview", "com.google.antigravity", "com.panic.Nova", "com.google.android.studio",
];
const EDITOR_FAMILY: &str = "com.jetbrains.";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Ordinary,
    /// Return could run a command, so it is never pressed there.
    Editor,
    Terminal,
    PasswordManager,
    /// It has no bundle id, so nothing is known of it.
    Unknown,
}

pub fn kind(id: Option<&str>) -> Kind {
    let among = |all: &[&str], id: &str| all.iter().any(|a| a.eq_ignore_ascii_case(id));
    match id {
        None => Kind::Unknown,
        Some(id) if among(TERMINALS, id) => Kind::Terminal,
        Some(id) if among(PASSWORD_MANAGERS, id) => Kind::PasswordManager,
        Some(id) if among(EDITORS, id) || id.starts_with(EDITOR_FAMILY) => Kind::Editor,
        Some(_) => Kind::Ordinary,
    }
}

#[derive(Clone, Default)]
pub struct Known {
    pub id: Option<String>,
    pub name: Option<String>,
}

fn known(app: &NSRunningApplication) -> Known {
    Known {
        id: app.bundleIdentifier().map(|s| s.to_string()),
        name: app.localizedName().map(|s| s.to_string()),
    }
}

pub fn of(app: &AppHandle, pid: i32) -> Known {
    on_main(app, move |_| {
        NSRunningApplication::runningApplicationWithProcessIdentifier(pid).map(|a| known(&a))
    })
    .flatten()
    .unwrap_or_default()
}

/// Those with a place in the Dock, but not this one, by their names.
pub fn running(app: &AppHandle) -> Vec<RunningApp> {
    let mut all = on_main(app, |_| {
        let own = std::process::id() as i32;
        let is_regular = |a: &NSRunningApplication| {
            a.activationPolicy() == NSApplicationActivationPolicy::Regular
                && a.processIdentifier() != own
        };
        let running = NSWorkspace::sharedWorkspace().runningApplications();
        let regular = running.iter().filter(|a| is_regular(a));
        let apps = regular.filter_map(|a| {
            let Known { id, name } = known(&a);
            let app = id?;
            let icon = app_icon::of(&[&app]);
            Some(RunningApp {
                name: name?,
                icon,
                app,
            })
        });
        apps.collect::<Vec<_>>()
    })
    .unwrap_or_default();
    all.sort_by_key(|a| a.name.to_lowercase());
    all.dedup_by(|a, b| a.app == b.app);
    all
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn some_apps_are_left_alone() {
        assert_eq!(kind(Some("com.apple.Terminal")), Kind::Terminal);
        assert_eq!(kind(Some("com.apple.passwords")), Kind::PasswordManager);
        assert_eq!(kind(Some("com.microsoft.VSCode")), Kind::Editor);
        assert_eq!(kind(Some("com.jetbrains.intellij")), Kind::Editor);
        assert_eq!(kind(Some("com.apple.mail")), Kind::Ordinary);
        assert_eq!(kind(None), Kind::Unknown);
    }
}
