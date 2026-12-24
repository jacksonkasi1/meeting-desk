//! Recognises pictures by their first bytes and reads their size. Nothing is
//! decoded. SVG is refused, because it can hold scripts and links.

/// Longest side in pixels.
const MAX_SIDE: u32 = 20_000;
/// A picture takes four bytes of memory per pixel when it is shown.
const MAX_PIXELS: u64 = 50_000_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Picture {
    pub media_type: &'static str,
    /// As shown, so after turning a photo upright.
    pub width: u32,
    pub height: u32,
}

impl Picture {
    /// None when it is not a PNG, JPEG, GIF or WebP picture.
    pub fn read(data: &[u8]) -> Option<Self> {
        let (media_type, (width, height)) = if data.starts_with(b"\x89PNG\r\n\x1a\n") {
            ("image/png", png(data)?)
        } else if data.starts_with(b"\xff\xd8\xff") {
            ("image/jpeg", jpeg(data)?)
        } else if data.starts_with(b"GIF87a") || data.starts_with(b"GIF89a") {
            ("image/gif", (le16(data, 6)?, le16(data, 8)?))
        } else if data.starts_with(b"RIFF") && data.get(8..12)? == b"WEBP" {
            ("image/webp", webp(data)?)
        } else {
            return None;
        };
        (width > 0 && height > 0).then_some(Self {
            media_type,
            width,
            height,
        })
    }

    pub fn is_reasonable(&self) -> bool {
        self.width.max(self.height) <= MAX_SIDE
            && u64::from(self.width) * u64::from(self.height) <= MAX_PIXELS
    }
}

fn bytes<const N: usize>(data: &[u8], at: usize) -> Option<[u8; N]> {
    data.get(at..)?.first_chunk().copied()
}

fn be16(data: &[u8], at: usize) -> Option<u32> {
    bytes(data, at).map(|b| u16::from_be_bytes(b).into())
}

fn le16(data: &[u8], at: usize) -> Option<u32> {
    bytes(data, at).map(|b| u16::from_le_bytes(b).into())
}

fn le24(data: &[u8], at: usize) -> Option<u32> {
    bytes(data, at).map(|[a, b, c]| u32::from_le_bytes([a, b, c, 0]))
}

fn png(data: &[u8]) -> Option<(u32, u32)> {
    if data.get(12..16)? != b"IHDR" {
        return None;
    }
    let side = |at| bytes(data, at).map(u32::from_be_bytes);
    Some((side(16)?, side(20)?))
}

fn webp(data: &[u8]) -> Option<(u32, u32)> {
    match data.get(12..16)? {
        b"VP8 " if data.get(23..26)? == b"\x9d\x01\x2a" => {
            Some((le16(data, 26)? & 0x3fff, le16(data, 28)? & 0x3fff))
        }
        b"VP8L" if *data.get(20)? == 0x2f => {
            let bits = bytes(data, 21).map(u32::from_le_bytes)?;
            Some(((bits & 0x3fff) + 1, (bits >> 14 & 0x3fff) + 1))
        }
        b"VP8X" => Some((le24(data, 24)? + 1, le24(data, 27)? + 1)),
        _ => None,
    }
}

/// Walks the segments up to the one that holds the size.
fn jpeg(data: &[u8]) -> Option<(u32, u32)> {
    let mut at = 2;
    let mut on_its_side = false;
    loop {
        if *data.get(at)? != 0xff {
            return None;
        }
        let marker = *data.get(at + 1)?;
        match marker {
            // Padding before a marker.
            0xff => {
                at += 1;
                continue;
            }
            // Markers without content.
            0x01 | 0xd0..=0xd7 => {
                at += 2;
                continue;
            }
            // The picture itself or its end, before any size.
            0xd8..=0xda => return None,
            _ => {}
        }
        let length = be16(data, at + 2)? as usize;
        let content = data.get(at + 4..at + 2 + length)?;
        match marker {
            0xc4 | 0xc8 | 0xcc => {}
            0xc0..=0xcf => {
                let (height, width) = (be16(content, 1)?, be16(content, 3)?);
                return Some(if on_its_side {
                    (height, width)
                } else {
                    (width, height)
                });
            }
            0xe1 => on_its_side |= content.strip_prefix(b"Exif\0\0").is_some_and(is_turned),
            _ => {}
        }
        at += 2 + length;
    }
}

/// Phones save an upright photo lying on its side with a note to turn it.
fn is_turned(exif: &[u8]) -> bool {
    const ORIENTATION: u32 = 0x0112;
    let little = exif.starts_with(b"II");
    let short = |at| {
        if little {
            le16(exif, at)
        } else {
            be16(exif, at)
        }
    };
    let find = || {
        let start = bytes(exif, 4).map(if little {
            u32::from_le_bytes
        } else {
            u32::from_be_bytes
        })?;
        let start = usize::try_from(start).ok()?;
        let count = short(start)? as usize;
        (0..count)
            .map(|i| start + 2 + i * 12)
            .find(|&entry| short(entry) == Some(ORIENTATION))
            .and_then(|entry| short(entry + 8))
    };
    find().is_some_and(|turn| (5..=8).contains(&turn))
}

#[cfg(test)]
mod tests {
    use super::*;

    type Size = (&'static str, u32, u32);

    fn size(data: &[u8]) -> Option<Size> {
        Picture::read(data).map(|p| (p.media_type, p.width, p.height))
    }

    fn png(width: u32, height: u32) -> Vec<u8> {
        let mut data = b"\x89PNG\r\n\x1a\n\0\0\0\x0dIHDR".to_vec();
        data.extend(width.to_be_bytes());
        data.extend(height.to_be_bytes());
        data
    }

    /// 640 by 480, after the given segments.
    fn jpeg(before: &[u8]) -> Vec<u8> {
        let mut data = b"\xff\xd8".to_vec();
        data.extend(before);
        data.extend(
            b"\xff\xc4\x00\x03\x00\xff\xff\xc2\x00\x0b\x08\x01\xe0\x02\x80\x01\x01\x11\x00",
        );
        data
    }

    fn webp(kind: &[u8; 4], body: &[u8]) -> Vec<u8> {
        [b"RIFF\0\0\0\0WEBP", &kind[..], b"\0\0\0\0", body].concat()
    }

    const EXIF_BIG: &[u8] = b"\xff\xe1\x00\x22Exif\0\0MM\0\x2a\0\0\0\x08\0\x01\x01\x12\0\x03\0\0\0\x01\0\x06\0\0\0\0\0\0";
    const EXIF_LITTLE: &[u8] = b"\xff\xe1\x00\x22Exif\0\0II\x2a\0\x08\0\0\0\x01\0\x12\x01\x03\0\x01\0\0\0\x03\0\0\0\0\0\0\0";

    fn samples() -> Vec<(Vec<u8>, Size)> {
        vec![
            (png(300, 70_000), ("image/png", 300, 70_000)),
            (jpeg(b""), ("image/jpeg", 640, 480)),
            (jpeg(b"\xff\xe0\x00\x04ab"), ("image/jpeg", 640, 480)),
            // Turned by a quarter, and by a half.
            (jpeg(EXIF_BIG), ("image/jpeg", 480, 640)),
            (jpeg(EXIF_LITTLE), ("image/jpeg", 640, 480)),
            (b"GIF89a\x2c\x01\x02\x00".to_vec(), ("image/gif", 300, 2)),
            (
                webp(b"VP8 ", b"\0\0\0\x9d\x01\x2a\x2c\x41\x02\x00"),
                ("image/webp", 300, 2),
            ),
            (
                webp(b"VP8L", b"\x2f\x2b\x41\x00\x00"),
                ("image/webp", 300, 2),
            ),
            (
                webp(b"VP8X", b"\0\0\0\0\x2b\x01\x00\x01\x00\x00"),
                ("image/webp", 300, 2),
            ),
        ]
    }

    #[test]
    fn sizes_are_read_from_every_format() {
        for (data, expected) in samples() {
            assert_eq!(size(&data), Some(expected));
        }
    }

    #[test]
    fn cut_off_and_damaged_pictures_are_refused_without_a_panic() {
        for (data, _) in samples() {
            // The last bytes of the JPEG lie behind its size.
            for end in 0..data.len() - 4 {
                assert_eq!(size(&data[..end]), None);
            }
            for at in 0..data.len() {
                for value in [0, 0x7f, 0xff] {
                    let mut damaged = data.clone();
                    damaged[at] = value;
                    let _ = size(&damaged);
                }
            }
        }
        assert_eq!(size(&jpeg(b"\xff\xda\x00\x02")), None);
        assert_eq!(size(&jpeg(b"\xff\xe0\x00\x00")), None);
        assert_eq!(size(&png(0, 5)), None);
    }

    #[test]
    fn other_files_are_refused() {
        for data in [
            &b""[..],
            b"<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"5\" height=\"5\"/>",
            b"<?xml version=\"1.0\"?><svg/>",
            b"%PDF-1.7 and more than enough bytes to read a size from",
            b"BM and more than enough bytes to read a size from",
            b"\0\0\0\x18ftypheic and more than enough bytes",
        ] {
            assert_eq!(size(data), None);
        }
    }

    #[test]
    fn absurd_sizes_are_not_reasonable() {
        let reasonable = |w, h| Picture::read(&png(w, h)).unwrap().is_reasonable();
        // A 48 megapixel photo and a very long screenshot.
        assert!(reasonable(8064, 6048) && reasonable(1290, 20_000));
        assert!(!reasonable(20_001, 1) && !reasonable(1, 20_001));
        assert!(!reasonable(10_000, 5_001) && !reasonable(u32::MAX, u32::MAX));
    }
}
