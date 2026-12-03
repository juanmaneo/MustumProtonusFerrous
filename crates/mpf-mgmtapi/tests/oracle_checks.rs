//! Oracle-derived test vectors for the ported mgmtapi logic.
//!
//! Vectors were captured by compiling the verbatim Wine C bodies of `SnmpMgrOpen` and
//! `SnmpMgrTrapListen` (`dlls/mgmtapi/mgmtapi.c`) and `__wine_spec_unimplemented_stub`
//! (`dlls/ntdll/exception.c`) with `gcc -fsanitize=address,undefined -g` under
//! `target/canon/mgmtapi/`, and running the harness. The 16 printed rows were all clean under
//! ASan and UBSan, so none is excluded.

use mpf_mgmtapi::*;

fn raised(module: &'static str, function: &'static str) -> StubException {
    StubException {
        code: 0x8000_0100,
        flags: 0x01,
        number_parameters: 2,
        module,
        function,
    }
}

#[test]
fn oracle_snmp_mgr_open_rows() {
    let host = c"public-host";
    let community = c"public";
    let empty = c"";
    for (hostname, name, timeout, retries) in [
        (Some(host), Some(community), 1000, 3),
        (None, None, 0, 0),
        (Some(empty), Some(empty), -1, -1),
        (Some(host), None, i32::MAX, i32::MIN),
        (None, Some(community), 5, 0),
    ] {
        assert!(
            snmp_mgr_open(hostname, name, timeout, retries).is_none(),
            "Wine returns NULL for every input"
        );
    }
}

#[test]
fn trap_listen_reports_typed_failure_without_an_output_slot() {
    let mut last_error = 999;
    let error = snmp_mgr_trap_listen(None, &mut last_error)
        .expect_err("Wine returns FALSE for a NULL output slot");
    assert_eq!(last_error, 120, "Wine overwrites the previous last error");
    assert_eq!(error, TrapListenError::CallNotImplemented);
    assert_eq!(
        error.last_error(),
        120,
        "Wine stores ERROR_CALL_NOT_IMPLEMENTED"
    );
}

#[test]
fn trap_listen_leaves_output_untouched() {
    let mut handle = 0x1234;
    let mut last_error = 0;
    let error = snmp_mgr_trap_listen(Some(&mut handle), &mut last_error)
        .expect_err("Wine returns FALSE with an output slot");
    assert_eq!(
        error.last_error(),
        120,
        "Wine stores ERROR_CALL_NOT_IMPLEMENTED"
    );
    assert_eq!(handle, 0x1234, "Wine does not write to the output slot");
    assert_eq!(last_error, 120, "Wine sets last error with an output slot");
}

#[test]
fn oracle_stub_rows() {
    // row 10 SnmpMgrClose -> raise code=0x8000_0100u32 as i32 flags=0x1 nargs=2 p0=mgmtapi.dll p1=SnmpMgrClose
    assert_eq!(snmp_mgr_close(), raised("mgmtapi.dll", "SnmpMgrClose"));
    // row 11 SnmpMgrCtl -> raise code=0x8000_0100u32 as i32 flags=0x1 nargs=2 p0=mgmtapi.dll p1=SnmpMgrCtl
    assert_eq!(snmp_mgr_ctl(), raised("mgmtapi.dll", "SnmpMgrCtl"));
    // row 12 SnmpMgrGetTrap -> raise code=0x8000_0100u32 as i32 flags=0x1 nargs=2 p0=mgmtapi.dll p1=SnmpMgrGetTrap
    assert_eq!(snmp_mgr_get_trap(), raised("mgmtapi.dll", "SnmpMgrGetTrap"));
    // row 13 SnmpMgrGetTrapEx -> raise code=0x8000_0100u32 as i32 flags=0x1 nargs=2 p0=mgmtapi.dll p1=SnmpMgrGetTrapEx
    assert_eq!(
        snmp_mgr_get_trap_ex(),
        raised("mgmtapi.dll", "SnmpMgrGetTrapEx")
    );
    // row 14 SnmpMgrOidToStr -> raise code=0x8000_0100u32 as i32 flags=0x1 nargs=2 p0=mgmtapi.dll p1=SnmpMgrOidToStr
    assert_eq!(
        snmp_mgr_oid_to_str(),
        raised("mgmtapi.dll", "SnmpMgrOidToStr")
    );
    // row 15 SnmpMgrRequest -> raise code=0x8000_0100u32 as i32 flags=0x1 nargs=2 p0=mgmtapi.dll p1=SnmpMgrRequest
    assert_eq!(snmp_mgr_request(), raised("mgmtapi.dll", "SnmpMgrRequest"));
    // row 16 SnmpMgrStrToOid -> raise code=0x8000_0100u32 as i32 flags=0x1 nargs=2 p0=mgmtapi.dll p1=SnmpMgrStrToOid
    assert_eq!(
        snmp_mgr_str_to_oid(),
        raised("mgmtapi.dll", "SnmpMgrStrToOid")
    );
}
