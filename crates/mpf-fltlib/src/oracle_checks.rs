//! Recorded C-oracle rows for the ported fltlib logic.
//!
//! The 22 expected values below were recorded from the Wine C bodies and `winerror.h`. The prior
//! notes referenced `target/canon/fltlib/` for the capture harness, but those artifacts are not in
//! the current checkout, so the rows can be rerun against Rust but the original harness cannot be
//! independently rerun here.

use super::*;

type ConnectOracleRow<'a> = (
    Option<&'a [u16]>,
    u32,
    Option<&'a [u8]>,
    u32,
    Option<&'a [u8]>,
);

fn name() -> Vec<u16> {
    "MyFilter"
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect()
}

#[test]
fn oracle_hresult_from_win32_rows() {
    // hresult_from_win32 <x> => <hr>
    let rows: [(u32, i32); 11] = [
        (0, 0),
        (1, -2147024895),
        (2, -2147024894),
        (18, -2147024878),
        (50, -2147024846),
        (87, -2147024809),
        (259, -2147024637),
        (2147483647, -2146959361),
        (2147483648, -2147483648),
        (4294967295, -1),
        (65795, -2147024637),
    ];
    for (x, want) in rows {
        assert_eq!(hresult_from_win32(x), want, "input {x}");
    }
}

#[test]
fn oracle_connect_communication_port_rows() {
    // connect name=set opts=0 ctx=0 => hr=-2147467263 port=-1
    // connect name=null opts=7 ctx=16 => hr=-2147467263 port=-1
    // connect name=empty opts=max ctx=max => hr=-2147467263 port=-1
    let name_set = name();
    let name_empty = [0u16];
    let context = [0x5a; 16];
    let security_attributes = [0u8; 8];
    let rows: [ConnectOracleRow<'_>; 3] = [
        (Some(&name_set), 0, None, 0, None),
        (None, 7, Some(&context), 16, Some(&security_attributes)),
        (Some(&name_empty), u32::MAX, Some(&context), u32::MAX, None),
    ];

    for (name, options, context, context_size, security_attributes) in rows {
        let mut port = 0x1234;
        assert_eq!(
            filter_connect_communication_port(
                name,
                options,
                context,
                context_size,
                security_attributes,
                &mut port,
            ),
            -2147467263
        );
        assert_eq!(port, -1);
    }
}

#[test]
fn oracle_find_first_rows() {
    // findfirst class=0 buf=null size=0 => hr=-2147024637
    // findfirst class=1 buf=set size=4 => hr=-2147024637
    assert_eq!(filter_find_first(0, None, 0, None, None), -2147024637);

    let mut buffer = [0x5a; 4];
    let mut bytes_returned = 0x1234_5678;
    let mut handle = 0x1234;
    assert_eq!(
        filter_find_first(
            1,
            Some(&mut buffer),
            4,
            Some(&mut bytes_returned),
            Some(&mut handle),
        ),
        -2147024637
    );
    // Source-derived: fltlib.c does not write any of these output arguments.
    assert_eq!(buffer, [0x5a; 4]);
    assert_eq!(bytes_returned, 0x1234_5678);
    assert_eq!(handle, 0x1234);
}

#[test]
fn oracle_find_close_rows() {
    // findclose handle=null => hr=0
    // findclose handle=0x1234 => hr=0
    assert_eq!(filter_find_close(0), 0);
    assert_eq!(filter_find_close(0x1234), 0);
}

#[test]
fn oracle_load_rows() {
    // load name=null => hr=-2147024846
    // load name=set => hr=-2147024846
    assert_eq!(filter_load(None), -2147024846);
    assert_eq!(filter_load(Some(&name())), -2147024846);
}

#[test]
fn oracle_unload_rows() {
    // unload name=null => hr=-2147024809
    // unload name=set => hr=0
    assert_eq!(filter_unload(None), -2147024809);
    assert_eq!(filter_unload(Some(&name())), 0);
}
