//! A new version of a selected text for its card. It shares the model and the
//! turn of dictated words (`tidy.rs`), but a person watches it being written,
//! so it may take longer and says why it failed.

use super::tidy::Work;
use super::*;
use crate::assistant::revise::Revision;
use zeroize::Zeroizing;

/// A large model may have to be loaded first.
pub(super) const PATIENCE: Duration = Duration::from_secs(90);

impl Writer {
    /// Who would write a new version now, or why nobody can.
    pub fn reviser(&self) -> Result<RewriteModel> {
        let inner = &self.0;
        let settings = inner.store.settings()?;
        let (name, online) = chosen::who(&*inner.providers, &settings, Use::Rewrite)?;
        if inner.queue.is_recording() {
            inner.has_room_beside(Use::Rewrite)?;
        }
        Ok(match online {
            true => RewriteModel::Online { name },
            false => RewriteModel::Local { name },
        })
    }

    /// Blocks. The same text comes back when nothing needs to change.
    pub fn revise(
        &self,
        text: &str,
        request: &RewriteRequest,
        mark: u64,
    ) -> Result<Zeroizing<String>> {
        self.reviser()?;
        let memory = self.0.store.settings()?.writing_memory;
        let work = Work::Revise(Revision::new(request, &memory)?);
        self.ask_model(text, work, mark)?.ok_or_else(|| {
            AppError::new(
                ErrorCode::InvalidInput,
                "The text could not be changed like that.",
            )
            .with_action("Try it again or in other words. Your text is as it was.")
        })
    }
}
