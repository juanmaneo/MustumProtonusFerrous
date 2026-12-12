use super::*;

#[test]
fn makefile_metadata_matches_wine_11_22() {
    assert_eq!(MODULE_NAME, "softpub.dll");
    assert_eq!(IMPORTS, ["wintrust"]);
    assert_eq!(SOURCES, ["softpub.spec"]);
    assert!(EXTRA_DLL_FLAGS.is_empty());
}

#[test]
fn i386_def_decoration_matches_spec_arguments() {
    assert_eq!(EXPORTS[0].stack_bytes(), 4);
    assert_eq!(EXPORTS[4].stack_bytes(), 0);
    assert_eq!(EXPORTS[12].stack_bytes(), 28);
    assert_eq!(EXPORTS[16].stack_bytes(), 4);
    assert_eq!(EXPORTS[18].stack_bytes(), 16);
    assert_eq!(
        def_line(&EXPORTS[12], Cpu::I386),
        "  FindCertsByIssuer@28=wintrust.FindCertsByIssuer @13"
    );
    assert_eq!(
        def_line(&EXPORTS[7], Cpu::I386),
        "  DllRegisterServer@0=wintrust.SoftpubDllRegisterServer @8 PRIVATE"
    );
    assert_eq!(
        def_line(&EXPORTS[4], Cpu::I386),
        "  SoftpubFreeDefUsageCallData@0 @5 PRIVATE"
    );
}

#[test]
fn non_i386_def_rows_do_not_decorate_stdcall_names() {
    assert_eq!(
        def_line(&EXPORTS[12], Cpu::X86_64),
        "  FindCertsByIssuer=wintrust.FindCertsByIssuer @13"
    );
    assert_eq!(
        def_line(&EXPORTS[4], Cpu::Arm64),
        "  SoftpubFreeDefUsageCallData @5 PRIVATE"
    );
}
