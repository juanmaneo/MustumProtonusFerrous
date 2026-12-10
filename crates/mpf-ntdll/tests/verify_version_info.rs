//! Source-derived cases for Wine 11.22 `RtlVerifyVersionInfo` in `dlls/ntdll/version.c`.

use mpf_ntdll::ntstatus::{STATUS_INVALID_PARAMETER, STATUS_REVISION_MISMATCH, STATUS_SUCCESS};
use mpf_ntdll::version::{
    rtl_verify_version_info, ver_set_condition_mask, OsVersionInfoEx, VER_AND, VER_BUILDNUMBER,
    VER_EQUAL, VER_GREATER, VER_GREATER_EQUAL, VER_LESS, VER_MAJORVERSION, VER_MINORVERSION,
    VER_OR, VER_PLATFORMID, VER_PRODUCT_TYPE, VER_SERVICEPACKMAJOR, VER_SERVICEPACKMINOR,
    VER_SUITENAME,
};

/// Windows 7 SP1 workstation, as in Wine's `VersionData`.
fn current() -> OsVersionInfoEx {
    OsVersionInfoEx {
        major: 6,
        minor: 1,
        build: 7601,
        platform_id: 2,
        service_pack_major: 1,
        service_pack_minor: 0,
        suite_mask: 0x100,
        product_type: 1,
    }
}

fn mask(conditions: &[(u32, u8)]) -> u64 {
    conditions.iter().fold(0, |acc, &(field, cond)| {
        ver_set_condition_mask(acc, field, cond)
    })
}

fn verify(requested: &OsVersionInfoEx, type_mask: u32, conditions: &[(u32, u8)]) -> i32 {
    rtl_verify_version_info(&current(), requested, type_mask, mask(conditions))
}

#[test]
fn rejects_empty_type_or_condition_mask() {
    let requested = current();
    assert_eq!(
        rtl_verify_version_info(&current(), &requested, 0, 1),
        STATUS_INVALID_PARAMETER,
        "a zero type mask should be invalid"
    );
    assert_eq!(
        rtl_verify_version_info(&current(), &requested, VER_BUILDNUMBER, 0),
        STATUS_INVALID_PARAMETER,
        "a zero condition mask should be invalid"
    );
}

#[test]
fn compares_build_number_with_each_condition() {
    let requested = OsVersionInfoEx {
        build: 7600,
        ..current()
    };
    for (cond, expected) in [
        (VER_EQUAL, STATUS_REVISION_MISMATCH),
        (VER_GREATER, STATUS_SUCCESS),
        (VER_GREATER_EQUAL, STATUS_SUCCESS),
        (VER_LESS, STATUS_REVISION_MISMATCH),
        (5, STATUS_REVISION_MISMATCH),
    ] {
        assert_eq!(
            verify(&requested, VER_BUILDNUMBER, &[(VER_BUILDNUMBER, cond)]),
            expected,
            "build 7601 against 7600 with condition {cond}"
        );
    }
}

#[test]
fn unknown_condition_value_is_a_mismatch() {
    assert_eq!(
        verify(&current(), VER_BUILDNUMBER, &[(VER_BUILDNUMBER, 7)]),
        STATUS_REVISION_MISMATCH,
        "conditions outside 1..=5 never match for numeric fields"
    );
}

#[test]
fn compares_product_type_and_platform() {
    let requested = OsVersionInfoEx {
        product_type: 3,
        platform_id: 2,
        ..current()
    };
    assert_eq!(
        verify(
            &requested,
            VER_PRODUCT_TYPE,
            &[(VER_PRODUCT_TYPE, VER_EQUAL)]
        ),
        STATUS_REVISION_MISMATCH,
        "workstation should not equal server"
    );
    assert_eq!(
        verify(
            &requested,
            VER_PRODUCT_TYPE,
            &[(VER_PRODUCT_TYPE, VER_LESS)]
        ),
        STATUS_SUCCESS,
        "workstation (1) is less than server (3)"
    );
    assert_eq!(
        verify(&requested, VER_PLATFORMID, &[(VER_PLATFORMID, VER_EQUAL)]),
        STATUS_SUCCESS,
        "platform ids are equal"
    );
}

#[test]
fn suite_mask_supports_and_or_only() {
    let subset = OsVersionInfoEx {
        suite_mask: 0x100,
        ..current()
    };
    let missing = OsVersionInfoEx {
        suite_mask: 0x101,
        ..current()
    };
    let disjoint = OsVersionInfoEx {
        suite_mask: 0x002,
        ..current()
    };
    let none = OsVersionInfoEx {
        suite_mask: 0,
        ..current()
    };
    let and = [(VER_SUITENAME, VER_AND)];
    let or = [(VER_SUITENAME, VER_OR)];
    assert_eq!(
        verify(&subset, VER_SUITENAME, &and),
        STATUS_SUCCESS,
        "AND with owned suite"
    );
    assert_eq!(
        verify(&missing, VER_SUITENAME, &and),
        STATUS_REVISION_MISMATCH,
        "AND requires every requested suite bit"
    );
    assert_eq!(
        verify(&missing, VER_SUITENAME, &or),
        STATUS_SUCCESS,
        "OR needs one shared bit"
    );
    assert_eq!(
        verify(&disjoint, VER_SUITENAME, &or),
        STATUS_REVISION_MISMATCH,
        "OR with no shared bit"
    );
    assert_eq!(
        verify(&none, VER_SUITENAME, &or),
        STATUS_SUCCESS,
        "OR with empty request passes"
    );
    assert_eq!(
        verify(&subset, VER_SUITENAME, &[(VER_SUITENAME, VER_EQUAL)]),
        STATUS_INVALID_PARAMETER,
        "suite names accept only AND or OR"
    );
}

#[test]
fn greater_major_skips_minor_check() {
    let requested = OsVersionInfoEx {
        major: 5,
        minor: 2,
        ..current()
    };
    let conditions = [
        (VER_MAJORVERSION, VER_GREATER_EQUAL),
        (VER_MINORVERSION, VER_GREATER_EQUAL),
    ];
    assert_eq!(
        verify(&requested, VER_MAJORVERSION | VER_MINORVERSION, &conditions),
        STATUS_SUCCESS,
        "6.1 is at least 5.2 even though minor 1 < 2"
    );
}

#[test]
fn strict_greater_continues_after_equal_major() {
    let requested = OsVersionInfoEx {
        minor: 0,
        ..current()
    };
    let conditions = [
        (VER_MAJORVERSION, VER_GREATER),
        (VER_MINORVERSION, VER_GREATER),
    ];
    assert_eq!(
        verify(&requested, VER_MAJORVERSION | VER_MINORVERSION, &conditions),
        STATUS_SUCCESS,
        "equal major must continue to a greater minor even with a strict condition"
    );
}

#[test]
fn equal_major_checks_minor() {
    let requested = OsVersionInfoEx {
        major: 6,
        minor: 2,
        ..current()
    };
    let conditions = [
        (VER_MAJORVERSION, VER_GREATER_EQUAL),
        (VER_MINORVERSION, VER_GREATER_EQUAL),
    ];
    assert_eq!(
        verify(&requested, VER_MAJORVERSION | VER_MINORVERSION, &conditions),
        STATUS_REVISION_MISMATCH,
        "6.1 is below 6.2"
    );
}

#[test]
fn lower_major_with_less_condition_succeeds_without_minor_check() {
    let requested = OsVersionInfoEx {
        major: 7,
        minor: 0,
        ..current()
    };
    let conditions = [(VER_MAJORVERSION, VER_LESS), (VER_MINORVERSION, VER_LESS)];
    assert_eq!(
        verify(&requested, VER_MAJORVERSION | VER_MINORVERSION, &conditions),
        STATUS_SUCCESS,
        "6.x is less than 7.0"
    );
}

#[test]
fn minor_inherits_compatible_major_condition() {
    let requested = OsVersionInfoEx {
        major: 6,
        minor: 0,
        ..current()
    };
    let conditions = [
        (VER_MAJORVERSION, VER_EQUAL),
        (VER_MINORVERSION, VER_GREATER),
    ];
    assert_eq!(
        verify(&requested, VER_MAJORVERSION | VER_MINORVERSION, &conditions),
        STATUS_SUCCESS,
        "EQUAL major followed by GREATER minor compares 1 > 0"
    );
}

#[test]
fn unset_condition_in_version_group_is_a_mismatch() {
    assert_eq!(
        verify(&current(), VER_MAJORVERSION, &[]),
        STATUS_INVALID_PARAMETER,
        "an empty condition mask is invalid before any field is compared"
    );
    assert_eq!(
        verify(
            &current(),
            VER_MAJORVERSION,
            &[(VER_MINORVERSION, VER_EQUAL)]
        ),
        STATUS_REVISION_MISMATCH,
        "a major check without its own condition cannot match"
    );
}

#[test]
fn service_pack_fields_follow_the_cascade() {
    let both = VER_MAJORVERSION | VER_MINORVERSION | VER_SERVICEPACKMAJOR | VER_SERVICEPACKMINOR;
    let conditions = [
        (VER_MAJORVERSION, VER_EQUAL),
        (VER_MINORVERSION, VER_EQUAL),
        (VER_SERVICEPACKMAJOR, VER_GREATER_EQUAL),
        (VER_SERVICEPACKMINOR, VER_GREATER_EQUAL),
    ];
    let newer = OsVersionInfoEx {
        service_pack_major: 2,
        ..current()
    };
    assert_eq!(
        verify(&newer, both, &conditions),
        STATUS_REVISION_MISMATCH,
        "SP1 does not satisfy SP2"
    );
    let older = OsVersionInfoEx {
        service_pack_major: 0,
        service_pack_minor: 5,
        ..current()
    };
    assert_eq!(
        verify(&older, both, &conditions),
        STATUS_SUCCESS,
        "greater service pack major skips the minor comparison"
    );
    let same = OsVersionInfoEx {
        service_pack_minor: 1,
        ..current()
    };
    assert_eq!(
        verify(&same, both, &conditions),
        STATUS_REVISION_MISMATCH,
        "equal service pack major compares minor 0 against 1"
    );
}

#[test]
fn all_fields_must_pass() {
    let requested = OsVersionInfoEx {
        build: 9200,
        ..current()
    };
    let type_mask = VER_PRODUCT_TYPE | VER_BUILDNUMBER;
    let conditions = [
        (VER_PRODUCT_TYPE, VER_EQUAL),
        (VER_BUILDNUMBER, VER_GREATER_EQUAL),
    ];
    assert_eq!(
        verify(&requested, type_mask, &conditions),
        STATUS_REVISION_MISMATCH,
        "a failing build check should fail the whole verification"
    );
}
