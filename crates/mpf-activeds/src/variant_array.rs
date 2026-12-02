//! Portable value representation of Wine's `ADsBuildVarArrayStr` and
//! `ADsBuildVarArrayInt` helpers. The COM `SAFEARRAY` wrapper and allocation
//! failures are not modeled, except for a NULL BSTR element, which
//! `SysAllocString` cannot allocate. Rust vectors preserve the helpers'
//! zero-based element order and empty-array behavior.

use crate::{nul_terminated, ValueError};

/// A value stored in an Active Directory Services variant array.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AdsVariant {
    /// An initialized `VT_EMPTY` variant, used by a new `IADsDNWithBinary` object.
    Empty,
    /// A `VT_BSTR` item.
    BStr(String),
    /// A `VT_I4` item carrying the original 32-bit `DWORD` payload.
    I4(u32),
}

/// Builds the values produced by Wine's `ADsBuildVarArrayStr`.
pub fn build_var_array_str(values: &[&str]) -> Vec<AdsVariant> {
    values
        .iter()
        .map(|value| AdsVariant::BStr(nul_terminated(value).to_owned()))
        .collect()
}

/// Builds the values produced by Wine's `ADsBuildVarArrayInt`.
pub fn build_var_array_int(values: &[u32]) -> Vec<AdsVariant> {
    values.iter().copied().map(AdsVariant::I4).collect()
}

/// Builds the values produced by Wine's `ADsBuildVarArrayStr`. A `None` element is a NULL BSTR:
/// `SysAllocString(NULL)` returns NULL, so the whole array fails with `E_OUTOFMEMORY`.
pub fn try_build_var_array_str(values: &[Option<&str>]) -> Result<Vec<AdsVariant>, ValueError> {
    values
        .iter()
        .map(|value| match value {
            Some(value) => Ok(AdsVariant::BStr(nul_terminated(value).to_owned())),
            None => Err(ValueError::OutOfMemory),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::{build_var_array_int, build_var_array_str, AdsVariant};

    #[test]
    fn wine_build_var_array_str_cases() {
        assert_eq!(build_var_array_str(&[]), Vec::<AdsVariant>::new());
        assert_eq!(
            build_var_array_str(&["prop1", "prop2"]),
            vec![
                AdsVariant::BStr("prop1".to_owned()),
                AdsVariant::BStr("prop2".to_owned()),
            ]
        );
    }

    #[test]
    fn wine_build_var_array_int_cases() {
        assert_eq!(build_var_array_int(&[]), Vec::<AdsVariant>::new());
        assert_eq!(
            build_var_array_int(&[1, 2, 3, 4]),
            vec![
                AdsVariant::I4(1),
                AdsVariant::I4(2),
                AdsVariant::I4(3),
                AdsVariant::I4(4),
            ]
        );
        assert_eq!(
            build_var_array_int(&[u32::MAX]),
            vec![AdsVariant::I4(u32::MAX)]
        );
    }
}
