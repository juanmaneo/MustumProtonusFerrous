//! Wine 11.22 winebuild output rows for `target/wine/dlls/sfc/sfc.spec`.

use super::*;

const I386_DEF: &str = "; File generated automatically from target/wine/dlls/sfc/sfc.spec; do not edit!\n\nLIBRARY sfc.dll\n\nEXPORTS\n  SRSetRestorePoint@8=sfc_os.SRSetRestorePointA @10\n  SRSetRestorePointA@8=sfc_os.SRSetRestorePointA @11\n  SRSetRestorePointW@8=sfc_os.SRSetRestorePointW @12\n  SfcGetNextProtectedFile@8=sfc_os.SfcGetNextProtectedFile @13\n  SfcIsFileProtected@8=sfc_os.SfcIsFileProtected @14\n  SfcIsKeyProtected@12=sfc_os.SfcIsKeyProtected @15\n  SfpVerifyFile@12=sfc_os.SfpVerifyFile @16\n";

const NON_I386_DEF: &str = "; File generated automatically from target/wine/dlls/sfc/sfc.spec; do not edit!\n\nLIBRARY sfc.dll\n\nEXPORTS\n  SRSetRestorePoint=sfc_os.SRSetRestorePointA @10\n  SRSetRestorePointA=sfc_os.SRSetRestorePointA @11\n  SRSetRestorePointW=sfc_os.SRSetRestorePointW @12\n  SfcGetNextProtectedFile=sfc_os.SfcGetNextProtectedFile @13\n  SfcIsFileProtected=sfc_os.SfcIsFileProtected @14\n  SfcIsKeyProtected=sfc_os.SfcIsKeyProtected @15\n  SfpVerifyFile=sfc_os.SfpVerifyFile @16\n";

#[test]
fn winebuild_def_output_matches_wine_11_22() {
    assert_eq!(def_file(Cpu::I386), I386_DEF);
    assert_eq!(def_file(Cpu::X86_64), NON_I386_DEF);
    assert_eq!(def_file(Cpu::Arm), NON_I386_DEF);
    assert_eq!(def_file(Cpu::Arm64), NON_I386_DEF);
}

#[test]
fn wine_makefile_metadata_matches_reference() {
    assert_eq!(MODULE_NAME, "sfc.dll");
    assert_eq!(IMPORT_LIB, "sfc");
    assert_eq!(EXTRA_DLL_FLAGS, ["-Wl,-noentry"]);
    assert_eq!(SOURCES, ["sfc.spec"]);
}
