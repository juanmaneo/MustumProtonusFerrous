/// `HRESULT` as the C bodies compare it.
pub type Hresult = i32;

/// `S_OK` from `include/winerror.h`.
pub const S_OK: Hresult = 0;

/// `S_FALSE` from `include/winerror.h`.
pub const S_FALSE: Hresult = 1;

/// The midl-generated `IEnumShellItems_RemoteNext_Proxy` and `IEnumObjects_RemoteNext_Proxy`
/// callees, and the `IEnumShellItems_Next` and `IEnumObjects_Next` callees of the stubs, reduced
/// to the `pceltFetched` out-parameter. The other arguments are not modelled.
pub type NextFn = fn(celt: u32, celt_fetched: &mut u32) -> Hresult;

/// `IEnumShellItems_Next_Proxy`. A NULL `pceltFetched` is replaced by a local, so the callee always
/// receives a valid pointer.
pub fn enum_next_proxy(celt: u32, celt_fetched: Option<&mut u32>, next: NextFn) -> Hresult {
    match celt_fetched {
        Some(fetched) => next(celt, fetched),
        // The C local is uninitialised. It is zeroed here, and the callee's value is discarded.
        None => next(celt, &mut 0),
    }
}

/// `IEnumObjects_Next_Proxy`. A NULL `pceltFetched` is replaced by a local, so the callee always
/// receives a valid pointer.
pub fn enum_objects_next_proxy(celt: u32, celt_fetched: Option<&mut u32>, next: NextFn) -> Hresult {
    match celt_fetched {
        Some(fetched) => next(celt, fetched),
        // The C local is uninitialised. It is zeroed here, and the callee's value is discarded.
        None => next(celt, &mut 0),
    }
}

/// `IEnumShellItems_Next_Stub`. Clears `*pceltFetched`, calls the implementation, and on `S_OK`
/// reports `celt` items. Any other return value keeps what the implementation wrote.
pub fn enum_shell_items_next_stub(celt: u32, celt_fetched: &mut u32, next: NextFn) -> Hresult {
    *celt_fetched = 0;
    let hr = next(celt, celt_fetched);
    if hr == S_OK {
        *celt_fetched = celt;
    }
    hr
}

/// `IEnumObjects_Next_Stub`. Clears `*pceltFetched` and returns the implementation's value with
/// whatever count it wrote.
pub fn enum_objects_next_stub(celt: u32, celt_fetched: &mut u32, next: NextFn) -> Hresult {
    *celt_fetched = 0;
    next(celt, celt_fetched)
}

/// `IEnumOleDocumentViews_RemoteNext_Proxy` and `IEnumOleDocumentViews_Next` callees, which
/// receive `pcFetched` unchanged (including NULL).
pub type DocumentViewsNextFn = fn(cviews: u32, pc_fetched: Option<&mut u32>) -> Hresult;

/// Calls `IServiceProvider_RemoteQueryService_Proxy` or `IServiceProvider_QueryService` with the
/// interface pointer cast applied by Wine's proxy/stub wrapper.
pub type QueryServiceFn = fn(service: u128, iid: u128, object: &mut Option<u64>) -> Hresult;

/// Calls the remote or local `ICatInformation_EnumClassesOfCategories` implementation.
pub type EnumClassesOfCategoriesFn =
    fn(implemented: &[u128], required: &[u128], enumerator: &mut Option<u64>) -> Hresult;

/// Calls the remote or local `ICatInformation_IsClassOfCategories` implementation.
pub type IsClassOfCategoriesFn =
    fn(class_id: u128, implemented: &[u128], required: &[u128]) -> Hresult;

/// Arguments forwarded by `IPrint_Print_Proxy`/`IPrint_Print_Stub`. The storage-medium pointer is
/// represented as an opaque address because Wine casts it between `STGMEDIUM *` and `RemSTGMEDIUM *`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PrintArgs {
    pub flags: u32,
    pub target_device: usize,
    pub page_set: usize,
    pub storage_medium: usize,
    pub callback: usize,
    pub first_page: i32,
    pub pages_printed: usize,
    pub last_page: usize,
}

/// Calls the remote or local `IPrint_Print` implementation.
pub type PrintFn = fn(PrintArgs) -> Hresult;

/// Calls the remote or local `IModalWindow_Show` implementation.
pub type ModalWindowShowFn = fn(owner_window: usize) -> Hresult;

/// Calls the remote or local `IFolderView2_GetGroupBy` implementation.
pub type GetGroupByFn = fn(property_key: &mut [u8; 20], ascending: &mut i32) -> Hresult;

/// Calls the remote or local `IParentAndItem_GetParentAndItem` implementation.
pub type GetParentAndItemFn =
    fn(parent: &mut Option<u64>, folder: &mut Option<u64>, child: &mut Option<u64>) -> Hresult;

/// Forwards the service and interface IDs and the output slot to the remote implementation, matching
/// the proxy cast from `void **` to `IUnknown **`.
pub fn query_service_proxy(
    service: u128,
    iid: u128,
    object: &mut Option<u64>,
    call: QueryServiceFn,
) -> Hresult {
    call(service, iid, object)
}

/// Forwards arguments and the output slot to the local `IServiceProvider` implementation, matching
/// the stub cast from `IUnknown **` to `void **`.
pub fn query_service_stub(
    service: u128,
    iid: u128,
    object: &mut Option<u64>,
    call: QueryServiceFn,
) -> Hresult {
    call(service, iid, object)
}

/// Forwards both category arrays and the enumerator out-parameter unchanged.
pub fn enum_classes_of_categories_proxy(
    implemented: &[u128],
    required: &[u128],
    enumerator: &mut Option<u64>,
    call: EnumClassesOfCategoriesFn,
) -> Hresult {
    call(implemented, required, enumerator)
}

/// Forwards both category arrays and the enumerator out-parameter unchanged.
pub fn enum_classes_of_categories_stub(
    implemented: &[u128],
    required: &[u128],
    enumerator: &mut Option<u64>,
    call: EnumClassesOfCategoriesFn,
) -> Hresult {
    call(implemented, required, enumerator)
}

/// Forwards the class ID and category arrays unchanged to the remote implementation.
pub fn is_class_of_categories_proxy(
    class_id: u128,
    implemented: &[u128],
    required: &[u128],
    call: IsClassOfCategoriesFn,
) -> Hresult {
    call(class_id, implemented, required)
}

/// Forwards the class ID and category arrays unchanged to the local implementation.
pub fn is_class_of_categories_stub(
    class_id: u128,
    implemented: &[u128],
    required: &[u128],
    call: IsClassOfCategoriesFn,
) -> Hresult {
    call(class_id, implemented, required)
}

/// Forwards the print arguments after the proxy's `STGMEDIUM *` to `RemSTGMEDIUM *` cast.
pub fn print_proxy(args: PrintArgs, call: PrintFn) -> Hresult {
    call(args)
}

/// Forwards the print arguments after the stub's `RemSTGMEDIUM *` to `STGMEDIUM *` cast.
pub fn print_stub(args: PrintArgs, call: PrintFn) -> Hresult {
    call(args)
}

/// Forwards the owner window to the remote `IModalWindow_Show` implementation.
pub fn modal_window_show_proxy(owner_window: usize, call: ModalWindowShowFn) -> Hresult {
    call(owner_window)
}

/// Forwards the owner window to the local `IModalWindow_Show` implementation.
pub fn modal_window_show_stub(owner_window: usize, call: ModalWindowShowFn) -> Hresult {
    call(owner_window)
}

/// Forwards the property key and ascending out-parameter to the local implementation.
pub fn get_group_by_stub(
    property_key: &mut [u8; 20],
    ascending: &mut i32,
    call: GetGroupByFn,
) -> Hresult {
    call(property_key, ascending)
}

/// Forwards the property key and ascending out-parameter to the remote implementation.
pub fn get_group_by_proxy(
    property_key: &mut [u8; 20],
    ascending: &mut i32,
    call: GetGroupByFn,
) -> Hresult {
    call(property_key, ascending)
}

/// Forwards all three output slots to the local implementation.
pub fn get_parent_and_item_stub(
    parent: &mut Option<u64>,
    folder: &mut Option<u64>,
    child: &mut Option<u64>,
    call: GetParentAndItemFn,
) -> Hresult {
    call(parent, folder, child)
}

/// Forwards all three output slots to the remote implementation.
pub fn get_parent_and_item_proxy(
    parent: &mut Option<u64>,
    folder: &mut Option<u64>,
    child: &mut Option<u64>,
    call: GetParentAndItemFn,
) -> Hresult {
    call(parent, folder, child)
}

/// `IEnumOleDocumentViews_Next_Proxy`. Unlike the other enumerator proxies, this wrapper does not
/// substitute a local when `pcFetched` is null; it forwards the count slot and `cViews` unchanged.
pub fn enum_ole_document_views_next_proxy(
    cviews: u32,
    pc_fetched: Option<&mut u32>,
    next: DocumentViewsNextFn,
) -> Hresult {
    next(cviews, pc_fetched)
}

/// `IEnumOleDocumentViews_Next_Stub`. The stub directly invokes the implementation without
/// clearing or rewriting `pcFetched`.
pub fn enum_ole_document_views_next_stub(
    cviews: u32,
    pc_fetched: Option<&mut u32>,
    next: DocumentViewsNextFn,
) -> Hresult {
    next(cviews, pc_fetched)
}
