//! Chooses the language to tell a model, which may know only a few and may
//! not be able to recognise which one it hears.

use md_types::{AppError, ErrorCode, Result};

pub struct Languages {
    /// As the model spells them, for example "en-US".
    known: Vec<String>,
    detects: bool,
}

impl Languages {
    pub fn new(known: Vec<String>, detects: bool) -> Self {
        Self { known, detects }
    }

    /// What to tell the model; None lets it listen for itself.
    pub fn choose(&self, wanted: Option<&str>, candidates: &[String]) -> Result<Option<String>> {
        if self.known.is_empty() {
            return Ok(None);
        }
        if let Some(wanted) = wanted {
            return self.find(wanted).map(Some).ok_or_else(unknown);
        }
        let possible: Vec<String> = candidates.iter().filter_map(|c| self.find(c)).collect();
        if possible.is_empty() && !candidates.is_empty() {
            return Err(unknown());
        }
        if possible.len() == 1 && candidates.len() == 1 {
            return Ok(possible.into_iter().next());
        }
        if self.detects {
            return Ok(None);
        }
        // It cannot tell, so take the first one that may be spoken. Without
        // any wish that is English, which all of these models know best.
        let first = possible.into_iter().next();
        Ok(first
            .or_else(|| self.find("en"))
            .or_else(|| self.known.first().cloned()))
    }

    /// A language to try instead when `heard` is not among the candidates.
    pub fn correction(&self, heard: &str, candidates: &[String]) -> Option<String> {
        let heard = base(heard);
        if heard.is_empty() || candidates.is_empty() || candidates.iter().any(|c| base(c) == heard)
        {
            return None;
        }
        // Hindi is easily heard as Urdu, and Tamil as a neighbour of it.
        let near = match heard.as_str() {
            "ur" | "mr" | "ne" | "sa" | "pa" => "hi",
            "ml" | "te" | "kn" | "si" => "ta",
            _ => "",
        };
        let close = candidates.iter().find(|c| base(c) == near);
        close
            .and_then(|c| self.find(c))
            .or_else(|| candidates.iter().find_map(|c| self.find(c)))
    }

    /// Whether it can be left to the model to recognise the language.
    pub fn detects(&self) -> bool {
        self.detects && self.known.len() != 1
    }

    /// As the model spells it, if it may be spoken here.
    pub fn find_allowed(&self, code: &str, candidates: &[String]) -> Option<String> {
        let allowed = candidates.is_empty() || candidates.iter().any(|c| base(c) == base(code));
        self.find(code).filter(|_| allowed)
    }

    /// The language of a model that knows only one.
    pub fn only(&self) -> Option<String> {
        match self.known.as_slice() {
            [one] => Some(one.clone()),
            _ => None,
        }
    }

    /// Without the region, as the rest of the application spells it.
    pub fn plain(&self, code: &str) -> String {
        base(code)
    }

    fn find(&self, code: &str) -> Option<String> {
        let exact = self.known.iter().find(|k| k.eq_ignore_ascii_case(code));
        exact
            .or_else(|| self.known.iter().find(|k| base(k) == base(code)))
            .cloned()
    }
}

fn base(code: &str) -> String {
    let code = code.split(['-', '_']).next().unwrap_or_default();
    match code.to_ascii_lowercase().as_str() {
        "nb" | "nn" => "no".into(),
        "fil" => "tl".into(),
        "iw" => "he".into(),
        other => other.into(),
    }
}

fn unknown() -> AppError {
    AppError::new(
        ErrorCode::ModelIncompatible,
        "The chosen speech model does not understand this language",
    )
    .with_action("Choose another speech model, or another language for the meeting")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn codes(list: &[&str]) -> Vec<String> {
        list.iter().map(|c| c.to_string()).collect()
    }

    #[test]
    fn a_wanted_language_is_used_or_refused() {
        let model = Languages::new(codes(&["en-US", "hi-IN", "nb-NO"]), true);
        let choose = |wanted: &str| model.choose(Some(wanted), &[]).ok().flatten();
        assert_eq!(choose("hi").as_deref(), Some("hi-IN"));
        assert_eq!(choose("no").as_deref(), Some("nb-NO"));
        assert_eq!(choose("ta"), None);
        let error = model.choose(Some("ta"), &[]).unwrap_err();
        assert_eq!(error.code, ErrorCode::ModelIncompatible);
        assert!(error.action.is_some());
        assert_eq!(model.plain("hi-IN"), "hi");
    }

    #[test]
    fn a_model_that_detects_is_left_to_it() {
        let model = Languages::new(codes(&["en", "hi"]), true);
        assert_eq!(model.choose(None, &[]).unwrap(), None);
        assert_eq!(model.choose(None, &codes(&["en", "hi"])).unwrap(), None);
        assert_eq!(model.choose(None, &codes(&["en", "ta"])).unwrap(), None);
        assert!(model.choose(None, &codes(&["ta"])).is_err());
        let one = model.choose(None, &codes(&["hi"])).unwrap();
        assert_eq!(one.as_deref(), Some("hi"));
        assert_eq!(model.correction("fr", &codes(&["ta", "hi"])).unwrap(), "hi");
        assert_eq!(model.correction("ur", &codes(&["en", "hi"])).unwrap(), "hi");
        assert_eq!(model.correction("fr", &[]), None);
        assert_eq!(model.correction("en", &codes(&["hi", "en"])), None);
    }

    #[test]
    fn a_model_that_cannot_detect_gets_a_sensible_default() {
        let model = Languages::new(codes(&["fr", "en", "de"]), false);
        let choose = |candidates: &[&str]| model.choose(None, &codes(candidates)).unwrap();
        assert_eq!(choose(&[]).as_deref(), Some("en"));
        assert_eq!(choose(&["hi", "de"]).as_deref(), Some("de"));
        assert!(model.choose(None, &codes(&["hi"])).is_err());
    }
}
