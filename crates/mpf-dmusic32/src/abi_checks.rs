//! Source-derived conformance checks for `dmusic32.spec` and `Makefile.in`.

use super::*;

#[test]
fn exports_match_wine_11_22_spec() {
    assert_eq!(
        EXPORTS,
        [
            Export {
                ordinal: 1,
                name: "CreateCDirectMusicEmulatePort",
                implementation_name: "DMUSIC32_CreateCDirectMusicEmulatePort",
                argument_count: 3,
                calling_convention: CallingConvention::Stdcall,
            },
            Export {
                ordinal: 2,
                name: "EnumLegacyDevices",
                implementation_name: "DMUSIC32_EnumLegacyDevices",
                argument_count: 2,
                calling_convention: CallingConvention::Stdcall,
            },
        ]
    );
}

#[test]
fn module_version_metadata_matches_wine_11_22_makefile() {
    assert_eq!(MODULE_NAME, "dmusic32.dll");
    assert_eq!(IMPORTS, &["uuid"]);
    assert_eq!(FILE_DESCRIPTION, "Wine DirectMusic Legacy Port");
    assert_eq!(PRODUCT_VERSION, (5, 3, 0, 900));
}

#[test]
fn fixme_trace_descriptors_match_the_c_call_sites() {
    assert_eq!(
        create_cdirectmusic_emulate_port_trace(),
        DebugTrace {
            channel: "dmusic32",
            function: "DMUSIC32_CreateCDirectMusicEmulatePort",
            message: "stub (undocumented function); if you see this, you're probably using native dmusic.dll. Use native dmusic32.dll as well!\n",
        }
    );
    assert_eq!(
        enum_legacy_devices_trace(),
        DebugTrace {
            channel: "dmusic32",
            function: "DMUSIC32_EnumLegacyDevices",
            message: "stub (undocumented function); if you see this, you're probably using native dmusic.dll. Use native dmusic32.dll as well!\n",
        }
    );
}
