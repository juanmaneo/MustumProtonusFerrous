//! UTF-16 string mutation helpers ported from Wine's `dlls/riched20/string.c`.

/// Inserts UTF-16 code units at `offset`, matching the content mutation in
/// Wine's `ME_InsertString`.
///
/// The offset is measured in code units and may point just past the end. On an
/// invalid offset or allocation failure, returns `false` without changing
/// `text`. UTF-16 code units are treated as data, so embedded NULs and
/// unpaired surrogates are preserved.
pub fn insert(text: &mut Vec<u16>, offset: usize, insertion: &[u16]) -> bool {
    if offset > text.len() {
        return false;
    }

    let old_len = text.len();
    let Some(new_len) = old_len.checked_add(insertion.len()) else {
        return false;
    };

    if text.try_reserve(insertion.len()).is_err() {
        return false;
    }

    text.resize(new_len, 0);
    text.copy_within(offset..old_len, offset + insertion.len());
    text[offset..offset + insertion.len()].copy_from_slice(insertion);
    true
}
