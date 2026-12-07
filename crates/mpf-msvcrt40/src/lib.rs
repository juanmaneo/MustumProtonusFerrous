//! Port of the portable logic in Wine's `dlls/msvcrt40/msvcrt40.spec` and `dlls/msvcrt40/Makefile.in`.
//!
//! `dlls/msvcrt40/` has no `.c`, `.idl`, `.rc` or `.tlb` sources. Its spec defines 1164 exports:
//! 1162 forwards (728 to `msvcrt.dll`, 434 to `msvcirt.dll`) and two `@ stub` exports. The port
//! models the export table, the forward of each entry, the stub records and the DLL name. The
//! verdict is partial because the DLL has no code of its own.
//!
//! Ported:
//! - `msvcrt40.spec` export table: [`EXPORTS`], [`Export`], [`ExportKind`], [`find_export`]
//! - the forward of each export: [`forward`], [`Forward`]
//! - `@ stub` records: [`StubException`] and [`wine_spec_unimplemented_stub`], plus one helper per
//!   stub export: [`iostream_init_vector_deleting_dtor`] and [`iostream_init_scalar_deleting_dtor`]
//! - `MODULE = msvcrt40.dll` from `Makefile.in`: [`MSVCRT40_DLL_NAME`]
//!
//! Forwarded to the ported `mpf-msvcrt` implementation under the spec's export name. The
//! `msvcrt.dll` forwards whose targets `mpf-msvcrt` ports are re-exported below. The set is the
//! same 85 names as `mpf-msvcrt20`, with the same `as` renames:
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
//! - The forwards to `msvcirt.dll`, 434 of them: 432 are mangled C++ iostream names and two are
//!   `_mtlock` and `_mtunlock`. `mpf-msvcrt` has no iostream or lock code.
//! - The `msvcrt.dll` forwards whose targets `mpf-msvcrt` does not port, such as `printf`, `fopen`
//!   and `localtime`. The loader resolves them; this crate has no code for them.
//!
//! Skipped:
//! - The ordinals. Winebuild numbers the entries from 1 in spec order (`assign_ordinals` in
//!   `tools/winebuild/parser.c`), and the table keeps spec order.
//! - The `-norelay` and `-ret64` flags on 12 forwards. Winebuild emits no relay for a forward
//!   (`tools/winebuild/spec32.c`), so the flags change nothing here.
//! - The `-private` flag on `atexit`. Winebuild leaves private entries out of the import list
//!   (`tools/winebuild/import.c`). The table keeps `atexit` as a forward.
//! - The argument lists, which describe the forwarded functions.

mod exports;
mod stub;

pub use exports::{find_export, forward, Export, ExportKind, Forward, EXPORTS};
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
    iostream_init_scalar_deleting_dtor, iostream_init_vector_deleting_dtor,
    wine_spec_unimplemented_stub, StubException, EXCEPTION_NONCONTINUABLE, EXCEPTION_WINE_STUB,
    MSVCRT40_DLL_NAME,
};

#[cfg(test)]
mod oracle_checks;

#[cfg(test)]
mod edge_checks;
