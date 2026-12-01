//! `ME_IsWSpace` (editor.h), `ME_WordBreakProc` and `ME_GetOptimalBuffer` (string.c).

pub const WB_LEFT: i32 = 0;
pub const WB_RIGHT: i32 = 1;
pub const WB_ISDELIMITER: i32 = 2;
pub const WB_MOVEWORDLEFT: i32 = 4;
pub const WB_MOVEWORDRIGHT: i32 = 5;

/// `ME_IsWSpace`: control characters and space, but not NUL or Unicode spaces.
pub const fn is_wspace(ch: u16) -> bool {
    ch > 0 && ch <= b' ' as u16
}

/// `ME_WordBreakProc` over `text[..len]`. Unknown codes return 0, and an out-of-range
/// `start` for `WB_ISDELIMITER` returns 0 rather than reading past the buffer.
pub fn word_break(text: &[u16], start: usize, len: usize, code: i32) -> usize {
    let len = len.min(text.len());
    let mut start = start;
    match code {
        WB_ISDELIMITER => usize::from(text.get(start).is_some_and(|&c| is_wspace(c))),
        WB_LEFT | WB_MOVEWORDLEFT => {
            start = start.min(len);
            while start > 0 && is_wspace(text[start - 1]) {
                start -= 1;
            }
            while start > 0 && !is_wspace(text[start - 1]) {
                start -= 1;
            }
            start
        }
        WB_RIGHT | WB_MOVEWORDRIGHT => {
            while start < len && !is_wspace(text[start]) {
                start += 1;
            }
            while start < len && is_wspace(text[start]) {
                start += 1;
            }
            start
        }
        _ => 0,
    }
}

/// `ME_GetOptimalBuffer`'s numeric result: `(2 * len + 128) & ~63`.
/// Returns None on arithmetic overflow rather than wrapping an allocation size.
pub fn optimal_buffer(len: usize) -> Option<usize> {
    len.checked_mul(2)?.checked_add(128).map(|size| size & !63)
}
