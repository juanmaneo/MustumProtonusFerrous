//! Headless subset of Wine's `dlls/faultrep/faultrep.c` fault-report API.
//!
//! The ported function returns the value name and the last error that Wine's C
//! body computes from its argument, plus the `ReportFault` stub return value.
//! The registry write, non-ASCII ANSI conversion, and report pipeline are not modelled.
//!
//! Ported (partial, the side effects are skipped):
//! - `AddERExcludedApplicationW`: `excluded_application_value_name`; the registry write is skipped, and its key and data are `EXCLUSION_LIST_KEY` and `EXCLUSION_VALUE_DATA`.
//! - `AddERExcludedApplicationA`: `excluded_application_value_name_a`; only ASCII names are converted, because every ANSI code page maps ASCII to the same UTF-16 units. Non-ASCII names are rejected, since the host code-page conversion is not modelled.
//! - `ReportFault`: `report_fault`; Wine's body ignores both arguments and returns `frrvOk`.
//!
//! Skipped:
//! - The 11 other `faultrep.spec` entries (`CreateMinidump*`, `ReportEREvent*`, `ReportFaultDWM`, `ReportFaultFromQueue`, `ReportFaultToQueue`, `ReportHang`, `ReportKernelFault*`): `@ stub` in the spec, not implemented in `faultrep.c`.

/// Win32 `ERROR_INVALID_PARAMETER`, the last error that a failed `AddERExcludedApplicationW` sets.
pub const ERROR_INVALID_PARAMETER: u32 = 87;
/// Win32 `ERROR_NO_UNICODE_TRANSLATION`, returned for ANSI names the port cannot convert.
pub const ERROR_NO_UNICODE_TRANSLATION: u32 = 1113;
/// The key under `HKEY_LOCAL_MACHINE` that `AddERExcludedApplicationW` writes its value to.
pub const EXCLUSION_LIST_KEY: &str = "Software\\Microsoft\\PCHealth\\ErrorReporting\\ExclusionList";
/// The `REG_DWORD` data stored under each excluded application's value name.
pub const EXCLUSION_VALUE_DATA: u32 = 1;
/// Wine's `frrvOk` value from `EFaultRepRetVal`.
pub const FRRV_OK: u32 = 0;

const BACKSLASH: u16 = b'\\' as u16;

/// The code units of a NUL-terminated UTF-16 string, without the terminator.
fn wstr(text: &[u16]) -> &[u16] {
    match text.iter().position(|&c| c == 0) {
        Some(end) => &text[..end],
        None => text,
    }
}

/// Returns the value name that `AddERExcludedApplicationW` registers: the text after the last backslash of `app_file_name`, or the whole name when it has none.
///
/// Returns `ERROR_INVALID_PARAMETER` when the name is null or empty, or when nothing follows its last backslash. A null name has no oracle row, because the C body passes it to `wcsrchr`.
pub fn excluded_application_value_name(app_file_name: Option<&[u16]>) -> Result<&[u16], u32> {
    let name = wstr(app_file_name.ok_or(ERROR_INVALID_PARAMETER)?);
    let value = match name.iter().rposition(|&c| c == BACKSLASH) {
        Some(index) => &name[index + 1..],
        None => name,
    };
    if value.is_empty() {
        Err(ERROR_INVALID_PARAMETER)
    } else {
        Ok(value)
    }
}

/// Returns the value name that `AddERExcludedApplicationA` registers, after converting `app_file_name` to UTF-16.
///
/// The name is cut at its first NUL byte, as a C string is.
///
/// # Errors
///
/// Returns `ERROR_NO_UNICODE_TRANSLATION` when the name has a non-ASCII byte before that NUL, because the host code page is not modelled. Otherwise the errors are those of [`excluded_application_value_name`].
pub fn excluded_application_value_name_a(app_file_name: Option<&[u8]>) -> Result<Vec<u16>, u32> {
    let bytes = app_file_name.ok_or(ERROR_INVALID_PARAMETER)?;
    let end = bytes.iter().position(|&b| b == 0).unwrap_or(bytes.len());
    let name = &bytes[..end];
    if !name.is_ascii() {
        return Err(ERROR_NO_UNICODE_TRANSLATION);
    }
    let wide: Vec<u16> = name.iter().map(|&b| u16::from(b)).collect();
    excluded_application_value_name(Some(&wide)).map(<[u16]>::to_vec)
}

/// Returns Wine's `ReportFault` result.
///
/// The Wine implementation is a stub: it logs the pointer and option value, ignores both, and returns `frrvOk`.
pub fn report_fault(_exception_pointers: Option<usize>, _options: u32) -> u32 {
    FRRV_OK
}

#[cfg(test)]
mod tests {
    use super::*;

    fn w(text: &str) -> Vec<u16> {
        text.encode_utf16().collect()
    }

    #[test]
    fn value_names_match_wine_oracle() {
        // Rows W01 to W22 of target/canon/faultrep/out_faultrep.txt, in input order.
        let cases: [(&str, Result<&str, u32>); 22] = [
            ("game.exe", Ok("game.exe")),
            ("C:\\Games\\Foo\\game.exe", Ok("game.exe")),
            ("C:\\Games\\Foo", Ok("Foo")),
            ("C:\\Games\\Foo\\", Err(ERROR_INVALID_PARAMETER)),
            ("", Err(ERROR_INVALID_PARAMETER)),
            ("\\", Err(ERROR_INVALID_PARAMETER)),
            ("\\\\server\\share\\app.exe", Ok("app.exe")),
            ("tool", Ok("tool")),
            ("game.exe\0junk", Ok("game.exe")),
            ("C:\\a\0\\b", Ok("a")),
            ("\0", Err(ERROR_INVALID_PARAMETER)),
            ("\0\\app.exe", Err(ERROR_INVALID_PARAMETER)),
            ("C:\\\u{e9}\\app\u{e9}.exe", Ok("app\u{e9}.exe")),
            ("a\\b\\c\\d.exe", Ok("d.exe")),
            ("C:/Games/app.exe", Ok("C:/Games/app.exe")),
            ("\\\\", Err(ERROR_INVALID_PARAMETER)),
            ("app.exe\\", Err(ERROR_INVALID_PARAMETER)),
            ("C:\\Program Files\\My App\\app.exe", Ok("app.exe")),
            ("C:\\\u{1F600}.exe", Ok("\u{1F600}.exe")),
            ("game\u{FFFF}", Ok("game\u{FFFF}")),
            ("C:\\x\\\0", Err(ERROR_INVALID_PARAMETER)),
            ("\\app.exe", Ok("app.exe")),
        ];
        for (index, (name, expected)) in cases.into_iter().enumerate() {
            let buffer = w(name);
            let actual =
                excluded_application_value_name(Some(buffer.as_slice())).map(<[u16]>::to_vec);
            assert_eq!(actual, expected.map(w), "W{:02} {name:?}", index + 1);
        }
    }

    #[test]
    fn null_name_is_rejected() {
        assert_eq!(
            excluded_application_value_name(None),
            Err(ERROR_INVALID_PARAMETER)
        );
    }

    #[test]
    fn registry_target_matches_wine_oracle() {
        // The W rows of the oracle record this key, REG_DWORD type 4, size 4 and data 1.
        assert_eq!(
            EXCLUSION_LIST_KEY,
            "Software\\Microsoft\\PCHealth\\ErrorReporting\\ExclusionList"
        );
        assert_eq!(EXCLUSION_VALUE_DATA, 1);
    }

    #[test]
    fn report_fault_matches_wine_stub() {
        // Wine's errorrep.h declares frrvOk as the first EFaultRepRetVal variant, and faultrep.c returns it unconditionally.
        assert_eq!(FRRV_OK, 0);
        assert_eq!(report_fault(None, 0), FRRV_OK);
        assert_eq!(report_fault(Some(0x1234), u32::MAX), FRRV_OK);
    }
}
