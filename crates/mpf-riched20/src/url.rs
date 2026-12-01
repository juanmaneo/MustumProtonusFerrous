//! Automatic URL detection from Wine `editor.c`: `isurlneutral`, `ME_FindNextURLCandidate`
//! and `ME_IsCandidateAnURL`, over a flat UTF-16 buffer instead of the run list.

/// Wine's `iswspace` (`tools/make_unicode`): Unicode `Zs`/`Zl`/`Zp` plus 0x09..=0x0D and 0x85.
pub const fn is_unicode_space(c: u16) -> bool {
    matches!(c, 0x09..=0x0D | 0x20 | 0x85 | 0xA0 | 0x1680 | 0x2000..=0x200A | 0x2028 | 0x2029 | 0x202F | 0x205F | 0x3000)
}

/// `isurlneutral`: punctuation that ends a URL only when followed by white space.
pub fn is_url_neutral(c: u16) -> bool {
    u8::try_from(c).is_ok_and(|c| b"!\"'(),-.:;<>?[]{}".contains(&c))
}

const PREFIXES: [&str; 12] = [
    "prospero:",
    "telnet:",
    "gopher:",
    "mailto:",
    "https:",
    "file:",
    "news:",
    "wais:",
    "nntp:",
    "http:",
    "www.",
    "ftp:",
];

/// `ME_IsCandidateAnURL`: case-sensitive prefix test over the first `len` units.
pub fn is_candidate_url(text: &[u16], len: usize) -> bool {
    let len = len.min(text.len());
    PREFIXES.iter().any(|prefix| {
        len >= prefix.len() && prefix.bytes().zip(text).all(|(p, &c)| u16::from(p) == c)
    })
}

/// `ME_FindNextURLCandidate` with `text` as the single run to scan: the `[min, max)` span of
/// the next possible URL, or `None` when no candidate starts in it.
pub fn find_next_url_candidate(text: &[u16]) -> Option<(usize, usize)> {
    let end = text.len();
    let mut pos = 0;
    let mut quoted = false;
    let mut min = None;
    while min.is_none() && pos < end {
        let c = text[pos];
        if !is_unicode_space(c) && !is_url_neutral(c) {
            min = Some(pos);
        } else {
            quoted = c == u16::from(b'<');
        }
        pos += 1;
    }
    let min = min?;
    let mut neutral_end = None;
    let mut space_end = None;
    while pos < end {
        let c = text[pos];
        if is_unicode_space(c) {
            if !(quoted && c != u16::from(b'\r')) {
                break;
            }
            if space_end.is_none() {
                space_end = Some(neutral_end.unwrap_or(pos));
            }
        } else if is_url_neutral(c) {
            if quoted && c == u16::from(b'>') {
                neutral_end = None;
                space_end = None;
                break;
            }
            if neutral_end.is_none() {
                neutral_end = Some(pos);
            }
        } else {
            neutral_end = None;
        }
        pos += 1;
    }
    Some((min, space_end.or(neutral_end).unwrap_or(pos)))
}
