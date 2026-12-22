//! Text files as Excel and Notepad save them (EC-2.07): UTF-8 with or
//! without a BOM, UTF-16 ("Unicode text"), or the Windows ANSI code page;
//! and the CSV separator Excel used (`,` `;` tab or `|`).

use std::borrow::Cow;

/// Decode a text file. Never fails. The second value is true when a UTF-8
/// file had a few bad bytes that now show as U+FFFD (P2-6): one stray byte
/// must not turn every accented or Tamil title into mojibake. Bytes that are
/// not UTF-8 at all are read as Windows-1252, which maps every byte.
pub(crate) fn text(bytes: &[u8]) -> (Cow<'_, str>, bool) {
    use encoding_rs::{UTF_16BE, UTF_16LE, WINDOWS_1252};
    if let Some(rest) = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF][..]) {
        let s = String::from_utf8_lossy(rest);
        let lossy = matches!(s, Cow::Owned(_));
        return (s, lossy);
    }
    if let Some(rest) = bytes.strip_prefix(&[0xFF, 0xFE][..]) {
        return (
            Cow::Owned(UTF_16LE.decode_without_bom_handling(rest).0.into_owned()),
            false,
        );
    }
    if let Some(rest) = bytes.strip_prefix(&[0xFE, 0xFF][..]) {
        return (
            Cow::Owned(UTF_16BE.decode_without_bom_handling(rest).0.into_owned()),
            false,
        );
    }
    // UTF-16 without a BOM: ASCII text has a zero in every other byte.
    if bytes.len() >= 4 && bytes.len().is_multiple_of(2) {
        let a = &bytes[..4];
        if a[1] == 0 && a[3] == 0 && a[0] != 0 && a[2] != 0 {
            return (
                Cow::Owned(UTF_16LE.decode_without_bom_handling(bytes).0.into_owned()),
                false,
            );
        }
        if a[0] == 0 && a[2] == 0 && a[1] != 0 && a[3] != 0 {
            return (
                Cow::Owned(UTF_16BE.decode_without_bom_handling(bytes).0.into_owned()),
                false,
            );
        }
    }
    if let Ok(s) = std::str::from_utf8(bytes) {
        return (Cow::Borrowed(s), false);
    }
    // Mostly UTF-8 (more valid multi-byte characters than bad bytes)?
    let (mut good, mut bad) = (0usize, 0usize);
    for chunk in bytes.utf8_chunks() {
        good += chunk.valid().chars().filter(|c| !c.is_ascii()).count();
        bad += chunk.invalid().len();
    }
    if good > 0 && good >= bad {
        (Cow::Owned(String::from_utf8_lossy(bytes).into_owned()), true)
    } else {
        (
            Cow::Owned(WINDOWS_1252.decode_without_bom_handling(bytes).0.into_owned()),
            false,
        )
    }
}

/// The separator of a CSV file, from its header line: the most frequent of
/// `,` `;` tab `|` outside quotes (`,` on a tie or when none is found).
/// Excel's `sep=;` first line is honoured; the second value says to skip it.
pub(crate) fn delimiter(text: &str) -> (u8, bool) {
    let first = text.lines().next().unwrap_or("");
    if let Some(rest) = first.trim().strip_prefix("sep=") {
        if let [b] = rest.as_bytes() {
            return (*b, true);
        }
    }
    let mut counts = [0usize; 4];
    let mut quoted = false;
    for c in first.chars() {
        match c {
            '"' => quoted = !quoted,
            ',' if !quoted => counts[0] += 1,
            ';' if !quoted => counts[1] += 1,
            '\t' if !quoted => counts[2] += 1,
            '|' if !quoted => counts[3] += 1,
            _ => {}
        }
    }
    let seps = *b",;\t|";
    let mut best = 0;
    for i in 1..4 {
        if counts[i] > counts[best] {
            best = i;
        }
    }
    (seps[best], false)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn utf16le(s: &str, bom: bool) -> Vec<u8> {
        let mut v = if bom { vec![0xFF, 0xFE] } else { Vec::new() };
        v.extend(s.encode_utf16().flat_map(u16::to_le_bytes));
        v
    }

    fn t(b: &[u8]) -> String {
        text(b).0.into_owned()
    }

    #[test]
    fn encodings_ec_2_07() {
        assert_eq!(t(b"\xEF\xBB\xBFCaf\xC3\xA9"), "Café");
        assert_eq!(t(b"Caf\xC3\xA9"), "Café");
        assert_eq!(t(b"Caf\xE9 \x80"), "Café €", "Windows-1252 fallback");
        assert_eq!(t(&utf16le("Title,Café", true)), "Title,Café");
        assert_eq!(t(&utf16le("Title,Café", false)), "Title,Café");
        let mut be = vec![0xFE, 0xFF];
        be.extend("Ünïcode".encode_utf16().flat_map(u16::to_be_bytes));
        assert_eq!(t(&be), "Ünïcode");
        assert!(
            matches!(text(b"plain"), (Cow::Borrowed(_), false)),
            "UTF-8 is not copied"
        );
    }

    /// ★ P2-6: one bad byte in a UTF-8 file keeps the rest as written.
    #[test]
    fn one_bad_byte_does_not_garble_utf8() {
        let mut b = "உள் Café, ".as_bytes().to_vec();
        b.push(0xFF);
        b.extend("é".as_bytes());
        let (s, lossy) = text(&b);
        assert_eq!(s, "உள் Café, \u{FFFD}é");
        assert!(lossy);
        // Plain ANSI with no valid multi-byte character is still Windows-1252.
        assert!(!text(b"Caf\xE9").1);
    }

    #[test]
    fn separator_from_the_header_line() {
        assert_eq!(delimiter("Case ID,Title,Step\n"), (b',', false));
        assert_eq!(delimiter("Case ID;Title;Step\nA;b,c;d"), (b';', false));
        assert_eq!(delimiter("Case ID\tTitle\tStep"), (b'\t', false));
        assert_eq!(delimiter("Case ID|Title|Step"), (b'|', false));
        assert_eq!(delimiter("\"Title; long\",Step"), (b',', false), "quoted ; ignored");
        assert_eq!(delimiter("sep=;\nTitle;Step"), (b';', true));
        assert_eq!(delimiter("Title"), (b',', false));
    }
}
