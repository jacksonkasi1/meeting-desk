//! Files attached to notes: what they are, and the text in them. Nothing is
//! written to a temporary file and nothing is loaded from elsewhere.

#[cfg(target_os = "macos")]
mod native;
mod office;
mod plain;

use std::sync::{mpsc, Arc};
use std::time::Duration;
use unicode_normalization::UnicodeNormalization;

/// Characters of text kept of one file.
const MAX_TEXT: usize = 500_000;
/// A file that takes longer is kept without its text.
const PATIENCE: Duration = Duration::from_secs(20);
const MAX_NAME: usize = 150;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Format {
    Pdf,
    Word,
    Slides,
    Sheets,
    Rtf,
    Markdown,
    Csv,
    Text,
}

impl Format {
    /// None for a kind that cannot be attached. The name decides that, the
    /// content decides which one it is.
    pub fn of(name: &str, data: &[u8]) -> Option<Self> {
        let extension = name.rsplit_once('.')?.1.to_ascii_lowercase();
        let named = match extension.as_str() {
            "pdf" => Self::Pdf,
            "docx" => Self::Word,
            "pptx" => Self::Slides,
            "xlsx" => Self::Sheets,
            "rtf" => Self::Rtf,
            "md" => Self::Markdown,
            "csv" => Self::Csv,
            "txt" => Self::Text,
            _ => return None,
        };
        let start = &data[..data.len().min(1024)];
        if start.windows(5).any(|w| w == b"%PDF-") {
            return Some(Self::Pdf);
        }
        if data.starts_with(b"{\\rtf") {
            return Some(Self::Rtf);
        }
        Some(office::format(data).unwrap_or(named))
    }

    pub fn media_type(self) -> &'static str {
        match self {
            Self::Pdf => "application/pdf",
            Self::Word => "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
            Self::Slides => {
                "application/vnd.openxmlformats-officedocument.presentationml.presentation"
            }
            Self::Sheets => "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
            Self::Rtf => "application/rtf",
            Self::Markdown => "text/markdown",
            Self::Csv => "text/csv",
            Self::Text => "text/plain",
        }
    }
}

/// The file name alone, without characters that could disguise it or that a
/// file system refuses.
pub(crate) fn clean_name(name: &str) -> String {
    let last = name.rsplit('/').next().unwrap_or_default();
    let name: String = last
        .nfc()
        .filter(|c| {
            // Marks that turn the direction can make "fdp.exe" of "exe.pdf".
            !c.is_control()
                && !matches!(c, '\u{200b}' | '\u{200e}' | '\u{200f}' | '\u{202a}'..='\u{202e}'
                    | '\u{2028}' | '\u{2029}' | '\u{2060}'..='\u{2069}' | '\u{feff}')
        })
        .map(|c| if matches!(c, ':' | '\\') { '-' } else { c })
        .collect();
    let name = name.trim().trim_start_matches('.');
    let (stem, extension) = match name.rsplit_once('.') {
        Some((stem, extension)) if extension.len() <= 10 => (stem, format!(".{extension}")),
        _ => (name, String::new()),
    };
    let stem: String = stem.trim().chars().take(MAX_NAME).collect();
    let stem = if stem.is_empty() { "File" } else { &stem };
    format!("{stem}{extension}")
}

/// The text of a file, or None when there is none to be had.
pub(crate) fn text(format: Format, data: &Arc<Vec<u8>>) -> Option<String> {
    let (send, receive) = mpsc::channel();
    let data = data.clone();
    // On its own thread, because the readers of macOS cannot be stopped.
    let reader = std::thread::Builder::new()
        .name("attached-text".into())
        .spawn(move || {
            let _ = send.send(read(format, &data));
        });
    reader.ok()?;
    let text = receive.recv_timeout(PATIENCE).ok().flatten()?;
    Some(tidy(&text)).filter(|t| !t.is_empty())
}

fn read(format: Format, data: &[u8]) -> Option<String> {
    match format {
        #[cfg(target_os = "macos")]
        Format::Pdf => native::pdf(data, PATIENCE),
        #[cfg(target_os = "macos")]
        Format::Rtf => native::rtf(data),
        #[cfg(not(target_os = "macos"))]
        Format::Pdf | Format::Rtf => None,
        Format::Word | Format::Slides | Format::Sheets => office::text(format, data),
        Format::Markdown | Format::Csv | Format::Text => plain::text(data),
    }
}

/// At most one empty line in a row, and no characters nobody can see.
fn tidy(text: &str) -> String {
    let mut out = String::new();
    let mut length = 0;
    let mut empty = 0;
    for line in text.lines() {
        let line = line.trim_end();
        empty = if line.trim().is_empty() { empty + 1 } else { 0 };
        if empty > 1 {
            continue;
        }
        for c in line.chars().chain(['\n']) {
            if length == MAX_TEXT {
                return out.trim().to_owned();
            }
            // Stands for pictures inside a text.
            if (c.is_control() && !matches!(c, '\n' | '\t')) || c == '\u{fffc}' {
                continue;
            }
            out.push(c);
            length += 1;
        }
    }
    out.trim().to_owned()
}

#[cfg(test)]
#[path = "tests.rs"]
mod tests;
