//! Public-API checks of AtlRegisterClassCategoriesHelper's dispatch and cleanup.

use crate::{
    register_class_categories, CategoryKind, CategoryManager, CategoryMapEntry, Error, Guid,
    Registry, RootKey, Value,
};

const CLASS: Guid = Guid {
    data1: 0xdeadbeef,
    data2: 0x0123,
    data3: 0xabcd,
    data4: [0xef, 0x45, 0x67, 0x89, 0xab, 0xcd, 0xef, 0x01],
};
const CATEGORY: Guid = Guid { data1: 7, ..CLASS };

#[derive(Default)]
struct Categories {
    initialized: usize,
    calls: Vec<(Guid, Guid, CategoryKind, bool)>,
    init_status: u32,
    statuses: Vec<u32>,
}

impl CategoryManager for Categories {
    fn initialize(&mut self) -> Result<(), Error> {
        self.initialized += 1;
        status(self.init_status)
    }

    fn set_category(
        &mut self,
        clsid: &Guid,
        catid: &Guid,
        kind: CategoryKind,
        register: bool,
    ) -> Result<(), Error> {
        let result = self.statuses.get(self.calls.len()).copied().unwrap_or(0);
        self.calls.push((*clsid, *catid, kind, register));
        status(result)
    }
}

fn status(code: u32) -> Result<(), Error> {
    if code & 0x8000_0000 == 0 {
        Ok(())
    } else {
        Err(Error::Hresult(code))
    }
}

#[derive(Default)]
struct Keys(Vec<String>);

impl Registry for Keys {
    type Key = u8;

    fn root(&self, root: RootKey) -> u8 {
        assert!(matches!(root, RootKey::ClassesRoot));
        1
    }
    fn delete_key(&mut self, parent: Option<u8>, name: &[u16]) {
        assert_eq!(parent, Some(1));
        self.0.push(String::from_utf16(name).expect("valid UTF-16"));
    }
    fn create_key(&mut self, _: Option<u8>, _: &[u16]) -> Result<u8, u32> {
        panic!("unexpected create_key")
    }
    fn open_key(&mut self, _: Option<u8>, _: &[u16]) -> Result<u8, u32> {
        panic!("unexpected open_key")
    }
    fn close_key(&mut self, _: u8) {
        panic!("unexpected close_key")
    }
    fn delete_tree(&mut self, _: Option<u8>, _: &[u16]) {
        panic!("unexpected delete_tree")
    }
    fn set_value(&mut self, _: Option<u8>, _: Option<&[u16]>, _: &Value) -> Result<(), u32> {
        panic!("unexpected set_value")
    }
}

fn map() -> [CategoryMapEntry; 2] {
    [
        CategoryMapEntry {
            kind: CategoryKind::Implemented,
            catid: CATEGORY,
        },
        CategoryMapEntry {
            kind: CategoryKind::Required,
            catid: CLASS,
        },
    ]
}

fn expected_paths() -> [&'static str; 2] {
    [
        r"CLSID\{DEADBEEF-0123-ABCD-EF45-6789ABCDEF01}\Implemented Categories",
        r"CLSID\{DEADBEEF-0123-ABCD-EF45-6789ABCDEF01}\Required Categories",
    ]
}

#[test]
fn absent_map_does_not_initialize_dispatch_or_delete() {
    for register in [false, true] {
        let mut cats = Categories {
            init_status: 0x8000_4005,
            ..Categories::default()
        };
        let mut keys = Keys::default();
        assert_eq!(
            register_class_categories(&mut keys, &mut cats, &CLASS, None, register),
            Ok(())
        );
        assert_eq!(cats.initialized, 0);
        assert!(cats.calls.is_empty());
        assert!(keys.0.is_empty());
    }
}

#[test]
fn empty_map_initializes_and_unregister_still_deletes_both_keys() {
    for register in [false, true] {
        let mut cats = Categories::default();
        let mut keys = Keys::default();
        assert_eq!(
            register_class_categories(&mut keys, &mut cats, &CLASS, Some(&[]), register),
            Ok(())
        );
        assert_eq!(cats.initialized, 1);
        assert!(cats.calls.is_empty());
        if register {
            assert!(keys.0.is_empty());
        } else {
            assert_eq!(keys.0, expected_paths());
        }
    }
}

#[test]
fn both_category_kinds_dispatch_in_order_in_both_directions() {
    for register in [false, true] {
        let mut cats = Categories {
            init_status: 1,
            statuses: vec![1, 0],
            ..Categories::default()
        };
        let mut keys = Keys::default();
        assert_eq!(
            register_class_categories(&mut keys, &mut cats, &CLASS, Some(&map()), register),
            Ok(())
        );
        assert_eq!(
            cats.calls,
            [
                (CLASS, CATEGORY, CategoryKind::Implemented, register),
                (CLASS, CLASS, CategoryKind::Required, register),
            ]
        );
        if register {
            assert!(keys.0.is_empty());
        } else {
            assert_eq!(keys.0, expected_paths());
        }
    }
}

#[test]
fn initialization_failure_prevents_calls_and_cleanup_even_for_empty_maps() {
    for entries in [&map()[..], &[][..]] {
        let mut cats = Categories {
            init_status: 0x8004_0154,
            ..Categories::default()
        };
        let mut keys = Keys::default();
        assert_eq!(
            register_class_categories(&mut keys, &mut cats, &CLASS, Some(entries), false),
            Err(Error::Hresult(0x8004_0154))
        );
        assert!(cats.calls.is_empty());
        assert!(keys.0.is_empty());
    }
}

#[test]
fn first_failure_stops_dispatch_and_prevents_cleanup_without_rollback() {
    for register in [false, true] {
        for fail_at in 0..2 {
            let mut cats = Categories {
                statuses: vec![0, 0],
                ..Categories::default()
            };
            cats.statuses[fail_at] = 0x8007_0005;
            let mut keys = Keys::default();
            assert_eq!(
                register_class_categories(&mut keys, &mut cats, &CLASS, Some(&map()), register),
                Err(Error::Hresult(0x8007_0005))
            );
            assert_eq!(cats.calls.len(), fail_at + 1);
            assert!(keys.0.is_empty());
        }
    }
}
