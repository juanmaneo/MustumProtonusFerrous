//! Build-contract subset of Wine's `dlls/msvcr120`.
//!
//! The runtime implementation is shared from `../msvcrt`; this module captures
//! the versioned DLL identity and its export/stub inventory from Wine's inputs.
//!
//! Forwarded to `mpf-msvcrt`, re-exported under the spec export name. An `as` in the re-export marks
//! a spec name that differs from the port's name. Forwarded exports (124): `__strncnt`, `_abs64`,
//! `_atoi64`, `_byteswap_uint64`, `_byteswap_ulong`, `_byteswap_ushort`, `_cabs`, `_chgsign`,
//! `_chgsignf`, `_dclass`, `_dpcomp`, `_dsign`, `_fdclass`, `_fdpcomp`, `_fdsign`, `_finite`,
//! `_finitef`, `_fpclass`, `_fpclassf`, `_i64toa`, `_i64tow`, `_isctype`, `_isnan`, `_isnanf`,
//! `_ldclass`, `_ldpcomp`, `_ldsign`, `_lrotl`, `_lrotr`, `_memccpy`, `_memicmp`, `_rotl`,
//! `_rotl64`, `_rotr`, `_rotr64`, `_strdup`, `_stricmp`, `_strlwr`, `_strnicmp`, `_strnset`,
//! `_strrev`, `_strset`, `_strtoi64`, `_strtoui64`, `_strupr`, `_swab`, `_ui64toa`, `_ui64tow`,
//! `_wcsdup`, `_wcsicmp`, `_wcslwr`, `_wcsnicmp`, `_wcsnset`, `_wcsrev`, `_wcsset`, `_wcstoi64`,
//! `_wcstoui64`, `_wcsupr`, `abs`, `atoi`, `atol`, `atoll`, `bsearch`, `div`, `isalnum`, `isalpha`,
//! `iscntrl`, `isdigit`, `isgraph`, `islower`, `isprint`, `ispunct`, `isspace`, `isupper`,
//! `isxdigit`, `labs`, `ldiv`, `llabs`, `memchr`, `memcmp`, `memcpy`, `memmove`, `memset`, `qsort`,
//! `strcat`, `strchr`, `strcmp`, `strcpy`, `strcspn`, `strncat`, `strncmp`, `strncpy`, `strnlen`,
//! `strpbrk`, `strrchr`, `strspn`, `strstr`, `strtoimax`, `strtol`, `strtoll`, `strtoul`,
//! `strtoull`, `strtoumax`, `tolower`, `toupper`, `wcscat`, `wcschr`, `wcscmp`, `wcscpy`, `wcscspn`,
//! `wcslen`, `wcsncat`, `wcsncmp`, `wcsncpy`, `wcsnlen`, `wcspbrk`, `wcsrchr`, `wcsspn`, `wcsstr`,
//! `wcstoimax`, `wcstol`, `wcstoll`, `wcstoull`, `wcstoumax`.
//!
//! Own code, in the private `own` module, ported from Wine's C source and tested in `tests/suite`
//! (10 exports): `_tolower`, `_toupper`, `_wtoi64`, `_wtoll`, `imaxdiv`, `lldiv`, `towctrans`,
//! `wcstoul`, `wctrans`, `wctype`.
//!
//! Unported: 1310 identifier exports, by name pattern (internal `__` 121, locale `_l` 245, other `_`
//! 527, plain 289, secure `_s` 128). Not counted here: 465 `@ stub` entries and 34 `@ extern`
//! entries, which have no code, and 550 mangled C++ names (`??...`).
//!
//! Divergences from Wine that this crate does not fix:
//! - `atoi` and `atol` wrap on overflow, as `mpf-msvcrt` models `msvcrt.dll`. The versioned CRTs
//!   saturate: the `_atoi_l` and `_atol_l` of Wine clamp to the int range (`dlls/msvcrt/string.c`). The msvcrt `atoi` wraps, and `test_atoi` in `dlls/msvcrt/tests/string.c` expects `0` for `"4294967296"`.
//! - `_i64toa`, `_ui64toa`, `_i64tow` and `_ui64tow` return the digits as an owned `Vec`, or `None`
//!   for a radix outside `2..=36`. Wine writes into a caller buffer; that ABI is not modeled.

/// Module name from `Makefile.in`.
pub const MODULE: &str = "msvcr120.dll";
/// Shared runtime source directory from `PARENTSRC`.
pub const PARENT_SOURCE: &str = "../msvcrt";
/// Product version from `VER_PRODUCTVERSION`.
pub const PRODUCT_VERSION: (u16, u16, u16, u16) = (12, 0, 40664, 0);
/// Non-comment, non-blank declarations in `msvcr120.spec`.
pub const SPEC_EXPORT_DECLARATIONS: usize = 2497;
/// Stub declarations in the spec.
pub const SPEC_STUB_DECLARATIONS: usize = 465;

/// Export aliases and forwarded targets declared by Wine's `msvcr120.spec`.
pub mod exports;

mod own;

pub use mpf_msvcrt::ctype::{
    isalnum, isalpha, iscntrl, isctype as _isctype, isdigit, isgraph, islower, isprint, ispunct,
    isspace, isupper, isxdigit, tolower, toupper,
};
pub use mpf_msvcrt::math::{
    abs, abs64 as _abs64, abs64 as llabs, cabs as _cabs, chgsign as _chgsign,
    chgsignf as _chgsignf, dclass as _dclass, dclass as _ldclass, div, dpcomp as _dpcomp,
    dpcomp as _ldpcomp, dsign as _dsign, dsign as _ldsign, fdclass as _fdclass,
    fdpcomp as _fdpcomp, fdsign as _fdsign, finite as _finite, finitef as _finitef,
    fpclass as _fpclass, fpclassf as _fpclassf, isnan as _isnan, isnanf as _isnanf, labs, ldiv,
    lrotl as _lrotl, lrotr as _lrotr, rotl as _rotl, rotl64 as _rotl64, rotr as _rotr,
    rotr64 as _rotr64,
};
pub use mpf_msvcrt::misc::{
    bsearch, byteswap_uint64 as _byteswap_uint64, byteswap_ulong as _byteswap_ulong,
    byteswap_ushort as _byteswap_ushort, qsort,
};
pub use mpf_msvcrt::{
    atoi, atoi64 as _atoi64, atoi64 as atoll, atol, format_i64 as _i64toa,
    format_i64_wide as _i64tow, format_u64 as _ui64toa, format_u64_wide as _ui64tow,
    memccpy as _memccpy, memchr, memcmp, memcpy, memicmp as _memicmp, memmove, memset, strcat,
    strchr, strcmp, strcpy, strcspn, strdup as _strdup, stricmp as _stricmp, strlwr as _strlwr,
    strncat, strncmp, strncpy, strnicmp as _strnicmp, strnlen as __strncnt, strnlen,
    strnset as _strnset, strpbrk, strrchr, strrev as _strrev, strset as _strset, strspn, strstr,
    strtoi64 as _strtoi64, strtoi64 as strtoimax, strtoi64 as strtoll, strtol,
    strtoui64 as _strtoui64, strtoui64 as strtoull, strtoui64 as strtoumax, strtoul,
    strupr as _strupr, swab as _swab, wcscat, wcschr, wcscmp, wcscpy, wcscspn, wcsdup as _wcsdup,
    wcsicmp as _wcsicmp, wcslen, wcslwr as _wcslwr, wcsncat, wcsncmp, wcsncpy,
    wcsnicmp as _wcsnicmp, wcsnlen, wcsnset as _wcsnset, wcspbrk, wcsrchr, wcsrev as _wcsrev,
    wcsset as _wcsset, wcsspn, wcsstr, wcstoi64 as _wcstoi64, wcstoi64 as wcstoimax,
    wcstoi64 as wcstoll, wcstol, wcstoui64 as _wcstoui64, wcstoui64 as wcstoull,
    wcstoui64 as wcstoumax, wcsupr as _wcsupr,
};
pub use own::{
    _tolower, _toupper, _wtoi64, _wtoll, imaxdiv, lldiv, towctrans, wcstoul, wctrans, wctype,
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn module_version_and_spec_inventory_are_pinned() {
        assert_eq!(MODULE, "msvcr120.dll");
        assert_eq!(PARENT_SOURCE, "../msvcrt");
        assert_eq!(PRODUCT_VERSION, (12, 0, 40664, 0));
        assert_eq!(SPEC_EXPORT_DECLARATIONS, 2497);
        assert_eq!(SPEC_STUB_DECLARATIONS, 465);
        const {
            assert!(SPEC_STUB_DECLARATIONS < SPEC_EXPORT_DECLARATIONS);
        }
    }
}
