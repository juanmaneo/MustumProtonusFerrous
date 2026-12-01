use mpf_compobj_dll16::{legacy_guid, Guid, MallocAllocator, OLE_E_ENUM_NOMORE};

#[test]
fn query_interface_accepts_iunknown_and_imalloc_without_adding_a_reference() {
    let allocator = MallocAllocator::create_standard();
    let iunknown = legacy_guid("_IID_IUnknown").expect("_IID_IUnknown is a spec variable");
    let imalloc = legacy_guid("_IID_IMalloc").expect("_IID_IMalloc is a spec variable");

    for iid in [iunknown, imalloc] {
        let queried = allocator
            .query_interface(&iid)
            .expect("IMalloc16_QueryInterface should accept IUnknown and IMalloc");
        assert_eq!(
            queried.allocator_id(),
            allocator.allocator_id(),
            "QueryInterface should return the same allocator interface pointer"
        );
    }
    assert_eq!(
        allocator.reference_count(),
        1,
        "QueryInterface should not add a COM reference, matching Wine's `*obj = This; return 0`"
    );
}

#[test]
fn query_interface_rejects_other_iids_with_ole_e_enum_nomore() {
    let allocator = MallocAllocator::create_standard();
    let unsupported =
        legacy_guid("_IID_IClassFactory").expect("_IID_IClassFactory is a spec variable");

    assert_eq!(
        allocator.query_interface(&unsupported).map(|_| ()),
        Err(OLE_E_ENUM_NOMORE),
        "IMalloc16_QueryInterface should return OLE_E_ENUM_NOMORE for other IIDs"
    );
    assert_eq!(
        allocator.query_interface(&Guid::NULL).map(|_| ()),
        Err(OLE_E_ENUM_NOMORE),
        "the null GUID is not IUnknown or IMalloc"
    );
    assert_eq!(
        allocator.reference_count(),
        1,
        "a rejected QueryInterface should leave the reference count unchanged"
    );
}
