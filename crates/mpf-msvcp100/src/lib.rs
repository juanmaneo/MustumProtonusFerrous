//! Bounded, source-grounded ports for Wine's `msvcp100` exports.
//!
//! `msvcp100/Makefile.in` selects the shared `../msvcp90` implementations. This
//! crate includes the exact C-locale `wctype` name-to-mask lookup from
//! `msvcp90/misc.c`, and a safe byte-oriented model of the `_Yarn<char>`
//! constructor, assignment, copy, `c_str`, `empty`, and tidy operations from
//! `msvcp90/string.c`. These exports are present in `msvcp100/msvcp100.spec`.
//!
//! The `_Yarn` model owns its allocation and represents a nullable C string as
//! `Option<Vec<u8>>`; stored strings include their trailing NUL. Its methods
//! accept byte slices and stop at the first NUL, avoiding unsafe pointers while
//! preserving the source's observable string contents and null/empty
//! distinction. Pointer identity and allocation behavior are not modeled.
//!
//! All other exports in the large spec are intentionally skipped, including
//! locale, stream, container, threading, time, and wide-character routines.
//! This crate does not claim to implement the full DLL ABI or its architecture-
//! specific calling conventions.

/// Returns the MSVCP100 class mask for a recognized C-locale property name.
///
/// Matching is byte-exact and case-sensitive. As in Wine's `wctype`, matching
/// stops at the first NUL byte and an unknown name returns zero.
pub fn wctype(property: &[u8]) -> u16 {
    let end = property
        .iter()
        .position(|&byte| byte == 0)
        .unwrap_or(property.len());

    match &property[..end] {
        b"alnum" => 0x107,
        b"alpha" => 0x103,
        b"cntrl" => 0x020,
        b"digit" => 0x004,
        b"graph" => 0x117,
        b"lower" => 0x002,
        b"print" => 0x157,
        b"punct" => 0x010,
        b"space" => 0x008,
        b"upper" => 0x001,
        b"xdigit" => 0x080,
        _ => 0,
    }
}

/// Safe byte-oriented model of Wine's `_Yarn<char>` object.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct YarnChar {
    storage: Option<Vec<u8>>,
}

impl YarnChar {
    /// Constructs a null/empty `_Yarn<char>` object.
    pub fn new() -> Self {
        Self::default()
    }

    /// Constructs an object from a nullable NUL-terminated byte string.
    pub fn from_c_str(value: Option<&[u8]>) -> Self {
        let mut result = Self::new();
        result.assign_c_str(value);
        result
    }

    /// Replaces the stored string from a nullable NUL-terminated byte string.
    ///
    /// `None` represents a null pointer. `Some(&[])` represents a pointer to an
    /// empty string and therefore remains distinct from the null state, matching
    /// Wine's `_Yarn_char_empty` implementation.
    pub fn assign_c_str(&mut self, value: Option<&[u8]>) {
        self.storage = value.map(|bytes| {
            let end = bytes
                .iter()
                .position(|&byte| byte == 0)
                .unwrap_or(bytes.len());
            let mut stored = bytes[..end].to_vec();
            stored.push(0);
            stored
        });
    }

    /// Copies the source object's nullable string state into this object.
    pub fn copy_from(&mut self, source: &Self) {
        self.storage.clone_from(&source.storage);
    }

    /// Returns the stored C string including its terminating NUL byte.
    ///
    /// A null object returns a one-byte NUL string, corresponding to the
    /// `null_str` member returned by Wine's `_Yarn_char_c_str`.
    pub fn c_str(&self) -> &[u8] {
        match &self.storage {
            Some(value) => value,
            None => b"\0",
        }
    }

    /// Returns whether the object's string pointer is null.
    ///
    /// This intentionally tests nullness, not string length: a non-null empty
    /// C string is not considered empty by Wine's `_Yarn_char_empty`.
    pub fn is_empty(&self) -> bool {
        self.storage.is_none()
    }

    /// Releases the stored string and restores the null state.
    pub fn tidy(&mut self) {
        self.storage = None;
    }
}

#[cfg(test)]
mod tests {
    use super::{wctype, YarnChar};

    #[test]
    fn wctype_recognizes_every_exported_c_locale_name() {
        let cases: &[(&[u8], u16)] = &[
            (b"alnum", 0x107),
            (b"alpha", 0x103),
            (b"cntrl", 0x020),
            (b"digit", 0x004),
            (b"graph", 0x117),
            (b"lower", 0x002),
            (b"print", 0x157),
            (b"punct", 0x010),
            (b"space", 0x008),
            (b"upper", 0x001),
            (b"xdigit", 0x080),
        ];
        for &(name, mask) in cases {
            assert_eq!(wctype(name), mask);
        }
    }

    #[test]
    fn wctype_uses_exact_c_string_matching() {
        assert_eq!(wctype(b"alpha\0ignored"), 0x103);
        assert_eq!(wctype(b"\0alpha"), 0);
        assert_eq!(wctype(b""), 0);
        assert_eq!(wctype(b"alp"), 0);
        assert_eq!(wctype(b" alpha"), 0);
        assert_eq!(wctype(b"ALPHA"), 0);
        assert_eq!(wctype(&[0xff, b'a', b'l', b'p', b'h', b'a']), 0);
        assert_eq!(wctype(b"print\n"), 0);
    }

    #[test]
    fn yarn_constructor_and_c_str_preserve_null_and_terminated_values() {
        let null = YarnChar::new();
        assert!(null.is_empty());
        assert_eq!(null.c_str(), b"\0");

        let value = YarnChar::from_c_str(Some(b"wine"));
        assert!(!value.is_empty());
        assert_eq!(value.c_str(), b"wine\0");

        let empty_string = YarnChar::from_c_str(Some(b""));
        assert!(!empty_string.is_empty());
        assert_eq!(empty_string.c_str(), b"\0");
    }

    #[test]
    fn yarn_assignment_handles_null_and_c_string_termination() {
        let mut value = YarnChar::from_c_str(Some(b"old"));
        value.assign_c_str(Some(b"new\0ignored"));
        assert!(!value.is_empty());
        assert_eq!(value.c_str(), b"new\0");

        value.assign_c_str(None);
        assert!(value.is_empty());
        assert_eq!(value.c_str(), b"\0");

        value.assign_c_str(Some(b""));
        assert!(!value.is_empty());
        assert_eq!(value.c_str(), b"\0");
    }

    #[test]
    fn yarn_copy_and_tidy_cover_both_null_states() {
        let source = YarnChar::from_c_str(Some(b"copy"));
        let mut destination = YarnChar::new();
        destination.copy_from(&source);
        assert_eq!(destination.c_str(), b"copy\0");
        assert!(!destination.is_empty());

        let null_source = YarnChar::new();
        destination.copy_from(&null_source);
        assert!(destination.is_empty());
        assert_eq!(destination.c_str(), b"\0");

        destination.assign_c_str(Some(b"tidy"));
        destination.tidy();
        assert!(destination.is_empty());
        assert_eq!(destination.c_str(), b"\0");
        destination.tidy();
        assert!(destination.is_empty());
    }
}
