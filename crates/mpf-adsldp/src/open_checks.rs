//! Source-derived openobj_OpenDSObject and ldap_ParseDisplayName routing tests.
use crate::fixtures::{narrow, wide};
use crate::hresult_from_win32;
use crate::open::{open_path, parse_display_name, OpenError};

#[test]
fn rootdse_and_namespace_routing() {
    let mut calls = 0;
    let path = wide("LDAP:");
    let result = open_path(&path, |_, _| {
        calls += 1;
        Ok(())
    })
    .unwrap();
    assert!(!result.bound && !result.schema_check_required);
    assert_eq!(calls, 0);
    assert_eq!(result.object, None);
    let path = wide("LDAP://rOoTdSe:389");
    let result = open_path(&path, |host, port| {
        assert_eq!(host, None);
        assert_eq!(port, 389);
        Ok(())
    })
    .unwrap();
    assert!(result.bound && !result.schema_check_required);
    assert_eq!(result.object.map(narrow), Some("rOoTdSe".into()));
    assert_eq!(
        open_path(&wide("LDAP://rootDSE/x"), |_, _| {
            calls += 1;
            Ok(())
        }),
        Err(OpenError::BadPathname)
    );
    assert_eq!(calls, 0);
    assert_eq!(
        open_path(&wide("HTTP://x"), |_, _| Ok(())),
        Err(OpenError::BadPathname)
    );
}

#[test]
fn server_down_retries_default_host_or_creates_virtual_object() {
    let path = wide("LDAP://DC=example:389");
    let mut calls = vec![];
    let result = open_path(&path, |host, port| {
        calls.push((host.map(narrow), port));
        if host.is_some() {
            Err(0x8007203a)
        } else {
            Ok(())
        }
    })
    .unwrap();
    assert_eq!(calls, vec![(Some("DC=example".into()), 389), (None, 389)]);
    assert_eq!(result.host, None);
    assert_eq!(result.object.map(narrow), Some("DC=example:389".into()));
    assert!(result.bound && result.schema_check_required);
    let path = wide("LDAP://schema/user");
    let result = open_path(&path, |_, _| Err(0x8007203a)).unwrap();
    assert_eq!(result.object.map(narrow), Some("schema/user".into()));
    assert_eq!(result.host, None); // No reproduction of Wine's dangling host pointer.
    assert!(!result.bound && !result.schema_check_required);
}

#[test]
fn binding_errors_propagate_and_success_marks_schema_check() {
    for path in ["LDAP://h/x", "LDAP://h", "LDAP://rootDSE"] {
        let mut calls = 0;
        assert_eq!(
            open_path(&wide(path), |_, _| {
                calls += 1;
                Err(0x80070005)
            }),
            Err(OpenError::Bind(0x80070005))
        );
        assert_eq!(calls, 1);
    }
    let mut calls = 0;
    assert_eq!(
        open_path(&wide("LDAP://h"), |_, _| {
            calls += 1;
            Err(0x8007203a)
        }),
        Err(OpenError::Bind(0x8007203a))
    );
    assert_eq!(calls, 2);
    for (path, required) in [
        ("LDAP://h/x", true),
        ("LDAP://h", false),
        ("LDAP://h/rootDSE", false),
    ] {
        assert_eq!(
            open_path(&wide(path), |_, _| Ok(()))
                .unwrap()
                .schema_check_required,
            required
        );
    }
}

#[test]
fn display_name_retries_secure_auth_and_counts_utf16_units() {
    let mut flags = vec![];
    let name = wide("LDAP://😀\0ignored");
    let result = parse_display_name(&name, |text, flag| {
        assert_eq!(text, &name[..9]);
        flags.push(flag);
        if flag == 1 {
            Err(OpenError::Bind(1))
        } else {
            Ok(42)
        }
    });
    assert_eq!(result, Ok((42, 9)));
    assert_eq!(flags, vec![1, 0]);
    let mut calls = 0;
    assert_eq!(
        parse_display_name(&name, |_, _| {
            calls += 1;
            Ok::<_, OpenError>(7)
        }),
        Ok((7, 9))
    );
    assert_eq!(calls, 1);
    assert_eq!(
        parse_display_name(&name, |_, flag| Err::<(), _>(OpenError::Bind(flag))),
        Err(OpenError::Bind(0))
    );
}

#[test]
fn hresult_conversion_keeps_success_and_already_negative_codes() {
    for (input, expected) in [
        (0, 0),
        (8250, 0x8007203a),
        (0x123456, 0x80073456),
        (0x80005000, 0x80005000),
        (u32::MAX, u32::MAX),
    ] {
        assert_eq!(hresult_from_win32(input), expected);
    }
}
