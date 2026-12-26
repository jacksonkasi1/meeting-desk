//! Which model writes what. An online one is used only where a person chose
//! it, and never in place of another that fails.

use super::rest::Choice;
use crate::Providers;
use md_types::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Use {
    Answer,
    /// Summaries and titles.
    Summary,
    /// Dictated text, and a selected one that is changed by voice. They
    /// always stay on this Mac.
    Dictation,
    /// A new version of a selected text on its card. Online only if a person
    /// said so for exactly this.
    Rewrite,
}

fn online(settings: &Settings, what: Use) -> Option<&OnlineModel> {
    let online = &settings.online;
    let model = online.assistant.as_ref();
    model.filter(|m| {
        online.connected.contains(&m.app)
            && match what {
                Use::Answer => true,
                Use::Summary => online.summaries,
                Use::Dictation => false,
                Use::Rewrite => online.rewrites,
            }
    })
}

/// Whether the pictures in the notes may go to the model for this. One on
/// this Mac needs nobody's consent.
pub(super) fn may_see(settings: &Settings, what: Use) -> bool {
    online(settings, what).is_none() || settings.online.pictures
}

/// "Block internet access" counts for these models too.
pub(super) fn allowed(settings: &Settings, what: Use) -> Result<()> {
    if settings.block_network && online(settings, what).is_some() {
        return Err(AppError::new(
            ErrorCode::Network,
            "Internet access is blocked, so the online model cannot answer.",
        )
        .with_action("Choose the model on this Mac, or allow internet access in Settings."));
    }
    Ok(())
}

pub(super) fn text_model(
    providers: &dyn Providers,
    settings: &Settings,
    what: Use,
) -> Result<Box<dyn TextProvider>> {
    allowed(settings, what)?;
    if let Some(model) = online(settings, what) {
        return providers.online(model);
    }
    let model = providers.text(&settings.summary_model, settings.hardware_acceleration);
    model.map_err(|e| match e.code {
        ErrorCode::ModelMissing => {
            AppError::new(ErrorCode::ModelMissing, "No summary model is installed.")
                .with_action("Download a summary model in AI Models.")
        }
        _ => e,
    })
}

/// The name of the model that would write, and whether it is an online one.
pub(super) fn who(
    providers: &dyn Providers,
    settings: &Settings,
    what: Use,
) -> Result<(String, bool)> {
    let model = text_model(providers, settings, what)?;
    Ok(match online(settings, what) {
        Some(online) => (format!("{} {}", online.app.name(), online.name), true),
        None => (model.descriptor().name.clone(), false),
    })
}

/// Tells one model from another.
pub(super) fn choice(settings: &Settings, what: Use) -> Choice {
    match online(settings, what) {
        Some(model) => (format!("online:{}:{}", model.app.name(), model.id), false),
        None => {
            let gpu = settings.hardware_acceleration;
            (settings.summary_model.clone(), gpu)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_online_model_is_used_only_where_it_was_chosen() {
        let model = OnlineModel {
            app: OnlineApp::Codex,
            id: "m".into(),
            name: "M".into(),
        };
        let mut settings = Settings::default();
        let is_online = |s: &Settings, what| choice(s, what).0.starts_with("online:");
        assert!(!is_online(&settings, Use::Answer), "off at first");

        settings.online.assistant = Some(model);
        assert!(!is_online(&settings, Use::Answer), "not connected");

        settings.online.connected = vec![OnlineApp::Codex];
        assert!(is_online(&settings, Use::Answer));
        assert!(!is_online(&settings, Use::Summary));

        settings.online.summaries = true;
        assert!(is_online(&settings, Use::Summary));
        assert!(!is_online(&settings, Use::Dictation));
        assert!(!is_online(&settings, Use::Rewrite), "asked on its own");
        settings.online.rewrites = true;
        assert!(is_online(&settings, Use::Rewrite));
        assert!(
            !is_online(&settings, Use::Dictation),
            "the voice stays here"
        );

        assert!(may_see(&Settings::default(), Use::Answer), "stays here");
        assert!(!may_see(&settings, Use::Answer) && !may_see(&settings, Use::Summary));
        settings.online.pictures = true;
        assert!(may_see(&settings, Use::Answer) && may_see(&settings, Use::Summary));

        settings.block_network = true;
        assert!(allowed(&settings, Use::Answer).is_err());
        assert!(allowed(&settings, Use::Summary).is_err());
        assert!(allowed(&settings, Use::Dictation).is_ok());
    }
}
