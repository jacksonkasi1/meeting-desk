//! Plain text in UTF-8 or UTF-16.

pub(super) fn text(data: &[u8]) -> Option<String> {
    let units = |order: fn([u8; 2]) -> u16, data: &[u8]| {
        let units: Vec<u16> = data.as_chunks().0.iter().map(|c| order(*c)).collect();
        String::from_utf16(&units).ok()
    };
    let text = match data {
        [0xff, 0xfe, rest @ ..] => units(u16::from_le_bytes, rest),
        [0xfe, 0xff, rest @ ..] => units(u16::from_be_bytes, rest),
        [0xef, 0xbb, 0xbf, rest @ ..] => String::from_utf8(rest.to_vec()).ok(),
        // Without a mark, every other byte of most texts is zero.
        [_, 0, ..] => units(u16::from_le_bytes, data),
        [0, _, ..] => units(u16::from_be_bytes, data),
        _ => String::from_utf8(data.to_vec()).ok(),
    }?;
    // Something else with a wrong name.
    (!text.contains('\0')).then_some(text)
}
