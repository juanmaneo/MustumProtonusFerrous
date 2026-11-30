use mpf_capi2032::{get_version, CapiVersion};

#[test]
fn queries_controller_zero() {
    get_version(|controller| {
        assert_eq!(controller, 0, "Wine should query controller zero");
        Some([2, 0, 1, 0])
    })
    .expect("a backend version should succeed");
}

#[test]
fn preserves_the_order_and_width_of_the_version_words() {
    let version = get_version(|_| Some([2, 3, 0x1234_5678, u32::MAX]))
        .expect("all four backend version words should be returned");

    assert_eq!(
        version,
        CapiVersion {
            capi_major: 2,
            capi_minor: 3,
            manufacturer_major: 0x1234_5678,
            manufacturer_minor: u32::MAX,
        },
        "version fields should match Wine's DWORD output order"
    );
}

#[test]
fn missing_backend_version_returns_wines_error_status() {
    let error = get_version(|_| None).expect_err("a null backend result should fail");

    assert_eq!(
        error.status_code(),
        0x1108,
        "a null backend result should produce Wine's CAPI error status"
    );
}
