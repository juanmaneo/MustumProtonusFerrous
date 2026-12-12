//! Metadata and shared-runtime edge checks for inkobj.

use super::*;

const ZERO: Guid = [0; 16];
const ONES: Guid = [0xff; 16];

#[test]
fn constants_are_pinned() {
    assert_eq!(CLASS_E_CLASSNOTAVAILABLE, 0x8004_0111u32 as i32);
    assert_eq!(S_FALSE, 1);
    assert_eq!(S_OK, 0);
    assert_eq!(DLL_PROCESS_ATTACH, 1);
}

#[test]
fn class_object_boundary_ids_always_return_unavailable() {
    let ids: [Option<&Guid>; 3] = [None, Some(&ZERO), Some(&ONES)];
    for rclsid in ids {
        for riid in ids {
            assert_eq!(
                dll_get_class_object(rclsid, riid),
                CLASS_E_CLASSNOTAVAILABLE
            );
        }
    }
}

#[test]
fn export_table_matches_spec_order_signatures_and_import_policy() {
    let expected: [(u16, &str, ExportKind, usize); 4] = [
        (1, "DllCanUnloadNow", ExportKind::WineDefault, 0),
        (2, "DllGetClassObject", ExportKind::Implemented, 3),
        (3, "DllRegisterServer", ExportKind::WineDefault, 0),
        (4, "DllUnregisterServer", ExportKind::WineDefault, 0),
    ];
    assert_eq!(EXPORTS.len(), expected.len());
    for (entry, (ordinal, name, kind, arg_count)) in EXPORTS.iter().zip(expected) {
        assert_eq!(entry.ordinal, ordinal);
        assert_eq!(entry.name, name);
        assert_eq!(entry.kind, kind);
        assert_eq!(entry.args.len(), arg_count);
        assert!(entry.private);
        assert!(!entry.importable());
        assert_eq!(entry.stdcall_arg_bytes(), arg_count as u32 * 4);
        assert_eq!(export_kind(name), Some(kind));
        assert_eq!(export_ordinal(name), Some(ordinal));
        assert_eq!(import_ordinal(name), None);
    }
    assert_eq!(EXPORTS[1].args, &[ExportArg::Ptr; 3]);
    assert_eq!(export_kind("dllgetclassobject"), None);
    assert_eq!(export_kind("unknown"), None);
}

#[test]
fn wine_crt_default_exports_match_their_bodies() {
    assert_eq!(dll_can_unload_now(), S_FALSE);
    assert_eq!(dll_register_server(), S_OK);
    assert_eq!(dll_unregister_server(), S_OK);
}

#[test]
fn default_dll_main_matches_winecrt0_entrypoint() {
    for reason in [0, DLL_PROCESS_ATTACH, 2, 3, u32::MAX] {
        assert_eq!(
            dll_main(reason),
            DllMainOutcome {
                ret: true,
                disable_thread_library_calls: reason == DLL_PROCESS_ATTACH,
            }
        );
    }
}

#[test]
fn makefile_metadata_matches_wine_module() {
    assert_eq!(MODULE_NAME, "inkobj.dll");
    assert_eq!(SOURCES, ["inkobj.c"]);
}
