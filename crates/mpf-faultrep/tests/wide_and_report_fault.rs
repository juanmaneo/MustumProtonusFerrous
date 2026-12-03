//! Public-API tests for `AddERExcludedApplicationW` and `ReportFault`, from the Wine oracle rows W01 to W22.

use mpf_faultrep::{
    excluded_application_value_name, report_fault, ERROR_INVALID_PARAMETER, EXCLUSION_LIST_KEY,
    EXCLUSION_VALUE_DATA, FRRV_OK,
};

fn w(text: &str) -> Vec<u16> {
    text.encode_utf16().collect()
}

#[test]
fn value_names_match_wine_oracle() {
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
        let actual = excluded_application_value_name(Some(buffer.as_slice())).map(<[u16]>::to_vec);
        assert_eq!(actual, expected.map(w), "W{:02} {name:?}", index + 1);
    }
}

#[test]
fn null_name_is_rejected() {
    assert_eq!(
        excluded_application_value_name(None),
        Err(ERROR_INVALID_PARAMETER),
        "a null name must fail"
    );
}

#[test]
fn registry_target_matches_wine_oracle() {
    assert_eq!(
        EXCLUSION_LIST_KEY, "Software\\Microsoft\\PCHealth\\ErrorReporting\\ExclusionList",
        "key must match Wine"
    );
    assert_eq!(EXCLUSION_VALUE_DATA, 1, "data must be DWORD 1");
}

#[test]
fn report_fault_matches_wine_stub() {
    assert_eq!(FRRV_OK, 0, "frrvOk is the first variant");
    assert_eq!(report_fault(None, 0), FRRV_OK, "null pointer ignored");
    assert_eq!(
        report_fault(Some(0x1234), u32::MAX),
        FRRV_OK,
        "arguments ignored"
    );
}
