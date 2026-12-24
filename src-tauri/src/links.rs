//! Which addresses in a person's notes may be handed to the browser.

use md_types::{AppError, ErrorCode, Result};
use tauri::Url;

const MAX_LENGTH: usize = 4096;

/// An http or https address that was checked, in the parser's own spelling.
/// So the browser gets exactly what was checked.
#[derive(Debug)]
pub struct WebLink(Url);

impl WebLink {
    pub fn parse(address: &str) -> Result<Self> {
        // The parser silently drops line breaks and corrects a missing "//".
        let plain = address.len() <= MAX_LENGTH
            && !address.contains(|c: char| c.is_control() || c.is_whitespace() || c == '\\')
            && ["http://", "https://"].iter().any(|scheme| {
                address
                    .get(..scheme.len())
                    .is_some_and(|s| s.eq_ignore_ascii_case(scheme))
            });
        plain
            .then_some(address)
            .and_then(|a| Url::parse(a).ok())
            // "https://bank.com@evil.com" is not what it seems.
            .filter(|url| url.username().is_empty() && url.password().is_none())
            .map(Self)
            .ok_or_else(|| {
                AppError::new(
                    ErrorCode::InvalidInput,
                    "Only links to web pages can be opened.",
                )
            })
    }

    pub fn as_str(&self) -> &str {
        self.0.as_str()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn web_pages_are_accepted() {
        for (address, opened) in [
            ("https://example.com", "https://example.com/"),
            (
                "HTTP://Example.com:8080/a?b=c&d=%20#e",
                "http://example.com:8080/a?b=c&d=%20#e",
            ),
            (
                "https://example.com/வணக்கம்",
                "https://example.com/%E0%AE%B5%E0%AE%A3%E0%AE%95%E0%AF%8D%E0%AE%95%E0%AE%AE%E0%AF%8D",
            ),
            // Shown for what it is, not as the letters it imitates.
            ("https://ex\u{430}mple.com/", "https://xn--exmple-4nf.com/"),
            ("https://example.com/$(id);'\"`", "https://example.com/$(id);'%22%60"),
        ] {
            let link = WebLink::parse(address).unwrap();
            assert_eq!(link.as_str(), opened);
        }
        let longest = format!("https://example.com/{}", "a".repeat(MAX_LENGTH - 20));
        assert!(WebLink::parse(&longest).is_ok());
        assert!(WebLink::parse(&format!("{longest}a")).is_err());
    }

    #[test]
    fn everything_else_is_refused_without_repeating_it() {
        for address in [
            "",
            "example.com",
            "-a Calculator",
            "/Applications/Calculator.app",
            "file:///etc/passwd",
            "javascript:alert(1)",
            "data:text/html,hi",
            "ftp://example.com",
            "mailto:a@example.com",
            "x-apple.systempreferences:com.apple.preference.security",
            "https:example.com",
            "https:/example.com",
            "https://",
            "https://exa mple.com",
            " https://example.com",
            "https://example.com\n",
            "https://exam\tple.com",
            "https://example.com/\0",
            "https://example.com/\u{85}",
            "https:\\\\example.com",
            "https://user@example.com",
            "https://user:secret@example.com",
            "https://:secret@example.com",
            "https://example.com:99999",
        ] {
            let error = WebLink::parse(address).expect_err(address);
            assert_eq!(error.code, ErrorCode::InvalidInput);
            assert_eq!(error.message, "Only links to web pages can be opened.");
        }
    }
}
