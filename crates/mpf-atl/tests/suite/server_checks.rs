//! Checks of the `AtlModuleRegisterServer` walk against `dlls/atl/atl30.c`, with the host
//! recording the category and type-library calls it receives.

use std::sync::atomic::{AtomicU32, Ordering};

use mpf_atl::{CategoryKind, CategoryMapEntry, Error, Guid, Module, ObjectMapEntry, ServerHost};

/// Defines a `fn(bool)` registration callback that counts its calls and returns `$result`.
macro_rules! counting_update {
    ($name:ident, $counter:ident, $result:expr) => {
        static $counter: AtomicU32 = AtomicU32::new(0);

        fn $name(register: bool) -> Result<(), Error> {
            assert!(register, "AtlModuleRegisterServer only registers");
            $counter.fetch_add(1, Ordering::SeqCst);
            $result
        }
    };
}

counting_update!(update_a, CALLS_A, Ok(()));
counting_update!(update_b, CALLS_B, Ok(()));
counting_update!(update_c, CALLS_C, Ok(()));
counting_update!(update_d, CALLS_D, Ok(()));
counting_update!(update_e, CALLS_E, Err(Error::Fail));
counting_update!(update_f, CALLS_F, Ok(()));
counting_update!(update_g, CALLS_G, Ok(()));
counting_update!(update_h, CALLS_H, Ok(()));
counting_update!(update_i, CALLS_I, Ok(()));

const CLSID_1: Guid = guid(1);
const CLSID_2: Guid = guid(2);
const CLSID_3: Guid = guid(3);
const CLSID_4: Guid = guid(4);

const fn guid(data1: u32) -> Guid {
    Guid {
        data1,
        data2: 0,
        data3: 0,
        data4: [0; 8],
    }
}

static IMPLEMENTED: [CategoryMapEntry; 1] = [CategoryMapEntry {
    kind: CategoryKind::Implemented,
    catid: guid(0x100),
}];

/// Records each host call as text, and fails the operations selected by the flags.
#[derive(Default)]
struct RecordingHost {
    log: Vec<String>,
    fail_categories: bool,
    fail_type_lib: bool,
}

impl ServerHost for RecordingHost {
    fn register_class_categories(
        &mut self,
        clsid: &Guid,
        catmap: &[CategoryMapEntry],
    ) -> Result<(), Error> {
        self.log
            .push(format!("categories {} {}", clsid.data1, catmap.len()));
        if self.fail_categories {
            Err(Error::Hresult(0x8000_4005))
        } else {
            Ok(())
        }
    }

    fn register_type_lib(&mut self, index: Option<&[u16]>) -> Result<(), Error> {
        let index = index.map_or_else(|| "all".to_owned(), String::from_utf16_lossy);
        self.log.push(format!("typelib {index}"));
        if self.fail_type_lib {
            Err(Error::Hresult(0x8002_801c))
        } else {
            Ok(())
        }
    }
}

fn v2_module() -> Module {
    Module::init(Module::SIZE, &[]).expect("AtlModuleInit with sizeof succeeds")
}

#[test]
fn registers_every_object_then_its_categories_then_the_type_library() {
    let objects = [
        ObjectMapEntry {
            clsid: CLSID_1,
            update_registry: update_a,
            category_map: Some(&IMPLEMENTED),
        },
        ObjectMapEntry {
            clsid: CLSID_2,
            update_registry: update_b,
            category_map: None,
        },
    ];
    let mut host = RecordingHost::default();
    v2_module()
        .register_server(&mut host, &objects, None, true)
        .expect("registration succeeds");
    assert_eq!(
        host.log,
        ["categories 1 1", "typelib all"],
        "each object's categories should be registered before the type library"
    );
    assert_eq!(CALLS_A.load(Ordering::SeqCst), 1, "object A registers once");
    assert_eq!(CALLS_B.load(Ordering::SeqCst), 1, "object B registers once");
}

#[test]
fn clsid_filter_selects_one_object_and_skips_the_type_library() {
    let objects = [
        ObjectMapEntry {
            clsid: CLSID_3,
            update_registry: update_c,
            category_map: Some(&IMPLEMENTED),
        },
        ObjectMapEntry {
            clsid: CLSID_4,
            update_registry: update_d,
            category_map: None,
        },
    ];
    let mut host = RecordingHost::default();
    v2_module()
        .register_server(&mut host, &objects, Some(&CLSID_4), false)
        .expect("registration succeeds");
    assert!(
        host.log.is_empty(),
        "a non-matching object's categories and the skipped type library should not be reached"
    );
    assert_eq!(
        CALLS_C.load(Ordering::SeqCst),
        0,
        "a non-matching object should not be registered"
    );
    assert_eq!(
        CALLS_D.load(Ordering::SeqCst),
        1,
        "the matching object should be registered"
    );
}

#[test]
fn failing_object_stops_the_walk_before_later_objects() {
    let objects = [
        ObjectMapEntry {
            clsid: CLSID_1,
            update_registry: update_e,
            category_map: None,
        },
        ObjectMapEntry {
            clsid: CLSID_2,
            update_registry: update_f,
            category_map: Some(&IMPLEMENTED),
        },
    ];
    let mut host = RecordingHost::default();
    let result = v2_module().register_server(&mut host, &objects, None, true);
    assert_eq!(
        result,
        Err(Error::Fail),
        "the object's failure should be returned"
    );
    assert_eq!(
        CALLS_F.load(Ordering::SeqCst),
        0,
        "the walk should stop before the second object"
    );
    assert!(
        host.log.is_empty(),
        "no categories or type library should be registered after a failure"
    );
}

#[test]
fn category_failure_stops_before_later_objects_and_the_type_library() {
    let objects = [
        ObjectMapEntry {
            clsid: CLSID_1,
            update_registry: update_g,
            category_map: Some(&IMPLEMENTED),
        },
        ObjectMapEntry {
            clsid: CLSID_2,
            update_registry: update_h,
            category_map: None,
        },
    ];
    let mut host = RecordingHost {
        fail_categories: true,
        ..RecordingHost::default()
    };
    let result = v2_module().register_server(&mut host, &objects, None, true);
    assert_eq!(
        result,
        Err(Error::Hresult(0x8000_4005)),
        "the category failure should be returned unchanged"
    );
    assert_eq!(
        host.log,
        ["categories 1 1"],
        "only the failing category call should be recorded"
    );
    assert_eq!(
        CALLS_H.load(Ordering::SeqCst),
        0,
        "the walk should stop before the second object"
    );
}

#[test]
fn type_library_failure_is_returned() {
    let mut host = RecordingHost {
        fail_type_lib: true,
        ..RecordingHost::default()
    };
    let result = v2_module().register_server(&mut host, &[], None, true);
    assert_eq!(
        result,
        Err(Error::Hresult(0x8002_801c)),
        "the type-library failure should be returned unchanged"
    );
    assert_eq!(host.log, ["typelib all"]);
}

#[test]
fn v1_module_skips_category_maps() {
    let objects = [ObjectMapEntry {
        clsid: CLSID_1,
        update_registry: update_i,
        category_map: Some(&IMPLEMENTED),
    }];
    let module = Module::init(Module::V1_SIZE, &[]).expect("AtlModuleInit with V1 size succeeds");
    let mut host = RecordingHost::default();
    module
        .register_server(&mut host, &objects, None, false)
        .expect("registration succeeds");
    assert!(
        host.log.is_empty(),
        "a V1 module object has no category map, so no category call is made"
    );
    assert_eq!(
        CALLS_I.load(Ordering::SeqCst),
        1,
        "the V1 object should still register"
    );
}

#[test]
fn type_library_registration_forwards_the_index() {
    let module = v2_module();
    let mut host = RecordingHost::default();
    module
        .register_type_lib(&mut host, None)
        .expect("whole library registers");
    let index: Vec<u16> = "2".encode_utf16().collect();
    module
        .register_type_lib(&mut host, Some(&index))
        .expect("indexed type library registers");
    assert_eq!(
        host.log,
        ["typelib all", "typelib 2"],
        "the index should be forwarded unchanged, with None meaning the whole library"
    );
}

#[test]
fn unregister_stubs_return_wine_results() {
    let module = v2_module();
    assert_eq!(
        module.unregister_server(),
        Err(Error::Fail),
        "AtlModuleUnregisterServer is a Wine stub returning E_FAIL"
    );
    assert_eq!(
        module.unregister_server_ex(),
        Ok(()),
        "AtlModuleUnregisterServerEx is a Wine stub returning S_OK"
    );
    assert_eq!(
        module.revoke_class_objects(),
        Err(Error::Fail),
        "AtlModuleRevokeClassObjects is a Wine stub returning E_FAIL"
    );
    assert_eq!(Error::Fail.hresult(), 0x8000_4005, "E_FAIL is 0x80004005");
}
