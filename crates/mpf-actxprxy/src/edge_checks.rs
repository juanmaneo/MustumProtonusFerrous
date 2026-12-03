//! Edge-case tests for the ported actxprxy logic.
//!
//! These cover the NULL `pceltFetched` substitution, the `S_OK`-only count rule, and the
//! `RefCount` boundary. Not every expectation is oracle-derived; the ones that aren't say so in a
//! comment.

use super::*;

fn writes_celt_and_ok(celt: u32, celt_fetched: &mut u32) -> Hresult {
    *celt_fetched = celt;
    S_OK
}

fn writes_nothing_and_fails(_celt: u32, _celt_fetched: &mut u32) -> Hresult {
    -2147467259
}

fn returns_slot_value(_celt: u32, celt_fetched: &mut u32) -> Hresult {
    *celt_fetched as Hresult
}

fn writes_count_and_returns_s_false(celt: u32, celt_fetched: &mut u32) -> Hresult {
    *celt_fetched = celt + 2;
    S_FALSE
}

fn returns_success_code_two(_celt: u32, celt_fetched: &mut u32) -> Hresult {
    *celt_fetched = 4;
    2
}

fn adds_requested_views_and_returns_s_false(cviews: u32, pc_fetched: Option<&mut u32>) -> Hresult {
    *pc_fetched.unwrap() += cviews;
    S_FALSE
}

fn returns_s_false_only_for_null_count_slot(_cviews: u32, pc_fetched: Option<&mut u32>) -> Hresult {
    if pc_fetched.is_none() {
        S_FALSE
    } else {
        S_OK
    }
}

fn updates_service_object(service: u128, iid: u128, object: &mut Option<u64>) -> Hresult {
    assert_eq!(service, 11);
    assert_eq!(iid, 22);
    *object = Some(33);
    S_FALSE
}

fn updates_class_enumerator(
    implemented: &[u128],
    required: &[u128],
    enumerator: &mut Option<u64>,
) -> Hresult {
    assert_eq!(implemented, [1, 2]);
    assert_eq!(required, [3]);
    *enumerator = Some(44);
    S_OK
}

fn validates_class_categories(class_id: u128, implemented: &[u128], required: &[u128]) -> Hresult {
    assert_eq!(class_id, 55);
    assert_eq!(implemented, [1, 2]);
    assert_eq!(required, [3]);
    S_FALSE
}

fn updates_print_call(args: PrintArgs) -> Hresult {
    assert_eq!(args.flags, 1);
    assert_eq!(args.target_device, 2);
    assert_eq!(args.page_set, 3);
    assert_eq!(args.storage_medium, 4);
    assert_eq!(args.callback, 5);
    assert_eq!(args.first_page, 6);
    assert_eq!(args.pages_printed, 7);
    assert_eq!(args.last_page, 8);
    S_FALSE
}

fn updates_window_owner(owner: usize) -> Hresult {
    assert_eq!(owner, 99);
    S_FALSE
}

fn updates_group_by(key: &mut [u8; 20], ascending: &mut i32) -> Hresult {
    key[0] = 77;
    *ascending = 1;
    S_FALSE
}

fn updates_parent_folder_child(
    parent: &mut Option<u64>,
    folder: &mut Option<u64>,
    child: &mut Option<u64>,
) -> Hresult {
    *parent = Some(1);
    *folder = Some(2);
    *child = Some(3);
    S_FALSE
}

#[test]
fn constants_are_pinned() {
    // Not oracle-derived: values from include/winerror.h.
    assert_eq!(S_OK, 0);
    assert_eq!(S_FALSE, 1);
}

#[test]
fn proxy_with_null_slot_gives_callee_a_zeroed_local() {
    // Not oracle-derived: the C local is uninitialised. The port zeroes it, so the callee sees 0.
    assert_eq!(enum_next_proxy(5, None, returns_slot_value), 0);
}

#[test]
fn objects_proxy_with_null_slot_uses_a_private_local() {
    // Wine replaces NULL with a local fetched slot; writes to that local are not visible to caller.
    assert_eq!(
        enum_objects_next_proxy(5, None, writes_count_and_returns_s_false),
        S_FALSE
    );
}

#[test]
fn objects_proxy_with_slot_passes_the_caller_pointer_through() {
    let mut slot = 0;
    assert_eq!(
        enum_objects_next_proxy(5, Some(&mut slot), writes_count_and_returns_s_false),
        S_FALSE
    );
    assert_eq!(slot, 7);
}

#[test]
fn proxy_with_slot_passes_the_caller_pointer_through() {
    // Not oracle-derived: the proxy forwards the caller's slot, so the callee's write is visible.
    let mut slot = 0;
    assert_eq!(
        enum_next_proxy(5, Some(&mut slot), writes_celt_and_ok),
        S_OK
    );
    assert_eq!(slot, 5);
}

#[test]
fn shell_items_stub_counts_only_on_exact_s_ok() {
    // Not oracle-derived: the C test is `hr == S_OK`, so another success code (2) keeps the count
    // the callee wrote, and the count is not set to celt.
    let mut slot = 9;
    assert_eq!(
        enum_shell_items_next_stub(3, &mut slot, returns_success_code_two),
        2
    );
    assert_eq!(slot, 4);
}

#[test]
fn shell_items_stub_failure_clears_count_before_call() {
    // Not oracle-derived: the count is zeroed before the call and a failing callee writes nothing,
    // so the caller sees 0.
    let mut slot = 9;
    assert_eq!(
        enum_shell_items_next_stub(3, &mut slot, writes_nothing_and_fails),
        -2147467259
    );
    assert_eq!(slot, 0);
}

#[test]
fn objects_stub_zeroes_before_the_call() {
    // Not oracle-derived: the callee sees the zeroed count and leaves it unchanged, so the caller
    // sees 0.
    let mut slot = 9;
    assert_eq!(enum_objects_next_stub(3, &mut slot, returns_slot_value), 0);
    assert_eq!(slot, 0);
}

#[test]
fn document_views_proxy_forwards_count_and_preserves_callee_result() {
    let mut slot = 10;
    assert_eq!(
        enum_ole_document_views_next_proxy(
            3,
            Some(&mut slot),
            adds_requested_views_and_returns_s_false
        ),
        S_FALSE
    );
    assert_eq!(slot, 13);
}

#[test]
fn document_views_stub_forwards_count_without_zeroing_the_slot() {
    let mut slot = 20;
    assert_eq!(
        enum_ole_document_views_next_stub(
            4,
            Some(&mut slot),
            adds_requested_views_and_returns_s_false
        ),
        S_FALSE
    );
    assert_eq!(slot, 24);
}

#[test]
fn document_views_proxy_and_stub_forward_a_null_count_slot() {
    assert_eq!(
        enum_ole_document_views_next_proxy(2, None, returns_s_false_only_for_null_count_slot),
        S_FALSE
    );
    assert_eq!(
        enum_ole_document_views_next_stub(5, None, returns_s_false_only_for_null_count_slot),
        S_FALSE
    );
}

#[test]
fn document_views_proxy_and_stub_forward_a_present_count_slot() {
    let mut slot = 0;
    assert_eq!(
        enum_ole_document_views_next_proxy(
            2,
            Some(&mut slot),
            returns_s_false_only_for_null_count_slot
        ),
        S_OK
    );
    assert_eq!(
        enum_ole_document_views_next_stub(
            5,
            Some(&mut slot),
            returns_s_false_only_for_null_count_slot
        ),
        S_OK
    );
}

#[test]
fn service_query_proxy_and_stub_forward_slots_and_results() {
    for call in [query_service_proxy, query_service_stub] {
        let mut object = None;
        assert_eq!(call(11, 22, &mut object, updates_service_object), S_FALSE);
        assert_eq!(object, Some(33));
    }
}

#[test]
fn category_enumeration_proxy_and_stub_forward_arguments_and_output() {
    for call in [
        enum_classes_of_categories_proxy,
        enum_classes_of_categories_stub,
    ] {
        let mut enumerator = None;
        assert_eq!(
            call(&[1, 2], &[3], &mut enumerator, updates_class_enumerator),
            S_OK
        );
        assert_eq!(enumerator, Some(44));
    }
}

#[test]
fn category_predicate_proxy_and_stub_preserve_result() {
    for call in [is_class_of_categories_proxy, is_class_of_categories_stub] {
        assert_eq!(call(55, &[1, 2], &[3], validates_class_categories), S_FALSE);
    }
}

#[test]
fn print_proxy_and_stub_forward_every_argument() {
    let args = PrintArgs {
        flags: 1,
        target_device: 2,
        page_set: 3,
        storage_medium: 4,
        callback: 5,
        first_page: 6,
        pages_printed: 7,
        last_page: 8,
    };
    assert_eq!(print_proxy(args, updates_print_call), S_FALSE);
    assert_eq!(print_stub(args, updates_print_call), S_FALSE);
}

#[test]
fn modal_window_proxy_and_stub_forward_owner_window() {
    assert_eq!(modal_window_show_proxy(99, updates_window_owner), S_FALSE);
    assert_eq!(modal_window_show_stub(99, updates_window_owner), S_FALSE);
}

#[test]
fn folder_view_proxy_and_stub_forward_output_parameters() {
    for call in [get_group_by_proxy, get_group_by_stub] {
        let mut key = [0; 20];
        let mut ascending = 0;
        assert_eq!(call(&mut key, &mut ascending, updates_group_by), S_FALSE);
        assert_eq!(key[0], 77);
        assert_eq!(ascending, 1);
    }
}

#[test]
fn parent_and_item_proxy_and_stub_forward_all_outputs() {
    for call in [get_parent_and_item_proxy, get_parent_and_item_stub] {
        let (mut parent, mut folder, mut child) = (None, None, None);
        assert_eq!(
            call(
                &mut parent,
                &mut folder,
                &mut child,
                updates_parent_folder_child
            ),
            S_FALSE
        );
        assert_eq!((parent, folder, child), (Some(1), Some(2), Some(3)));
    }
}

#[test]
fn proxy_stub_clsid_matches_every_wrapper_idl() {
    // Not oracle-derived: the uuid on the PSFactoryBuffer coclass in all twelve actxprxy_*.idl
    // wrappers, which include the shared proxy/stub factory.
    assert_eq!(
        PS_FACTORY_BUFFER_CLSID,
        0xb8da6310_e19b_11d0_933c_00a0c90dcaa9
    );
}

#[test]
fn get_proxy_dll_info_is_ordinal_three() {
    // Not oracle-derived: the `3 stdcall -private GetProxyDllInfo(ptr ptr)` line in actxprxy.spec.
    assert_eq!(GET_PROXY_DLL_INFO_ORDINAL, 3);
}

#[test]
fn can_unload_only_zero_is_s_ok() {
    // Not oracle-derived: the RefCount boundaries around zero, from the `!= 0` test in
    // NdrDllCanUnloadNow.
    assert_eq!(dll_can_unload_now(i32::MIN), S_FALSE);
    assert_eq!(dll_can_unload_now(-1), S_FALSE);
    assert_eq!(dll_can_unload_now(0), S_OK);
    assert_eq!(dll_can_unload_now(1), S_FALSE);
    assert_eq!(dll_can_unload_now(i32::MAX), S_FALSE);
}
