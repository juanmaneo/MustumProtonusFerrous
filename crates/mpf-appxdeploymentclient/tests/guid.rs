//! IID values from Wine's IDL files, and the `riid` dispatch that `package.c` does with `IsEqualGUID`.

use mpf_appxdeploymentclient::{
    ActivationFactory, DeploymentError, Guid, Iid, View, IID_IACTIVATION_FACTORY,
    IID_IAGILE_OBJECT, IID_IINSPECTABLE, IID_IPACKAGE_MANAGER, IID_IPACKAGE_MANAGER2, IID_IUNKNOWN,
};

#[test]
fn guid_constants_match_the_idl_uuids() {
    assert_eq!(
        IID_IUNKNOWN,
        Guid {
            data1: 0x0000_0000,
            data2: 0x0000,
            data3: 0x0000,
            data4: [0xC0, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x46],
        }
    );
    assert_eq!(
        IID_IINSPECTABLE,
        Guid {
            data1: 0xaf86_e2e0,
            data2: 0xb12d,
            data3: 0x4c6a,
            data4: [0x9c, 0x5a, 0xd7, 0xaa, 0x65, 0x10, 0x1e, 0x90],
        }
    );
    assert_eq!(
        IID_IACTIVATION_FACTORY,
        Guid {
            data1: 0x0000_0035,
            data2: 0x0000,
            data3: 0x0000,
            data4: [0xc0, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x46],
        }
    );
    assert_eq!(
        IID_IAGILE_OBJECT,
        Guid {
            data1: 0x94ea_2b94,
            data2: 0xe9cc,
            data3: 0x49e0,
            data4: [0xc0, 0xff, 0xee, 0x64, 0xca, 0x8f, 0x5b, 0x90],
        }
    );
    assert_eq!(
        IID_IPACKAGE_MANAGER,
        Guid {
            data1: 0x9a7d_4b65,
            data2: 0x5e8f,
            data3: 0x4fc7,
            data4: [0xa2, 0xe5, 0x7f, 0x69, 0x25, 0xcb, 0x8b, 0x53],
        }
    );
    assert_eq!(
        IID_IPACKAGE_MANAGER2,
        Guid {
            data1: 0xf7aa_d08d,
            data2: 0x0840,
            data3: 0x46f2,
            data4: [0xb5, 0xd8, 0xca, 0xd4, 0x76, 0x93, 0xa0, 0x95],
        }
    );
}

#[test]
fn iid_from_guid_names_the_six_interfaces_that_query_interface_compares() {
    assert_eq!(Iid::from_guid(&IID_IUNKNOWN), Iid::Unknown);
    assert_eq!(Iid::from_guid(&IID_IINSPECTABLE), Iid::Inspectable);
    assert_eq!(Iid::from_guid(&IID_IAGILE_OBJECT), Iid::AgileObject);
    assert_eq!(Iid::from_guid(&IID_IPACKAGE_MANAGER), Iid::PackageManager);
    assert_eq!(Iid::from_guid(&IID_IPACKAGE_MANAGER2), Iid::PackageManager2);
    assert_eq!(
        Iid::from_guid(&IID_IACTIVATION_FACTORY),
        Iid::ActivationFactory
    );
}

#[test]
fn iid_from_guid_maps_every_other_guid_to_other() {
    let zero = Guid {
        data1: 0,
        data2: 0,
        data3: 0,
        data4: [0; 8],
    };
    assert_eq!(Iid::from_guid(&zero), Iid::Other);

    let near_miss = Guid {
        data4: [0xb5, 0xd8, 0xca, 0xd4, 0x76, 0x93, 0xa0, 0x96],
        ..IID_IPACKAGE_MANAGER2
    };
    assert_eq!(Iid::from_guid(&near_miss), Iid::Other);
}

#[test]
fn riid_dispatch_selects_a_view_or_refuses_with_no_interface() {
    let factory = ActivationFactory::default();
    let manager = factory
        .activate_instance(true)
        .expect("allocation succeeds");

    assert_eq!(
        manager.query_interface(Iid::from_guid(&IID_IPACKAGE_MANAGER2)),
        Ok(View::PackageManager2)
    );
    assert_eq!(
        manager.ref_count(),
        2,
        "a successful query adds a reference"
    );

    assert_eq!(
        factory.query_interface(Iid::from_guid(&IID_IPACKAGE_MANAGER)),
        Err(DeploymentError::NoInterface)
    );
    assert_eq!(factory.ref_count(), 1, "a refused query adds nothing");
}
