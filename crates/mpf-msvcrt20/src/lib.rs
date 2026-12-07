//! Port of the portable logic in Wine's `dlls/msvcrt20/msvcrt20.c` and `dlls/msvcrt20/msvcrt20.spec`.
//!
//! Ported:
//! - `MSVCRT20__getmainargs` and `MSVCRT20__wgetmainargs` (exported as `__getmainargs` and
//!   `__wgetmainargs`): [`getmainargs`] and [`wgetmainargs`]. `new_mode` reaches the CRT by address
//!   of a local copy, so the CRT's writes through it are not seen by the caller.
//! - `MSVCRT20__matherr` (exported as `_matherr`): [`matherr`], which returns 0.
//! - The two `@ stub` exports, `??_EIostream_init@@QAEPAXI@Z` and `??_GIostream_init@@QAEPAXI@Z`:
//!   [`vector_deleting_dtor_iostream_init`] and [`scalar_deleting_dtor_iostream_init`], and the
//!   `__wine_spec_unimplemented_stub` record they raise: [`wine_spec_unimplemented_stub`],
//!   [`StubException`], [`EXCEPTION_WINE_STUB`] and [`EXCEPTION_NONCONTINUABLE`].
//!
//! Forwarded to the ported `mpf-msvcrt` implementation under the spec's export name. Each
//! `msvcrt.dll` forward whose target is ported is re-exported below; the name shown is the export
//! name, and `as` marks an export whose name differs from the port's:
//! - byte and wide strings, memory, and parsing, from `mpf_msvcrt`: `atoi`, `atol`, `memchr`,
//!   `memcmp`, `memcpy`, `memmove`, `memset`, `strcat`, `strchr`, `strcmp`, `strcpy`, `strcspn`,
//!   `strncat`, `strncmp`, `strncpy`, `strpbrk`, `strrchr`, `strspn`, `strstr`, `strtol`,
//!   `strtoul`, `_memccpy`, `_memicmp`, `_strdup`, `_stricmp`, `_strlwr`, `_strnicmp`, `_strnset`,
//!   `_strrev`, `_strset`, `_strupr`, `_swab`, `_wcsdup`, `_wcsicmp`, `_wcslwr`, `_wcsnicmp`,
//!   `_wcsnset`, `_wcsrev`, `_wcsset`, `_wcsupr`, and the `wcs*` set: `wcscat`, `wcschr`,
//!   `wcscmp`, `wcscpy`, `wcscspn`, `wcslen`, `wcsncat`, `wcsncmp`, `wcsncpy`, `wcspbrk`,
//!   `wcsrchr`, `wcsspn`, `wcsstr`, `wcstol`.
//! - ctype, from `mpf_msvcrt::ctype`: `isalnum`, `isalpha`, `iscntrl`, `isdigit`, `isgraph`,
//!   `islower`, `isprint`, `ispunct`, `isspace`, `isupper`, `isxdigit`, `tolower`, `toupper`,
//!   `_isctype`, `_tolower`, `_toupper`.
//! - math, from `mpf_msvcrt::math`: `abs`, `div`, `labs`, `ldiv`, `_cabs`, `_chgsign`, `_finite`,
//!   `_fpclass`, `_isnan`, `_lrotl`, `_lrotr`, `_rotl`, `_rotr`.
//! - `bsearch` and `qsort`, from `mpf_msvcrt::misc`.
//! - `rand` and `srand` are not re-exported. In the port they are methods on `mpf_msvcrt::Rand`,
//!   which holds the seed, so a free function would need a global seed that the port does not have.
//!
//! Stub-only (no port counterpart, so no code runs):
//! - The forwards to `msvcirt.dll`, 426 of them: 424 are mangled C++ iostream names (`??0`, `??1`,
//!   and similar) and two are `_mtlock` and `_mtunlock`. `mpf-msvcrt` has no iostream or lock code,
//!   so the loader is the only resolver for these.
//! - The `msvcrt.dll` forwards whose targets `mpf-msvcrt` does not port, such as `printf`, `fopen`
//!   and `localtime`. The PE loader resolves them, and this DLL has no code for them.
//! - The `@ extern` data forwards and the `# extern _fileinfo` comment line.
//! - The `__cdecl` calling convention, and the CRT's own `__getmainargs`, `__wgetmainargs` and
//!   `_matherr`: the CRT call is a closure argument, as `allocproc` is in `mpf-fontsub`.

mod mainargs;
mod matherr;
mod stub;

pub use mainargs::{getmainargs, wgetmainargs};
pub use matherr::matherr;
pub use mpf_msvcrt::ctype::{
    isalnum, isalpha, iscntrl, isctype as _isctype, isdigit, isgraph, islower, isprint, ispunct,
    isspace, isupper, isxdigit, tolower as _tolower, tolower, toupper as _toupper, toupper,
};
pub use mpf_msvcrt::math::{
    abs, cabs as _cabs, chgsign as _chgsign, div, finite as _finite, fpclass as _fpclass,
    isnan as _isnan, labs, ldiv, lrotl as _lrotl, lrotr as _lrotr, rotl as _rotl, rotr as _rotr,
};
pub use mpf_msvcrt::misc::{bsearch, qsort};
pub use mpf_msvcrt::{
    atoi, atol, memccpy as _memccpy, memchr, memcmp, memcpy, memicmp as _memicmp, memmove, memset,
    strcat, strchr, strcmp, strcpy, strcspn, strdup as _strdup, stricmp as _stricmp,
    strlwr as _strlwr, strncat, strncmp, strncpy, strnicmp as _strnicmp, strnset as _strnset,
    strpbrk, strrchr, strrev as _strrev, strset as _strset, strspn, strstr, strtol, strtoul,
    strupr as _strupr, swab as _swab, wcscat, wcschr, wcscmp, wcscpy, wcscspn, wcsdup as _wcsdup,
    wcsicmp as _wcsicmp, wcslen, wcslwr as _wcslwr, wcsncat, wcsncmp, wcsncpy,
    wcsnicmp as _wcsnicmp, wcsnset as _wcsnset, wcspbrk, wcsrchr, wcsrev as _wcsrev,
    wcsset as _wcsset, wcsspn, wcsstr, wcstol, wcsupr as _wcsupr,
};
pub use stub::{
    scalar_deleting_dtor_iostream_init, vector_deleting_dtor_iostream_init,
    wine_spec_unimplemented_stub, StubException, EXCEPTION_NONCONTINUABLE, EXCEPTION_WINE_STUB,
};

#[cfg(test)]
mod oracle_checks;

#[cfg(test)]
mod edge_checks;
