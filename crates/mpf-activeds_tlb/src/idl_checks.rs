//! Checks for the ported interfaces and coclasses against `include/iads.idl`.
//!
//! The expected rows are transcribed from the IDL, in IDL order. Each interface's method count
//! is the number of `HRESULT` methods in its body, so inherited methods are not counted.

use super::*;

/// `(name, iid, base, method count)` for each interface of `include/iads.idl`.
const IDL_INTERFACES: &[(&str, &str, &str, u32)] = &[
    (
        "IADsContainer",
        "001677d0-fd16-11ce-abc4-02608c9e7553",
        "IDispatch",
        11,
    ),
    (
        "IADs",
        "FD8256D0-FD15-11CE-ABC4-02608C9E7553",
        "IDispatch",
        13,
    ),
    (
        "IADsObjectOptions",
        "46F14FDA-232B-11D1-A808-00C04FD8D5A8",
        "IDispatch",
        2,
    ),
    (
        "IADsMembers",
        "451A0030-72EC-11CF-B03B-00AA006E0975",
        "IDispatch",
        4,
    ),
    ("IADsGroup", "27636B00-410F-11CF-B1FF-02608C9E7553", "IADs", 6),
    ("IADsUser", "3E37E320-17E2-11CF-ABC4-02608C9E7553", "IADs", 91),
    (
        "IDirectorySearch",
        "109BA8EC-92F0-11D0-A790-00C04FD8D5A8",
        "IUnknown",
        10,
    ),
    (
        "IDirectoryObject",
        "e798de2c-22e4-11d0-84fe-00c04fd8d503",
        "IUnknown",
        5,
    ),
    (
        "IADsOpenDSObject",
        "ddf2891e-0f9c-11d0-8ad4-00c04fd8d503",
        "IDispatch",
        1,
    ),
    (
        "IADsPathname",
        "d592aed4-f420-11d0-a36e-00c04fb950dc",
        "IDispatch",
        11,
    ),
    (
        "IADsADSystemInfo",
        "5bb11929-afd1-11d2-9cb9-0000f87a369e",
        "IDispatch",
        13,
    ),
    (
        "IADsDNWithBinary",
        "7e99c0a2-f935-11d2-ba96-00c04fb6d0d1",
        "IDispatch",
        4,
    ),
    (
        "IADsDNWithString",
        "370df02e-f934-11d2-ba96-00c04fb6d0d1",
        "IDispatch",
        4,
    ),
];

/// `(name, clsid, implemented interface)` for each coclass of `include/iads.idl`.
const IDL_COCLASSES: &[(&str, &str, &str)] = &[
    (
        "Pathname",
        "080d0d78-f421-11d0-a36e-00c04fb950dc",
        "IADsPathname",
    ),
    (
        "ADSystemInfo",
        "50b6327f-afd1-11d2-9cb9-0000f87a369e",
        "IADsADSystemInfo",
    ),
    (
        "DNWithBinary",
        "7e99c0a3-f935-11d2-ba96-00c04fb6d0d1",
        "IADsDNWithBinary",
    ),
    (
        "DNWithString",
        "334857cc-f934-11d2-ba96-00c04fb6d0d1",
        "IADsDNWithString",
    ),
];

#[test]
fn interfaces_match_the_idl() {
    assert_eq!(INTERFACES.len(), IDL_INTERFACES.len());
    for (interface, (name, iid, base, methods)) in INTERFACES.iter().zip(IDL_INTERFACES) {
        assert_eq!(interface.name, *name);
        assert_eq!(interface.iid, *iid, "{name}");
        assert_eq!(interface.base, *base, "{name}");
        assert_eq!(interface.methods, *methods, "{name}");
    }
}

#[test]
fn coclasses_match_the_idl() {
    assert_eq!(COCLASSES.len(), IDL_COCLASSES.len());
    for (coclass, (name, clsid, interface)) in COCLASSES.iter().zip(IDL_COCLASSES) {
        assert_eq!(coclass.name, *name);
        assert_eq!(coclass.clsid, *clsid, "{name}");
        assert_eq!(coclass.interface, *interface, "{name}");
    }
}

#[test]
fn every_coclass_implements_a_ported_interface() {
    for coclass in COCLASSES {
        assert!(
            INTERFACES
                .iter()
                .any(|interface| interface.name == coclass.interface),
            "{}",
            coclass.name
        );
    }
}

#[test]
fn every_base_is_ported_or_a_root_interface() {
    for interface in INTERFACES {
        let ported = INTERFACES
            .iter()
            .any(|base| base.name == interface.base);
        assert!(
            ported || matches!(interface.base, "IDispatch" | "IUnknown"),
            "{}",
            interface.name
        );
    }
}
