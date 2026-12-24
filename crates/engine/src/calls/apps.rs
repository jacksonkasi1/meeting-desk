//! The apps people hold calls in. Any other app that uses a microphone is left
//! alone.

pub struct CallApp {
    /// Of the app itself. Its helpers add an ending, such as ".helper".
    pub bundles: &'static [&'static str],
    pub name: &'static str,
    /// Also uses the microphone briefly, for a search or a voice message.
    pub also_listens: bool,
}

const fn app(name: &'static str, bundles: &'static [&'static str]) -> CallApp {
    CallApp {
        bundles,
        name,
        also_listens: false,
    }
}

/// A browser, or an app with voice messages.
const fn unsure(name: &'static str, bundles: &'static [&'static str]) -> CallApp {
    CallApp {
        bundles,
        name,
        also_listens: true,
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
    unsure("WhatsApp", &["net.whatsapp.whatsapp"]),
    app("Discord", &["com.hnc.discord"]),
    app("Skype", &["com.skype.skype"]),
    unsure("Signal", &["org.whispersystems.signal-desktop"]),
    unsure(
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
    unsure("Chrome", &["com.google.chrome"]),
    // Pages of Safari run in a process of WebKit.
    unsure("Safari", &["com.apple.safari", "com.apple.webkit.gpu"]),
    unsure("Firefox", &["org.mozilla.firefox"]),
    unsure("Edge", &["com.microsoft.edgemac"]),
    unsure("Brave", &["com.brave.browser"]),
    unsure("Arc", &["company.thebrowser.browser"]),
    unsure("Dia", &["company.thebrowser.dia"]),
    unsure("Vivaldi", &["com.vivaldi.vivaldi"]),
    unsure("Opera", &["com.operasoftware.opera"]),
    unsure("Zen", &["app.zen-browser.zen"]),
    unsure("Comet", &["ai.perplexity.comet"]),
    unsure("Chromium", &["org.chromium.chromium"]),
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
