//! Public-API tests for Wine's exception-code diagnostic labels.

use mpf_ntdll::exception::{
    exception_code_name, EXCEPTION_ACCESS_VIOLATION, EXCEPTION_ILLEGAL_INSTRUCTION,
    EXCEPTION_RUST_PANIC,
};

#[test]
fn wine_exception_codes_have_their_diagnostic_names() {
    let cases = [
        (0xC000_013A, "CONTROL_C_EXIT"),
        (0x4001_0005, "DBG_CONTROL_C"),
        (0x4001_0006, "DBG_PRINTEXCEPTION_C"),
        (0x4001_000A, "DBG_PRINTEXCEPTION_WIDE_C"),
        (EXCEPTION_ACCESS_VIOLATION, "EXCEPTION_ACCESS_VIOLATION"),
        (0xC000_008C, "EXCEPTION_ARRAY_BOUNDS_EXCEEDED"),
        (0x8000_0003, "EXCEPTION_BREAKPOINT"),
        (0x8000_0002, "EXCEPTION_DATATYPE_MISALIGNMENT"),
        (0xC000_008D, "EXCEPTION_FLT_DENORMAL_OPERAND"),
        (0xC000_008E, "EXCEPTION_FLT_DIVIDE_BY_ZERO"),
        (0xC000_008F, "EXCEPTION_FLT_INEXACT_RESULT"),
        (0xC000_0090, "EXCEPTION_FLT_INVALID_OPERATION"),
        (0xC000_0091, "EXCEPTION_FLT_OVERFLOW"),
        (0xC000_0092, "EXCEPTION_FLT_STACK_CHECK"),
        (0xC000_0093, "EXCEPTION_FLT_UNDERFLOW"),
        (0x8000_0001, "EXCEPTION_GUARD_PAGE"),
        (
            EXCEPTION_ILLEGAL_INSTRUCTION,
            "EXCEPTION_ILLEGAL_INSTRUCTION",
        ),
        (0xC000_0006, "EXCEPTION_IN_PAGE_ERROR"),
        (0xC000_0094, "EXCEPTION_INT_DIVIDE_BY_ZERO"),
        (0xC000_0095, "EXCEPTION_INT_OVERFLOW"),
        (0xC000_0026, "EXCEPTION_INVALID_DISPOSITION"),
        (0xC000_0008, "EXCEPTION_INVALID_HANDLE"),
        (0xC000_0025, "EXCEPTION_NONCONTINUABLE_EXCEPTION"),
        (0xC000_0096, "EXCEPTION_PRIV_INSTRUCTION"),
        (0x8000_0004, "EXCEPTION_SINGLE_STEP"),
        (0xC000_00FD, "EXCEPTION_STACK_OVERFLOW"),
        (0x8000_0101, "EXCEPTION_WINE_ASSERTION"),
        (0xE06D_7363, "EXCEPTION_WINE_CXX_EXCEPTION"),
        (0x406D_1388, "EXCEPTION_WINE_NAME_THREAD"),
        (0x8000_0100, "EXCEPTION_WINE_STUB"),
        (0x0000_06BA, "RPC_S_SERVER_UNAVAILABLE"),
    ];

    for (code, expected) in cases {
        assert_eq!(exception_code_name(code), expected, "code {code:#010x}");
    }
}

#[test]
fn unrecognised_codes_use_wines_unknown_label() {
    assert_eq!(exception_code_name(0xDEAD_BEEF), "unknown");
    assert_eq!(exception_code_name(EXCEPTION_RUST_PANIC), "unknown");
}

#[test]
fn exception_code_names_require_an_exact_code_match() {
    for code in [0xC000_013B, 0x4001_0007, 0x0000_06BB] {
        assert_eq!(exception_code_name(code), "unknown", "code {code:#010x}");
    }
}
