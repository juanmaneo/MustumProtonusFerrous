//! Header checks of [`Namespace::parse`], against `load_apiset_dll` in `dlls/ntdll/unix/loader.c` and the
//! version 6 layout in `include/winternl.h`.

use mpf_apisetschema::{apisetschema, Namespace, NamespaceError, Schema};

fn section_of(spec: &str) -> Vec<u8> {
    Schema::parse_spec(spec.as_bytes())
        .expect("apiset declaration should parse")
        .section()
}

fn put_dword(section: &mut [u8], at: usize, value: u32) {
    section[at..at + 4].copy_from_slice(&value.to_le_bytes());
}

#[test]
fn writer_output_parses_as_version_six() {
    let section = apisetschema().section();

    assert!(Namespace::parse(&section).is_ok());
}

#[test]
fn version_other_than_six_is_rejected() {
    let mut section = section_of("apiset api-a-1 = x.dll\n");
    put_dword(&mut section, 0, 5);

    assert_eq!(
        Namespace::parse(&section).err(),
        Some(NamespaceError::UnsupportedVersion(5))
    );
}

#[test]
fn size_past_the_section_is_truncated() {
    let mut section = section_of("apiset api-a-1 = x.dll\n");
    let past_end = section.len() as u32 + 1;
    put_dword(&mut section, 4, past_end);

    assert_eq!(
        Namespace::parse(&section).err(),
        Some(NamespaceError::Truncated)
    );
}

#[test]
fn section_shorter_than_its_version_and_size_is_truncated() {
    let section = section_of("apiset api-a-1 = x.dll\n");

    assert_eq!(Namespace::parse(&[]).err(), Some(NamespaceError::Truncated));
    assert_eq!(
        Namespace::parse(&section[..7]).err(),
        Some(NamespaceError::Truncated)
    );
}

#[test]
fn size_smaller_than_the_header_is_rejected() {
    let mut section = section_of("apiset api-a-1 = x.dll\n");
    put_dword(&mut section, 4, 0x1b);

    assert_eq!(
        Namespace::parse(&section).err(),
        Some(NamespaceError::SizeTooSmall(0x1b))
    );
}
