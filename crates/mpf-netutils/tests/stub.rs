#[path = "common/stubs.rs"]
mod stubs;

use mpf_netutils::{StubException, EXCEPTION_NONCONTINUABLE, EXCEPTION_WINE_STUB};
use stubs::STUB_ROWS;

/// Wine 11.22 confirmed the exception record for `NetpwPathType`; the other names follow the spec.
#[test]
fn every_stub_raises_the_wine_stub_record() {
    for (function, helper) in STUB_ROWS {
        assert_eq!(
            helper(),
            StubException {
                code: EXCEPTION_WINE_STUB,
                flags: EXCEPTION_NONCONTINUABLE,
                number_parameters: 2,
                module: "netutils.dll",
                function,
            },
            "{function} should raise the Wine stub record"
        );
    }
}

#[test]
fn stub_constants_match_wine_headers() {
    assert_eq!(
        EXCEPTION_WINE_STUB, 0x8000_0100,
        "EXCEPTION_WINE_STUB from winternl.h"
    );
    assert_eq!(
        EXCEPTION_NONCONTINUABLE, 0x01,
        "EXCEPTION_NONCONTINUABLE from winnt.h"
    );
}
