//! Build-contract subset of Wine's `dlls/msvcr110`.
//!
//! The runtime implementation is shared from `../msvcrt`; this module captures
//! the versioned DLL identity and its export/stub inventory from Wine's inputs.
//!
//! Forwarded to `mpf-msvcrt`, re-exported under the spec export name. An `as` in the re-export marks
//! a spec name that differs from the port's name. Forwarded exports (106): `__strncnt`, `_abs64`,
//! `_atoi64`, `_byteswap_uint64`, `_byteswap_ulong`, `_byteswap_ushort`, `_cabs`, `_chgsign`,
//! `_chgsignf`, `_finite`, `_finitef`, `_fpclass`, `_fpclassf`, `_i64toa`, `_i64tow`, `_isctype`,
//! `_isnan`, `_isnanf`, `_lrotl`, `_lrotr`, `_memccpy`, `_memicmp`, `_rotl`, `_rotl64`, `_rotr`,
//! `_rotr64`, `_strdup`, `_stricmp`, `_strlwr`, `_strnicmp`, `_strnset`, `_strrev`, `_strset`,
//! `_strtoi64`, `_strtoui64`, `_strupr`, `_swab`, `_ui64toa`, `_ui64tow`, `_wcsdup`, `_wcsicmp`,
//! `_wcslwr`, `_wcsnicmp`, `_wcsnset`, `_wcsrev`, `_wcsset`, `_wcstoi64`, `_wcstoui64`, `_wcsupr`,
//! `abs`, `atoi`, `atol`, `bsearch`, `div`, `isalnum`, `isalpha`, `iscntrl`, `isdigit`, `isgraph`,
//! `islower`, `isprint`, `ispunct`, `isspace`, `isupper`, `isxdigit`, `labs`, `ldiv`, `llabs`,
//! `memchr`, `memcmp`, `memcpy`, `memmove`, `memset`, `qsort`, `strcat`, `strchr`, `strcmp`,
//! `strcpy`, `strcspn`, `strncat`, `strncmp`, `strncpy`, `strnlen`, `strpbrk`, `strrchr`, `strspn`,
//! `strstr`, `strtol`, `strtoul`, `tolower`, `toupper`, `wcscat`, `wcschr`, `wcscmp`, `wcscpy`,
//! `wcscspn`, `wcslen`, `wcsncat`, `wcsncmp`, `wcsncpy`, `wcsnlen`, `wcspbrk`, `wcsrchr`, `wcsspn`,
//! `wcsstr`, `wcstol`.
//!
//! Own code, in the private `own` module, ported from Wine's C source and tested in `tests/suite` (5
//! exports): `_tolower`, `_toupper`, `_wtoi64`, `lldiv`, `wcstoul`.
//!
//! Unported: 1156 identifier exports, by name pattern (internal `__` 120, locale `_l` 228, other `_`
//! 520, plain 160, secure `_s` 128). Not counted here: 402 `@ stub` entries and 34 `@ extern`
//! entries, which have no code, and 546 mangled C++ names (`??...`).
//!
//! Divergences from Wine that this crate does not fix:
//! - `atoi` and `atol` wrap on overflow, as `mpf-msvcrt` models `msvcrt.dll`. The versioned CRTs
//!   saturate: the `_atoi_l` and `_atol_l` of Wine clamp to the int range (`dlls/msvcrt/string.c`). The msvcrt `atoi` wraps, and `test_atoi` in `dlls/msvcrt/tests/string.c` expects `0` for `"4294967296"`.
//! - `_i64toa`, `_ui64toa`, `_i64tow` and `_ui64tow` return the digits as an owned `Vec`, or `None`
//!   for a radix outside `2..=36`. Wine writes into a caller buffer; that ABI is not modeled.

mod exports;

pub use exports::{resolve_export, ExportTarget, EXPORT_TARGETS};

/// Module name from `Makefile.in`.
pub const MODULE: &str = "msvcr110.dll";
/// Shared runtime source directory from `PARENTSRC`.
pub const PARENT_SOURCE: &str = "../msvcrt";
/// Product version from `VER_PRODUCTVERSION`.
pub const PRODUCT_VERSION: (u16, u16, u16, u16) = (11, 0, 61030, 0);
/// Non-comment, non-blank declarations in `msvcr110.spec`.
pub const SPEC_EXPORT_DECLARATIONS: usize = 2253;
/// Stub declarations in the spec.
pub const SPEC_STUB_DECLARATIONS: usize = 402;

mod own;

pub use mpf_msvcrt::ctype::{
    isalnum, isalpha, iscntrl, isctype as _isctype, isdigit, isgraph, islower, isprint, ispunct,
    isspace, isupper, isxdigit, tolower, toupper,
};
pub use mpf_msvcrt::math::{
    abs, abs64 as _abs64, abs64 as llabs, cabs as _cabs, chgsign as _chgsign,
    chgsignf as _chgsignf, div, finite as _finite, finitef as _finitef, fpclass as _fpclass,
    fpclassf as _fpclassf, isnan as _isnan, isnanf as _isnanf, labs, ldiv, lrotl as _lrotl,
    lrotr as _lrotr, rotl as _rotl, rotl64 as _rotl64, rotr as _rotr, rotr64 as _rotr64,
};
pub use mpf_msvcrt::misc::{
    bsearch, byteswap_uint64 as _byteswap_uint64, byteswap_ulong as _byteswap_ulong,
    byteswap_ushort as _byteswap_ushort, qsort,
};
pub use mpf_msvcrt::{
    atoi, atoi64 as _atoi64, atol, format_i64 as _i64toa, format_i64_wide as _i64tow,
    format_u64 as _ui64toa, format_u64_wide as _ui64tow, memccpy as _memccpy, memchr, memcmp,
    memcpy, memicmp as _memicmp, memmove, memset, strcat, strchr, strcmp, strcpy, strcspn,
    strdup as _strdup, stricmp as _stricmp, strlwr as _strlwr, strncat, strncmp, strncpy,
    strnicmp as _strnicmp, strnlen as __strncnt, strnlen, strnset as _strnset, strpbrk, strrchr,
    strrev as _strrev, strset as _strset, strspn, strstr, strtoi64 as _strtoi64, strtol,
    strtoui64 as _strtoui64, strtoul, strupr as _strupr, swab as _swab, wcscat, wcschr, wcscmp,
    wcscpy, wcscspn, wcsdup as _wcsdup, wcsicmp as _wcsicmp, wcslen, wcslwr as _wcslwr, wcsncat,
    wcsncmp, wcsncpy, wcsnicmp as _wcsnicmp, wcsnlen, wcsnset as _wcsnset, wcspbrk, wcsrchr,
    wcsrev as _wcsrev, wcsset as _wcsset, wcsspn, wcsstr, wcstoi64 as _wcstoi64, wcstol,
    wcstoui64 as _wcstoui64, wcsupr as _wcsupr,
};
pub use own::{_tolower, _toupper, _wtoi64, lldiv, wcstoul};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn module_version_and_spec_inventory_are_pinned() {
        assert_eq!(MODULE, "msvcr110.dll");
        assert_eq!(PARENT_SOURCE, "../msvcrt");
        assert_eq!(PRODUCT_VERSION, (11, 0, 61030, 0));
        assert_eq!(SPEC_EXPORT_DECLARATIONS, 2253);
        assert_eq!(SPEC_STUB_DECLARATIONS, 402);
        const {
            assert!(SPEC_STUB_DECLARATIONS < SPEC_EXPORT_DECLARATIONS);
        }
    }

    #[test]
    fn spec_aliases_resolve_across_export_kinds() {
        assert_eq!(EXPORT_TARGETS.len(), 640);
        assert_eq!(
            resolve_export("??0?$_SpinWait@$00@details@Concurrency@@QAA@P6AXXZ@Z"),
            Some("SpinWait_ctor_yield")
        );
        assert_eq!(resolve_export("__argc"), Some("MSVCRT___argc"));
        assert_eq!(resolve_export("_calloc_crt"), Some("calloc"));
        assert_eq!(resolve_export("malloc"), None);
        assert_eq!(resolve_export("not_a_msvcr110_export"), None);
    }
}
