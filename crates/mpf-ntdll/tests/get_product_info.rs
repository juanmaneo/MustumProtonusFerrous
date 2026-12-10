//! Source-derived cases for Wine 11.22 `RtlGetProductInfo`.
//!
//! Wine reads the current product type from its process-wide version state. The
//! port takes it as a parameter instead.

use mpf_ntdll::version::{
    rtl_get_product_info, PRODUCT_STANDARD_SERVER, PRODUCT_ULTIMATE_N, PRODUCT_UNDEFINED,
    VER_NT_SERVER, VER_NT_WORKSTATION,
};

#[test]
fn workstation_reports_ultimate_n_for_vista_and_later() {
    let mut product = 0;
    assert!(
        rtl_get_product_info(VER_NT_WORKSTATION, 6, Some(&mut product)),
        "major version 6 should be supported"
    );
    assert_eq!(
        product, PRODUCT_ULTIMATE_N,
        "a workstation should report PRODUCT_ULTIMATE_N"
    );
}

#[test]
fn server_reports_standard_server() {
    let mut product = 0;
    assert!(
        rtl_get_product_info(VER_NT_SERVER, 10, Some(&mut product)),
        "major version 10 should be supported"
    );
    assert_eq!(
        product, PRODUCT_STANDARD_SERVER,
        "a non-workstation should report PRODUCT_STANDARD_SERVER"
    );
}

#[test]
fn unknown_product_type_reports_standard_server() {
    let mut product = 0;
    assert!(
        rtl_get_product_info(0, 6, Some(&mut product)),
        "an unknown product type should be accepted"
    );
    assert_eq!(
        product, PRODUCT_STANDARD_SERVER,
        "an unknown product type should report PRODUCT_STANDARD_SERVER"
    );
}

#[test]
fn version_before_six_is_rejected_and_writes_undefined() {
    let mut product = 0xdead_beef;
    assert!(
        !rtl_get_product_info(VER_NT_WORKSTATION, 5, Some(&mut product)),
        "major version 5 should be rejected"
    );
    assert_eq!(
        product, PRODUCT_UNDEFINED,
        "a rejected version should write PRODUCT_UNDEFINED"
    );
}

#[test]
fn null_output_is_rejected_without_writing() {
    assert!(
        !rtl_get_product_info(VER_NT_WORKSTATION, 10, None),
        "a missing output slot should be rejected"
    );
    assert!(
        !rtl_get_product_info(VER_NT_WORKSTATION, 5, None),
        "a missing output slot should be rejected for an old version too"
    );
}
