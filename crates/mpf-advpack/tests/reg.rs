use mpf_advpack::*;
fn w(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}
fn always_fail() -> Hresult {
    E_FAIL
}
fn always_succeed() -> Hresult {
    S_OK
}

#[test]
fn reg_install_quotes_predefined_and_user_strings_in_write_order() {
    for (module, root, expected) in [
        (
            r"C:\Windows\app.dll",
            r"c:\WINDOWS",
            r#""%SystemRoot%\app.dll""#,
        ),
        (
            r"C:\WindowsExtra\app.dll",
            r"C:\Windows",
            r#""%SystemRoot%Extra\app.dll""#,
        ),
        (r"D:\app.dll", r"C:\Windows", r#""D:\app.dll""#),
        (r"D:\app.dll", "", r#""%SystemRoot%D:\app.dll""#),
    ] {
        let entries = [
            (w("_MOD_PATH"), w("override")),
            (w("empty"), w("")),
            (w("quoted"), w("a\"b")),
        ];
        let result = reg_install_strings(&w(module), &w(root), &entries);
        assert_eq!(
            result,
            vec![
                (w("_MOD_PATH"), w(&format!("\"{module}\""))),
                (w("_SYS_MOD_PATH"), w(expected)),
                (w("_MOD_PATH"), w("\"override\"")),
                (w("empty"), w("\"\"")),
                (w("quoted"), w("\"a\"b\"")),
            ]
        );
    }
}

#[test]
fn ocx_registration_ignores_flags_params_and_registration_status() {
    for text in ["\"a,b.ocx\",N,param", "\"a,b.ocx\",I,param", "\"a,b.ocx\""] {
        let plan = parse_register_ocx(&w(text)).unwrap();
        assert_eq!(plan, w("a,b.ocx"));
    }
    assert_eq!(
        parse_register_ocx(&w(",I,param")),
        Err(AdvpackError::Failed)
    );
    assert_eq!(
        invoke_ocx_registration(None::<fn() -> Hresult>),
        Err(AdvpackError::Failed)
    );
    assert_eq!(
        invoke_ocx_registration(Some(always_fail as fn() -> Hresult)),
        Ok(())
    );
    assert_eq!(
        invoke_ocx_registration(Some(always_succeed as fn() -> Hresult)),
        Ok(())
    );
    assert!(!should_register_ocx(None));
    assert!(!should_register_ocx(Some(&w("@missing.ocx"))));
    assert!(should_register_ocx(Some(&w("missing.ocx"))));
    assert!(should_register_ocx(Some(&[])));
}

#[test]
fn reg_install_leaves_module_unchanged_when_system_root_is_longer() {
    let writes = reg_install_strings(&w(r"C:\a"), &w(r"C:\Windows"), &[]);

    assert_eq!(writes[1], (w("_SYS_MOD_PATH"), w(r#""C:\a""#)));
}
