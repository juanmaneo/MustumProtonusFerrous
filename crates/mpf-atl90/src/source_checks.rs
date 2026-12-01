//! Tests derived from Wine 11.22 `dlls/atl/atl.c`, `dlls/atl90/atl90.spec`,
//! `dlls/atl90/Makefile.in`, and `include/atlbase.h`.

use super::*;
use std::cell::RefCell;

const E_FAIL: Hresult = 0x8000_4005_u32 as Hresult;
const CLSID_A: Guid = Guid {
    data1: 0x41,
    data2: 0,
    data3: 0,
    data4: [0; 8],
};
const CLSID_B: Guid = Guid {
    data1: 0x42,
    data2: 0,
    data3: 0,
    data4: [0; 8],
};
const CATID: Guid = Guid {
    data1: 0x58,
    data2: 0,
    data3: 0,
    data4: [0; 8],
};
static CATMAP: [CatMapEntry; 1] = [CatMapEntry {
    i_type: 1,
    catid: CATID,
}];

thread_local! {
    static CALLS: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
}

fn record(call: impl Into<String>) {
    CALLS.with(|calls| calls.borrow_mut().push(call.into()));
}

fn calls() -> Vec<String> {
    CALLS.with(|calls| std::mem::take(&mut *calls.borrow_mut()))
}

fn update_a(register: bool) -> Hresult {
    record(format!("update-a-{register}"));
    S_OK
}
fn update_b(register: bool) -> Hresult {
    record(format!("update-b-{register}"));
    S_OK
}
fn update_fail(register: bool) -> Hresult {
    record(format!("update-fail-{register}"));
    E_FAIL
}
fn categories() -> Option<&'static [CatMapEntry]> {
    Some(&CATMAP)
}
fn no_categories() -> Option<&'static [CatMapEntry]> {
    None
}
fn categories_ok(clsid: &Guid, map: &[CatMapEntry], register: bool) -> Hresult {
    assert_eq!(map, &CATMAP);
    record(format!("categories-{}-{register}", clsid.data1));
    S_OK
}
fn categories_fail(clsid: &Guid, _: &[CatMapEntry], register: bool) -> Hresult {
    record(format!("categories-{}-{register}", clsid.data1));
    E_FAIL
}
fn typelib(hinst: HInstance) -> Hresult {
    record(format!("typelib-{hinst}"));
    S_OK
}
fn typelib_fail(hinst: HInstance) -> Hresult {
    record(format!("typelib-fail-{hinst}"));
    E_FAIL
}

fn entry(
    clsid: Guid,
    update_registry: fn(bool) -> Hresult,
    get_category_map: fn() -> Option<&'static [CatMapEntry]>,
) -> Option<ObjMapEntry> {
    Some(ObjMapEntry {
        clsid,
        update_registry,
        get_category_map,
    })
}

#[test]
fn atl90_version_and_per_user_registration_follow_shared_atl_source() {
    // `atl90/Makefile.in` sets _ATL_VER_90; `AtlGetVersion` returns _ATL_VER verbatim.
    assert_eq!(atl_get_version(0xdead), 0x0900);
    // The `_ATL_VER >= _ATL_VER_90` implementation returns E_NOTIMPL for set and writes FALSE,
    // then returns S_OK for get.
    assert_eq!(atl_set_per_user_registration(true), E_NOTIMPL);
    assert_eq!(atl_set_per_user_registration(false), E_NOTIMPL);
    let mut enabled = true;
    assert_eq!(atl_get_per_user_registration(&mut enabled), S_OK);
    assert!(!enabled);
}

#[test]
fn unregister_server_filters_and_removes_categories_before_registry() {
    let map = [
        entry(CLSID_A, update_a, categories),
        None,
        entry(CLSID_B, update_b, categories),
    ];
    assert_eq!(
        atl_com_module_unregister_server(&map, 9, true, Some(&CLSID_B), categories_ok, typelib),
        S_OK
    );
    assert_eq!(
        calls(),
        ["categories-66-false", "update-b-false", "typelib-9"]
    );
}

#[test]
fn unregister_without_category_map_only_updates_registry() {
    let map = [entry(CLSID_A, update_a, no_categories)];
    assert_eq!(
        atl_com_module_unregister_server(&map, 0, false, None, categories_ok, typelib),
        S_OK
    );
    assert_eq!(calls(), ["update-a-false"]);
}

#[test]
fn unregister_failure_stops_the_walk_and_skips_type_library() {
    let map = [
        entry(CLSID_A, update_fail, categories),
        entry(CLSID_B, update_b, no_categories),
    ];
    assert_eq!(
        atl_com_module_unregister_server(&map, 7, true, None, categories_ok, typelib),
        E_FAIL
    );
    assert_eq!(calls(), ["categories-65-false", "update-fail-false"]);

    let map = [entry(CLSID_A, update_a, categories)];
    assert_eq!(
        atl_com_module_unregister_server(&map, 7, true, None, categories_fail, typelib),
        E_FAIL
    );
    assert_eq!(calls(), ["categories-65-false"]);
}

#[test]
fn unregister_type_library_failure_is_returned_unchanged() {
    assert_eq!(
        atl_com_module_unregister_server(&[], 0x1234, true, None, categories_ok, typelib_fail),
        E_FAIL
    );
    assert_eq!(calls(), ["typelib-fail-4660"]);
}

#[test]
fn win_module_init_rejects_wrong_size_and_keeps_pending_data() {
    // AtlWinModuleInit (atl.c) returns E_INVALIDARG when cbSize != sizeof(*winmod) and does not
    // touch the module, so pending create-window data survives.
    let module = AtlWinModule::default();
    atl_win_module_add_create_wnd_data(&module, 7, 0xdead_0001)
        .expect("adding pending data should succeed");

    assert_eq!(
        atl_win_module_init(&module, 0x30, 0x38).expect("invalid size should not lock the list"),
        E_INVALIDARG
    );
    assert_eq!(
        atl_win_module_extract_create_wnd_data(&module, 7)
            .expect("extracting pending data should succeed"),
        Some(0xdead_0001),
        "a rejected AtlWinModuleInit must leave the create-window list unchanged"
    );
}

#[test]
fn win_module_init_at_exact_size_resets_the_pending_list() {
    // AtlWinModuleInit sets m_pCreateWndList to NULL after the size check succeeds.
    let module = AtlWinModule::default();
    atl_win_module_add_create_wnd_data(&module, 7, 0xdead_0001)
        .expect("adding pending data should succeed");

    assert_eq!(
        atl_win_module_init(&module, 0x38, 0x38).expect("initializing exact size should succeed"),
        S_OK
    );
    assert_eq!(
        atl_win_module_extract_create_wnd_data(&module, 7)
            .expect("extracting cleared data should succeed"),
        None,
        "a successful AtlWinModuleInit must clear the create-window list"
    );
}

#[test]
fn atl90_spec_stubs_identify_the_module_and_export() {
    let stubs = [
        (atl_set_error_info(), "AtlSetErrorInfo"),
        (atl_dev_mode_w2a(), "AtlDevModeW2A"),
        (
            atl_win_module_register_wnd_class_info_w(),
            "AtlWinModuleRegisterWndClassInfoW",
        ),
        (
            atl_win_module_register_wnd_class_info_a(),
            "AtlWinModuleRegisterWndClassInfoA",
        ),
        (atl_un_register_type_lib(), "AtlUnRegisterTypeLib"),
        (
            atl_win_module_register_class_ex_w(),
            "AtlWinModuleRegisterClassExW",
        ),
        (
            atl_win_module_register_class_ex_a(),
            "AtlWinModuleRegisterClassExA",
        ),
        (atl_win_module_term(), "AtlWinModuleTerm"),
    ];
    for (stub, export) in stubs {
        assert_eq!(stub.module, "atl90.dll");
        assert_eq!(stub.function, export);
        assert_eq!(stub.code, EXCEPTION_WINE_STUB);
        assert_eq!(stub.flags, EXCEPTION_NONCONTINUABLE);
        assert_eq!(stub.number_parameters, 2);
    }
}
