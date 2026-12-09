//! Integration tests for the type layouts of `mpf_ntdll`.
//!
//! Tests named `generated_*` port one check from the `_WIN64` arm of Wine's
//! `dlls/ntdll/tests/generated.c` (`test_pack_*` functions, lines 79-3506).
//! Each test asserts one behaviour: a size, an alignment, or signedness.
//!
//! # Ported checks
//!
//! - `test_pack_ATOM` (`generated.c` line 3120): `TEST_TYPE_SIZE(ATOM, 2)`,
//!   `TEST_TYPE_ALIGN(ATOM, 2)` and `TEST_TYPE_UNSIGNED(ATOM)`, for
//!   `mpf_ntdll::atom::RtlAtom`. 3 checks.
//!
//! # Not covered
//!
//! The `_WIN64` arm has 262 `test_pack_*` functions, with 325 type-size, 470
//! field-offset, 470 field-size, 795 alignment and 53 signedness checks. Only
//! `ATOM` is ported. The rest are not covered for these reasons:
//!
//! - `MEMORY_BASIC_INFORMATION` (7 fields, 23 checks). `virtual_memory`
//!   returns a plain struct without `repr(C)`, so no C layout is reachable.
//! - `RTL_CRITICAL_SECTION` (size 40 and its field offsets).
//!   `critical_section::CriticalSection` has no `repr(C)` and no public layout.
//! - `LARGE_INTEGER`. `large_int` models it as a plain `i64`, with no struct.
//! - `HANDLE` (size 8, align 8). `alpc::Handle` is an enum variant, not a type.
//! - `BOOLEAN` (size 1). The only size constant is the private
//!   `thread::BOOLEAN_LEN`. `bitmap` maps `BOOLEAN` to Rust `bool`, which is not
//!   the same type, so it is not checked as `BOOLEAN`.
//! - `NTSTATUS` and `LONG`. `ntstatus::NtStatus` is an `i32` alias, not checked
//!   as either C type here.
//! - `IMAGE_FUNCTION_ENTRY` (12 bytes). `unwind::RuntimeFunction` is a different
//!   type, and its size constant `RUNTIME_FUNCTION_SIZE` is private.
//! - The remaining Windows-only structs (for example `UNICODE_STRING`,
//!   `OBJECT_ATTRIBUTES`, `LPC` and `ALPC` structs, `CONTEXT`,
//!   `EXCEPTION_RECORD`). Some have a public size constant, but no generated.c
//!   check exists for them, or they have no C-layout type in the crate.
//!
//! Private constants are not tested, so no public test hook is added.

use std::mem::{align_of, size_of};

use mpf_ntdll::atom::RtlAtom;

#[test]
fn generated_atom_size_is_two_bytes() {
    assert_eq!(
        size_of::<RtlAtom>(),
        2,
        "ATOM should be 2 bytes, as in generated.c TEST_TYPE_SIZE(ATOM, 2)"
    );
}

#[test]
fn generated_atom_alignment_is_two_bytes() {
    assert_eq!(
        align_of::<RtlAtom>(),
        2,
        "ATOM should be 2-byte aligned, as in generated.c TEST_TYPE_ALIGN(ATOM, 2)"
    );
}

#[test]
fn generated_atom_is_unsigned() {
    assert_eq!(
        RtlAtom::MIN,
        0,
        "ATOM should be unsigned, as in generated.c TEST_TYPE_UNSIGNED(ATOM): MIN should be 0"
    );
}
