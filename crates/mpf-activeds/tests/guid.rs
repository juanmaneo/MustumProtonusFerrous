use mpf_activeds::guid::{
    Guid, CLSID_DN_WITH_BINARY, CLSID_DN_WITH_STRING, CLSID_PATHNAME, IID_IADS_DN_WITH_BINARY,
    IID_IADS_PATHNAME, IID_ICLASS_FACTORY, IID_IDISPATCH, IID_IUNKNOWN,
};

#[test]
fn class_ids_match_the_coclass_uuids_in_activeds_idl() {
    assert_eq!(
        CLSID_PATHNAME,
        Guid::new(
            0x080d_0d78,
            0xf421,
            0x11d0,
            [0xa3, 0x6e, 0x00, 0xc0, 0x4f, 0xb9, 0x50, 0xdc]
        )
    );
    assert_eq!(
        CLSID_DN_WITH_STRING,
        Guid::new(
            0x3348_57cc,
            0xf934,
            0x11d2,
            [0xba, 0x96, 0x00, 0xc0, 0x4f, 0xb6, 0xd0, 0xd1]
        )
    );
    assert_eq!(
        CLSID_DN_WITH_BINARY,
        Guid::new(
            0x7e99_c0a3,
            0xf935,
            0x11d2,
            [0xba, 0x96, 0x00, 0xc0, 0x4f, 0xb6, 0xd0, 0xd1]
        )
    );
}

#[test]
fn interface_ids_match_the_wine_idl_and_com_headers() {
    assert_eq!(
        IID_IADS_PATHNAME,
        Guid::new(
            0xd592_aed4,
            0xf420,
            0x11d0,
            [0xa3, 0x6e, 0x00, 0xc0, 0x4f, 0xb9, 0x50, 0xdc]
        )
    );
    assert_eq!(
        IID_IADS_DN_WITH_BINARY,
        Guid::new(
            0x7e99_c0a2,
            0xf935,
            0x11d2,
            [0xba, 0x96, 0x00, 0xc0, 0x4f, 0xb6, 0xd0, 0xd1]
        )
    );
    assert_eq!(
        IID_IUNKNOWN,
        Guid::new(0, 0, 0, [0xc0, 0, 0, 0, 0, 0, 0, 0x46])
    );
    assert_eq!(
        IID_IDISPATCH,
        Guid::new(0x0002_0400, 0, 0, [0xc0, 0, 0, 0, 0, 0, 0, 0x46])
    );
    assert_eq!(
        IID_ICLASS_FACTORY,
        Guid::new(1, 0, 0, [0xc0, 0, 0, 0, 0, 0, 0, 0x46])
    );
}
