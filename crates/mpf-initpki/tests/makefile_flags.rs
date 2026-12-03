//! `dlls/initpki/Makefile.in` settings, checked through the public API.

use mpf_initpki::EXTRA_DLL_FLAGS;

#[test]
fn extra_dll_flags_match_makefile() {
    // Not oracle-derived: EXTRADLLFLAGS = -Wb,--prefer-native from dlls/initpki/Makefile.in.
    assert_eq!(
        EXTRA_DLL_FLAGS,
        ["-Wb,--prefer-native"],
        "EXTRADLLFLAGS must be the single prefer-native flag"
    );
}
