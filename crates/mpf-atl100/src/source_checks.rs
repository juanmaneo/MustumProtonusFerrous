//! Source-derived behavior checks against Wine 11.22 `dlls/atl/atl.c`, the implementation shared
//! by atl100 with `_ATL_VER = _ATL_VER_100`, plus the exports in `dlls/atl100/atl100.spec`.

use super::object_map::{
    atl_com_module_get_class_object_optional, atl_com_module_register_class_objects_optional,
    atl_com_module_revoke_class_objects_optional, atl_com_module_unregister_server_optional,
};
use super::*;
use std::cell::RefCell;

const E_FAIL: Hresult = 0x8000_4005_u32 as Hresult;
const E_NOINTERFACE: Hresult = 0x8000_4002_u32 as Hresult;
const E_ACCESSDENIED: Hresult = 0x8007_0005_u32 as Hresult;
const S_FALSE: Hresult = 1;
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
const IID_A: Guid = Guid {
    data1: 0x61,
    data2: 0,
    data3: 0,
    data4: [0; 8],
};
const IID_B: Guid = Guid {
    data1: 0x62,
    data2: 0,
    data3: 0,
    data4: [0; 8],
};
const CATID_X: Guid = Guid {
    data1: 0x78,
    data2: 0,
    data3: 0,
    data4: [0; 8],
};
static CATMAP: [CatMapEntry; 1] = [CatMapEntry {
    i_type: 1,
    pcatid: CATID_X,
}];

thread_local! {
    static LOG: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
}

fn log(value: impl Into<String>) {
    LOG.with(|log| log.borrow_mut().push(value.into()));
}

fn take_log() -> Vec<String> {
    LOG.with(|log| std::mem::take(&mut *log.borrow_mut()))
}

fn query_connection_point_container(source: usize) -> (Hresult, usize) {
    log(format!("query-container:{source}"));
    (S_OK, 0x10)
}

fn query_connection_point_container_fail(source: usize) -> (Hresult, usize) {
    log(format!("query-container-fail:{source}"));
    (E_ACCESSDENIED, 0)
}

fn find_connection_point(container: usize, iid: &Guid) -> (Hresult, usize) {
    log(format!("find-connection-point:{container}:{}", iid.data1));
    (S_OK, 0x20)
}

fn find_connection_point_fail(container: usize, iid: &Guid) -> (Hresult, usize) {
    log(format!(
        "find-connection-point-fail:{container}:{}",
        iid.data1
    ));
    (E_FAIL, 0)
}

fn advise(connection_point: usize, sink: Option<usize>, cookie: &mut u32) -> Hresult {
    log(format!("advise:{connection_point}:{sink:?}"));
    *cookie = 0xdead_beef;
    S_OK
}

fn advise_fail(connection_point: usize, _: Option<usize>, _: &mut u32) -> Hresult {
    log(format!("advise-fail:{connection_point}"));
    E_ACCESSDENIED
}

fn unadvise(connection_point: usize, cookie: u32) -> Hresult {
    log(format!("unadvise:{connection_point}:{cookie}"));
    S_OK
}

fn unadvise_fail(connection_point: usize, cookie: u32) -> Hresult {
    log(format!("unadvise-fail:{connection_point}:{cookie}"));
    E_ACCESSDENIED
}

fn release_container(container: usize) {
    log(format!("release-container:{container}"));
}

fn release_connection_point(connection_point: usize) {
    log(format!("release-connection-point:{connection_point}"));
}

fn connection_point_callbacks() -> ConnectionPointCallbacks {
    ConnectionPointCallbacks {
        query_connection_point_container,
        find_connection_point,
        advise,
        unadvise,
        release_container,
        release_connection_point,
    }
}

#[test]
fn advise_and_unadvise_follow_wine_connection_point_order_and_return_results() {
    let callbacks = connection_point_callbacks();
    let mut cookie = 0;
    take_log();

    assert_eq!(
        atl_advise(None, Some(0x30), &IID_A, &mut cookie, &callbacks),
        E_INVALIDARG
    );
    assert_eq!(
        atl_unadvise(None, &IID_A, 0xdead_beef, &callbacks),
        E_INVALIDARG
    );
    assert!(take_log().is_empty());

    assert_eq!(
        atl_advise(Some(1), Some(0x30), &IID_A, &mut cookie, &callbacks),
        S_OK
    );
    assert_eq!(cookie, 0xdead_beef);
    assert_eq!(
        take_log(),
        [
            "query-container:1",
            "find-connection-point:16:97",
            "release-container:16",
            "advise:32:Some(48)",
            "release-connection-point:32",
        ]
    );

    assert_eq!(atl_unadvise(Some(1), &IID_A, cookie, &callbacks), S_OK);
    assert_eq!(
        take_log(),
        [
            "query-container:1",
            "find-connection-point:16:97",
            "release-container:16",
            "unadvise:32:3735928559",
            "release-connection-point:32",
        ]
    );
}

#[test]
fn connection_point_failures_preserve_hresult_and_release_only_acquired_objects() {
    let mut callbacks = connection_point_callbacks();
    let mut cookie = 0;
    callbacks.query_connection_point_container = query_connection_point_container_fail;
    take_log();
    assert_eq!(
        atl_advise(Some(1), None, &IID_A, &mut cookie, &callbacks),
        E_ACCESSDENIED
    );
    assert_eq!(take_log(), ["query-container-fail:1"]);

    callbacks.query_connection_point_container = query_connection_point_container;
    callbacks.find_connection_point = find_connection_point_fail;
    take_log();
    assert_eq!(atl_unadvise(Some(1), &IID_A, 7, &callbacks), E_FAIL);
    assert_eq!(
        take_log(),
        [
            "query-container:1",
            "find-connection-point-fail:16:97",
            "release-container:16",
        ]
    );

    callbacks.find_connection_point = find_connection_point;
    callbacks.advise = advise_fail;
    take_log();
    assert_eq!(
        atl_advise(Some(1), None, &IID_A, &mut cookie, &callbacks),
        E_ACCESSDENIED
    );
    assert_eq!(
        take_log(),
        [
            "query-container:1",
            "find-connection-point:16:97",
            "release-container:16",
            "advise-fail:32",
            "release-connection-point:32",
        ]
    );

    callbacks.unadvise = unadvise_fail;
    take_log();
    assert_eq!(atl_unadvise(Some(1), &IID_A, 7, &callbacks), E_ACCESSDENIED);
    assert_eq!(
        take_log(),
        [
            "query-container:1",
            "find-connection-point:16:97",
            "release-container:16",
            "unadvise-fail:32:7",
            "release-connection-point:32",
        ]
    );
}

fn categories() -> Option<&'static [CatMapEntry]> {
    Some(&CATMAP)
}

fn no_categories() -> Option<&'static [CatMapEntry]> {
    None
}

fn update_a(register: bool) -> Hresult {
    log(format!("update-a:{register}"));
    S_OK
}

fn update_b(register: bool) -> Hresult {
    log(format!("update-b:{register}"));
    S_OK
}

fn update_fail(register: bool) -> Hresult {
    log(format!("update-fail:{register}"));
    E_FAIL
}

fn register_categories(clsid: &Guid, map: &[CatMapEntry], register: bool) -> Hresult {
    log(format!(
        "categories-{}:{}:{}",
        clsid.data1,
        map.len(),
        register
    ));
    S_OK
}

fn fail_categories(_: &Guid, _: &[CatMapEntry], _: bool) -> Hresult {
    log("categories-fail");
    E_FAIL
}

fn unregister_type_lib(instance: HInstance) -> Hresult {
    log(format!("unregister-type-lib:{instance}"));
    S_OK
}

fn fail_type_lib(_: HInstance) -> Hresult {
    log("type-lib-fail");
    E_FAIL
}

#[test]
fn unregister_server_runs_categories_before_registry_and_type_library_last() {
    // `AtlComModuleUnregisterServer`: category helper(FALSE), update(FALSE), then type-library work.
    let entries = [
        Some(UnregisterEntry {
            pclsid: CLSID_A,
            get_category_map: categories,
            update_registry: update_a,
        }),
        Some(UnregisterEntry {
            pclsid: CLSID_B,
            get_category_map: no_categories,
            update_registry: update_b,
        }),
    ];

    take_log();
    assert_eq!(
        atl_com_module_unregister_server(
            &entries,
            7,
            true,
            None,
            register_categories,
            unregister_type_lib,
        ),
        S_OK
    );
    assert_eq!(
        take_log(),
        [
            "categories-65:1:false",
            "update-a:false",
            "update-b:false",
            "unregister-type-lib:7",
        ]
    );
}

#[test]
fn unregister_server_filters_and_stops_on_first_failure() {
    // Source checks `clsid` before doing any callback and returns the first FAILED HRESULT.
    let entries = [
        Some(UnregisterEntry {
            pclsid: CLSID_A,
            get_category_map: categories,
            update_registry: update_a,
        }),
        Some(UnregisterEntry {
            pclsid: CLSID_B,
            get_category_map: categories,
            update_registry: update_fail,
        }),
    ];
    take_log();
    assert_eq!(
        atl_com_module_unregister_server(
            &entries,
            0,
            true,
            Some(&CLSID_B),
            register_categories,
            fail_type_lib,
        ),
        E_FAIL
    );
    assert_eq!(take_log(), ["categories-66:1:false", "update-fail:false"]);

    let failure = [Some(UnregisterEntry {
        pclsid: CLSID_A,
        get_category_map: categories,
        update_registry: update_a,
    })];
    take_log();
    assert_eq!(
        atl_com_module_unregister_server(
            &failure,
            0,
            false,
            None,
            fail_categories,
            unregister_type_lib,
        ),
        E_FAIL
    );
    assert_eq!(take_log(), ["categories-fail"]);

    let successful = [Some(UnregisterEntry {
        pclsid: CLSID_A,
        get_category_map: no_categories,
        update_registry: update_a,
    })];
    take_log();
    assert_eq!(
        atl_com_module_unregister_server(
            &successful,
            9,
            true,
            None,
            register_categories,
            fail_type_lib,
        ),
        E_FAIL
    );
    assert_eq!(take_log(), ["update-a:false", "type-lib-fail"]);

    take_log();
    assert_eq!(
        atl_com_module_unregister_server(
            &[],
            12,
            true,
            None,
            register_categories,
            unregister_type_lib,
        ),
        S_OK
    );
    assert_eq!(take_log(), ["unregister-type-lib:12"]);

    take_log();
    assert_eq!(
        atl_com_module_unregister_server(
            &[],
            13,
            false,
            None,
            register_categories,
            unregister_type_lib,
        ),
        S_OK
    );
    assert!(take_log().is_empty());
}

fn get_factory() -> (Hresult, Option<usize>) {
    log("get-factory");
    (S_OK, Some(0x100))
}

fn get_factory_failure_with_pointer() -> (Hresult, Option<usize>) {
    log("get-factory-failed-with-pointer");
    (E_FAIL, Some(0x101))
}

fn get_factory_s_false_with_pointer() -> (Hresult, Option<usize>) {
    log("get-factory-s-false-with-pointer");
    (S_FALSE, Some(0x103))
}

fn get_factory_without_pointer() -> (Hresult, Option<usize>) {
    log("get-factory-without-pointer");
    (S_FALSE, None)
}

fn query_factory(factory: usize, iid: &Guid) -> (Hresult, Option<usize>) {
    log(format!("query:{factory}:{}", iid.data1));
    (S_OK, Some(factory + 1))
}

fn release_factory(factory: usize) {
    log(format!("release:{factory}"));
}

fn register_factory_result(
    clsid: &Guid,
    factory: usize,
    context: u32,
    flags: u32,
    cookie: &mut u32,
    result: Hresult,
) -> Hresult {
    log(format!(
        "register:{}:{factory}:{context}:{flags}",
        clsid.data1
    ));
    *cookie = 0xabc;
    result
}

fn register_factory(
    clsid: &Guid,
    factory: usize,
    context: u32,
    flags: u32,
    cookie: &mut u32,
) -> Hresult {
    register_factory_result(clsid, factory, context, flags, cookie, S_OK)
}

fn register_factory_failure_result(
    clsid: &Guid,
    factory: usize,
    context: u32,
    flags: u32,
    cookie: &mut u32,
    registration_result: Hresult,
) -> Hresult {
    let hr = register_factory_result(clsid, factory, context, flags, cookie, registration_result);
    log("register-failed");
    if hr == S_OK {
        E_FAIL
    } else {
        hr
    }
}

fn register_factory_failure(
    clsid: &Guid,
    factory: usize,
    context: u32,
    flags: u32,
    cookie: &mut u32,
) -> Hresult {
    register_factory_failure_result(clsid, factory, context, flags, cookie, S_OK)
}

fn register_factory_failure_passthrough(
    clsid: &Guid,
    factory: usize,
    context: u32,
    flags: u32,
    cookie: &mut u32,
) -> Hresult {
    register_factory_failure_result(clsid, factory, context, flags, cookie, E_ACCESSDENIED)
}

fn get_factory_failure() -> (Hresult, Option<usize>) {
    log("get-factory-failed");
    (E_FAIL, Some(0x102))
}

fn revoke(cookie: u32) -> Hresult {
    log(format!("revoke:{cookie}"));
    S_OK
}

fn revoke_fail(cookie: u32) -> Hresult {
    log(format!("revoke:{cookie}"));
    E_FAIL
}

fn class_entry(
    clsid: Guid,
    get_class_object: Option<GetClassObject>,
    cookie: u32,
) -> Option<ClassObjectEntry> {
    Some(ClassObjectEntry {
        pclsid: clsid,
        get_class_object,
        cached_factory: None,
        register_cookie: cookie,
        release_factory,
    })
}

#[test]
fn class_factory_is_cached_and_queried_for_each_request() {
    // `AtlComModuleGetClassObject` saves pCF after its first get-class-object callback.
    let mut entries = [class_entry(CLSID_A, Some(get_factory), 0)];
    take_log();
    assert_eq!(
        atl_com_module_get_class_object(&mut entries, &CLSID_A, &IID_A, query_factory),
        (S_OK, Some(0x101))
    );
    assert_eq!(
        atl_com_module_get_class_object(&mut entries, &CLSID_A, &IID_A, query_factory),
        (S_OK, Some(0x101))
    );
    assert_eq!(take_log(), ["get-factory", "query:256:97", "query:256:97"]);

    let mut entry = [class_entry(
        CLSID_A,
        Some(get_factory_failure_with_pointer),
        0,
    )];
    assert_eq!(
        atl_com_module_get_class_object(&mut entry, &CLSID_A, &IID_A, query_factory),
        (S_OK, Some(0x102))
    );

    // S_FALSE is a successful HRESULT. A returned factory is still cached and queried.
    let mut s_false_factory = [class_entry(
        CLSID_A,
        Some(get_factory_s_false_with_pointer),
        0,
    )];
    take_log();
    assert_eq!(
        atl_com_module_get_class_object(&mut s_false_factory, &CLSID_A, &IID_A, query_factory),
        (S_OK, Some(0x104))
    );
    assert_eq!(
        take_log(),
        ["get-factory-s-false-with-pointer", "query:259:97"]
    );
    assert_eq!(
        s_false_factory[0].as_ref().unwrap().cached_factory,
        Some(0x103)
    );

    let mut unavailable = [None, class_entry(CLSID_B, None, 0)];
    assert_eq!(
        atl_com_module_get_class_object(&mut unavailable, &CLSID_A, &IID_A, query_factory),
        (0x8004_0111_u32 as Hresult, None)
    );

    let mut no_factory = [class_entry(CLSID_A, Some(get_factory_without_pointer), 0)];
    take_log();
    assert_eq!(
        atl_com_module_get_class_object(&mut no_factory, &CLSID_A, &IID_A, query_factory),
        (S_FALSE, None)
    );
    assert_eq!(take_log(), ["get-factory-without-pointer"]);

    // Wine leaves the output HRESULT at E_NOINTERFACE if the factory callback returns no pointer.
    take_log();
    let mut s_false_without_factory = [class_entry(CLSID_A, Some(get_factory_without_pointer), 0)];
    assert_eq!(
        atl_com_module_get_class_object_optional(
            Some(&mut s_false_without_factory),
            &CLSID_A,
            &IID_A,
            query_factory,
        ),
        (S_FALSE, None)
    );
    assert_eq!(
        atl_com_module_get_class_object_optional(None, &CLSID_A, &IID_A, query_factory),
        (E_INVALIDARG, None)
    );
    assert_eq!(
        atl_com_module_register_class_objects_optional(None, 0, 0, register_factory),
        E_INVALIDARG
    );
    assert_eq!(
        atl_com_module_revoke_class_objects_optional(None, revoke),
        E_INVALIDARG
    );
    assert_eq!(
        atl_com_module_unregister_server_optional(
            None,
            0,
            false,
            None,
            register_categories,
            unregister_type_lib,
        ),
        E_INVALIDARG
    );
    assert_eq!(take_log(), ["get-factory-without-pointer"]);
}

#[test]
fn class_object_walk_registers_then_releases_and_revoke_uses_cookies() {
    // Source releases the factory immediately after CoRegisterClassObject, including failure.
    let mut entries = [
        None,
        class_entry(CLSID_A, None, 11),
        class_entry(CLSID_B, Some(get_factory), 0),
    ];
    take_log();
    assert_eq!(
        atl_com_module_register_class_objects(&mut entries, 3, 4, register_factory),
        S_OK
    );
    assert_eq!(
        take_log(),
        ["get-factory", "register:66:256:3:4", "release:256"]
    );
    assert_eq!(entries[2].as_ref().unwrap().register_cookie, 0xabc);

    take_log();
    assert_eq!(atl_com_module_revoke_class_objects(&entries, revoke), S_OK);
    assert_eq!(take_log(), ["revoke:11", "revoke:2748"]);

    let mut failing = [class_entry(CLSID_A, Some(get_factory), 0)];
    take_log();
    assert_eq!(
        atl_com_module_register_class_objects(&mut failing, 1, 2, register_factory_failure),
        E_FAIL
    );
    assert_eq!(
        take_log(),
        [
            "get-factory",
            "register:65:256:1:2",
            "register-failed",
            "release:256",
        ]
    );

    let mut registration_failure = [class_entry(CLSID_A, Some(get_factory), 0)];
    take_log();
    assert_eq!(
        atl_com_module_register_class_objects(
            &mut registration_failure,
            1,
            2,
            register_factory_failure_passthrough,
        ),
        E_ACCESSDENIED
    );
    assert_eq!(
        take_log(),
        [
            "get-factory",
            "register:65:256:1:2",
            "register-failed",
            "release:256",
        ]
    );

    take_log();
    assert_eq!(
        atl_com_module_revoke_class_objects(&failing, revoke_fail),
        E_FAIL
    );
    assert_eq!(take_log(), ["revoke:2748"]);

    let mut factory_failure = [class_entry(CLSID_A, Some(get_factory_failure), 0)];
    take_log();
    assert_eq!(
        atl_com_module_register_class_objects(&mut factory_failure, 1, 2, register_factory),
        E_FAIL
    );
    assert_eq!(take_log(), ["get-factory-failed"]);

    let mut no_factory = [
        class_entry(CLSID_A, Some(get_factory_without_pointer), 0),
        class_entry(CLSID_B, Some(get_factory), 0),
    ];
    take_log();
    assert_eq!(
        atl_com_module_register_class_objects(&mut no_factory, 3, 4, register_factory),
        S_OK
    );
    assert_eq!(
        take_log(),
        [
            "get-factory-without-pointer",
            "get-factory",
            "register:66:256:3:4",
            "release:256",
        ]
    );

    // Registration proceeds for any non-failing HRESULT when the factory pointer is present.
    let mut s_false_factory = [class_entry(
        CLSID_A,
        Some(get_factory_s_false_with_pointer),
        0,
    )];
    take_log();
    assert_eq!(
        atl_com_module_register_class_objects(&mut s_false_factory, 5, 7, register_factory),
        S_OK
    );
    assert_eq!(
        take_log(),
        [
            "get-factory-s-false-with-pointer",
            "register:65:259:5:7",
            "release:259",
        ]
    );
    assert_eq!(s_false_factory[0].as_ref().unwrap().register_cookie, 0xabc);
}

fn add_ref(interface: usize) {
    log(format!("addref:{interface}"));
}

fn wildcard_fail(this: usize, _: &Guid, _: &mut Option<usize>, dw: usize) -> Hresult {
    log(format!("wildcard:{this}:{dw}"));
    E_FAIL
}

fn wildcard_success(this: usize, _: &Guid, output: &mut Option<usize>, dw: usize) -> Hresult {
    log(format!("wildcard-success:{this}:{dw}"));
    *output = Some(this + dw);
    S_OK
}

fn exact_s_false(this: usize, _: &Guid, output: &mut Option<usize>, _: usize) -> Hresult {
    log(format!("exact:{this}"));
    *output = Some(0xfeed);
    S_FALSE
}

#[test]
fn internal_query_interface_offset_target_adjusts_pointer_and_addrefs() {
    let entries = [InterfaceMapEntry {
        piid: Some(IID_A),
        dw: 0x28,
        target: InterfaceMapTarget::Offset,
    }];
    take_log();

    assert_eq!(
        atl_internal_query_interface(0x1000, &entries, &IID_A, add_ref),
        (S_OK, Some(0x1028))
    );
    assert_eq!(take_log(), ["addref:4136"]);
}

#[test]
fn internal_query_interface_obeys_iunknown_wildcards_and_exact_matches() {
    // `AtlInternalQueryInterface`: IUnknown uses pEntries[0].dw; wildcard failures continue,
    // wildcard S_OK returns, while an exact IID returns even a non-S_OK result immediately.
    let entries = [
        InterfaceMapEntry {
            piid: Some(IID_A),
            dw: 0x20,
            target: InterfaceMapTarget::Offset,
        },
        InterfaceMapEntry {
            piid: None,
            dw: 9,
            target: InterfaceMapTarget::Callback(wildcard_fail),
        },
        InterfaceMapEntry {
            piid: Some(IID_A),
            dw: 0x30,
            target: InterfaceMapTarget::Offset,
        },
    ];
    take_log();
    assert_eq!(
        atl_internal_query_interface(0x100, &entries, &IID_IUNKNOWN, add_ref),
        (S_OK, Some(0x120))
    );
    assert_eq!(take_log(), ["addref:288"]);

    take_log();
    assert_eq!(
        atl_internal_query_interface(0x100, &entries, &IID_A, add_ref),
        (S_OK, Some(0x120))
    );
    assert_eq!(take_log(), ["addref:288"]);

    let wildcard_then_exact = [
        InterfaceMapEntry {
            piid: None,
            dw: 9,
            target: InterfaceMapTarget::Callback(wildcard_fail),
        },
        InterfaceMapEntry {
            piid: Some(IID_A),
            dw: 0,
            target: InterfaceMapTarget::Callback(exact_s_false),
        },
    ];
    take_log();
    assert_eq!(
        atl_internal_query_interface(0x200, &wildcard_then_exact, &IID_A, add_ref),
        (S_FALSE, Some(0xfeed))
    );
    assert_eq!(take_log(), ["wildcard:512:9", "exact:512"]);

    let only_wildcard = [InterfaceMapEntry {
        piid: None,
        dw: 4,
        target: InterfaceMapTarget::Callback(wildcard_success),
    }];
    assert_eq!(
        atl_internal_query_interface(0x10, &only_wildcard, &IID_B, add_ref),
        (S_OK, Some(0x14))
    );
    assert_eq!(
        atl_internal_query_interface(0x10, &[], &IID_B, add_ref),
        (E_NOINTERFACE, None)
    );
    assert_eq!(
        atl_internal_query_interface(0x10, &[], &IID_IUNKNOWN, add_ref),
        (E_NOINTERFACE, None)
    );

    let unmatched_then_wildcard = [
        InterfaceMapEntry {
            piid: Some(IID_A),
            dw: 0,
            target: InterfaceMapTarget::Offset,
        },
        InterfaceMapEntry {
            piid: None,
            dw: 6,
            target: InterfaceMapTarget::Callback(wildcard_fail),
        },
    ];
    take_log();
    assert_eq!(
        atl_internal_query_interface(0x10, &unmatched_then_wildcard, &IID_B, add_ref),
        (E_FAIL, None)
    );
    assert_eq!(take_log(), ["wildcard:16:6"]);
}

#[test]
fn smart_pointer_assignment_matches_addref_release_order_and_ignored_qi_failure() {
    // Source AddRefs before releasing for AtlComPtrAssign, while QIPtrAssign ignores QI's HRESULT.
    take_log();
    let mut slot = Some(3);
    assert_eq!(
        atl_com_ptr_assign(&mut slot, Some(4), add_ref, |v| log(format!("release:{v}"))),
        Some(4)
    );
    assert_eq!(slot, Some(4));
    assert_eq!(take_log(), ["addref:4", "release:3"]);

    fn query_failure(_: usize, _: &Guid) -> (Hresult, Option<usize>) {
        (E_FAIL, None)
    }
    take_log();
    assert_eq!(
        atl_com_qiptr_assign(&mut slot, Some(8), &IID_A, query_failure, |v| {
            log(format!("release:{v}"))
        }),
        None
    );
    assert_eq!(slot, None);
    assert_eq!(take_log(), ["release:4"]);

    slot = Some(5);
    take_log();
    assert_eq!(
        atl_com_ptr_assign(&mut slot, None, add_ref, |v| log(format!("release:{v}"))),
        None
    );
    assert_eq!(slot, None);
    assert_eq!(take_log(), ["release:5"]);

    slot = Some(9);
    take_log();
    assert_eq!(
        atl_com_qiptr_assign(&mut slot, None, &IID_A, query_factory, |v| {
            log(format!("release:{v}"))
        }),
        None
    );
    assert_eq!(slot, None);
    assert_eq!(take_log(), ["release:9"]);

    slot = Some(12);
    take_log();
    assert_eq!(
        atl_com_qiptr_assign(&mut slot, Some(10), &IID_A, query_factory, |v| {
            log(format!("release:{v}"))
        }),
        Some(11)
    );
    assert_eq!(slot, Some(11));
    assert_eq!(take_log(), ["query:10:97", "release:12"]);

    let mut empty_slot = None;
    take_log();
    assert_eq!(
        atl_com_ptr_assign(&mut empty_slot, Some(0x20), add_ref, release_factory),
        Some(0x20)
    );
    assert_eq!(empty_slot, Some(0x20));
    assert_eq!(take_log(), ["addref:32"]);

    empty_slot = None;
    take_log();
    assert_eq!(
        atl_com_qiptr_assign(
            &mut empty_slot,
            Some(0x30),
            &IID_A,
            query_factory,
            release_factory
        ),
        Some(0x31)
    );
    assert_eq!(empty_slot, Some(0x31));
    assert_eq!(take_log(), ["query:48:97"]);
}

#[test]
fn module_term_functions_are_lifo_and_create_wnd_data_is_thread_scoped() {
    // `AtlModuleAddTermFunc` prepends; `AtlCallTermFunc` drains; window data is searched by thread.
    fn term(value: usize) {
        log(format!("term:{value}"));
    }
    let mut module = AtlModule::default();
    assert_eq!(module.add_term_func(term, 1), S_OK);
    assert_eq!(module.add_term_func(term, 2), S_OK);
    assert_eq!(module.pending_term_funcs(), 2);
    take_log();
    module.call_term_funcs();
    assert_eq!(take_log(), ["term:2", "term:1"]);
    assert_eq!(module.pending_term_funcs(), 0);
    module.call_term_funcs();
    assert!(take_log().is_empty());

    module.add_create_wnd_data(CreateWndData::default(), 1, 0xa);
    module.add_create_wnd_data(CreateWndData::default(), 2, 0xb);
    module.add_create_wnd_data(CreateWndData::default(), 1, 0xc);
    assert_eq!(module.extract_create_wnd_data(2), Some(0xb));
    assert_eq!(module.extract_create_wnd_data(1), Some(0xc));
    assert_eq!(module.extract_create_wnd_data(1), Some(0xa));
    assert_eq!(module.extract_create_wnd_data(1), None);
}

#[test]
fn atl100_export_stubs_and_version_return_source_values() {
    // Direct return values from atl.c; winebuild stubs report module and function arguments to ntdll.
    assert_eq!(ATL_VER_100, 0x0a00);
    assert_eq!(atl_get_version(), 0x0a00);
    assert_eq!(atl_free_marshal_stream(), S_OK);
    assert_eq!(atl_marshal_ptr_in_proc(), E_FAIL);
    assert_eq!(atl_unmarshal_ptr(), E_FAIL);
    assert_eq!(atl_ipersist_stream_init_load(), S_OK);
    assert_eq!(atl_ipersist_stream_init_save(), S_OK);
    assert_eq!(atl_ipersist_property_bag_load(), S_OK);
    assert_eq!(atl_ipersist_property_bag_save(), S_OK);
    assert_eq!(atl_set_per_user_registration(true), E_NOTIMPL);
    let mut enabled = true;
    assert_eq!(atl_get_per_user_registration(&mut enabled), S_OK);
    assert!(!enabled);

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
    for (stub, function) in stubs {
        assert_eq!(stub.module, "atl100.dll");
        assert_eq!(stub.function, function);
        assert_eq!(stub.code, EXCEPTION_WINE_STUB);
        assert_eq!(stub.flags, EXCEPTION_NONCONTINUABLE);
        assert_eq!(stub.number_parameters, 2);
    }
}
