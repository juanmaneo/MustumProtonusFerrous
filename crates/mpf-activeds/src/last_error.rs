//! Portable model of the record that `ADsSetLastError` stores and `ADsGetLastError` reads back.
//!
//! The reference is a stub, so this follows the documented ActiveDS contract. The caller owns the
//! record instead of a thread-local slot, and caller-provided buffer sizes are not modeled.

/// The error code, message and provider name recorded by the last `ADsSetLastError` call.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LastError {
    code: u32,
    message: String,
    provider: String,
}

impl LastError {
    /// `ADsSetLastError`: replaces the recorded error. An empty message or provider means none.
    pub fn set(&mut self, code: u32, message: &str, provider: &str) {
        self.code = code;
        self.message = message.to_owned();
        self.provider = provider.to_owned();
    }

    /// The error code. Zero when no error has been recorded.
    pub fn code(&self) -> u32 {
        self.code
    }

    /// The error message, or an empty string when none was recorded.
    pub fn message(&self) -> &str {
        &self.message
    }

    /// The provider name, or an empty string when none was recorded.
    pub fn provider(&self) -> &str {
        &self.provider
    }
}

#[cfg(test)]
mod tests {
    use super::LastError;

    #[test]
    fn new_record_has_no_error() {
        let record = LastError::default();

        assert_eq!(record.code(), 0);
        assert_eq!(record.message(), "");
        assert_eq!(record.provider(), "");
    }

    #[test]
    fn set_records_code_message_and_provider() {
        let mut record = LastError::default();

        record.set(0x8007_0005, "access denied", "LDAP");

        assert_eq!(record.code(), 0x8007_0005);
        assert_eq!(record.message(), "access denied");
        assert_eq!(record.provider(), "LDAP");
    }

    #[test]
    fn set_replaces_every_field_of_the_previous_record() {
        let mut record = LastError::default();
        record.set(5, "first", "WinNT");

        record.set(7, "", "");

        assert_eq!(record.code(), 7);
        assert_eq!(record.message(), "");
        assert_eq!(record.provider(), "");
    }
}
