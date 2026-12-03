//! Edge-case tests for the typed dpnlobby forwarder table and lookups.

use super::*;

#[test]
fn source_metadata_is_pinned() {
    assert_eq!(MODULE, "dpnlobby.dll");
    assert_eq!(DLL_NAME, MODULE);
    assert_eq!(PRODUCT_VERSION, [5, 3, 2600, 2180]);
    assert_eq!(FILE_DESCRIPTION, "Wine DpnLobby dll");
    const { assert!(DATA_ONLY) };
    assert_eq!(FORWARDS.len(), 1);
    assert_eq!(FORWARDS[0].name, "DirectPlay8LobbyCreate");
    assert_eq!(FORWARDS[0].ordinal, 1);
    assert_eq!(FORWARDS[0].pointer_args, 3);
    assert_eq!(FORWARDS[0].target_dll, "dpnet");
    assert_eq!(FORWARDS[0].target_name, "DirectPlay8Create");
    assert_eq!(FORWARDS[0].forwarder_string(), "dpnet.DirectPlay8Create");
}

#[test]
fn lookups_match_name_and_ordinal_exactly() {
    let forwarder = &FORWARDS[0];
    assert_eq!(forwarder_by_name("DirectPlay8LobbyCreate"), Some(forwarder));
    assert_eq!(forwarder_by_ordinal(1), Some(forwarder));
    assert_eq!(export_by_name("DirectPlay8LobbyCreate"), Some(forwarder));
    assert_eq!(export_by_ordinal(1), Some(forwarder));

    assert_eq!(forwarder_by_name("directplay8lobbycreate"), None);
    assert_eq!(forwarder_by_name("DirectPlay8Create"), None);
    assert_eq!(forwarder_by_name(""), None);
    assert_eq!(forwarder_by_ordinal(0), None);
    assert_eq!(forwarder_by_ordinal(2), None);
}

#[test]
fn data_only_requires_forwarded_entries() {
    assert!(data_only_accepts(true));
    assert!(!data_only_accepts(false));
    assert!(FORWARDS.iter().all(Forwarder::is_forward));
}

#[test]
fn def_line_decoration_uses_pointer_argument_bytes() {
    let forwarder = Forwarder {
        name: "Sample",
        ordinal: 300,
        pointer_args: 0,
        target_dll: "target",
        target_name: "Function",
    };
    assert_eq!(
        forwarder.def_line(true, false),
        "Sample@0=target.Function @300"
    );

    let forwarder = Forwarder {
        pointer_args: 5,
        ..forwarder
    };
    assert_eq!(
        forwarder.def_line(true, false),
        "Sample@20=target.Function @300"
    );
    assert_eq!(
        forwarder.def_line(true, true),
        "Sample=target.Function @300"
    );
    assert_eq!(
        forwarder.def_line(false, false),
        "Sample=target.Function @300"
    );
}
