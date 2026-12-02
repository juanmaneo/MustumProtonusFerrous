use mpf_atl100::{
    atl_internal_query_interface, Guid, Hresult, InterfaceMapEntry, InterfaceMapTarget, S_OK,
};

const E_FAIL: Hresult = 0x8000_4005_u32 as Hresult;
const S_FALSE: Hresult = 1;
const IID_A: Guid = Guid {
    data1: 0x61,
    data2: 0,
    data3: 0,
    data4: [0; 8],
};
const IID_B: Guid = Guid {
    data1: 0x62,
    data2: 0,
    data3: 0,
    data4: [0; 8],
};

fn add_ref(_: usize) {}

fn wildcard_s_false(_: usize, _: &Guid, _: &mut Option<usize>, _: usize) -> Hresult {
    S_FALSE
}

fn wildcard_failure(_: usize, _: &Guid, _: &mut Option<usize>, _: usize) -> Hresult {
    E_FAIL
}

fn wildcard_success(_: usize, _: &Guid, result: &mut Option<usize>, _: usize) -> Hresult {
    *result = Some(0x30);
    S_OK
}

#[test]
fn wildcard_callback_s_false_falls_through_to_a_later_interface_map_entry() {
    let entries = [
        InterfaceMapEntry {
            piid: None,
            dw: 0,
            target: InterfaceMapTarget::Callback(wildcard_s_false),
        },
        InterfaceMapEntry {
            piid: Some(IID_A),
            dw: 0,
            target: InterfaceMapTarget::Callback(wildcard_success),
        },
    ];

    assert_eq!(
        atl_internal_query_interface(0x10, &entries, &IID_A, add_ref),
        (S_OK, Some(0x30)),
        "a wildcard callback returning S_FALSE should allow a later exact entry to succeed"
    );
}

#[test]
fn wildcard_callback_returns_its_last_hresult_when_no_later_entry_succeeds() {
    let entries = [
        InterfaceMapEntry {
            piid: None,
            dw: 0,
            target: InterfaceMapTarget::Callback(wildcard_s_false),
        },
        InterfaceMapEntry {
            piid: Some(IID_B),
            dw: 0,
            target: InterfaceMapTarget::Offset,
        },
    ];

    assert_eq!(
        atl_internal_query_interface(0x10, &entries, &IID_A, add_ref),
        (S_FALSE, None),
        "the final wildcard callback HRESULT should be returned when no entry matches"
    );
}

#[test]
fn last_wildcard_callback_hresult_replaces_an_earlier_failure() {
    let entries = [
        InterfaceMapEntry {
            piid: None,
            dw: 0,
            target: InterfaceMapTarget::Callback(wildcard_failure),
        },
        InterfaceMapEntry {
            piid: None,
            dw: 0,
            target: InterfaceMapTarget::Callback(wildcard_s_false),
        },
    ];

    assert_eq!(
        atl_internal_query_interface(0x10, &entries, &IID_A, add_ref),
        (S_FALSE, None),
        "each continuing wildcard callback should replace the pending HRESULT"
    );
}
