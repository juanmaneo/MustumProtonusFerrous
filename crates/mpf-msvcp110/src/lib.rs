//! Source-grounded subset of Wine's `dlls/msvcp110`.
//!
//! `msvcp110/Makefile.in` selects the shared `../msvcp90/string.c` implementation.
//! This crate ports the `_Yarn<char>` constructor, copy/assignment, `_Tidy`,
//! `_C_str`/`c_str`, and `_Empty`/`empty` behavior, plus the exported
//! `_Yarn<wchar_t>` default constructor, C-string assignment, `_Tidy`,
//! `_C_str`, and `_Empty` behavior. The `msvcp90/tests/string.c` tests exercise
//! `basic_string`, not Yarn directly. These are portable value models, not DLL
//! ABI shims: native pointer identity, allocation failures, and calling
//! conventions are intentionally outside the model.

/// A safe model of Wine's `_Yarn<char>` nullable string buffer.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct YarnChar {
    storage: Option<Vec<u8>>,
}

impl YarnChar {
    /// Constructs the default null-string state.
    pub fn new() -> Self {
        Self::default()
    }

    /// Constructs from a nullable NUL-terminated byte string.
    pub fn from_c_str(value: Option<&[u8]>) -> Self {
        let mut result = Self::new();
        result.assign_c_str(value);
        result
    }

    /// Replaces the value while preserving null versus non-null empty strings.
    pub fn assign_c_str(&mut self, value: Option<&[u8]>) {
        self.storage = value.map(|bytes| {
            let end = bytes
                .iter()
                .position(|&byte| byte == 0)
                .unwrap_or(bytes.len());
            let mut value = bytes[..end].to_vec();
            value.push(0);
            value
        });
    }

    /// Copies the nullable string state from another Yarn value.
    pub fn copy_from(&mut self, source: &Self) {
        self.storage.clone_from(&source.storage);
    }

    /// Returns a NUL-terminated view; a null object uses the source's static empty string.
    pub fn c_str(&self) -> &[u8] {
        match &self.storage {
            Some(value) => value,
            None => b"\0",
        }
    }

    /// True only when the stored pointer is null, as `_Yarn_char_empty` tests it.
    pub fn is_empty(&self) -> bool {
        self.storage.is_none()
    }

    /// Releases the owned string and restores the null state.
    pub fn tidy(&mut self) {
        self.storage = None;
    }
}

/// A portable model of Wine's exported `_Yarn<wchar_t>` subset.
///
/// UTF-16 code units are used because Windows `wchar_t` strings use 16-bit
/// units. This models null-terminated content, not native pointer identity or
/// allocation behavior.
#[derive(Debug, Default, Eq, PartialEq)]
pub struct YarnWchar {
    storage: Option<Vec<u16>>,
}

impl YarnWchar {
    /// Constructs the default null-string state.
    pub fn new() -> Self {
        Self::default()
    }

    /// Constructs from a nullable NUL-terminated UTF-16 string.
    pub fn from_c_str(value: Option<&[u16]>) -> Self {
        let mut result = Self::new();
        result.assign_c_str(value);
        result
    }

    /// Replaces the value while preserving null versus non-null empty strings.
    pub fn assign_c_str(&mut self, value: Option<&[u16]>) {
        self.storage = value.map(|units| {
            let end = units
                .iter()
                .position(|&unit| unit == 0)
                .unwrap_or(units.len());
            let mut value = units[..end].to_vec();
            value.push(0);
            value
        });
    }

    /// Returns a NUL-terminated view; a null object uses its embedded NUL.
    pub fn c_str(&self) -> &[u16] {
        match &self.storage {
            Some(value) => value,
            None => &[0],
        }
    }

    /// True only when the stored pointer is null, as `_Yarn_wchar__Empty` tests it.
    pub fn is_empty(&self) -> bool {
        self.storage.is_none()
    }

    /// Releases the owned string and restores the null state.
    pub fn tidy(&mut self) {
        self.storage = None;
    }
}

#[cfg(test)]
mod tests {
    use super::YarnChar;

    #[test]
    fn default_and_null_c_strings_are_null() {
        let value = YarnChar::new();
        assert!(value.is_empty());
        assert_eq!(value.c_str(), b"\0");
        assert_eq!(YarnChar::from_c_str(None), value);
    }

    #[test]
    fn assignment_stops_at_nul_and_keeps_non_null_empty_distinct() {
        let mut value = YarnChar::new();
        value.assign_c_str(Some(b"wine\0ignored"));
        assert!(!value.is_empty());
        assert_eq!(value.c_str(), b"wine\0");
        value.assign_c_str(Some(b""));
        assert!(!value.is_empty());
        assert_eq!(value.c_str(), b"\0");
        value.assign_c_str(None);
        assert!(value.is_empty());
    }

    #[test]
    fn copy_and_tidy_preserve_the_nullable_state() {
        let source = YarnChar::from_c_str(Some(b"copy"));
        let mut target = YarnChar::new();
        target.copy_from(&source);
        assert_eq!(target, source);
        target.tidy();
        assert!(target.is_empty());
        assert_eq!(target.c_str(), b"\0");
    }
}
