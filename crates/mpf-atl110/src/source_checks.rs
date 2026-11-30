//! Source-derived checks against Wine 11.22 `dlls/atl/atl.c`, `dlls/atl110/atl110.spec`, and
//! `include/atlbase.h`. They pin observable call ordering and state transitions rather than the
//! export table alone.

use super::*;
use std::cell::RefCell;

const E_ACCESSDENIED: Hresult = 0x8007_0005_u32 as Hresult;
const CLSID_A: Guid = Guid {
    data1: 0x41,
    data2: 0,
    data3: 0,
    data4: [0; 8],
};
const CLSID_B: Guid = Guid {
    data1: 0x42,
    ..CLSID_A
};
const IID_TEST: Guid = Guid {
    data1: 0x99,
    ..CLSID_A
};
const CATID_TEST: Guid = Guid {
    data1: 0x58,
    ..CLSID_A
};
static CATEGORIES: [CatMapEntry; 1] = [CatMapEntry {
    i_type: 1,
    category: CATID_TEST,
}];

thread_local! {
    static LOG: RefCell<String> = const { RefCell::new(String::new()) };
}

fn log(event: &str) {
    LOG.with(|log| log.borrow_mut().push_str(event));
}

fn take_log() -> String {
    LOG.with(|log| std::mem::take(&mut *log.borrow_mut()))
}

fn categories() -> Option<&'static [CatMapEntry]> {
    Some(&CATEGORIES)
}

fn no_categories() -> Option<&'static [CatMapEntry]> {
    None
}

fn update_registry(register: bool) -> Hresult {
    log(if register {
        "update:true;"
    } else {
        "update:false;"
    });
    S_OK
}

fn update_registry_failure(register: bool) -> Hresult {
    log(if register {
        "update:true;"
    } else {
        "update:false;"
    });
    E_ACCESSDENIED
}

#[test]
fn registry_update_callbacks_preserve_registration_mode_and_hresult() {
    take_log();
    assert_eq!(update_registry(true), S_OK);
    assert_eq!(take_log(), "update:true;");

    take_log();
    assert_eq!(update_registry_failure(true), E_ACCESSDENIED);
    assert_eq!(take_log(), "update:true;");
}

fn entry(class_id: Guid, getter: Option<usize>, creator: usize) -> Option<ObjMapEntry> {
    Some(ObjMapEntry::new(
        class_id,
        getter,
        creator,
        update_registry,
        categories,
    ))
}

struct Runtime {
    events: Vec<String>,
    create_hr: Hresult,
    create_object: Option<usize>,
    query_hr: Hresult,
    query_object: Option<usize>,
    register_hr: Hresult,
    cookie: u32,
    revoke_hr: Hresult,
    categories_hr: Hresult,
    type_library_hr: Hresult,
}

impl Default for Runtime {
    fn default() -> Self {
        Self {
            events: Vec::new(),
            create_hr: S_OK,
            create_object: Some(90),
            query_hr: S_OK,
            query_object: Some(91),
            register_hr: S_OK,
            cookie: 123,
            revoke_hr: S_OK,
            categories_hr: S_OK,
            type_library_hr: S_OK,
        }
    }
}

impl Runtime {
    fn record(&mut self, event: String) {
        log(&event);
        self.events.push(event);
    }
}

impl ComRuntime for Runtime {
    fn create_class_factory(
        &mut self,
        getter: usize,
        creator: usize,
        iid: &Guid,
    ) -> (Hresult, Option<usize>) {
        self.record(format!("factory:{getter}:{creator}:{};", iid.data1));
        (self.create_hr, self.create_object)
    }

    fn query_interface(&mut self, unknown: usize, iid: &Guid) -> (Hresult, Option<usize>) {
        self.record(format!("query:{unknown}:{};", iid.data1));
        (self.query_hr, self.query_object)
    }

    fn register_class_object(
        &mut self,
        class_id: &Guid,
        class_factory: usize,
        context: u32,
        flags: u32,
    ) -> (Hresult, u32) {
        self.record(format!(
            "register:{}:{class_factory}:{context}:{flags};",
            class_id.data1
        ));
        (self.register_hr, self.cookie)
    }

    fn revoke_class_object(&mut self, registration_cookie: u32) -> Hresult {
        self.record(format!("revoke:{registration_cookie};"));
        self.revoke_hr
    }

    fn register_class_categories(
        &mut self,
        class_id: &Guid,
        categories: &[CatMapEntry],
        register: bool,
    ) -> Hresult {
        self.record(format!(
            "categories:{}:{}:{};",
            class_id.data1,
            categories.len(),
            register
        ));
        self.categories_hr
    }

    fn unregister_type_library(&mut self, module_instance: usize) -> Hresult {
        self.record(format!("typelib:{module_instance};"));
        self.type_library_hr
    }

    fn release(&mut self, unknown: usize) {
        self.record(format!("release:{unknown};"));
    }
}

#[test]
fn atl110_class_factory_is_cached_but_each_request_queries_the_iid() {
    // `AtlComModuleGetClassObject` fills `pCache->pCF` once, and then calls
    // `IUnknown_QueryInterface` for each requested IID.
    let mut map = [entry(CLSID_A, Some(10), 20)];
    let mut runtime = Runtime::default();
    take_log();

    assert_eq!(
        atl_com_module_get_class_object(&mut map, &CLSID_A, &IID_TEST, &mut runtime),
        (S_OK, Some(91))
    );
    assert_eq!(
        atl_com_module_get_class_object(&mut map, &CLSID_A, &IID_TEST, &mut runtime),
        (S_OK, Some(91))
    );
    assert_eq!(take_log(), "factory:10:20:0;query:90:153;query:90:153;");
    assert_eq!(map[0].as_ref().unwrap().cached_class_factory, Some(90));

    // `S_FALSE` is successful: retain the non-null factory and query it just like `S_OK`.
    let mut map = [entry(CLSID_A, Some(10), 20)];
    let mut runtime = Runtime {
        create_hr: 1,
        ..Runtime::default()
    };
    take_log();
    assert_eq!(
        atl_com_module_get_class_object(&mut map, &CLSID_A, &IID_TEST, &mut runtime),
        (S_OK, Some(91))
    );
    assert_eq!(take_log(), "factory:10:20:0;query:90:153;");
    assert_eq!(map[0].as_ref().unwrap().cached_class_factory, Some(90));
}

#[test]
fn get_class_object_skips_null_and_nonmatching_entries_and_reports_missing_class() {
    // The C loop skips NULL map entries and returns `CLASS_E_CLASSNOTAVAILABLE` when no matching
    // class with a `pfnGetClassObject` is found.
    let mut map = [None, entry(CLSID_A, None, 20), entry(CLSID_B, Some(12), 22)];
    let mut runtime = Runtime::default();
    take_log();

    assert_eq!(
        atl_com_module_get_class_object(&mut map, &CLSID_A, &IID_TEST, &mut runtime),
        (CLASS_E_CLASSNOTAVAILABLE, None)
    );
    assert!(take_log().is_empty());
}

#[test]
fn get_class_object_returns_factory_creation_failure_without_caching_or_querying() {
    let mut map = [entry(CLSID_A, Some(10), 20)];
    let mut runtime = Runtime {
        create_hr: E_ACCESSDENIED,
        create_object: None,
        ..Runtime::default()
    };
    take_log();

    assert_eq!(
        atl_com_module_get_class_object(&mut map, &CLSID_A, &IID_TEST, &mut runtime),
        (E_ACCESSDENIED, None)
    );
    assert_eq!(take_log(), "factory:10:20:0;");
    assert!(map[0].as_ref().unwrap().cached_class_factory.is_none());
}

#[test]
fn get_class_object_propagates_query_failure_after_caching_factory() {
    let mut map = [entry(CLSID_A, Some(10), 20)];
    let mut runtime = Runtime {
        query_hr: E_ACCESSDENIED,
        query_object: None,
        ..Runtime::default()
    };
    take_log();

    assert_eq!(
        atl_com_module_get_class_object(&mut map, &CLSID_A, &IID_TEST, &mut runtime),
        (E_ACCESSDENIED, None)
    );
    assert_eq!(take_log(), "factory:10:20:0;query:90:153;");
    assert_eq!(map[0].as_ref().unwrap().cached_class_factory, Some(90));
}

#[test]
fn register_class_objects_creates_registers_releases_and_caches_cookie() {
    // `AtlComModuleRegisterClassObjects` uses the IUnknown factory, stores the registration cookie,
    // releases the temporary factory after CoRegisterClassObject, and skips missing creators.
    let mut map = [None, entry(CLSID_A, Some(10), 20), entry(CLSID_B, None, 22)];
    let mut runtime = Runtime::default();
    take_log();

    assert_eq!(
        atl_com_module_register_class_objects(&mut map, 5, 7, &mut runtime),
        S_OK
    );
    assert_eq!(take_log(), "factory:10:20:0;register:65:90:5:7;release:90;");
    assert_eq!(map[1].as_ref().unwrap().registration_cookie, 123);
}

#[test]
fn register_class_objects_returns_s_false_when_map_has_no_creatable_entries() {
    let mut map = [None, entry(CLSID_A, None, 20)];
    let mut runtime = Runtime::default();
    take_log();

    assert_eq!(
        atl_com_module_register_class_objects(&mut map, 5, 7, &mut runtime),
        S_FALSE
    );
    assert!(take_log().is_empty());
}

#[test]
fn register_class_objects_returns_s_ok_when_entry_is_registered() {
    let mut map = [entry(CLSID_A, Some(10), 20)];
    let mut runtime = Runtime {
        create_hr: 1,
        ..Runtime::default()
    };
    take_log();

    assert_eq!(
        atl_com_module_register_class_objects(&mut map, 5, 7, &mut runtime),
        S_OK
    );
    assert_eq!(take_log(), "factory:10:20:0;register:65:90:5:7;release:90;");
}

#[test]
fn register_class_objects_releases_factory_on_registration_failure_and_stops() {
    // C releases the temporary IUnknown after CoRegisterClassObject regardless of its HRESULT,
    // then returns the failing HRESULT without processing later entries.
    let mut map = [entry(CLSID_A, Some(10), 20), entry(CLSID_B, Some(11), 21)];
    let mut runtime = Runtime {
        register_hr: E_ACCESSDENIED,
        ..Runtime::default()
    };
    take_log();

    assert_eq!(
        atl_com_module_register_class_objects(&mut map, 1, 2, &mut runtime),
        E_ACCESSDENIED
    );
    assert_eq!(take_log(), "factory:10:20:0;register:65:90:1:2;release:90;");
}

#[test]
fn register_class_objects_stops_when_factory_creation_fails_or_returns_no_interface() {
    let mut map = [entry(CLSID_A, Some(10), 20), entry(CLSID_B, Some(11), 21)];
    let mut runtime = Runtime {
        create_hr: E_ACCESSDENIED,
        ..Runtime::default()
    };
    take_log();

    assert_eq!(
        atl_com_module_register_class_objects(&mut map, 1, 2, &mut runtime),
        E_ACCESSDENIED
    );
    assert_eq!(take_log(), "factory:10:20:0;");

    let mut map = [entry(CLSID_A, Some(10), 20)];
    let mut runtime = Runtime {
        create_object: None,
        ..Runtime::default()
    };
    take_log();

    assert_eq!(
        atl_com_module_register_class_objects(&mut map, 1, 2, &mut runtime),
        E_FAIL
    );
    assert_eq!(take_log(), "factory:10:20:0;");
}

#[test]
fn revoke_stops_at_first_failure() {
    let mut first = entry(CLSID_A, None, 0).unwrap();
    first.registration_cookie = 4;
    let mut second = entry(CLSID_B, None, 0).unwrap();
    second.registration_cookie = 8;
    let map = [Some(first), Some(second)];
    let mut runtime = Runtime {
        revoke_hr: E_ACCESSDENIED,
        ..Runtime::default()
    };
    take_log();

    assert_eq!(
        atl_com_module_revoke_class_objects(&map, &mut runtime),
        E_ACCESSDENIED
    );
    assert_eq!(take_log(), "revoke:4;");
}

#[test]
fn revoke_walks_all_nonnull_entries_including_entries_without_creators() {
    // `AtlComModuleRevokeClassObjects` does not check `pfnGetClassObject`; it revokes every
    // non-NULL entry using the cookie in the ATL 110 cache.
    let mut first = entry(CLSID_A, None, 0).unwrap();
    first.registration_cookie = 4;
    let mut second = entry(CLSID_B, Some(11), 21).unwrap();
    second.registration_cookie = 8;
    let map = [None, Some(first), Some(second)];
    let mut runtime = Runtime::default();
    take_log();

    assert_eq!(
        atl_com_module_revoke_class_objects(&map, &mut runtime),
        S_OK
    );
    assert_eq!(take_log(), "revoke:4;revoke:8;");
}

#[test]
fn unregister_server_orders_categories_registry_and_type_library_and_filters_clsid() {
    // `AtlComModuleUnregisterServer` visits only matching CLSIDs and orders category removal before
    // `pfnUpdateRegistry(FALSE)`, with type-library unregister last.
    let map = [entry(CLSID_A, None, 0), entry(CLSID_B, None, 0)];
    let mut runtime = Runtime::default();
    take_log();

    assert_eq!(
        atl_com_module_unregister_server(&map, 7, true, Some(&CLSID_B), &mut runtime),
        S_OK
    );
    assert_eq!(take_log(), "categories:66:1:false;update:false;typelib:7;");
}

#[test]
fn unregister_server_skips_a_null_category_map() {
    // Wine calls `pfnGetCategoryMap` but skips the category-helper pass when it returns NULL.
    let map = [Some(ObjMapEntry::new(
        CLSID_A,
        None,
        0,
        update_registry,
        no_categories,
    ))];
    let mut runtime = Runtime::default();
    take_log();

    assert_eq!(
        atl_com_module_unregister_server(&map, 0, false, None, &mut runtime),
        S_OK
    );
    assert_eq!(take_log(), "update:false;");
}

#[test]
fn unregister_server_stops_at_first_category_failure() {
    // A failing category helper returns immediately, before registry updates and the typelib pass.
    let map = [entry(CLSID_A, None, 0)];
    let mut runtime = Runtime {
        categories_hr: E_ACCESSDENIED,
        ..Runtime::default()
    };
    take_log();

    assert_eq!(
        atl_com_module_unregister_server(&map, 7, true, None, &mut runtime),
        E_ACCESSDENIED
    );
    assert_eq!(take_log(), "categories:65:1:false;");
}

#[test]
fn unregister_server_stops_on_registry_failure_and_returns_type_library_failure() {
    let map = [Some(ObjMapEntry::new(
        CLSID_A,
        None,
        0,
        update_registry_failure,
        no_categories,
    ))];
    let mut runtime = Runtime::default();
    take_log();

    assert_eq!(
        atl_com_module_unregister_server(&map, 7, true, None, &mut runtime),
        E_ACCESSDENIED
    );
    assert_eq!(take_log(), "update:false;");

    let mut runtime = Runtime {
        type_library_hr: E_ACCESSDENIED,
        ..Runtime::default()
    };
    take_log();

    assert_eq!(
        atl_com_module_unregister_server(&[], 7, true, None, &mut runtime),
        E_ACCESSDENIED
    );
    assert_eq!(take_log(), "typelib:7;");
}

#[test]
fn atl110_module_version_per_user_behavior_and_term_callbacks_match_source() {
    // `AtlGetVersion` returns `_ATL_VER_110`; the Wine implementations of the per-user APIs are
    // respectively E_NOTIMPL and S_OK with a false output. ATL 110 term functions are prepended
    // and therefore called newest-first.
    assert_eq!(atl_get_version(usize::MAX), 0x0b00);
    assert_eq!(atl_set_per_user_registration(true), E_NOTIMPL);
    let mut enabled = true;
    assert_eq!(atl_get_per_user_registration(&mut enabled), S_OK);
    assert!(!enabled);

    thread_local! {
        static TERM_LOG: RefCell<Vec<usize>> = const { RefCell::new(Vec::new()) };
    }
    fn record_term(data: usize) {
        TERM_LOG.with(|log| log.borrow_mut().push(data));
    }

    let mut module = TermFunc::new();
    assert_eq!(atl_module_add_term_func(&mut module, record_term, 1), S_OK);
    assert_eq!(atl_module_add_term_func(&mut module, record_term, 2), S_OK);
    assert_eq!(atl_module_add_term_func(&mut module, record_term, 3), S_OK);
    atl_call_term_func(&mut module);
    assert!(module.is_empty());
    TERM_LOG.with(|log| assert_eq!(&*log.borrow(), &[3, 2, 1]));

    // Calling the drain operation again on an empty module is a no-op.
    atl_call_term_func(&mut module);
    assert!(module.is_empty());
    TERM_LOG.with(|log| assert_eq!(&*log.borrow(), &[3, 2, 1]));
}

#[test]
fn win_module_init_checks_cb_size_and_initializes_the_create_window_list() {
    // Wine's AtlWinModuleInit checks `cbSize != sizeof(*winmod)` before initializing the critical
    // section and setting `m_pCreateWndList` to NULL (atl.c:418-423; exported by atl110.spec).
    let mut module = WinModule::new();
    let blank = CreateWndData {
        this_pointer: 0,
        thread_id: 0,
    };
    atl_win_module_add_create_wnd_data(&mut module, blank, 42, 7);
    assert_eq!(module.pending_create_window_data(), 1);

    assert_eq!(atl_win_module_init(&mut module, 10, 11), E_INVALIDARG);
    assert_eq!(module.pending_create_window_data(), 1);

    assert_eq!(atl_win_module_init(&mut module, 11, 11), S_OK);
    assert_eq!(module.pending_create_window_data(), 0);
}

#[test]
fn create_window_data_is_thread_tagged_and_extracted_from_the_thread_specific_position() {
    // `AtlWinModuleAddCreateWndData` prepends and stores the current thread ID. Extraction removes
    // the first matching thread entry without removing entries for other threads.
    let mut module = WinModule::new();
    let blank = CreateWndData {
        this_pointer: 0,
        thread_id: 0,
    };
    atl_win_module_add_create_wnd_data(&mut module, blank, 10, 1);
    atl_win_module_add_create_wnd_data(&mut module, blank, 20, 2);
    atl_win_module_add_create_wnd_data(&mut module, blank, 30, 1);

    assert_eq!(
        atl_win_module_extract_create_wnd_data(&mut module, 1),
        Some(30)
    );
    assert_eq!(atl_win_module_extract_create_wnd_data(&mut module, 3), None);
    assert_eq!(
        atl_win_module_extract_create_wnd_data(&mut module, 1),
        Some(10)
    );
    assert_eq!(
        atl_win_module_extract_create_wnd_data(&mut module, 2),
        Some(20)
    );
    assert_eq!(module.pending_create_window_data(), 0);
}
