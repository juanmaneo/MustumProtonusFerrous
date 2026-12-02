//! `DllGetClassObject`, the class factory and object `QueryInterface` from
//! `dlls/activeds/pathname.c` and `dnwithbinary.c`.

use mpf_activeds::class_factory::{get_class_object, ComError, ComObject};
use mpf_activeds::dn_with_binary::DnWithBinary;
use mpf_activeds::guid::{
    Guid, CLSID_DN_WITH_BINARY, CLSID_DN_WITH_STRING, CLSID_PATHNAME, IID_IADS_DN_WITH_BINARY,
    IID_IADS_PATHNAME, IID_ICLASS_FACTORY, IID_IDISPATCH, IID_IUNKNOWN,
};
use mpf_activeds::{
    Pathname, ADS_FORMAT_X500, CLASS_E_CLASSNOTAVAILABLE, CLASS_E_NOAGGREGATION, E_NOINTERFACE,
    S_OK,
};

#[test]
fn com_errors_carry_the_winerror_codes() {
    assert_eq!(ComError::NoInterface.hresult(), E_NOINTERFACE);
    assert_eq!(ComError::NoInterface.hresult(), 0x8000_4002);
    assert_eq!(ComError::NoAggregation.hresult(), CLASS_E_NOAGGREGATION);
    assert_eq!(ComError::NoAggregation.hresult(), 0x8004_0110);
    assert_eq!(
        ComError::ClassNotAvailable.hresult(),
        CLASS_E_CLASSNOTAVAILABLE
    );
    assert_eq!(ComError::ClassNotAvailable.hresult(), 0x8004_0111);
}

#[test]
fn unknown_clsid_is_not_available_whatever_the_iid() {
    let unknown = Guid::new(1, 2, 3, [4; 8]);
    for iid in [IID_IUNKNOWN, IID_ICLASS_FACTORY, IID_IADS_PATHNAME] {
        assert_eq!(
            get_class_object(&unknown, &iid),
            Err(ComError::ClassNotAvailable)
        );
    }
}

#[test]
fn dn_with_string_has_no_class_object_in_wine() {
    assert_eq!(
        get_class_object(&CLSID_DN_WITH_STRING, &IID_ICLASS_FACTORY),
        Err(ComError::ClassNotAvailable)
    );
}

#[test]
fn class_object_accepts_only_iunknown_and_iclassfactory() {
    for clsid in [CLSID_PATHNAME, CLSID_DN_WITH_BINARY] {
        assert!(get_class_object(&clsid, &IID_IUNKNOWN).is_ok());
        assert!(get_class_object(&clsid, &IID_ICLASS_FACTORY).is_ok());
        assert_eq!(
            get_class_object(&clsid, &IID_IDISPATCH),
            Err(ComError::NoInterface)
        );
        assert_eq!(
            get_class_object(&clsid, &IID_IADS_PATHNAME),
            Err(ComError::NoInterface)
        );
    }
}

#[test]
fn factory_query_interface_and_lock_server() {
    let factory = get_class_object(&CLSID_PATHNAME, &IID_IUNKNOWN).unwrap();

    assert_eq!(factory.query_interface(&IID_IUNKNOWN), Ok(()));
    assert_eq!(factory.query_interface(&IID_ICLASS_FACTORY), Ok(()));
    assert_eq!(
        factory.query_interface(&IID_IDISPATCH),
        Err(ComError::NoInterface)
    );
    assert_eq!(factory.lock_server(true), S_OK);
    assert_eq!(factory.lock_server(false), S_OK);
}

#[test]
fn pathname_factory_creates_a_default_pathname() {
    let factory = get_class_object(&CLSID_PATHNAME, &IID_ICLASS_FACTORY).unwrap();

    let object = factory.create_instance(false, &IID_IADS_PATHNAME).unwrap();

    assert_eq!(object, ComObject::Pathname(Pathname::default()));
    match object {
        ComObject::Pathname(path) => {
            assert_eq!(path.retrieve(ADS_FORMAT_X500), Ok("LDAP://".to_owned()));
        }
        ComObject::DnWithBinary(_) => panic!("pathname factory created a DNWithBinary"),
    }
}

#[test]
fn dn_with_binary_factory_creates_a_default_object() {
    let factory = get_class_object(&CLSID_DN_WITH_BINARY, &IID_ICLASS_FACTORY).unwrap();

    let object = factory
        .create_instance(false, &IID_IADS_DN_WITH_BINARY)
        .unwrap();

    assert_eq!(object, ComObject::DnWithBinary(DnWithBinary::default()));
}

#[test]
fn pathname_object_accepts_iunknown_idispatch_and_iadspathname() {
    let factory = get_class_object(&CLSID_PATHNAME, &IID_IUNKNOWN).unwrap();

    for iid in [IID_IUNKNOWN, IID_IDISPATCH, IID_IADS_PATHNAME] {
        let object = factory.create_instance(false, &iid).unwrap();
        assert_eq!(object.query_interface(&IID_IUNKNOWN), Ok(()));
        assert_eq!(object.query_interface(&IID_IDISPATCH), Ok(()));
        assert_eq!(object.query_interface(&IID_IADS_PATHNAME), Ok(()));
        assert_eq!(
            object.query_interface(&IID_IADS_DN_WITH_BINARY),
            Err(ComError::NoInterface)
        );
        assert_eq!(
            object.query_interface(&IID_ICLASS_FACTORY),
            Err(ComError::NoInterface)
        );
    }
}

#[test]
fn dn_with_binary_object_accepts_iunknown_idispatch_and_its_own_interface() {
    let factory = get_class_object(&CLSID_DN_WITH_BINARY, &IID_IUNKNOWN).unwrap();

    for iid in [IID_IUNKNOWN, IID_IDISPATCH, IID_IADS_DN_WITH_BINARY] {
        let object = factory.create_instance(false, &iid).unwrap();
        assert_eq!(object.query_interface(&IID_IUNKNOWN), Ok(()));
        assert_eq!(object.query_interface(&IID_IDISPATCH), Ok(()));
        assert_eq!(object.query_interface(&IID_IADS_DN_WITH_BINARY), Ok(()));
        assert_eq!(
            object.query_interface(&IID_IADS_PATHNAME),
            Err(ComError::NoInterface)
        );
    }
}

#[test]
fn create_instance_rejects_an_interface_the_object_lacks() {
    let pathname = get_class_object(&CLSID_PATHNAME, &IID_IUNKNOWN).unwrap();
    assert_eq!(
        pathname.create_instance(false, &IID_IADS_DN_WITH_BINARY),
        Err(ComError::NoInterface)
    );
    assert_eq!(
        pathname.create_instance(false, &IID_ICLASS_FACTORY),
        Err(ComError::NoInterface)
    );
}

#[test]
fn aggregation_is_refused_before_the_interface_is_checked() {
    let factory = get_class_object(&CLSID_PATHNAME, &IID_IUNKNOWN).unwrap();

    assert_eq!(
        factory.create_instance(true, &IID_IADS_PATHNAME),
        Err(ComError::NoAggregation)
    );
    assert_eq!(
        factory.create_instance(true, &IID_ICLASS_FACTORY),
        Err(ComError::NoAggregation)
    );
}
