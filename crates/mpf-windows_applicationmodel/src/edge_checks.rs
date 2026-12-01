//! Expected values are from `dlls/windows.applicationmodel/{main,package,designmode}.c`,
//! `dlls/windows.applicationmodel/tests/{application,model}.c`, and, for filename/path
//! helpers, `dlls/kernelbase/{loader,path}.c`, `dlls/ntdll/{loader,rtlstr}.c`,
//! `dlls/combase/string.c`, `include/winerror.h`, and
//! `libs/winecrt0/dll_canunload.c` in the same Wine reference tree.

use super::*;

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}

fn path(s: &str) -> Vec<u16> {
    wide(s)
}

#[test]
fn build_contract_and_exports() {
    // Makefile.in, windows.applicationmodel.spec, main.c and dll_canunload.c.
    assert_eq!(MODULE, "windows.applicationmodel.dll");
    assert_eq!(IMPORTS, "combase kernelbase");
    assert_eq!(
        (EXPORT_DECLARATIONS, STUB_DECLARATIONS, BUILD_INPUTS),
        (3, 0, 4)
    );
    assert_eq!(dll_can_unload_now(), S_FALSE);
    assert_eq!(dll_get_class_object(), CLASS_E_CLASSNOTAVAILABLE);
}

#[test]
fn win32_hresult_conversion() {
    // include/winerror.h: HRESULT_FROM_WIN32 leaves 0 and negative codes unchanged,
    // keeping only the low 16 bits of positive Win32 errors.
    assert_eq!(hresult_from_win32(0), S_OK);
    assert_eq!(hresult_from_win32(126), 0x8007_007E_u32 as i32);
    assert_eq!(hresult_from_win32(0x1234_0057), E_INVALIDARG);
    assert_eq!(hresult_from_win32(0x8000_4001), E_NOTIMPL);
}

#[test]
fn activation_factory_dispatch_is_ordinal_and_resets_output() {
    // main.c: exactly these two names; failed lookups leave *factory NULL.
    let mut found = Some(ActivationFactory::DesignMode);
    assert_eq!(
        dll_get_activation_factory(None, &mut found),
        CLASS_E_CLASSNOTAVAILABLE
    );
    assert_eq!(found, None);
    for name in [
        "",
        "Windows.ApplicationModel",
        "windows.ApplicationModel.Package",
        "Windows.ApplicationModel.Package ",
        "Windows.ApplicationModel.DesignModeX",
    ] {
        found = Some(ActivationFactory::Package);
        assert_eq!(
            dll_get_activation_factory(Some(&wide(name)), &mut found),
            CLASS_E_CLASSNOTAVAILABLE
        );
        assert_eq!(found, None);
    }
    for (name, expected) in [
        (
            "Windows.ApplicationModel.Package",
            ActivationFactory::Package,
        ),
        (
            "Windows.ApplicationModel.DesignMode",
            ActivationFactory::DesignMode,
        ),
    ] {
        let mut class_id = wide(name);
        class_id.extend(wide("\0ignored"));
        assert_eq!(
            dll_get_activation_factory(Some(&class_id), &mut found),
            S_OK
        );
        assert_eq!(found, Some(expected));
    }
    // wcscmp compares UTF-16 units, not case-folded characters.
    assert_eq!(
        dll_get_activation_factory(Some(&wide("Windows.ApplicationModel.Packagé")), &mut found),
        CLASS_E_CLASSNOTAVAILABLE
    );
    assert_eq!(found, None);
}

#[test]
fn interface_maps() {
    // package.c factory_QueryInterface, package_QueryInterface,
    // storage_folder_QueryInterface; designmode.c activation_factory_QueryInterface.
    // Tests application.c:test_PackageStatics and model.c:test_DesignMode check
    // IUnknown/IInspectable/IAgileObject and the supported WinRT interfaces.
    let p = PackageStatics;
    let d = DesignModeStatics;
    for iid in [
        IID_IUNKNOWN,
        IID_IINSPECTABLE,
        IID_IAGILEOBJECT,
        IID_IACTIVATIONFACTORY,
    ] {
        assert_eq!(p.query_interface(&iid), Ok(Interface::ActivationFactory));
        assert_eq!(d.query_interface(&iid), Ok(Interface::ActivationFactory));
    }
    assert_eq!(
        p.query_interface(&IID_IPACKAGESTATICS),
        Ok(Interface::PackageStatics)
    );
    assert_eq!(
        d.query_interface(&IID_IDESIGNMODESTATICS),
        Ok(Interface::DesignModeStatics)
    );
    assert_eq!(
        d.query_interface(&IID_IDESIGNMODESTATICS2),
        Ok(Interface::DesignModeStatics2)
    );
    for iid in [IID_IPACKAGE, IID_IDESIGNMODESTATICS2, IID_ISTORAGEFOLDER] {
        assert_eq!(p.query_interface(&iid), Err(E_NOINTERFACE));
    }
    for iid in [IID_IPACKAGESTATICS, IID_IPACKAGE, IID_ISTORAGEITEM] {
        assert_eq!(d.query_interface(&iid), Err(E_NOINTERFACE));
    }

    let pkg = Package;
    for iid in [
        IID_IUNKNOWN,
        IID_IINSPECTABLE,
        IID_IAGILEOBJECT,
        IID_IPACKAGE,
    ] {
        assert_eq!(pkg.query_interface(&iid), Ok(Interface::Package));
    }
    for iid in [
        IID_IACTIVATIONFACTORY,
        IID_IPACKAGESTATICS,
        IID_ISTORAGEITEM,
    ] {
        assert_eq!(pkg.query_interface(&iid), Err(E_NOINTERFACE));
    }

    let folder = StorageFolder;
    for iid in [IID_IUNKNOWN, IID_IINSPECTABLE, IID_ISTORAGEFOLDER] {
        assert_eq!(folder.query_interface(&iid), Ok(Interface::StorageFolder));
    }
    assert_eq!(
        folder.query_interface(&IID_ISTORAGEITEM),
        Ok(Interface::StorageItem)
    );
    for iid in [IID_IAGILEOBJECT, IID_IPACKAGE, IID_IACTIVATIONFACTORY] {
        assert_eq!(folder.query_interface(&iid), Err(E_NOINTERFACE));
    }
}

#[test]
fn current_location_and_null_out_argument() {
    // package.c get_Current/get_InstalledLocation and
    // tests/application.c:test_PackageStatics; tests/model.c:test_PackageStatics
    // marks the 0x80073d54/no-package expectation todo_wine, while Wine returns S_OK.
    let statics = PackageStatics;
    assert_eq!(statics.get_current(None), E_INVALIDARG);
    let mut current = None;
    assert_eq!(statics.get_current(Some(&mut current)), S_OK);
    assert_eq!(current, Some(Package));
    let package = current.unwrap();
    assert_eq!(package.get_installed_location(None), E_INVALIDARG);
    let mut folder = None;
    assert_eq!(package.get_installed_location(Some(&mut folder)), S_OK);
    assert_eq!(folder, Some(StorageFolder));
    // Each call allocates a fresh object, replacing an existing out value.
    let mut old = Some(Package);
    assert_eq!(statics.get_current(Some(&mut old)), S_OK);
    assert_eq!(old, Some(Package));
    let mut old_folder = Some(StorageFolder);
    assert_eq!(package.get_installed_location(Some(&mut old_folder)), S_OK);
    assert_eq!(old_folder, Some(StorageFolder));
}

#[test]
fn all_reference_stubs_are_not_implemented() {
    // The named FIXME bodies in package.c and designmode.c return E_NOTIMPL.
    let p = PackageStatics;
    for result in [
        p.get_iids(),
        p.get_runtime_class_name(),
        p.get_trust_level(),
        p.activate_instance(),
    ] {
        assert_eq!(result, E_NOTIMPL);
    }
    let d = DesignModeStatics;
    for result in [
        d.get_iids(),
        d.get_runtime_class_name(),
        d.get_trust_level(),
        d.activate_instance(),
        d.design_mode_enabled(),
        d.design_mode2_enabled(),
    ] {
        assert_eq!(result, E_NOTIMPL);
    }
    let pkg = Package;
    for result in [
        pkg.get_iids(),
        pkg.get_runtime_class_name(),
        pkg.get_trust_level(),
        pkg.get_id(),
        pkg.get_is_framework(),
        pkg.get_dependencies(),
    ] {
        assert_eq!(result, E_NOTIMPL);
    }
    let folder = StorageFolder;
    for result in [
        folder.get_iids(),
        folder.get_runtime_class_name(),
        folder.get_trust_level(),
        folder.create_file_async_overload_default_options(),
        folder.create_file_async(),
        folder.create_folder_async_overload_default_options(),
        folder.create_folder_async(),
        folder.get_file_async(),
        folder.get_folder_async(),
        folder.get_item_async(),
        folder.get_files_async_overload_default_options_start_and_count(),
        folder.get_folders_async_overload_default_options_start_and_count(),
        folder.get_items_async_overload_default_start_and_count(),
        folder.rename_async_overload_default_options(),
        folder.rename_async(),
        folder.delete_async_overload_default_options(),
        folder.delete_async(),
        folder.get_basic_properties_async(),
        folder.get_name(),
        folder.get_attributes(),
        folder.get_date_created(),
        folder.is_of_type(),
    ] {
        assert_eq!(result, E_NOTIMPL);
    }
}

#[test]
fn root_parsing_cases_from_pathcch_skiproot() {
    // kernelbase/path.c: get_root_end and PathCchSkipRoot. The public method is
    // used by the `storage_item_get_Path`'s PathCchRemoveFileSpec call.
    for (name, root) in [
        ("", None),
        ("file", None),
        ("/file", None),
        ("\\", Some(1)),
        ("\\\\", Some(2)),
        ("C:", Some(2)),
        ("c:\\", Some(3)),
        ("C:relative", Some(2)),
        ("\\dir\\file", Some(1)),
        ("\\\\server\\share\\file", Some(15)),
        ("\\\\server\\share", Some(14)),
        ("\\\\server\\\\share", Some(9)),
        ("\\\\?\\C:\\dir\\file", Some(7)),
        ("\\\\?\\c:dir", Some(6)),
        ("\\\\?\\uNc\\server\\share\\file", Some(21)),
        ("\\\\?\\", None),
        ("\\\\?\\xyz", None),
        ("\\\\?", None),
    ] {
        assert_eq!(path_cch_skip_root(&wide(name)), root, "{name:?}");
    }
    let volume = "\\\\?\\vOlUmE{12345678-1234-ABCD-1234-0123456789ab}\\folder\\file".to_string();
    assert_eq!(path_cch_skip_root(&wide(&volume)), Some(49));
    let no_slash = "\\\\?\\Volume{12345678-1234-ABCD-1234-0123456789ab}".to_string();
    assert_eq!(path_cch_skip_root(&wide(&no_slash)), Some(48));
    for bad in [
        "\\\\?\\Volume{1234567z-1234-ABCD-1234-0123456789ab}",
        "\\\\?\\Volume{123456781234-ABCD-1234-0123456789ab}",
        "\\\\?\\Volume[12345678-1234-ABCD-1234-0123456789ab}",
        "\\\\?\\Volume{12345678-1234-ABCD-1234-0123456789ab]",
        "\\\\?\\Volume{12345678-1234-ABCD-1234-0123456789a}",
        "\\\\?\\1:\\dir",
    ] {
        assert_eq!(path_cch_skip_root(&wide(bad)), None, "{bad:?}");
    }
    // `isalpha` and `_wcsnicmp` use ASCII-only folding (ntdll/string.c, wcstring.c).
    assert_eq!(path_cch_skip_root(&wide("é:\\file")), None);
    assert_eq!(path_cch_skip_root(&wide("\\\\?\\ÜNC\\share")), None);
}

#[test]
fn remove_file_spec_cases_from_kernelbase_pathcch() {
    // kernelbase/path.c: PathCchRemoveFileSpec's branch at root_end, StrRChrW,
    // repeated backslash and S_FALSE on an already-terminated root.
    for (input, hr, output) in [
        ("", S_FALSE, ""),
        ("file", S_OK, ""),
        ("folder/file", S_OK, ""), // forward slash is not a path separator here
        ("foo\\bar", S_OK, "foo"),
        ("foo\\bar\\", S_OK, "foo\\bar"),
        // doubled separator is dropped too (kernelbase/tests/path.c:1798 "C:\\a\\\\b" -> "C:\\a")
        ("foo\\\\bar", S_OK, "foo"),
        ("C:\\a\\\\b", S_OK, "C:\\a"),
        ("foo\\\\bar\\baz", S_OK, "foo\\\\bar"),
        ("C:", S_FALSE, "C:"),
        ("C:\\", S_FALSE, "C:\\"),
        ("C:\\folder\\file", S_OK, "C:\\folder"),
        ("C:relative", S_OK, "C:"),
        ("\\", S_FALSE, "\\"),
        ("\\folder\\file", S_OK, "\\folder"),
        ("\\\\", S_FALSE, "\\\\"),
        ("\\\\server\\share\\file", S_OK, "\\\\server\\share"),
        // kernelbase/tests/path.c: removefilespec_tests keeps a complete UNC share root.
        ("\\\\server\\share", S_FALSE, "\\\\server\\share"),
        ("\\\\server\\share\\", S_OK, "\\\\server\\share"),
        ("\\\\?\\C:\\folder\\file", S_OK, "\\\\?\\C:\\folder"),
        ("\\\\?\\C:\\", S_FALSE, "\\\\?\\C:\\"),
        (
            "\\\\?\\UNC\\server\\share\\file",
            S_OK,
            "\\\\?\\UNC\\server\\share",
        ),
        (
            "\\\\?\\UNC\\server\\share",
            S_FALSE,
            "\\\\?\\UNC\\server\\share",
        ),
        ("foo\\\\?bar", S_OK, "foo\\"), // last[1] == '?' keeps the extra separator
    ] {
        let mut got = path(input);
        assert_eq!(path_cch_remove_file_spec(&mut got), hr, "{input:?}");
        assert_eq!(got, path(output), "{input:?}");
    }
    let mut nul = path("C:\\folder\\file\0ignored");
    assert_eq!(path_cch_remove_file_spec(&mut nul), S_OK);
    assert_eq!(nul, path("C:\\folder"));
    // kernelbase/path.c: last - path >= size returns E_INVALIDARG, without removal.
    let mut long = path(&format!("C:\\{}\\file", "a".repeat(MAX_PATH)));
    let original = long.clone();
    assert_eq!(path_cch_remove_file_spec(&mut long), E_INVALIDARG);
    assert_eq!(long, original);
}

#[test]
fn module_name_truncation_and_storage_item_path() {
    // package.c:storage_item_get_Path; tests/application.c:test_PackageStatics
    // compares the result against GetModuleFileNameW then PathRemoveFileSpecW.
    // This function's removal rules are specifically PathCchRemoveFileSpec (kernelbase/path.c).
    let folder = StorageFolder;
    let mut output = None;
    assert_eq!(
        folder.get_path(Ok(&path("C:\\a\\application.exe")), Some(&mut output)),
        S_OK
    );
    assert_eq!(output, Some(wide("C:\\a")));
    assert_eq!(
        folder.get_path(Ok(&path("application.exe")), Some(&mut output)),
        S_OK
    );
    assert_eq!(output, None); // WindowsCreateString with zero length is NULL HSTRING
    assert_eq!(
        folder.get_path(Ok(&path("C:\\app.exe")), None),
        E_INVALIDARG
    );
    assert_eq!(
        folder.get_path(Err(126), Some(&mut output)),
        hresult_from_win32(126)
    );
    assert_eq!(
        folder.get_path(Err(0x8000_4001), Some(&mut output)),
        E_NOTIMPL
    );
    assert_eq!(output, None);
    let mut untouched = Some(wide("previous"));
    assert_eq!(folder.get_path(Ok(&[]), Some(&mut untouched)), S_OK);
    assert_eq!(untouched, Some(wide("previous")));
    // loader.c:GetModuleFileNameW and ntdll/loader.c:LdrGetDllFullName:
    // when the name is >= MAX_PATH, only MAX_PATH - 1 units survive, then NUL.
    let long = format!("C:\\{}\\program.exe", "x".repeat(MAX_PATH));
    let truncated = module_file_name_buffer(&wide(&long));
    assert_eq!(truncated.len(), MAX_PATH - 1);
    assert_eq!(truncated[0..3], wide("C:\\"));
    assert_eq!(folder.get_path(Ok(&wide(&long)), Some(&mut output)), S_OK);
    assert_eq!(output, Some(wide("C:\\")));
    assert_eq!(
        module_file_name_buffer(&wide("C:\\a\0ignored")),
        wide("C:\\a")
    );
    assert_eq!(module_file_name_buffer(&wide("")), Vec::<u16>::new());
}

#[test]
fn windows_create_string_validation_and_empty_value() {
    // combase/string.c:WindowsCreateString checks out before checking len.
    let mut out = Some(wide("old"));
    assert_eq!(windows_create_string(&wide("x"), None), E_INVALIDARG);
    assert_eq!(windows_create_string(&wide(""), Some(&mut out)), S_OK);
    assert_eq!(out, None);
    assert_eq!(windows_create_string(&wide("x\0y"), Some(&mut out)), S_OK);
    assert_eq!(out, Some(wide("x")));
}
