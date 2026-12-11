//! Integration coverage for the status-returning atom pin operation.
//!
//! Wine 11.22 source: `dlls/ntdll/atom.c`, `RtlPinAtomInAtomTable`.

use mpf_ntdll::atom::{
    rtl_pin_atom_in_atom_table, AtomError, AtomInfo, AtomName, AtomTable, RtlAtom, MAXINTATOM,
};
use mpf_ntdll::ntstatus::{STATUS_INVALID_PARAMETER, STATUS_SUCCESS, STATUS_WAS_LOCKED};

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().collect()
}

#[test]
fn pin_null_atom_table_returns_invalid_parameter() {
    assert_eq!(
        rtl_pin_atom_in_atom_table(None, MAXINTATOM),
        STATUS_INVALID_PARAMETER
    );
}

#[test]
fn pin_returns_success_for_live_integer_and_unknown_atoms() {
    let mut table = AtomTable::new(37);

    assert_eq!(
        rtl_pin_atom_in_atom_table(Some(&mut table), 42),
        STATUS_SUCCESS,
        "pinning an integer atom succeeds without changing table state"
    );

    let unknown_atom: RtlAtom = MAXINTATOM;
    assert_eq!(
        rtl_pin_atom_in_atom_table(Some(&mut table), unknown_atom),
        STATUS_SUCCESS,
        "pinning an unused string atom is a successful no-op"
    );
    assert_eq!(
        table.add(AtomName::Str(&wide("created after pin"))),
        Ok(unknown_atom),
        "the first atom slot remains available after the no-op pin"
    );
    assert_eq!(
        table.query(unknown_atom, None),
        Ok(AtomInfo {
            ref_count: 1,
            pin_count: 0,
            name_len: 0,
        }),
        "an unused atom was not pinned for its later allocation"
    );
    let live_atom = MAXINTATOM + 1;
    assert_eq!(table.add(AtomName::Str(&wide("live atom"))), Ok(live_atom));
    assert_eq!(
        rtl_pin_atom_in_atom_table(Some(&mut table), live_atom),
        STATUS_SUCCESS,
        "pinning a live string atom succeeds"
    );
    assert_eq!(table.delete(unknown_atom), Ok(()));
    assert_eq!(
        table.query(live_atom, None),
        Ok(AtomInfo {
            ref_count: 1,
            pin_count: 1,
            name_len: 0,
        })
    );
    assert_eq!(
        table.delete(live_atom).map_err(AtomError::status),
        Err(STATUS_WAS_LOCKED)
    );
}
