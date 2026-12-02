//! Portable stored-value behavior of Wine's `IADsDNWithBinary` implementation in
//! `dlls/activeds/dnwithbinary.c`.
//!
//! COM dispatch, `VARIANT` allocation failures, and variant types other than the ones represented
//! by [`crate::variant_array::AdsVariant`] are outside this model.

use crate::variant_array::AdsVariant;
use crate::{nul_terminated, HResult, ValueError, E_OUTOFMEMORY, S_OK};

/// The DN string and binary variant stored by an `IADsDNWithBinary` object.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DnWithBinary {
    dn: Option<String>,
    binary: AdsVariant,
}

impl Default for DnWithBinary {
    /// Wine initializes the DN to NULL and the binary value to `VT_EMPTY`.
    fn default() -> Self {
        Self {
            dn: None,
            binary: AdsVariant::Empty,
        }
    }
}

impl DnWithBinary {
    /// `get_BinaryValue`: returns a copy of the stored variant.
    pub fn binary_value(&self) -> AdsVariant {
        self.binary.clone()
    }

    /// `put_BinaryValue`: replaces the stored variant with a copy of `value`.
    pub fn set_binary_value(&mut self, value: &AdsVariant) {
        self.binary = value.clone();
    }

    /// `get_DNString`: a NULL DN fails because Wine's `SysAllocString(NULL)` returns NULL.
    pub fn dn_string(&self) -> Result<String, HResult> {
        self.dn.clone().ok_or(E_OUTOFMEMORY)
    }

    /// `put_DNString`. `None` is a NULL BSTR: the stored DN is cleared and the call fails with
    /// `E_OUTOFMEMORY`, because `SysAllocString(NULL)` returns NULL. An empty string is stored.
    pub fn put_dn_string(&mut self, value: Option<&str>) -> Result<(), ValueError> {
        match value {
            Some(value) => {
                self.dn = Some(nul_terminated(value).to_owned());
                Ok(())
            }
            None => {
                self.dn = None;
                Err(ValueError::OutOfMemory)
            }
        }
    }

    /// `put_DNString` with a string that is not a NULL BSTR.
    pub fn set_dn_string(&mut self, value: &str) -> HResult {
        match self.put_dn_string(Some(value)) {
            Ok(()) => S_OK,
            Err(error) => error.hresult(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::DnWithBinary;
    use crate::variant_array::AdsVariant;
    use crate::{E_OUTOFMEMORY, S_OK};

    #[test]
    fn new_object_has_empty_variant_and_unset_dn() {
        let value = DnWithBinary::default();

        assert_eq!(value.binary_value(), AdsVariant::Empty);
        assert_eq!(value.dn_string(), Err(E_OUTOFMEMORY));
    }

    #[test]
    fn binary_value_get_and_put_copy_the_variant() {
        let mut value = DnWithBinary::default();
        let original = AdsVariant::BStr("binary payload".to_owned());

        value.set_binary_value(&original);
        assert_eq!(value.binary_value(), original);

        value.set_binary_value(&AdsVariant::I4(u32::MAX));
        assert_eq!(value.binary_value(), AdsVariant::I4(u32::MAX));
        assert_eq!(original, AdsVariant::BStr("binary payload".to_owned()));
    }

    #[test]
    fn dn_string_set_get_and_empty_value() {
        let mut value = DnWithBinary::default();

        assert_eq!(value.set_dn_string("cn=User,dc=example"), S_OK);
        assert_eq!(value.dn_string(), Ok("cn=User,dc=example".to_owned()));
        assert_eq!(value.set_dn_string(""), S_OK);
        assert_eq!(value.dn_string(), Ok(String::new()));
    }
}
