//! Port of the deterministic, self-contained logic in Wine's `dlls/msvcp90`: value semantics
//! of `basic_string`, `char_traits`, `complex`, the `math.c` scalar helpers and a few
//! C-locale helpers from `locale.c`.
//!
//! Ported:
//! - `wctype`, the case-sensitive class-name to mask lookup: [`wctype`].
//! - `basic_string<char>` / `basic_string<wchar_t>` (`string.c`): the `res` capacity rule of
//!   `_Grow`/`_Tidy`, assign/append/erase/insert/replace/resize/reserve/substr, `compare*`,
//!   `find*`/`rfind`/`find_{first,last}_{of,not_of}`, `at`, `_Copy_s`, `swap`, `max_size` and
//!   concatenation: [`string::BasicString`].
//! - `char_traits<char|wchar_t|unsigned short>` (`string.c`): assign, eq, lt, compare, length,
//!   find, `_Copy_s`, `_Move_s`, assign-n, `to_char_type`, `to_int_type`, `eq_int_type`, `eof`
//!   and `not_eof`: [`char_traits`].
//! - `complex<float>` and `complex<double>` (`math.c`): construction, comparison, the four
//!   arithmetic operators (complex and scalar forms, plus the compound assignments), `abs`,
//!   `arg`, `norm`, `conj`, `polar`, `cos`/`sin`/`tan`, `cosh`/`sinh`/`tanh`, `exp`, `log`,
//!   `log10`, `pow` (complex, scalar and integer exponents), `sqrt` and `_Fabs`:
//!   [`complex::Complex`].
//! - `_Dtest`, `_FDtest`, `_Dscale`, `_FDscale`, `_Exp`, `_FExp`, `_Cosh`, `_Sinh`, `_FCosh`,
//!   `_FSinh`, `_XLgamma` (double and float): [`math`].
//! - `wctrans`, `towctrans`, and `_Strxfrm`/`_Wcsxfrm` for the zero ("C") `_Collvec`:
//!   [`misc`].
//!
//! Skipped:
//! - The C++ ABI: vtables, `thiscall` wrappers, mangled-name aliases and exception objects
//!   (exceptions become `Result`s).
//! - Allocator and out-of-memory paths, `_Yarn`, and the pointer-identity plumbing of the
//!   string constructors.
//! - Threads, mutexes, `_Lockit`, `xtime`, `_Cnd` and the other concurrency helpers.
//! - iostreams (`ios.c`), locale facets, `_Locinfo`, `ctype`/`numpunct`/`num_get`/`num_put`
//!   (they depend on the CRT locale and on iostream state objects), `numeric_limits` tables
//!   and the `long double` variants.
//! - `_Ctraits` wrappers (each is a single libm call) and LCID-dependent collation or case
//!   mapping (`_Strxfrm`/`_Wcsxfrm` with a non-zero locale, `getctype`, `btowc`).
//!
//! Reference quirks that are kept:
//! - `char_traits<wchar_t>::compare` is a `memcmp` on the little-endian bytes of each unit, so
//!   `0x0100` compares less than `0x0001`. The `unsigned short` specialization compares units.
//! - `char_traits<char>::lt` compares as signed `char`; `compare` compares as unsigned bytes.
//! - `_Copy_s` zeroes the whole destination and fails with `ERANGE` when it is too small.
//! - `basic_string::_Grow` over-allocates `new_size | 0xf`, or 1.5 x `res` when that is less
//!   than a 3x growth, and a clear keeps `res`. `reserve` may shrink back to the inline buffer.
//! - `complex<float>` evaluates transcendental functions in `double` and stores `float`.
//! - `complex` division by a zero or NaN operand is `NaN + NaN i`; `_Fabs` of a NaN or zero
//!   returns scale 0.
//! - `_FDtest` widens to `double`, so a subnormal `float` is `FP_NORMAL`.
//!
//! Divergences from C:
//! - Pointers are slices, `size_t` is `usize`, and C++ exceptions `_Xran`/`_Xlen` are
//!   [`string::StringError`]. NULL-pointer invalid-parameter paths are not representable.
//! - An operation that would exceed `npos` returns `LengthError` where C would exhaust memory
//!   or crash; the allocator and `_Grow` themselves are infallible here.
//! - `res` is the logical Wine capacity, not the `Vec` capacity.
//! - `towctrans` maps ASCII only, where C calls the CRT `towupper`/`towlower`.
//! - `complex::powi` negates the exponent with `unsigned_abs`, so `i32::MIN` is defined.
//! - `math::exp` converts the integral exponent with a saturating cast, avoiding C's UB.

pub mod char_traits;
pub mod complex;
pub mod math;
pub mod misc;
pub mod string;

#[cfg(test)]
mod char_traits_checks;
#[cfg(test)]
mod complex_checks;
#[cfg(test)]
mod edge_checks;
#[cfg(test)]
mod math_checks;
#[cfg(test)]
mod misc_checks;
#[cfg(test)]
mod oracle_checks;
#[cfg(test)]
mod string_checks;

/// Returns the MSVCP90 class mask for a recognized C-locale property name.
///
/// The property is a byte string so callers need not provide UTF-8. Like Wine's
/// `wctype`, matching is exact and stops at the first NUL; unknown names return 0.
pub fn wctype(property: &[u8]) -> u16 {
    let end = property
        .iter()
        .position(|&byte| byte == 0)
        .unwrap_or(property.len());

    match &property[..end] {
        b"alnum" => 0x107,
        b"alpha" => 0x103,
        b"cntrl" => 0x020,
        b"digit" => 0x004,
        b"graph" => 0x117,
        b"lower" => 0x002,
        b"print" => 0x157,
        b"punct" => 0x010,
        b"space" => 0x008,
        b"upper" => 0x001,
        b"xdigit" => 0x080,
        _ => 0,
    }
}
