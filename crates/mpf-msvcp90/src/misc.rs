//! C-locale transformations from Wine's `locale.c`.

/// Case-sensitive `wctrans` property lookup, terminated by the first NUL.
pub fn wctrans(property: &[u8]) -> u16 {
    let end = property
        .iter()
        .position(|&c| c == 0)
        .unwrap_or(property.len());
    match &property[..end] {
        b"tolower" => 2,
        b"toupper" => 1,
        _ => 0,
    }
}

/// C-locale `towctrans`: category 1 uppercases, *every* other value lowercases.
/// Non-ASCII code units (including surrogates and WEOF) are left unchanged.
pub fn towctrans(c: u16, category: u16) -> u16 {
    if category == 1 {
        if (b'a' as u16..=b'z' as u16).contains(&c) {
            c - 32
        } else {
            c
        }
    } else if (b'A' as u16..=b'Z' as u16).contains(&c) {
        c + 32
    } else {
        c
    }
}

/// `_Strxfrm` for `_Collvec { handle: 0, page: 0 }` only.
/// Source bounds, not NUL, determine length. A short destination is untouched.
pub fn strxfrm(dest: &mut [u8], source: &[u8]) -> usize {
    transform(dest, source)
}
/// `_Wcsxfrm` for `_Collvec { handle: 0 }` only.
pub fn wcsxfrm(dest: &mut [u16], source: &[u16]) -> usize {
    transform(dest, source)
}
fn transform<T: Copy>(dest: &mut [T], source: &[T]) -> usize {
    if source.len() <= dest.len() {
        dest[..source.len()].copy_from_slice(source);
    }
    source.len()
}
