//! `StringFromGUID2` in Wine's `dlls/combase/combase.c`.

use crate::Guid;

/// `CHARS_IN_GUID`: the braced 36-digit form and its 2 braces and 4 hyphens, plus
/// the terminator.
pub const CHARS_IN_GUID: usize = 39;

/// `StringFromGUID2`: the braced, upper-case form of `guid`, with its terminator,
/// which is always `CHARS_IN_GUID` units. `None` when `guid` is null or when the
/// caller's buffer `cmax` is shorter than that. Wine returns 0 in both cases, and
/// a negative `cmax` is refused as well, so it cannot wrap into a large size.
pub fn string_from_guid2(guid: Option<&Guid>, cmax: i32) -> Option<Vec<u16>> {
    let guid = guid?;
    if usize::try_from(cmax).map_or(true, |cmax| cmax < CHARS_IN_GUID) {
        return None;
    }
    let text = format!(
        "{{{:08X}-{:04X}-{:04X}-{:02X}{:02X}-{:02X}{:02X}{:02X}{:02X}{:02X}{:02X}}}",
        guid.data1,
        guid.data2,
        guid.data3,
        guid.data4[0],
        guid.data4[1],
        guid.data4[2],
        guid.data4[3],
        guid.data4[4],
        guid.data4[5],
        guid.data4[6],
        guid.data4[7],
    );
    let mut units: Vec<u16> = text.encode_utf16().collect();
    units.push(0);
    Some(units)
}
