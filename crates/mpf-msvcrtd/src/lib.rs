//! Source-grounded subset of Wine's `dlls/msvcrtd/debug.c` and build contract.
//!
//! The two debug setters preserve and replace their C global values. The
//! remaining modeled debug entry points match the deterministic return values
//! in Wine's source; other runtime exports are not included.
//!
//! Forwarded to `mpf-msvcrt`, re-exported under the spec export name. An `as` in the re-export marks
//! a spec name that differs from the port's name. Forwarded exports (90): `_atoi64`, `_cabs`,
//! `_chgsign`, `_finite`, `_fpclass`, `_i64toa`, `_i64tow`, `_isctype`, `_isnan`, `_lrotl`,
//! `_lrotr`, `_mbsdup`, `_memccpy`, `_memicmp`, `_rotl`, `_rotr`, `_strcmpi`, `_strdup`, `_stricmp`,
//! `_strlwr`, `_strnicmp`, `_strnset`, `_strrev`, `_strset`, `_strupr`, `_swab`, `_ui64toa`,
//! `_ui64tow`, `_wcsdup`, `_wcsicmp`, `_wcslwr`, `_wcsnicmp`, `_wcsnset`, `_wcsrev`, `_wcsset`,
//! `_wcsupr`, `abs`, `atoi`, `atol`, `bsearch`, `div`, `isalnum`, `isalpha`, `iscntrl`, `isdigit`,
//! `isgraph`, `islower`, `isprint`, `ispunct`, `isspace`, `isupper`, `isxdigit`, `labs`, `ldiv`,
//! `memchr`, `memcmp`, `memcpy`, `memmove`, `memset`, `qsort`, `strcat`, `strchr`, `strcmp`,
//! `strcpy`, `strcspn`, `strncat`, `strncmp`, `strncpy`, `strpbrk`, `strrchr`, `strspn`, `strstr`,
//! `strtol`, `strtoul`, `tolower`, `toupper`, `wcscat`, `wcschr`, `wcscmp`, `wcscpy`, `wcscspn`,
//! `wcslen`, `wcsncat`, `wcsncmp`, `wcsncpy`, `wcspbrk`, `wcsrchr`, `wcsspn`, `wcsstr`, `wcstol`.
//!
//! Own code, in the private `own` module, ported from Wine's C source and tested in `tests/suite` (4
//! exports): `_tolower`, `_toupper`, `_wtoi64`, `wcstoul`.
//!
//! Unported: 575 identifier exports, by name pattern (internal `__` 59, other `_` 376, plain 140).
//! Not counted here: 33 `@ stub` entries and 46 `@ extern` entries, which have no code, and 46
//! mangled C++ names (`??...`).
//!
//! Divergences from Wine that this crate does not fix:
//! - `_i64toa`, `_ui64toa`, `_i64tow` and `_ui64tow` return the digits as an owned `Vec`, or `None`
//!   for a radix outside `2..=36`. Wine writes into a caller buffer; that ABI is not modeled.

use std::sync::atomic::{AtomicI32, Ordering};

pub const MODULE: &str = "msvcrtd.dll";
pub const PARENT_SOURCE: &str = "../msvcrt";
pub const ARCHITECTURE: &str = "i386";
pub const SPEC_EXPORT_DECLARATIONS: usize = 794;
pub const SPEC_STUB_DECLARATIONS: usize = 33;
pub const SOURCE_FILES: usize = 33;
pub const INITIAL_CRT_ASSERT_BUSY: i32 = -1;
pub const INITIAL_CRT_BREAK_ALLOC: i32 = -1;
pub const INITIAL_CRT_DBG_FLAG: i32 = 0;

static CRT_BREAK_ALLOC: AtomicI32 = AtomicI32::new(INITIAL_CRT_BREAK_ALLOC);
static CRT_DBG_FLAG: AtomicI32 = AtomicI32::new(INITIAL_CRT_DBG_FLAG);

mod exports;

pub use exports::{resolve_export_target, Export, ExportTarget, EXPORTS};

/// Current value of Wine's `_crtAssertBusy` global (initialized to `-1`).
pub const fn crt_assert_busy() -> i32 {
    INITIAL_CRT_ASSERT_BUSY
}

/// Current value of Wine's `_crtBreakAlloc` global.
pub fn crt_break_alloc() -> i32 {
    CRT_BREAK_ALLOC.load(Ordering::SeqCst)
}

/// Current value of Wine's `_crtDbgFlag` global.
pub fn crt_dbg_flag() -> i32 {
    CRT_DBG_FLAG.load(Ordering::SeqCst)
}

/// Model `_CrtSetBreakAlloc`: set the allocation number and return its old value.
pub fn crt_set_break_alloc(new_value: i32) -> i32 {
    CRT_BREAK_ALLOC.swap(new_value, Ordering::SeqCst)
}

/// Model `_CrtSetDbgFlag`: set the debug flags and return their old value.
pub fn crt_set_dbg_flag(new_value: i32) -> i32 {
    CRT_DBG_FLAG.swap(new_value, Ordering::SeqCst)
}

/// Wine's `_CrtSetDumpClient` discards the callback and returns null.
pub const fn crt_set_dump_client(_dump_client: Option<usize>) -> Option<usize> {
    None
}

/// Wine's `_CrtSetReportHook` discards the callback and returns null.
pub const fn crt_set_report_hook(_report_hook: Option<usize>) -> Option<usize> {
    None
}

/// Wine's `_CrtSetReportMode` currently returns zero without storing a mode.
pub const fn crt_set_report_mode(_report_type: i32, _report_mode: i32) -> i32 {
    0
}

/// Wine's `_CrtDbgReport` is a no-op returning zero.
pub const fn crt_dbg_report() -> i32 {
    0
}

/// Wine's `_CrtDumpMemoryLeaks` is a no-op returning zero.
pub const fn crt_dump_memory_leaks() -> i32 {
    0
}

/// Wine's `_CrtCheckMemory` reports success.
pub const fn crt_check_memory() -> bool {
    true
}

mod own;

pub use mpf_msvcrt::ctype::{
    isalnum, isalpha, iscntrl, isctype as _isctype, isdigit, isgraph, islower, isprint, ispunct,
    isspace, isupper, isxdigit, tolower, toupper,
};
pub use mpf_msvcrt::math::{
    abs, cabs as _cabs, chgsign as _chgsign, div, finite as _finite, fpclass as _fpclass,
    isnan as _isnan, labs, ldiv, lrotl as _lrotl, lrotr as _lrotr, rotl as _rotl, rotr as _rotr,
};
pub use mpf_msvcrt::misc::{bsearch, qsort};
pub use mpf_msvcrt::{
    atoi, atoi64 as _atoi64, atol, format_i64 as _i64toa, format_i64_wide as _i64tow,
    format_u64 as _ui64toa, format_u64_wide as _ui64tow, memccpy as _memccpy, memchr, memcmp,
    memcpy, memicmp as _memicmp, memmove, memset, strcat, strchr, strcmp, strcpy, strcspn,
    strdup as _mbsdup, strdup as _strdup, stricmp as _strcmpi, stricmp as _stricmp,
    strlwr as _strlwr, strncat, strncmp, strncpy, strnicmp as _strnicmp, strnset as _strnset,
    strpbrk, strrchr, strrev as _strrev, strset as _strset, strspn, strstr, strtol, strtoul,
    strupr as _strupr, swab as _swab, wcscat, wcschr, wcscmp, wcscpy, wcscspn, wcsdup as _wcsdup,
    wcsicmp as _wcsicmp, wcslen, wcslwr as _wcslwr, wcsncat, wcsncmp, wcsncpy,
    wcsnicmp as _wcsnicmp, wcsnset as _wcsnset, wcspbrk, wcsrchr, wcsrev as _wcsrev,
    wcsset as _wcsset, wcsspn, wcsstr, wcstol, wcsupr as _wcsupr,
};
pub use own::{_tolower, _toupper, _wtoi64, wcstoul};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn debug_setters_return_old_values_and_update_state() {
        assert_eq!(crt_set_break_alloc(1234), INITIAL_CRT_BREAK_ALLOC);
        assert_eq!(crt_set_break_alloc(-1), 1234);
        assert_eq!(crt_set_dbg_flag(0x21), INITIAL_CRT_DBG_FLAG);
        assert_eq!(crt_set_dbg_flag(0), 0x21);
    }

    #[test]
    fn debug_noop_entry_points_match_source_returns() {
        assert_eq!(crt_set_dump_client(Some(0x1234)), None);
        assert_eq!(crt_set_report_hook(Some(0x5678)), None);
        assert_eq!(crt_set_report_mode(1, 2), 0);
        assert_eq!(crt_dbg_report(), 0);
        assert_eq!(crt_dump_memory_leaks(), 0);
        assert!(crt_check_memory());
    }

    #[test]
    fn pinned_build_and_spec_contract() {
        assert_eq!(MODULE, "msvcrtd.dll");
        assert_eq!(PARENT_SOURCE, "../msvcrt");
        assert_eq!(ARCHITECTURE, "i386");
        assert_eq!(SPEC_EXPORT_DECLARATIONS, 794);
        assert_eq!(SPEC_STUB_DECLARATIONS, 33);
        assert_eq!(SOURCE_FILES, 33);
        assert_eq!(INITIAL_CRT_ASSERT_BUSY, -1);
    }
}
