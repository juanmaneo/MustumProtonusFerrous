use mpf_msxml3::namespace::{NamespaceManager, XML_URI};
use mpf_msxml3::{E_INVALIDARG, E_NOTIMPL, S_FALSE, S_OK};

#[test]
fn uri_lookup_preserves_wine_hresult_statuses() {
    // Wine dlls/msxml3/tests/domdoc.c::test_mxnamespacemanager checks S_OK
    // for "xml" and S_FALSE for an undefined "xml1" prefix.
    let mut manager = NamespaceManager::default();
    assert_eq!(manager.uri_hr(Some("xml"), false), (S_OK, Some(XML_URI)));
    assert_eq!(manager.uri_hr(Some("xml1"), false), (S_FALSE, None));

    assert_eq!(
        manager.declare_prefix(Some("ns"), Some("urn:example")),
        S_OK
    );
    assert_eq!(
        manager.uri_hr(Some("ns"), false),
        (S_OK, Some("urn:example"))
    );

    // mxnamespace.c rejects NULL prefixes and does not resolve from DOM nodes.
    assert_eq!(manager.uri_hr(None, false), (E_INVALIDARG, None));
    assert_eq!(manager.uri_hr(Some("xml"), true), (E_NOTIMPL, None));
}
