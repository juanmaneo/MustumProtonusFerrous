//! C-locale character classification from Wine's `dlls/msvcrt/ctype.c`.
//!
//! Wine classifies through `_isctype`, whose table covers `-1..=255` where
//! `-1` is EOF. The C locale defines classes only for ASCII, so EOF and bytes
//! above 127 belong to no class. `toupper` and `tolower` map only ASCII.

/// Ctype bit returned for uppercase ASCII letters by [`isctype`].
pub const CTYPE_UPPER: i32 = 0x01;
/// Ctype bit returned for lowercase ASCII letters by [`isctype`].
pub const CTYPE_LOWER: i32 = 0x02;
/// Ctype bit returned for ASCII decimal digits by [`isctype`].
pub const CTYPE_DIGIT: i32 = 0x04;
/// Ctype bit returned for ASCII whitespace by [`isctype`].
pub const CTYPE_SPACE: i32 = 0x08;
/// Ctype bit returned for ASCII punctuation by [`isctype`].
pub const CTYPE_PUNCT: i32 = 0x10;
/// Ctype bit returned for ASCII control characters by [`isctype`].
pub const CTYPE_CONTROL: i32 = 0x20;
/// Ctype bit returned for the space character by [`isctype`].
pub const CTYPE_BLANK: i32 = 0x40;
/// Ctype bit returned for ASCII hexadecimal digits by [`isctype`].
pub const CTYPE_HEX: i32 = 0x80;
/// Combined uppercase and lowercase letter bits.
pub const CTYPE_ALPHA: i32 = CTYPE_UPPER | CTYPE_LOWER;

fn ascii_byte(c: i32) -> Option<u8> {
    u8::try_from(c).ok()
}

/// Returns the ctype class bits for `c` selected by `mask`, like Wine's `_isctype`.
///
/// Only the ASCII C locale is modeled. The result is zero for EOF, values outside
/// the byte range, and bytes above ASCII. A character can match multiple bits,
/// such as an ASCII hexadecimal letter matching both its case and [`CTYPE_HEX`].
pub fn isctype(c: i32, mask: i32) -> i32 {
    let Some(byte) = ascii_byte(c) else {
        return 0;
    };

    let mut classes = 0;
    if byte.is_ascii_uppercase() {
        classes |= CTYPE_UPPER;
    }
    if byte.is_ascii_lowercase() {
        classes |= CTYPE_LOWER;
    }
    if byte.is_ascii_digit() {
        classes |= CTYPE_DIGIT;
    }
    if isspace(c) {
        classes |= CTYPE_SPACE;
    }
    if byte.is_ascii_punctuation() {
        classes |= CTYPE_PUNCT;
    }
    if byte.is_ascii_control() {
        classes |= CTYPE_CONTROL;
    }
    if byte == b' ' {
        classes |= CTYPE_BLANK;
    }
    if byte.is_ascii_hexdigit() {
        classes |= CTYPE_HEX;
    }
    classes & mask
}

pub fn isalpha(c: i32) -> bool {
    ascii_byte(c).is_some_and(|b| b.is_ascii_alphabetic())
}

pub fn isdigit(c: i32) -> bool {
    ascii_byte(c).is_some_and(|b| b.is_ascii_digit())
}

pub fn isalnum(c: i32) -> bool {
    ascii_byte(c).is_some_and(|b| b.is_ascii_alphanumeric())
}

pub fn isupper(c: i32) -> bool {
    ascii_byte(c).is_some_and(|b| b.is_ascii_uppercase())
}

pub fn islower(c: i32) -> bool {
    ascii_byte(c).is_some_and(|b| b.is_ascii_lowercase())
}

pub fn isxdigit(c: i32) -> bool {
    ascii_byte(c).is_some_and(|b| b.is_ascii_hexdigit())
}

/// `isspace` includes vertical tab, which Rust's `is_ascii_whitespace` omits.
pub fn isspace(c: i32) -> bool {
    ascii_byte(c).is_some_and(|b| matches!(b, b' ' | b'\t'..=b'\r'))
}

pub fn iscntrl(c: i32) -> bool {
    ascii_byte(c).is_some_and(|b| b.is_ascii_control())
}

pub fn isgraph(c: i32) -> bool {
    ascii_byte(c).is_some_and(|b| b.is_ascii_graphic())
}

pub fn isprint(c: i32) -> bool {
    ascii_byte(c).is_some_and(|b| b == b' ' || b.is_ascii_graphic())
}

pub fn ispunct(c: i32) -> bool {
    ascii_byte(c).is_some_and(|b| b.is_ascii_punctuation())
}

/// Maps ASCII lowercase to uppercase; every other value is returned unchanged.
pub fn toupper(c: i32) -> i32 {
    ascii_byte(c).map_or(c, |b| i32::from(b.to_ascii_uppercase()))
}

/// Maps ASCII uppercase to lowercase; every other value is returned unchanged.
pub fn tolower(c: i32) -> i32 {
    ascii_byte(c).map_or(c, |b| i32::from(b.to_ascii_lowercase()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn letters_digits_and_alnum() {
        assert!(isalpha(i32::from(b'a')) && isalpha(i32::from(b'Z')));
        assert!(!isalpha(i32::from(b'5')) && !isalpha(-1) && !isalpha(0xe9));
        assert!(isdigit(i32::from(b'0')) && isdigit(i32::from(b'9')));
        assert!(!isdigit(i32::from(b'a')));
        assert!(isalnum(i32::from(b'q')) && isalnum(i32::from(b'7')));
        assert!(!isalnum(i32::from(b'_')));
        assert!(isupper(i32::from(b'A')) && !isupper(i32::from(b'a')));
        assert!(islower(i32::from(b'a')) && !islower(i32::from(b'A')));
        assert!(isxdigit(i32::from(b'F')) && isxdigit(i32::from(b'9')));
        assert!(!isxdigit(i32::from(b'g')));
    }

    #[test]
    fn isctype_returns_selected_wine_ascii_class_bits() {
        assert_eq!(
            isctype(i32::from(b'A'), CTYPE_UPPER | CTYPE_HEX),
            CTYPE_UPPER | CTYPE_HEX
        );
        assert_eq!(
            isctype(i32::from(b'G'), CTYPE_UPPER | CTYPE_HEX),
            CTYPE_UPPER
        );
        assert_eq!(
            isctype(i32::from(b'g'), CTYPE_ALPHA | CTYPE_DIGIT),
            CTYPE_LOWER
        );
        assert_eq!(
            isctype(i32::from(b'7'), CTYPE_ALPHA | CTYPE_DIGIT | CTYPE_HEX),
            CTYPE_DIGIT | CTYPE_HEX
        );
        assert_eq!(
            isctype(i32::from(b' '), CTYPE_SPACE | CTYPE_BLANK | CTYPE_PUNCT),
            CTYPE_SPACE | CTYPE_BLANK
        );
        assert_eq!(
            isctype(i32::from(b'\t'), CTYPE_SPACE | CTYPE_CONTROL | CTYPE_BLANK),
            CTYPE_SPACE | CTYPE_CONTROL
        );
        assert_eq!(
            isctype(i32::from(b'!'), CTYPE_ALPHA | CTYPE_DIGIT | CTYPE_PUNCT),
            CTYPE_PUNCT
        );
        assert_eq!(isctype(0, CTYPE_CONTROL | CTYPE_SPACE), CTYPE_CONTROL);
        assert_eq!(isctype(0x7f, CTYPE_CONTROL), CTYPE_CONTROL);
        assert_eq!(isctype(-1, CTYPE_UPPER | CTYPE_CONTROL), 0);
        assert_eq!(isctype(0x80, CTYPE_UPPER | CTYPE_CONTROL), 0);
        assert_eq!(isctype(256, CTYPE_UPPER | CTYPE_CONTROL), 0);
        assert_eq!(isctype(i32::from(b'A'), 0), 0);
    }

    #[test]
    fn space_includes_vertical_tab() {
        for b in [b' ', b'\t', b'\n', 0x0b, 0x0c, b'\r'] {
            assert!(isspace(i32::from(b)));
        }
        assert!(!isspace(i32::from(b'a')) && !isspace(0x85) && !isspace(-1));
    }

    #[test]
    fn control_graph_print_punct() {
        assert!(iscntrl(0) && iscntrl(0x1f) && iscntrl(0x7f));
        assert!(!iscntrl(i32::from(b' ')));
        assert!(isgraph(i32::from(b'!')) && !isgraph(i32::from(b' ')));
        assert!(isprint(i32::from(b' ')) && !isprint(0x1f));
        assert!(ispunct(i32::from(b'!')) && !ispunct(i32::from(b'a')));
        assert!(!ispunct(i32::from(b' ')));
    }

    #[test]
    fn eof_and_high_bytes_are_unclassified() {
        assert!(!isalpha(-1) && !isdigit(-1) && !isspace(-1));
        assert!(!isalnum(256) && !isprint(0x80));
    }

    #[test]
    fn case_mapping_is_ascii_only() {
        assert_eq!(toupper(i32::from(b'a')), i32::from(b'A'));
        assert_eq!(toupper(i32::from(b'A')), i32::from(b'A'));
        assert_eq!(toupper(0xe9), 0xe9);
        assert_eq!(toupper(-1), -1);
        assert_eq!(tolower(i32::from(b'Z')), i32::from(b'z'));
        assert_eq!(tolower(i32::from(b'1')), i32::from(b'1'));
        assert_eq!(tolower(0xc9), 0xc9);
    }
}
