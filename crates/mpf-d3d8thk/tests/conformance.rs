//! Public-API conformance for the d3d8thk port.
//!
//! The expected names are the 56 `@ stub` lines of `dlls/d3d8thk/d3d8thk.spec` (Wine 9f8c4ae),
//! in spec order. The oracle DLL built from that spec exports the same set. The expected stub
//! fields come from `__wine_spec_unimplemented_stub` (`dlls/ntdll/exception.c`) and the module
//! name from `dlls/d3d8thk/Makefile.in` (`MODULE = d3d8thk.dll`). Each test only uses items the
//! crate exports.

use mpf_d3d8thk::{
    export_name_by_ordinal, export_ordinal, export_stub, export_stub_by_ordinal,
    os_thunk_d3d_context_create, os_thunk_d3d_context_destroy, os_thunk_d3d_context_destroy_all,
    os_thunk_d3d_draw_primitives2, os_thunk_d3d_validate_texture_stage_state,
    os_thunk_dd_add_attached_surface, os_thunk_dd_alpha_blt, os_thunk_dd_attach_surface,
    os_thunk_dd_begin_mo_comp_frame, os_thunk_dd_blt, os_thunk_dd_can_create_d3d_buffer,
    os_thunk_dd_can_create_surface, os_thunk_dd_color_control, os_thunk_dd_create_d3d_buffer,
    os_thunk_dd_create_direct_draw_object, os_thunk_dd_create_mo_comp, os_thunk_dd_create_surface,
    os_thunk_dd_create_surface_ex, os_thunk_dd_create_surface_object,
    os_thunk_dd_delete_direct_draw_object, os_thunk_dd_delete_surface_object,
    os_thunk_dd_destroy_d3d_buffer, os_thunk_dd_destroy_mo_comp, os_thunk_dd_destroy_surface,
    os_thunk_dd_end_mo_comp_frame, os_thunk_dd_flip, os_thunk_dd_flip_to_gdi_surface,
    os_thunk_dd_get_avail_driver_memory, os_thunk_dd_get_blt_status, os_thunk_dd_get_dc,
    os_thunk_dd_get_driver_info, os_thunk_dd_get_driver_state, os_thunk_dd_get_dx_handle,
    os_thunk_dd_get_flip_status, os_thunk_dd_get_internal_mo_comp_info,
    os_thunk_dd_get_mo_comp_buff_info, os_thunk_dd_get_mo_comp_formats,
    os_thunk_dd_get_mo_comp_guids, os_thunk_dd_get_scan_line, os_thunk_dd_lock,
    os_thunk_dd_lock_d3d, os_thunk_dd_query_direct_draw_object, os_thunk_dd_query_mo_comp_status,
    os_thunk_dd_reenable_direct_draw_object, os_thunk_dd_release_dc, os_thunk_dd_render_mo_comp,
    os_thunk_dd_reset_visrgn, os_thunk_dd_set_color_key, os_thunk_dd_set_exclusive_mode,
    os_thunk_dd_set_gamma_ramp, os_thunk_dd_set_overlay_position, os_thunk_dd_unattach_surface,
    os_thunk_dd_unlock, os_thunk_dd_unlock_d3d, os_thunk_dd_update_overlay,
    os_thunk_dd_wait_for_vertical_blank, wine_spec_unimplemented_stub, StubException,
    EXCEPTION_NONCONTINUABLE, EXCEPTION_WINE_STUB, EXPORTS, EXPORT_ORDINAL_BASE,
};
use std::collections::HashSet;
use std::path::PathBuf;
use std::process::Command;

type Helper = fn() -> StubException;

const SPEC_EXPORTS: [(&str, Helper); 56] = [
    ("OsThunkD3dContextCreate", os_thunk_d3d_context_create),
    ("OsThunkD3dContextDestroy", os_thunk_d3d_context_destroy),
    (
        "OsThunkD3dContextDestroyAll",
        os_thunk_d3d_context_destroy_all,
    ),
    ("OsThunkD3dDrawPrimitives2", os_thunk_d3d_draw_primitives2),
    (
        "OsThunkD3dValidateTextureStageState",
        os_thunk_d3d_validate_texture_stage_state,
    ),
    (
        "OsThunkDdAddAttachedSurface",
        os_thunk_dd_add_attached_surface,
    ),
    ("OsThunkDdAlphaBlt", os_thunk_dd_alpha_blt),
    ("OsThunkDdAttachSurface", os_thunk_dd_attach_surface),
    ("OsThunkDdBeginMoCompFrame", os_thunk_dd_begin_mo_comp_frame),
    ("OsThunkDdBlt", os_thunk_dd_blt),
    (
        "OsThunkDdCanCreateD3DBuffer",
        os_thunk_dd_can_create_d3d_buffer,
    ),
    ("OsThunkDdCanCreateSurface", os_thunk_dd_can_create_surface),
    ("OsThunkDdColorControl", os_thunk_dd_color_control),
    ("OsThunkDdCreateD3DBuffer", os_thunk_dd_create_d3d_buffer),
    (
        "OsThunkDdCreateDirectDrawObject",
        os_thunk_dd_create_direct_draw_object,
    ),
    ("OsThunkDdCreateMoComp", os_thunk_dd_create_mo_comp),
    ("OsThunkDdCreateSurface", os_thunk_dd_create_surface),
    ("OsThunkDdCreateSurfaceEx", os_thunk_dd_create_surface_ex),
    (
        "OsThunkDdCreateSurfaceObject",
        os_thunk_dd_create_surface_object,
    ),
    (
        "OsThunkDdDeleteDirectDrawObject",
        os_thunk_dd_delete_direct_draw_object,
    ),
    (
        "OsThunkDdDeleteSurfaceObject",
        os_thunk_dd_delete_surface_object,
    ),
    ("OsThunkDdDestroyD3DBuffer", os_thunk_dd_destroy_d3d_buffer),
    ("OsThunkDdDestroyMoComp", os_thunk_dd_destroy_mo_comp),
    ("OsThunkDdDestroySurface", os_thunk_dd_destroy_surface),
    ("OsThunkDdEndMoCompFrame", os_thunk_dd_end_mo_comp_frame),
    ("OsThunkDdFlip", os_thunk_dd_flip),
    ("OsThunkDdFlipToGDISurface", os_thunk_dd_flip_to_gdi_surface),
    (
        "OsThunkDdGetAvailDriverMemory",
        os_thunk_dd_get_avail_driver_memory,
    ),
    ("OsThunkDdGetBltStatus", os_thunk_dd_get_blt_status),
    ("OsThunkDdGetDC", os_thunk_dd_get_dc),
    ("OsThunkDdGetDriverInfo", os_thunk_dd_get_driver_info),
    ("OsThunkDdGetDriverState", os_thunk_dd_get_driver_state),
    ("OsThunkDdGetDxHandle", os_thunk_dd_get_dx_handle),
    ("OsThunkDdGetFlipStatus", os_thunk_dd_get_flip_status),
    (
        "OsThunkDdGetInternalMoCompInfo",
        os_thunk_dd_get_internal_mo_comp_info,
    ),
    (
        "OsThunkDdGetMoCompBuffInfo",
        os_thunk_dd_get_mo_comp_buff_info,
    ),
    ("OsThunkDdGetMoCompFormats", os_thunk_dd_get_mo_comp_formats),
    ("OsThunkDdGetMoCompGuids", os_thunk_dd_get_mo_comp_guids),
    ("OsThunkDdGetScanLine", os_thunk_dd_get_scan_line),
    ("OsThunkDdLock", os_thunk_dd_lock),
    ("OsThunkDdLockD3D", os_thunk_dd_lock_d3d),
    (
        "OsThunkDdQueryDirectDrawObject",
        os_thunk_dd_query_direct_draw_object,
    ),
    (
        "OsThunkDdQueryMoCompStatus",
        os_thunk_dd_query_mo_comp_status,
    ),
    (
        "OsThunkDdReenableDirectDrawObject",
        os_thunk_dd_reenable_direct_draw_object,
    ),
    ("OsThunkDdReleaseDC", os_thunk_dd_release_dc),
    ("OsThunkDdRenderMoComp", os_thunk_dd_render_mo_comp),
    ("OsThunkDdResetVisrgn", os_thunk_dd_reset_visrgn),
    ("OsThunkDdSetColorKey", os_thunk_dd_set_color_key),
    ("OsThunkDdSetExclusiveMode", os_thunk_dd_set_exclusive_mode),
    ("OsThunkDdSetGammaRamp", os_thunk_dd_set_gamma_ramp),
    (
        "OsThunkDdSetOverlayPosition",
        os_thunk_dd_set_overlay_position,
    ),
    ("OsThunkDdUnattachSurface", os_thunk_dd_unattach_surface),
    ("OsThunkDdUnlock", os_thunk_dd_unlock),
    ("OsThunkDdUnlockD3D", os_thunk_dd_unlock_d3d),
    ("OsThunkDdUpdateOverlay", os_thunk_dd_update_overlay),
    (
        "OsThunkDdWaitForVerticalBlank",
        os_thunk_dd_wait_for_vertical_blank,
    ),
];

const SPEC_MODULE: &str = "d3d8thk.dll";
const ORACLE_CODE: u32 = 0x8000_0100;
const ORACLE_FLAGS: u32 = 0x01;
const ORACLE_NUMBER_PARAMETERS: u32 = 2;

fn expected_record(function: &'static str) -> StubException {
    StubException {
        code: ORACLE_CODE,
        flags: ORACLE_FLAGS,
        number_parameters: ORACLE_NUMBER_PARAMETERS,
        module: SPEC_MODULE,
        function,
    }
}

#[test]
fn live_oracle_raises_the_expected_stub_for_every_named_export() {
    let project_root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .expect("crate should be inside the workspace");
    let wine = project_root.join("target/oracle/wine-build/wine");
    let probe = project_root.join("target/oracle/probes/stubprobe.exe");
    let dll = project_root.join("target/oracle/wine-build/dlls/d3d8thk/x86_64-windows/d3d8thk.dll");
    let prefix = project_root.join("target/oracle/prefix");

    if !wine.is_file() || !probe.is_file() || !dll.is_file() || !prefix.is_dir() {
        eprintln!(
            "skipping live d3d8thk oracle test: runner, probe, DLL, or prefix is unavailable"
        );
        return;
    }

    let dll_argument = format!(
        "Z:{}",
        dll.to_str()
            .expect("oracle path should be UTF-8")
            .replace('/', "\\")
    );
    let output = Command::new(&wine)
        .env("WINEPREFIX", &prefix)
        .env("WINEDEBUG", "-all")
        .arg(&probe)
        .arg(dll_argument)
        .args(EXPORTS.iter().map(|(name, _)| *name))
        .output()
        .expect("could not launch the live d3d8thk oracle probe");

    assert!(
        output.status.success(),
        "oracle probe exited with {}: {}",
        output.status,
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8(output.stdout).expect("oracle output should be UTF-8");
    let actual: Vec<String> = stdout.lines().map(str::to_owned).collect();
    let expected: Vec<String> = EXPORTS
        .iter()
        .map(|(name, _)| {
            format!("{name} code=0x80000100 flags=0x1 n=2 module=[d3d8thk.dll] function=[{name}]")
        })
        .collect();
    assert_eq!(actual, expected, "live oracle output for named exports");
}

#[test]
fn exception_code_constants_match_oracle() {
    assert_eq!(EXCEPTION_WINE_STUB, ORACLE_CODE);
    assert_eq!(EXCEPTION_NONCONTINUABLE, ORACLE_FLAGS);
}

#[test]
fn export_table_order_matches_spec() {
    let ported: Vec<&str> = EXPORTS.iter().map(|(name, _)| *name).collect();
    let spec: Vec<&str> = SPEC_EXPORTS.iter().map(|(name, _)| *name).collect();
    assert_eq!(
        ported, spec,
        "EXPORTS must list the spec names in spec order"
    );
}

#[test]
fn export_ordinals_follow_spec_order_and_round_trip() {
    for (index, (name, helper)) in SPEC_EXPORTS.iter().enumerate() {
        let ordinal = EXPORT_ORDINAL_BASE + index as u16;
        assert_eq!(export_ordinal(name), Some(ordinal), "{name}: ordinal");
        assert_eq!(export_name_by_ordinal(ordinal), Some(*name));
        assert_eq!(export_stub_by_ordinal(ordinal), Some(helper()));
    }
}

#[test]
fn ordinals_outside_the_export_table_are_not_exports() {
    assert_eq!(export_name_by_ordinal(0), None);
    assert_eq!(export_stub_by_ordinal(0), None);
    assert_eq!(
        export_name_by_ordinal(EXPORT_ORDINAL_BASE + EXPORTS.len() as u16),
        None
    );
    assert_eq!(
        export_stub_by_ordinal(EXPORT_ORDINAL_BASE + EXPORTS.len() as u16),
        None
    );
    assert_eq!(export_ordinal("not-an-export"), None);
}

#[test]
fn export_table_pairs_each_name_with_its_helper() {
    for (index, ((name, helper), (ported_name, ported_helper))) in
        SPEC_EXPORTS.iter().zip(EXPORTS.iter()).enumerate()
    {
        assert_eq!(ported_name, name, "export #{index} name");
        assert_eq!(
            ported_helper(),
            helper(),
            "export #{index} {name}: EXPORTS helper must match the public helper"
        );
    }
}

#[test]
fn every_export_has_a_public_helper_raising_the_spec_record() {
    for (name, helper) in SPEC_EXPORTS {
        assert_eq!(
            helper(),
            expected_record(name),
            "{name}: helper must raise the EXCEPTION_WINE_STUB record"
        );
    }
}

#[test]
fn every_export_is_found_by_name_with_the_spec_record() {
    for (name, _) in SPEC_EXPORTS {
        assert_eq!(
            export_stub(name),
            Some(expected_record(name)),
            "{name}: export_stub must return the spec record"
        );
    }
}

#[test]
fn every_export_stub_has_wine_stub_exception_code() {
    for (name, _) in SPEC_EXPORTS {
        let record = export_stub(name).expect("spec export must be found");
        assert_eq!(record.code, ORACLE_CODE, "{name}: ExceptionCode");
    }
}

#[test]
fn every_export_stub_is_noncontinuable() {
    for (name, _) in SPEC_EXPORTS {
        let record = export_stub(name).expect("spec export must be found");
        assert_eq!(record.flags, ORACLE_FLAGS, "{name}: ExceptionFlags");
    }
}

#[test]
fn every_export_stub_reports_two_parameters() {
    for (name, _) in SPEC_EXPORTS {
        let record = export_stub(name).expect("spec export must be found");
        assert_eq!(
            record.number_parameters, ORACLE_NUMBER_PARAMETERS,
            "{name}: NumberParameters"
        );
    }
}

#[test]
fn every_export_stub_names_d3d8thk_dll_as_module() {
    for (name, _) in SPEC_EXPORTS {
        let record = export_stub(name).expect("spec export must be found");
        assert_eq!(record.module, SPEC_MODULE, "{name}: module");
    }
}

#[test]
fn every_export_stub_carries_its_own_name_as_function() {
    for (name, _) in SPEC_EXPORTS {
        let record = export_stub(name).expect("spec export must be found");
        assert_eq!(record.function, name, "function field of {name}");
    }
}

#[test]
fn export_names_are_distinct() {
    let names: HashSet<&str> = SPEC_EXPORTS.iter().map(|(name, _)| *name).collect();
    assert_eq!(names.len(), 56, "duplicate export name would shadow a stub");
}

#[test]
fn lookup_is_case_sensitive_and_exact() {
    for name in [
        "osthunkddblt",
        "OSTHUNKDDBLT",
        "OsThunkDdBlt ",
        " OsThunkDdBlt",
    ] {
        assert_eq!(export_stub(name), None, "{name:?} must not match an export");
    }
}

#[test]
fn names_outside_d3d8thk_are_not_exports() {
    for name in ["MergeFontPackage", "", "OsThunk"] {
        assert_eq!(
            export_stub(name),
            None,
            "{name:?} must not be a d3d8thk export"
        );
    }
}

#[test]
fn stub_record_passes_module_and_function_through() {
    let record = wine_spec_unimplemented_stub("other.dll", "Foo");
    assert_eq!(
        record,
        StubException {
            code: ORACLE_CODE,
            flags: ORACLE_FLAGS,
            number_parameters: ORACLE_NUMBER_PARAMETERS,
            module: "other.dll",
            function: "Foo",
        }
    );
}

#[test]
fn stub_record_accepts_empty_module_and_function() {
    let record = wine_spec_unimplemented_stub("", "");
    assert_eq!(record.module, "");
    assert_eq!(record.function, "");
    assert_eq!(record.number_parameters, ORACLE_NUMBER_PARAMETERS);
}
