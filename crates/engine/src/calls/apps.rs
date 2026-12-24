//! The apps people hold calls in. Any other app that uses a microphone is left
//! alone.

pub struct CallApp {
    /// Of the app itself. Its helpers add an ending, such as ".helper".
    bundles: &'static [&'static str],
    pub name: &'static str,
    /// A browser also listens for a search or a voice message.
    pub is_browser: bool,
}

const fn app(name: &'static str, bundles: &'static [&'static str]) -> CallApp {
    CallApp {
        bundles,
        name,
        is_browser: false,
    }
}

const fn browser(name: &'static str, bundles: &'static [&'static str]) -> CallApp {
    CallApp {
        bundles,
        name,
        is_browser: true,
    }
}

static APPS: &[CallApp] = &[
    app("Zoom", &["us.zoom.xos"]),
    app("Teams", &["com.microsoft.teams2", "com.microsoft.teams"]),
    app("Slack", &["com.tinyspeck.slackmacgap"]),
    app(
        "Webex",
        &[
            "com.cisco.webexmeetingsapp",
            "com.webex.meetingmanager",
            "cisco-systems.spark",
        ],
    ),
    // macOS itself holds the microphone for FaceTime.
    app(
        "FaceTime",
        &["com.apple.facetime", "com.apple.avconferenced"],
    ),
    app("WhatsApp", &["net.whatsapp.whatsapp"]),
    app("Discord", &["com.hnc.discord"]),
    app("Skype", &["com.skype.skype"]),
    app("Signal", &["org.whispersystems.signal-desktop"]),
    app(
        "Telegram",
        &[
            "ru.keepcoder.telegram",
            "org.telegram.desktop",
            "com.tdesktop.telegram",
        ],
    ),
    app("GoTo", &["com.logmein.goto", "com.logmein.gotomeeting"]),
    app("RingCentral", &["com.ringcentral.glip"]),
    app("Jitsi Meet", &["org.jitsi.jitsi-meet"]),
    app("Lark", &["com.larksuite.larkapp", "com.electron.lark"]),
    app("Tuple", &["app.tuple.app"]),
    browser("Chrome", &["com.google.chrome"]),
    // Pages of Safari run in a process of WebKit.
    browser("Safari", &["com.apple.safari", "com.apple.webkit.gpu"]),
    browser("Firefox", &["org.mozilla.firefox"]),
    browser("Edge", &["com.microsoft.edgemac"]),
    browser("Brave", &["com.brave.browser"]),
    browser("Arc", &["company.thebrowser.browser"]),
    browser("Dia", &["company.thebrowser.dia"]),
    browser("Vivaldi", &["com.vivaldi.vivaldi"]),
    browser("Opera", &["com.operasoftware.opera"]),
    browser("Zen", &["app.zen-browser.zen"]),
    browser("Comet", &["ai.perplexity.comet"]),
    browser("Chromium", &["org.chromium.chromium"]),
];

/// The app that this process belongs to.
pub fn call_app(bundle: &str) -> Option<&'static CallApp> {
    let bundle = bundle.to_ascii_lowercase();
    let belongs = |base: &&str| {
        bundle
            .strip_prefix(*base)
            .is_some_and(|rest| rest.is_empty() || rest.starts_with('.'))
    };
    APPS.iter().find(|app| app.bundles.iter().any(belongs))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_helper_belongs_to_its_app_and_a_stranger_to_none() {
        let name = |bundle| call_app(bundle).map(|app| app.name);
        assert_eq!(name("us.zoom.xos"), Some("Zoom"));
        assert_eq!(name("com.google.Chrome.helper"), Some("Chrome"));
        assert_eq!(name("com.google.Chrome.canary"), Some("Chrome"));
        assert_eq!(name("com.microsoft.teams2.helper"), Some("Teams"));
        assert_eq!(name("com.microsoft.teams2"), Some("Teams"));
        assert_eq!(name("com.apple.WebKit.GPU"), Some("Safari"));
        for stranger in [
            "",
            "com.apple.VoiceMemos",
            "com.apple.QuickTimePlayerX",
            "com.meetingdesk.app",
            "com.google.chromecast",
            "us.zoom",
        ] {
            assert_eq!(name(stranger), None, "{stranger}");
        }
    }

    #[test]
    fn every_name_is_written_as_it_is_compared() {
        for bundle in APPS.iter().flat_map(|app| app.bundles) {
            assert_eq!(*bundle, bundle.to_ascii_lowercase());
        }
    }
}
