//! Source-grounded subset of Wine's `dlls/msvcp110`.
//!
//! `msvcp110/Makefile.in` selects the shared `../msvcp90/string.c` implementation.
//! The `_Yarn<char>` export family in `msvcp110.spec` uses that implementation;
//! this crate ports its nullable C-string state and value operations without
//! exposing native pointers or allocator details.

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
