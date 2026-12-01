use mpf_msvcp110::{YarnChar, YarnWchar};

#[test]
fn char_public_api_preserves_null_and_terminates_assignments() {
    let mut yarn = YarnChar::new();
    assert!(yarn.is_empty());
    assert_eq!(yarn.c_str(), b"\0");

    yarn.assign_c_str(Some(b"wine\0ignored"));
    assert!(!yarn.is_empty());
    assert_eq!(yarn.c_str(), b"wine\0");

    yarn.assign_c_str(Some(b""));
    assert!(!yarn.is_empty());
    assert_eq!(yarn.c_str(), b"\0");

    yarn.assign_c_str(None);
    assert!(yarn.is_empty());
    assert_eq!(yarn.c_str(), b"\0");
}

#[test]
fn char_public_api_copies_and_tidies_state() {
    let source = YarnChar::from_c_str(Some(b"copy me"));
    let mut target = YarnChar::new();

    target.copy_from(&source);
    assert_eq!(target.c_str(), b"copy me\0");
    assert!(!target.is_empty());

    target.tidy();
    target.tidy();
    assert!(target.is_empty());
    assert_eq!(target.c_str(), b"\0");
}

#[test]
fn wchar_public_api_uses_utf16_and_preserves_null_state() {
    let mut yarn = YarnWchar::new();
    assert!(yarn.is_empty());
    assert_eq!(yarn.c_str(), &[0]);

    yarn.assign_c_str(Some(&[0x6c34, 0, 0x706b]));
    assert!(!yarn.is_empty());
    assert_eq!(yarn.c_str(), &[0x6c34, 0]);

    yarn.assign_c_str(Some(&[]));
    assert!(!yarn.is_empty());
    assert_eq!(yarn.c_str(), &[0]);

    yarn.tidy();
    yarn.tidy();
    assert!(yarn.is_empty());
    assert_eq!(yarn.c_str(), &[0]);
}
