use mpf_advpack::*;

#[test]
fn advpack_errors_map_to_the_wine_hresults() {
    assert_eq!(AdvpackError::Failed.hresult(), E_FAIL);
    assert_eq!(AdvpackError::InvalidArgument.hresult(), E_INVALIDARG);
    assert_eq!(E_FAIL as u32, 0x8000_4005);
    assert_eq!(E_INVALIDARG as u32, 0x8007_0057);
}
