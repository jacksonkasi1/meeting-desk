//! What the app and its helper share: one JSON message per line, of a limited
//! length, between processes of the same user. The helper includes this file
//! by itself, so it uses nothing but the standard library and libc.

use std::io::{BufRead, Result};
use std::os::fd::AsRawFd;
use std::os::unix::net::UnixStream;

/// Bytes of one message from an AI app.
pub const MAX_REQUEST: usize = 256 * 1024;
/// Bytes of one message to an AI app.
pub const MAX_ANSWER: usize = 1024 * 1024;
/// How the helper passes on what the AI app calls itself.
pub const HELLO: &str = "notifications/meeting-desk/hello";

#[derive(Debug, PartialEq, Eq)]
pub enum Line {
    /// In the buffer, without its end.
    Whole,
    /// Read to its end and thrown away.
    TooLong,
    /// Nobody will send more. A line that was cut off is not given out.
    End,
}

/// Reads one line. Never holds more than `most` bytes of it.
pub fn read_line(input: &mut impl BufRead, line: &mut Vec<u8>, most: usize) -> Result<Line> {
    line.clear();
    let mut too_long = false;
    loop {
        let piece = input.fill_buf()?;
        if piece.is_empty() {
            return Ok(Line::End);
        }
        let end = piece.iter().position(|b| *b == b'\n');
        let text = &piece[..end.unwrap_or(piece.len())];
        too_long = too_long || line.len() + text.len() > most;
        if too_long {
            line.clear();
        } else {
            line.extend_from_slice(text);
        }
        let used = text.len() + usize::from(end.is_some());
        input.consume(used);
        if end.is_some() {
            return Ok(if too_long { Line::TooLong } else { Line::Whole });
        }
    }
}

/// Whether the other end belongs to the user this process runs as.
pub fn is_same_user(stream: &UnixStream) -> bool {
    let (mut user, mut group) = (libc::uid_t::MAX, libc::gid_t::MAX);
    // SAFETY: the descriptor is open during the call, which writes two ids.
    let asked = unsafe { libc::getpeereid(stream.as_raw_fd(), &mut user, &mut group) };
    // SAFETY: has no arguments and cannot fail.
    asked == 0 && user == unsafe { libc::geteuid() }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn all(input: &str, most: usize) -> Vec<Option<String>> {
        let mut input = std::io::BufReader::with_capacity(3, input.as_bytes());
        let (mut line, mut found) = (vec![], vec![]);
        loop {
            match read_line(&mut input, &mut line, most).unwrap() {
                Line::Whole => found.push(Some(String::from_utf8(line.clone()).unwrap())),
                Line::TooLong => found.push(None),
                Line::End => return found,
            }
        }
    }

    #[test]
    fn long_lines_are_dropped_and_the_next_is_read() {
        let read = all("12345\n123456\n\nlast\ncut", 5);
        let expected = [Some("12345"), None, Some(""), Some("last")];
        assert_eq!(read, expected.map(|l| l.map(str::to_owned)));
    }

    #[test]
    fn a_pair_of_this_process_is_the_same_user() {
        assert!(is_same_user(&UnixStream::pair().unwrap().0));
    }
}
