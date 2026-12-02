//! `AtlInternalQueryInterface` checks, from the IUnknown case and the entry loop of Wine's
//! `dlls/atl/atl.c`. These use only the crate's public API.

use crate::IID_IUNKNOWN;
use crate::{internal_query_interface, Creator, Error, Guid, IntMapEntry, Resolved, Target};

const E_NOINTERFACE: u32 = 0x8000_4002;
const E_FAIL: u32 = 0x8000_4005;
const E_OUTOFMEMORY: u32 = 0x8007_000e;

const IID_A: Guid = Guid {
    data1: 0x0000_000a,
    data2: 0,
    data3: 0,
    data4: [0; 8],
};
const IID_B: Guid = Guid {
    data1: 0x0000_000b,
    data2: 0,
    data3: 0,
    data4: [0; 8],
};
const IID_C: Guid = Guid {
    data1: 0x0000_000c,
    data2: 0,
    data3: 0,
    data4: [0; 8],
};

fn offset(iid: Option<Guid>, dw: usize) -> IntMapEntry<usize> {
    IntMapEntry {
        iid,
        dw,
        target: Target::Offset,
    }
}

fn creator(iid: Option<Guid>, dw: usize, create: Creator<usize>) -> IntMapEntry<usize> {
    IntMapEntry {
        iid,
        dw,
        target: Target::Creator(create),
    }
}

fn add_this_and_dw(this: usize, _iid: &Guid, dw: usize) -> Result<usize, Error> {
    Ok(this + dw)
}

fn succeed_with_seven(_this: usize, _iid: &Guid, _dw: usize) -> Result<usize, Error> {
    Ok(7)
}

fn answer_only_for_b(_this: usize, iid: &Guid, _dw: usize) -> Result<usize, Error> {
    if *iid == IID_B {
        Ok(1)
    } else {
        Err(Error::Hresult(E_NOINTERFACE))
    }
}

fn fail_with_e_fail(_this: usize, _iid: &Guid, _dw: usize) -> Result<usize, Error> {
    Err(Error::Hresult(E_FAIL))
}

fn fail_with_out_of_memory(_this: usize, _iid: &Guid, _dw: usize) -> Result<usize, Error> {
    Err(Error::Hresult(E_OUTOFMEMORY))
}

#[test]
fn iunknown_guid_has_the_wine_value() {
    assert_eq!(
        IID_IUNKNOWN,
        Guid {
            data1: 0,
            data2: 0,
            data3: 0,
            data4: [0xc0, 0, 0, 0, 0, 0, 0, 0x46],
        }
    );
}

#[test]
fn iunknown_returns_the_first_entry_offset_whatever_the_table_holds() {
    let entries = [offset(Some(IID_A), 8), offset(Some(IID_B), 16)];
    assert_eq!(
        internal_query_interface(0x1000, &entries, &IID_IUNKNOWN),
        Ok(Resolved::Offset(8))
    );
}

#[test]
fn iunknown_ignores_the_first_entry_target() {
    let entries = [creator(Some(IID_A), 12, fail_with_e_fail)];
    assert_eq!(
        internal_query_interface(0x1000, &entries, &IID_IUNKNOWN),
        Ok(Resolved::Offset(12))
    );
}

#[test]
fn iunknown_with_an_empty_table_is_no_interface() {
    let entries: [IntMapEntry<usize>; 0] = [];
    assert_eq!(
        internal_query_interface(0x1000, &entries, &IID_IUNKNOWN),
        Err(Error::Hresult(E_NOINTERFACE))
    );
}

#[test]
fn exact_iid_returns_its_offset() {
    let entries = [offset(Some(IID_A), 8), offset(Some(IID_B), 16)];
    assert_eq!(
        internal_query_interface(0x1000, &entries, &IID_B),
        Ok(Resolved::Offset(16))
    );
}

#[test]
fn unmatched_iid_is_no_interface() {
    let entries = [offset(Some(IID_A), 8), offset(Some(IID_B), 16)];
    assert_eq!(
        internal_query_interface(0x1000, &entries, &IID_C),
        Err(Error::Hresult(E_NOINTERFACE))
    );
}

#[test]
fn wildcard_offset_matches_any_iid() {
    let entries = [offset(None, 24)];
    assert_eq!(
        internal_query_interface(0x1000, &entries, &IID_A),
        Ok(Resolved::Offset(24))
    );
}

#[test]
fn first_matching_entry_wins() {
    let entries = [offset(Some(IID_A), 8), offset(None, 16)];
    assert_eq!(
        internal_query_interface(0x1000, &entries, &IID_A),
        Ok(Resolved::Offset(8))
    );
    assert_eq!(
        internal_query_interface(0x1000, &entries, &IID_B),
        Ok(Resolved::Offset(16))
    );
}

#[test]
fn creator_gets_this_iid_and_dw() {
    let entries = [creator(Some(IID_A), 4, add_this_and_dw)];
    assert_eq!(
        internal_query_interface(100, &entries, &IID_A),
        Ok(Resolved::Created(104))
    );
}

#[test]
fn creator_gets_the_queried_iid() {
    let entries = [creator(None, 0, answer_only_for_b)];
    assert_eq!(
        internal_query_interface(0x1000, &entries, &IID_B),
        Ok(Resolved::Created(1))
    );
    assert_eq!(
        internal_query_interface(0x1000, &entries, &IID_C),
        Err(Error::Hresult(E_NOINTERFACE))
    );
}

#[test]
fn specific_creator_failure_is_returned_without_trying_later_entries() {
    let entries = [
        creator(Some(IID_A), 0, fail_with_e_fail),
        offset(Some(IID_A), 8),
    ];
    assert_eq!(
        internal_query_interface(0x1000, &entries, &IID_A),
        Err(Error::Hresult(E_FAIL))
    );
}

#[test]
fn wildcard_creator_failure_falls_through_to_later_entries() {
    let entries = [creator(None, 0, fail_with_e_fail), offset(Some(IID_A), 8)];
    assert_eq!(
        internal_query_interface(0x1000, &entries, &IID_A),
        Ok(Resolved::Offset(8))
    );
}

#[test]
fn wildcard_creator_success_stops_the_search() {
    let entries = [creator(None, 0, succeed_with_seven), offset(None, 8)];
    assert_eq!(
        internal_query_interface(0x1000, &entries, &IID_A),
        Ok(Resolved::Created(7))
    );
}

#[test]
fn last_wildcard_failure_code_is_returned_when_nothing_matches() {
    let entries = [
        creator(None, 0, fail_with_e_fail),
        creator(None, 0, fail_with_out_of_memory),
        offset(Some(IID_B), 8),
    ];
    assert_eq!(
        internal_query_interface(0x1000, &entries, &IID_A),
        Err(Error::Hresult(E_OUTOFMEMORY))
    );
}

#[test]
fn empty_table_is_no_interface() {
    let entries: [IntMapEntry<usize>; 0] = [];
    assert_eq!(
        internal_query_interface(0x1000, &entries, &IID_A),
        Err(Error::Hresult(E_NOINTERFACE))
    );
}
