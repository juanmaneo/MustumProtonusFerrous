//! Source-derived checks against Wine 11.22 `dlls/atl/atl.c` `AtlInternalQueryInterface`
//! (lines 196-237) and `include/atlbase.h` `_ATL_INTMAP_ENTRY`. Exported by `atl110.spec:32`.

use crate::{
    atl_internal_query_interface, Guid, Hresult, InterfaceMapEntry, InterfaceMapFunction,
    InterfaceMapRuntime, E_NOINTERFACE, IID_IUNKNOWN, S_OK,
};

const E_ACCESSDENIED: Hresult = 0x8007_0005_u32 as Hresult;
const IID_FIRST: Guid = Guid {
    data1: 1,
    data2: 0,
    data3: 0,
    data4: [0; 8],
};
const IID_SECOND: Guid = Guid {
    data1: 2,
    ..IID_FIRST
};

#[derive(Default)]
struct Runtime {
    add_refs: Vec<usize>,
    calls: Vec<(usize, usize, Guid, usize)>,
    responses: Vec<(Hresult, Option<usize>)>,
}

impl InterfaceMapRuntime for Runtime {
    fn add_ref(&mut self, interface: usize) {
        self.add_refs.push(interface);
    }

    fn invoke_creator(
        &mut self,
        creator: usize,
        instance: usize,
        iid: &Guid,
        data: usize,
    ) -> (Hresult, Option<usize>) {
        self.calls.push((creator, instance, *iid, data));
        self.responses.remove(0)
    }
}

#[test]
fn raw_pfunc_sentinels_decode_to_end_offset_and_creator() {
    assert_eq!(
        InterfaceMapEntry::from_raw(None, 0, 0).function,
        InterfaceMapFunction::End
    );
    assert_eq!(
        InterfaceMapEntry::from_raw(Some(IID_FIRST), 8, 1).function,
        InterfaceMapFunction::Offset
    );
    assert_eq!(
        InterfaceMapEntry::from_raw(None, 4, 0x1234).function,
        InterfaceMapFunction::Creator(0x1234)
    );
}

#[test]
fn unknown_uses_first_entry_offset_without_matching_its_iid() {
    let entries = [InterfaceMapEntry::offset(Some(IID_FIRST), 0x18)];
    let mut runtime = Runtime::default();

    assert_eq!(
        atl_internal_query_interface(0x1000, &entries, &IID_IUNKNOWN, &mut runtime),
        (S_OK, Some(0x1018))
    );
    assert_eq!(runtime.add_refs, [0x1018]);
    assert!(runtime.calls.is_empty());
}

#[test]
fn unknown_with_empty_map_reports_no_interface_without_addref() {
    let mut runtime = Runtime::default();

    assert_eq!(
        atl_internal_query_interface(0x1000, &[], &IID_IUNKNOWN, &mut runtime),
        (E_NOINTERFACE, None)
    );
    assert!(runtime.add_refs.is_empty());
}

#[test]
fn matching_offset_entry_addrefs_and_stops_the_walk() {
    let entries = [
        InterfaceMapEntry::offset(Some(IID_FIRST), 0x10),
        InterfaceMapEntry::offset(Some(IID_SECOND), 0x20),
    ];
    let mut runtime = Runtime::default();

    assert_eq!(
        atl_internal_query_interface(0x4000, &entries, &IID_SECOND, &mut runtime),
        (S_OK, Some(0x4020))
    );
    assert_eq!(runtime.add_refs, [0x4020]);
}

#[test]
fn wildcard_creator_success_returns_without_consulting_later_entries() {
    let entries = [
        InterfaceMapEntry::creator(None, 7, 10),
        InterfaceMapEntry::creator(None, 8, 11),
        InterfaceMapEntry::end(),
    ];
    let mut runtime = Runtime {
        responses: vec![(S_OK, Some(0x5050))],
        ..Runtime::default()
    };

    assert_eq!(
        atl_internal_query_interface(0x5000, &entries, &IID_SECOND, &mut runtime),
        (S_OK, Some(0x5050))
    );
    assert_eq!(runtime.calls, [(10, 0x5000, IID_SECOND, 7)]);
}

#[test]
fn failed_wildcard_creator_falls_through_but_explicit_iid_failure_is_final() {
    let entries = [
        InterfaceMapEntry::creator(None, 7, 10),
        InterfaceMapEntry::creator(Some(IID_SECOND), 9, 11),
        InterfaceMapEntry::creator(None, 12, 12),
        InterfaceMapEntry::end(),
        InterfaceMapEntry::offset(Some(IID_SECOND), 99),
    ];
    let mut runtime = Runtime {
        responses: vec![(E_NOINTERFACE, None), (E_ACCESSDENIED, Some(0x2020))],
        ..Runtime::default()
    };

    assert_eq!(
        atl_internal_query_interface(0x2000, &entries, &IID_SECOND, &mut runtime),
        (E_ACCESSDENIED, Some(0x2020))
    );
    assert_eq!(
        runtime.calls,
        [(10, 0x2000, IID_SECOND, 7), (11, 0x2000, IID_SECOND, 9)]
    );
    assert!(runtime.add_refs.is_empty());
}

#[test]
fn wildcard_failure_is_returned_when_no_later_entry_matches() {
    let entries = [
        InterfaceMapEntry::creator(None, 4, 20),
        InterfaceMapEntry::offset(Some(IID_FIRST), 8),
        InterfaceMapEntry::end(),
    ];
    let mut runtime = Runtime {
        responses: vec![(E_ACCESSDENIED, Some(0x3030))],
        ..Runtime::default()
    };

    assert_eq!(
        atl_internal_query_interface(0x3000, &entries, &IID_SECOND, &mut runtime),
        (E_ACCESSDENIED, Some(0x3030))
    );
    assert_eq!(runtime.calls.len(), 1);
    assert!(runtime.add_refs.is_empty());
}

#[test]
fn end_entry_stops_the_walk_even_when_it_carries_an_iid() {
    let entries = [
        InterfaceMapEntry::from_raw(Some(IID_SECOND), 0, 0),
        InterfaceMapEntry::creator(None, 4, 20),
    ];
    let mut runtime = Runtime::default();

    assert_eq!(
        atl_internal_query_interface(0x6000, &entries, &IID_SECOND, &mut runtime),
        (E_NOINTERFACE, None)
    );
    assert!(runtime.calls.is_empty());
}

#[test]
fn no_matching_entry_reports_no_interface_without_side_effects() {
    let entries = [
        InterfaceMapEntry::offset(Some(IID_FIRST), 8),
        InterfaceMapEntry::end(),
    ];
    let mut runtime = Runtime::default();

    assert_eq!(
        atl_internal_query_interface(0x7000, &entries, &IID_SECOND, &mut runtime),
        (E_NOINTERFACE, None)
    );
    assert!(runtime.add_refs.is_empty());
    assert!(runtime.calls.is_empty());
}
