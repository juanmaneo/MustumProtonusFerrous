//! Public lifecycle cases based on Wine 11.22 dlls/user32/tests/class.c.

use std::io::ErrorKind;

use mpf_user32::{
    create_window, create_window_ex_w, destroy_window, get_class_atom, get_class_info, is_window,
    register_class, register_class_w, unregister_class, window_info, ClassError,
};

#[test]
fn class_lifetime_tracks_all_windows() {
    let atom = register_class("LifecyclePublicClass").expect("class should register");
    let snapshot = get_class_info(atom).expect("atom should resolve");
    assert_eq!(
        get_class_atom("lifecyclepublicclass"),
        Ok(atom),
        "names should match ignoring ASCII case"
    );
    assert_eq!(
        register_class("LIFECYCLEPUBLICCLASS"),
        Err(ClassError::AlreadyExists),
        "duplicates should fail"
    );
    let first = create_window(atom, &[], 0, 0, 0, 1, 1).expect("atom should create a window");
    let second = create_window("lifecyclepublicclass", &[], 0, 0, 0, 1, 1)
        .expect("name should create a window");
    assert_eq!(
        window_info(second).map(|info| info.0),
        Some(snapshot.name.clone()),
        "window should retain registered spelling"
    );
    assert_eq!(
        unregister_class(atom),
        Err(ClassError::HasWindows),
        "live windows should prevent unregister"
    );
    assert!(destroy_window(first), "first window should be destroyed");
    assert_eq!(
        unregister_class("LifecyclePublicClass"),
        Err(ClassError::HasWindows),
        "remaining window should prevent unregister"
    );
    assert!(
        is_window(second),
        "failed unregister should preserve windows"
    );
    assert!(destroy_window(second), "second window should be destroyed");
    assert_eq!(
        unregister_class(atom),
        Ok(()),
        "class should unregister after destruction"
    );
    assert_eq!(
        get_class_info(atom),
        Err(ClassError::DoesNotExist),
        "unregistered atom should not resolve"
    );
    assert_eq!(
        snapshot.name, "LifecyclePublicClass",
        "snapshot should remain owned"
    );
    assert_eq!(
        unregister_class(atom),
        Err(ClassError::DoesNotExist),
        "second unregister should fail"
    );
}

#[test]
fn integral_class_names_and_atoms_share_identity() {
    let atom = register_class("#001234").expect("integer class should register");
    assert_eq!(atom, 1234, "decimal class should use its integer atom");
    assert_eq!(
        register_class("#1234"),
        Err(ClassError::AlreadyExists),
        "equivalent integers should conflict"
    );
    assert_eq!(
        get_class_atom("#1234"),
        Ok(atom),
        "canonical decimal name should resolve"
    );
    let window =
        create_window(atom, &[], 0, 0, 0, 1, 1).expect("integer atom should create window");
    assert_eq!(
        unregister_class("#1234"),
        Err(ClassError::HasWindows),
        "integer class should remain live"
    );
    assert!(
        destroy_window(window),
        "integer class window should be destroyed"
    );
    assert_eq!(
        unregister_class("#001234"),
        Ok(()),
        "integer name should unregister"
    );
}

#[test]
fn invalid_names_and_missing_classes_leave_state_unchanged() {
    assert_eq!(
        register_class(""),
        Err(ClassError::InvalidName),
        "empty name should fail"
    );
    assert_eq!(
        register_class("bad\0name"),
        Err(ClassError::InvalidName),
        "embedded NUL should fail"
    );
    assert_eq!(
        register_class(&"x".repeat(256)),
        Err(ClassError::NameTooLong),
        "overlong name should fail"
    );
    assert_eq!(
        register_class(&"😀".repeat(128)),
        Err(ClassError::NameTooLong),
        "limit should count UTF-16 units"
    );
    assert_eq!(
        get_class_atom(0_u16),
        Err(ClassError::DoesNotExist),
        "zero atom should not resolve"
    );
    assert_eq!(
        create_window("#unregistered-public", &[], 0, 0, 0, 1, 1),
        Err(ClassError::DoesNotExist),
        "unregistered hash name should not create a window"
    );
    assert_eq!(
        create_window_ex_w("#unregistered-public", &[], 0, 0, 0, 1, 1),
        0,
        "legacy creation should return zero"
    );
    assert_eq!(register_class_w(&[0xd800]), 0, "invalid UTF-16 should fail");
}

#[test]
fn wide_registration_stops_at_nul_and_rejects_duplicates() {
    let name: Vec<u16> = "WideLifecycleClass\0ignored".encode_utf16().collect();
    let atom = register_class_w(&name);
    assert_ne!(atom, 0, "wide class should register");
    assert_eq!(
        register_class_w(&name),
        0,
        "duplicate wide registration should fail"
    );
    assert_eq!(
        get_class_atom("WideLifecycleClass"),
        Ok(atom),
        "first NUL should terminate name"
    );
    assert_eq!(
        unregister_class(atom),
        Ok(()),
        "wide class should unregister"
    );
}

#[test]
fn every_class_error_maps_to_its_win32_code_and_io_kind() {
    let cases = [
        (ClassError::InvalidName, ErrorKind::InvalidInput, 123),
        (ClassError::NameTooLong, ErrorKind::InvalidInput, 87),
        (ClassError::AlreadyExists, ErrorKind::AlreadyExists, 1410),
        (ClassError::DoesNotExist, ErrorKind::NotFound, 1411),
        (ClassError::HasWindows, ErrorKind::ResourceBusy, 1412),
        (ClassError::AtomTableFull, ErrorKind::OutOfMemory, 8),
    ];
    for (error, kind, code) in cases {
        assert_eq!(error.kind(), kind, "{error} should map to {kind:?}");
        assert_eq!(
            error.raw_os_error(),
            code,
            "{error} should keep its Win32 error code"
        );
    }
}

#[test]
fn duplicate_and_live_window_failures_report_win32_errors() {
    let duplicate = register_class("ErrorClassDuplicate").expect("class should register");
    assert_eq!(
        register_class("errorclassduplicate")
            .expect_err("duplicate should fail")
            .raw_os_error(),
        1410,
        "duplicate registration should report ERROR_CLASS_ALREADY_EXISTS"
    );
    let window = create_window(duplicate, &[], 0, 0, 0, 1, 1).expect("window should be created");
    assert_eq!(
        unregister_class(duplicate)
            .expect_err("live window should block unregister")
            .raw_os_error(),
        1412,
        "live windows should report ERROR_CLASS_HAS_WINDOWS"
    );
    assert!(destroy_window(window), "window should be destroyed");
    assert_eq!(
        unregister_class("ErrorClassDuplicate"),
        Ok(()),
        "class should unregister by its stable name"
    );
    assert_eq!(
        unregister_class("ErrorClassDuplicate")
            .expect_err("second unregister should fail")
            .raw_os_error(),
        1411,
        "a missing class should report ERROR_CLASS_DOES_NOT_EXIST"
    );
}

#[test]
fn name_at_the_255_unit_limit_registers() {
    let name = "y".repeat(255);
    let atom = register_class(&name).expect("255 UTF-16 units should be accepted");
    assert_eq!(
        get_class_atom(name.as_str()),
        Ok(atom),
        "the name should resolve"
    );
    assert_eq!(unregister_class(atom), Ok(()), "class should unregister");
}
