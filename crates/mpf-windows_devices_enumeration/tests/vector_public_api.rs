use mpf_windows_devices_enumeration::vector::{CollectionInterface, Vector, VectorIids};
use mpf_windows_devices_enumeration::{InterfaceId, E_BOUNDS, E_NOINTERFACE, S_OK};

fn iids() -> VectorIids {
    VectorIids {
        vector: InterfaceId::VectorInspectable,
        view: InterfaceId::VectorViewDeviceInformation,
        iterable: InterfaceId::IterableDeviceInformation,
        iterator: InterfaceId::IteratorDeviceInformation,
    }
}

#[test]
fn public_vector_clones_views_and_iterators_are_independent_snapshots() {
    let mut vector = Vector::new(iids());
    assert_eq!(vector.append(String::from("first")), S_OK);
    assert_eq!(vector.append(String::from("second")), S_OK);

    let clone = vector.clone();
    let view = vector.get_view();
    let view_clone = view.clone();
    assert_eq!(view_clone, view);
    assert_eq!(view_clone.size(), 2);
    assert_eq!(
        view_clone.query_interface(InterfaceId::IterableDeviceInformation),
        Ok(CollectionInterface::Iterable)
    );
    assert_eq!(
        view_clone.query_interface(InterfaceId::ActivationFactory),
        Err(E_NOINTERFACE)
    );
    assert_eq!(view_clone.get_many(0, 0), Ok(Vec::<String>::new()));

    assert_eq!(vector.set_at(0, String::from("changed")), S_OK);
    assert_eq!(vector.append(String::from("third")), S_OK);
    assert_eq!(clone.get_at(0), Ok(String::from("first")));
    assert_eq!(view.get_at(0), Ok(String::from("first")));
    assert_eq!(view_clone.get_at(1), Ok(String::from("second")));

    let mut iterator = view_clone.first();
    assert_eq!(iterator.current(), Ok(String::from("first")));
    assert!(iterator.move_next());
    assert_eq!(iterator.current(), Ok(String::from("second")));
    assert!(!iterator.move_next());
    assert_eq!(iterator.get_many(0), Err(E_BOUNDS));
}

#[test]
fn public_vector_growth_replace_all_and_empty_boundaries_are_consistent() {
    let mut vector = Vector::new(iids());
    assert_eq!(vector.remove_at_end(), S_OK);
    assert_eq!(vector.get_many(0, 0), Err(E_BOUNDS));
    assert_eq!(vector.first().current(), Err(E_BOUNDS));
    assert!(!vector.first().move_next());

    for value in 0..33 {
        assert_eq!(vector.append(value), S_OK);
    }
    assert_eq!(vector.size(), 33);
    assert_eq!(
        vector.capacity(),
        48,
        "second growth uses 1.5x logical capacity"
    );
    assert_eq!(vector.insert_at(33, 99), S_OK);
    assert_eq!(vector.get_at(33), Ok(99));
    assert_eq!(vector.get_many(32, 10), Ok(vec![32, 99]));

    assert_eq!(vector.replace_all(&[]), S_OK);
    assert_eq!(vector.size(), 0);
    assert_eq!(vector.capacity(), 0);
    assert_eq!(vector.remove_at(0), E_BOUNDS);
    assert_eq!(vector.remove_at_end(), S_OK);
    assert_eq!(vector.clear(), S_OK);
}
