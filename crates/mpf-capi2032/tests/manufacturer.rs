use mpf_capi2032::manufacturer_status;

#[test]
fn unsupported_manufacturer_request_returns_wines_status() {
    assert_eq!(
        manufacturer_status(),
        0x1109,
        "unsupported CAPI_MANUFACTURER requests should return Wine's fixed status"
    );
}
