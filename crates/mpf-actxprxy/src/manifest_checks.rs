//! Not oracle-derived: every expectation below is read from `dlls/actxprxy/actxprxy.spec`,
//! `dlls/actxprxy/Makefile.in` and the twelve `dlls/actxprxy/actxprxy_*.idl` wrappers. Only the
//! public API is used.

use super::*;

#[test]
fn module_metadata_matches_makefile_in() {
    assert_eq!(MODULE_NAME, "actxprxy.dll");
    assert_eq!(IMPORTS, ["uuid", "oleaut32", "ole32", "rpcrt4"]);
    assert_eq!(EXTRA_DEFS, ["-DWINE_REGISTER_DLL", "-DPROXY_DELEGATION"]);
}

#[test]
fn sources_keep_makefile_order() {
    assert_eq!(
        SOURCES,
        [
            "actxprxy_activscp.idl",
            "actxprxy_comcat.idl",
            "actxprxy_docobj.idl",
            "actxprxy_hlink.idl",
            "actxprxy_htiface.idl",
            "actxprxy_htiframe.idl",
            "actxprxy_objsafe.idl",
            "actxprxy_ocmm.idl",
            "actxprxy_servprov.idl",
            "actxprxy_shldisp.idl",
            "actxprxy_shobjidl.idl",
            "actxprxy_urlhist.idl",
            "usrmarshal.c",
        ]
    );
}

#[test]
fn exports_follow_the_spec_file() {
    let names: Vec<&str> = EXPORTS.iter().map(|e| e.name).collect();
    assert_eq!(
        names,
        [
            "GetProxyDllInfo",
            "DllCanUnloadNow",
            "DllGetClassObject",
            "DllRegisterServer",
            "DllUnregisterServer",
        ]
    );
    for export in EXPORTS {
        assert_eq!(export.convention, CallingConvention::Stdcall);
        assert!(export.private, "{} is -private", export.name);
    }
}

#[test]
fn only_get_proxy_dll_info_has_a_fixed_ordinal() {
    for export in EXPORTS {
        let expected = if export.name == "GetProxyDllInfo" {
            Some(GET_PROXY_DLL_INFO_ORDINAL)
        } else {
            None
        };
        assert_eq!(export.ordinal, expected, "{}", export.name);
    }
}

#[test]
fn export_argument_lists_match_the_spec() {
    let args = |name: &str| export_by_name(name).map(|e| e.args.len());
    assert_eq!(args("GetProxyDllInfo"), Ok(2));
    assert_eq!(args("DllCanUnloadNow"), Ok(0));
    assert_eq!(args("DllGetClassObject"), Ok(3));
    assert_eq!(args("DllRegisterServer"), Ok(0));
    assert_eq!(args("DllUnregisterServer"), Ok(0));
    assert!(export_by_name("DllGetClassObject")
        .map(|e| e.args.iter().all(|a| *a == SpecArg::Ptr))
        .unwrap_or(false));
}

#[test]
fn unknown_export_is_a_typed_error() {
    assert_eq!(
        export_by_name("DllMain"),
        Err(ManifestError::UnknownExport("DllMain".to_string()))
    );
    // Lookup is case-sensitive, like the spec names.
    assert!(export_by_name("dllcanunloadnow").is_err());
}

#[test]
fn spec_has_no_stub_entries() {
    assert!(EXPORTS.iter().all(|e| !e.is_stub));
}

#[test]
fn wrapper_idls_include_the_matching_base_idl() {
    assert_eq!(WRAPPER_IDLS.len(), 12);
    for wrapper in WRAPPER_IDLS {
        let stem = wrapper.file.strip_prefix("actxprxy_");
        assert_eq!(
            stem.map(|s| s.replace(".idl", "")),
            Some(wrapper.included_idl.replace(".idl", "")),
            "{}",
            wrapper.file
        );
        assert!(SOURCES.contains(&wrapper.file));
        assert_eq!(wrapper.class_id, PS_FACTORY_BUFFER_CLSID);
        assert!(wrapper.threading_both);
    }
}

#[test]
fn wrapper_lookup_by_included_idl() {
    assert_eq!(
        wrapper_for_idl("shobjidl.idl").map(|w| w.file),
        Ok("actxprxy_shobjidl.idl")
    );
    assert_eq!(
        wrapper_for_idl("servprov.idl").map(|w| w.file),
        Ok("actxprxy_servprov.idl")
    );
    assert_eq!(
        wrapper_for_idl("oleaut.idl"),
        Err(ManifestError::UnknownIdl("oleaut.idl".to_string()))
    );
}

#[test]
fn manifest_errors_name_the_missing_entry() {
    let export = ManifestError::UnknownExport("DllMain".to_string());
    assert_eq!(
        export.to_string(),
        "actxprxy.spec has no export named DllMain"
    );
    let idl = ManifestError::UnknownIdl("oleaut.idl".to_string());
    assert_eq!(idl.to_string(), "no actxprxy wrapper includes oleaut.idl");
    let as_error: &dyn std::error::Error = &idl;
    assert_eq!(as_error.to_string(), idl.to_string());
}

#[test]
fn every_wrapper_is_listed_once() {
    for (i, a) in WRAPPER_IDLS.iter().enumerate() {
        for b in &WRAPPER_IDLS[i + 1..] {
            assert_ne!(a.file, b.file);
            assert_ne!(a.included_idl, b.included_idl);
        }
    }
}
