//! `put_DNString` from `dlls/activeds/dnwithbinary.c`, including NULL and embedded NULs.

use mpf_activeds::dn_with_binary::DnWithBinary;
use mpf_activeds::{ValueError, E_OUTOFMEMORY};

#[test]
fn put_dn_string_stores_a_value() {
    let mut value = DnWithBinary::default();
    assert_eq!(value.put_dn_string(Some("cn=User,dc=example")), Ok(()));
    assert_eq!(value.dn_string(), Ok("cn=User,dc=example".to_owned()));
}

#[test]
fn null_bstr_clears_the_dn_and_reports_out_of_memory() {
    let mut value = DnWithBinary::default();
    assert_eq!(value.put_dn_string(Some("cn=User")), Ok(()));
    assert_eq!(value.put_dn_string(None), Err(ValueError::OutOfMemory));
    assert_eq!(value.dn_string(), Err(E_OUTOFMEMORY));
    assert_eq!(ValueError::OutOfMemory.hresult(), E_OUTOFMEMORY);
}

#[test]
fn null_bstr_on_a_new_object_leaves_the_dn_unset() {
    let mut value = DnWithBinary::default();
    assert_eq!(value.put_dn_string(None), Err(ValueError::OutOfMemory));
    assert_eq!(value.dn_string(), Err(E_OUTOFMEMORY));
}

#[test]
fn empty_string_is_a_valid_non_null_dn() {
    let mut value = DnWithBinary::default();
    assert_eq!(value.put_dn_string(Some("")), Ok(()));
    assert_eq!(value.dn_string(), Ok(String::new()));
}

#[test]
fn sysallocstring_stops_at_the_first_nul() {
    let mut value = DnWithBinary::default();
    assert_eq!(value.put_dn_string(Some("cn=User\0,dc=ignored")), Ok(()));
    assert_eq!(value.dn_string(), Ok("cn=User".to_owned()));
    assert_eq!(value.put_dn_string(Some("\0ignored")), Ok(()));
    assert_eq!(value.dn_string(), Ok(String::new()));
}
