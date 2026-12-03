//! Tests for the `DllGetClassObject` dispatch and for the factory `RefCount` that `DllCanUnloadNow`
//! reads.
//!
//! Expectations come from `NdrDllGetClassObject` and `CStdPSFactory_QueryInterface` in
//! `dlls/rpcrt4/cpsf.c`. The IIDs and HRESULTs come from `include/objidlbase.idl`,
//! `include/unknwn.idl` and `include/winerror.h`. No Wine test case covers these paths.

use super::*;

const PROXIED_IID: u128 = 0x11111111_2222_3333_4444_555555555555;
const UNRELATED_IID: u128 = 0x66666666_7777_8888_9999_aaaaaaaaaaaa;

#[test]
fn class_object_constants_match_wine_headers() {
    assert_eq!(IID_IUNKNOWN, 0x00000000_0000_0000_c000_000000000046);
    assert_eq!(
        IID_IPS_FACTORY_BUFFER,
        0xd5f569d0_593b_101a_b569_08002b2dbf7a
    );
    assert_eq!(E_NOINTERFACE, -2147467262);
    assert_eq!(CLASS_E_CLASSNOTAVAILABLE, -2147221231);
}

#[test]
fn factory_starts_unreferenced_and_unloadable() {
    let factory = PsFactoryBuffer::default();
    assert_eq!(factory.ref_count(), 0);
    assert_eq!(dll_can_unload_now(factory.ref_count()), S_OK);
}

#[test]
fn query_interface_for_iunknown_takes_a_reference() {
    let mut factory = PsFactoryBuffer::default();
    assert_eq!(factory.query_interface(IID_IUNKNOWN), S_OK);
    assert_eq!(factory.ref_count(), 1);
    assert_eq!(dll_can_unload_now(factory.ref_count()), S_FALSE);
}

#[test]
fn query_interface_for_ipsfactorybuffer_takes_a_reference() {
    let mut factory = PsFactoryBuffer::default();
    assert_eq!(factory.query_interface(IID_IPS_FACTORY_BUFFER), S_OK);
    assert_eq!(factory.ref_count(), 1);
}

#[test]
fn query_interface_for_other_iids_fails_without_a_reference() {
    let mut factory = PsFactoryBuffer::default();
    assert_eq!(factory.query_interface(UNRELATED_IID), E_NOINTERFACE);
    assert_eq!(factory.ref_count(), 0);
}

#[test]
fn get_class_object_for_the_factory_clsid_queries_the_factory() {
    let mut factory = PsFactoryBuffer::default();
    assert_eq!(
        dll_get_class_object(
            &mut factory,
            PS_FACTORY_BUFFER_CLSID,
            IID_IPS_FACTORY_BUFFER,
            &[]
        ),
        S_OK
    );
    assert_eq!(factory.ref_count(), 1);
}

#[test]
fn get_class_object_for_the_factory_clsid_with_other_iid_is_no_interface() {
    // The clsid matched, so the C code takes the QueryInterface branch and never reports
    // CLASS_E_CLASSNOTAVAILABLE.
    let mut factory = PsFactoryBuffer::default();
    assert_eq!(
        dll_get_class_object(&mut factory, PS_FACTORY_BUFFER_CLSID, UNRELATED_IID, &[]),
        E_NOINTERFACE
    );
    assert_eq!(factory.ref_count(), 0);
}

#[test]
fn get_class_object_for_a_proxied_iid_used_as_clsid_queries_the_factory() {
    let mut factory = PsFactoryBuffer::default();
    assert_eq!(
        dll_get_class_object(&mut factory, PROXIED_IID, IID_IUNKNOWN, &[PROXIED_IID]),
        S_OK
    );
    assert_eq!(factory.ref_count(), 1);
}

#[test]
fn get_class_object_for_a_proxied_iid_with_other_iid_is_no_interface() {
    let mut factory = PsFactoryBuffer::default();
    assert_eq!(
        dll_get_class_object(&mut factory, PROXIED_IID, UNRELATED_IID, &[PROXIED_IID]),
        E_NOINTERFACE
    );
    assert_eq!(factory.ref_count(), 0);
}

#[test]
fn get_class_object_for_an_unknown_clsid_is_not_available_even_for_iunknown() {
    let mut factory = PsFactoryBuffer::default();
    assert_eq!(
        dll_get_class_object(&mut factory, UNRELATED_IID, IID_IUNKNOWN, &[PROXIED_IID]),
        CLASS_E_CLASSNOTAVAILABLE
    );
    assert_eq!(factory.ref_count(), 0);
}

#[test]
fn repeated_class_object_requests_keep_the_factory_pinned() {
    let mut factory = PsFactoryBuffer::default();
    for _ in 0..2 {
        assert_eq!(
            dll_get_class_object(&mut factory, PS_FACTORY_BUFFER_CLSID, IID_IUNKNOWN, &[]),
            S_OK
        );
    }
    assert_eq!(factory.ref_count(), 2);
    assert_eq!(dll_can_unload_now(factory.ref_count()), S_FALSE);
}
