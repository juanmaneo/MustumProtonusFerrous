//! Expectations are derived from Wine's dlls/windows.devices.radios/{main,async,vector}.c
//! and tests/radios.c. Function names below identify the relevant source oracle.

use super::*;
use AsyncStatus::{Canceled, Closed, Completed, Error, Started};

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}

fn success(_: bool) -> CallbackResult<u32> {
    CallbackResult {
        hr: S_OK,
        value: Some(42),
    }
}
fn failure(_: bool) -> CallbackResult<u32> {
    CallbackResult {
        hr: E_NOTIMPL,
        value: Some(99),
    }
}
fn pending(_: bool) -> CallbackResult<u32> {
    CallbackResult {
        hr: STATUS_PENDING,
        value: Some(17),
    }
}
fn empty(_: bool) -> CallbackResult<u32> {
    CallbackResult {
        hr: S_OK,
        value: None,
    }
}
fn action_success(_: bool) -> CallbackResult<()> {
    CallbackResult {
        hr: S_OK,
        value: None,
    }
}
fn action_failure(_: bool) -> CallbackResult<()> {
    CallbackResult {
        hr: E_NOTIMPL,
        value: None,
    }
}
fn action_pending(_: bool) -> CallbackResult<()> {
    CallbackResult {
        hr: STATUS_PENDING,
        value: None,
    }
}

#[test]
fn hresults_and_status_numbers() {
    // Wine include/winerror.h, include/ntstatus.h, include/asyncinfo.idl; async.c: Closed=4.
    assert_eq!(S_OK, 0);
    assert_eq!(E_BOUNDS as u32, 0x8000000b);
    assert_eq!(E_ILLEGAL_STATE_CHANGE as u32, 0x8000000d);
    assert_eq!(E_ILLEGAL_METHOD_CALL as u32, 0x8000000e);
    assert_eq!(E_ILLEGAL_DELEGATE_ASSIGNMENT as u32, 0x80000018);
    assert_eq!(E_NOTIMPL as u32, 0x80004001);
    assert_eq!(E_NOINTERFACE as u32, 0x80004002);
    assert_eq!(E_POINTER as u32, 0x80004003);
    assert_eq!(CLASS_E_CLASSNOTAVAILABLE as u32, 0x80040111);
    assert_eq!(STATUS_PENDING, 0x103);
    assert_eq!(
        [
            Started as u32,
            Completed as u32,
            Canceled as u32,
            Error as u32,
            Closed as u32
        ],
        [0, 1, 2, 3, 4]
    );
    for hr in [0, 1, i32::MAX, STATUS_PENDING] {
        assert!(!failed(hr));
    }
    for hr in [-1, i32::MIN, E_NOTIMPL] {
        assert!(failed(hr));
    }
}

#[test]
fn activation_dispatch_and_stubs() {
    // main.c: DllGetActivationFactory uses wcscmp; tests/radios.c: test_RadioStatics name.
    let name = "Windows.Devices.Radios.Radio";
    assert_eq!(RADIO_CLASS_NAME, name);
    assert_eq!(dll_get_activation_factory(&wide(name)), Ok(RadioStatics));
    assert_eq!(
        dll_get_activation_factory(&wide(&format!("{name}\0ignored"))),
        Ok(RadioStatics)
    );
    for name in [
        "",
        "windows.Devices.Radios.Radio",
        "Windows.Devices.Radios.RadioX",
        "Windows.Devices.Radios",
        "\0Windows.Devices.Radios.Radio",
        "é",
    ] {
        assert_eq!(
            dll_get_activation_factory(&wide(name)),
            Err(CLASS_E_CLASSNOTAVAILABLE)
        );
    }
    assert_eq!(
        dll_get_activation_factory(&[0xd800]),
        Err(CLASS_E_CLASSNOTAVAILABLE)
    );
    assert_eq!(dll_get_class_object(), CLASS_E_CLASSNOTAVAILABLE);
    // main.c: factory_* and radio_statics_* stubs, no argument validation in FromIdAsync.
    assert_eq!(RadioStatics.activate_instance(), E_NOTIMPL);
    assert_eq!(RadioStatics.get_device_selector(), E_NOTIMPL);
    assert_eq!(RadioStatics.from_id_async(&[]), E_NOTIMPL);
    assert_eq!(RadioStatics.from_id_async(&wide("anything")), E_NOTIMPL);
    assert_eq!(RadioStatics.request_access_async(), E_NOTIMPL);
    assert_stub_metadata(&RadioStatics);
}

fn assert_stub_metadata(object: &impl Inspectable) {
    // main.c/vector.c: GetIids/GetRuntimeClassName/GetTrustLevel return E_NOTIMPL.
    assert_eq!(object.get_iids(), E_NOTIMPL);
    assert_eq!(object.get_runtime_class_name(), Err(E_NOTIMPL));
    assert_eq!(object.get_trust_level(), E_NOTIMPL);
}

#[test]
fn radio_statics_wine_test_lifecycle() {
    // tests/radios.c: test_RadioStatics and check_vectorview_radio_async_.
    assert_eq!(RadioStatics.get_radios_async::<u32>(None), E_POINTER);
    let mut out = None;
    assert_eq!(RadioStatics.get_radios_async::<u32>(Some(&mut out)), S_OK);
    let mut operation = out.unwrap();
    assert_eq!(operation.get_completed(), (S_OK, None));
    assert_eq!(
        operation.put_completed(Some(7)),
        Ok(Some(Invoke {
            handler: 7,
            status: Completed
        }))
    );
    assert_eq!(
        operation.put_completed(Some(8)),
        Err(E_ILLEGAL_DELEGATE_ASSIGNMENT)
    );
    assert_eq!(operation.get_completed(), (S_OK, None));
    assert_eq!(operation.async_info_mut().cancel(), S_OK);
    assert_eq!(operation.async_info().get_id(), (S_OK, 1));
    assert_eq!(operation.async_info().get_status(), (S_OK, Completed));
    assert_eq!(operation.async_info().get_error_code(), (S_OK, S_OK));
    let (hr, view) = operation.get_results();
    assert_eq!(hr, S_OK);
    let view = view.unwrap();
    // main.c: get_radios_async never appends an element (the Wine test only checks size written).
    assert_eq!(view.size(), 0);
    assert_eq!(view.iids(), RADIO_VECTOR_IIDS);
    assert_eq!(get_radios_async_callback(true).value.unwrap().size(), 0);
    // async.c: actual generic class name, unlike tests/radios.c's todo_wine typed name.
    assert_eq!(
        ASYNC_OPERATION_CLASS_NAME,
        "Windows.Foundation.IAsyncOperation`1<IInspectable>"
    );
    assert_eq!(
        operation.get_runtime_class_name(),
        Ok(wide("Windows.Foundation.IAsyncOperation`1<IInspectable>\0"))
    );
    assert_eq!(operation.get_iids(), E_NOTIMPL);
    assert_eq!(operation.get_trust_level(), E_NOTIMPL);
    assert_eq!(operation.async_info_mut().close(), S_OK);
    assert_eq!(operation.async_info().get_id(), (E_ILLEGAL_METHOD_CALL, 1));
    assert_eq!(
        operation.async_info().get_status(),
        (E_ILLEGAL_METHOD_CALL, Closed)
    );
    assert_eq!(
        operation.async_info().get_error_code(),
        (E_ILLEGAL_METHOD_CALL, E_ILLEGAL_METHOD_CALL)
    );
    assert_eq!(operation.get_results(), (E_ILLEGAL_METHOD_CALL, None));
    assert_eq!(operation.get_completed(), (E_ILLEGAL_METHOD_CALL, None));
    assert_eq!(operation.put_completed(None), Err(E_ILLEGAL_METHOD_CALL));
    assert_eq!(operation.async_info_mut().cancel(), E_ILLEGAL_METHOD_CALL);
    assert_eq!(operation.async_info_mut().close(), S_OK);
}

#[test]
fn query_interface_tables() {
    // main.c: factory_QueryInterface; async.c: async_impl/inspectable/action_QueryInterface.
    let info = AsyncInfo::<u32, u32>::new(success);
    let (op, _) = AsyncOperation::<u32, u32>::create(Iid::AsyncOperationVectorViewRadio, success);
    let (action, _) = AsyncAction::<u32>::create(action_success);
    for iid in [Iid::Unknown, Iid::Inspectable, Iid::AgileObject] {
        assert_eq!(
            RadioStatics.query_interface(iid),
            Ok(StaticsInterface::ActivationFactory)
        );
        assert_eq!(info.query_interface(iid), Ok(AsyncInterface::AsyncInfoImpl));
        assert_eq!(op.query_interface(iid), Ok(AsyncInterface::Operation));
        assert_eq!(action.query_interface(iid), Ok(AsyncInterface::Operation));
    }
    assert_eq!(
        RadioStatics.query_interface(Iid::ActivationFactory),
        Ok(StaticsInterface::ActivationFactory)
    );
    assert_eq!(
        RadioStatics.query_interface(Iid::RadioStatics),
        Ok(StaticsInterface::RadioStatics)
    );
    assert_eq!(
        RadioStatics.query_interface(Iid::Other(0)),
        Err(E_NOINTERFACE)
    );
    assert_eq!(
        op.query_interface(Iid::AsyncOperationVectorViewRadio),
        Ok(AsyncInterface::Operation)
    );
    assert_eq!(
        action.query_interface(Iid::AsyncAction),
        Ok(AsyncInterface::Operation)
    );
    for (iid, expected) in [
        (Iid::AsyncInfo, Ok(AsyncInterface::AsyncInfo)),
        (Iid::AsyncInfoImpl, Ok(AsyncInterface::AsyncInfoImpl)),
        (Iid::Other(1), Err(E_NOINTERFACE)),
    ] {
        assert_eq!(info.query_interface(iid), expected);
        assert_eq!(op.query_interface(iid), expected);
        assert_eq!(action.query_interface(iid), expected);
    }
    assert_eq!(op.query_interface(Iid::AsyncAction), Err(E_NOINTERFACE));
    assert_eq!(
        action.query_interface(Iid::AsyncOperationVectorViewRadio),
        Err(E_NOINTERFACE)
    );
}

#[test]
fn async_initial_state_and_early_handler() {
    // async.c: async_info_create (calloc), put/get_Completed, complete and get_Result.
    let mut info = AsyncInfo::<u32, u32>::new(success);
    assert_eq!(info.get_status(), (S_OK, Started));
    assert_eq!(info.get_id(), (S_OK, 1));
    assert_eq!(info.get_error_code(), (S_OK, S_OK));
    assert_eq!(info.get_result(), (E_ILLEGAL_METHOD_CALL, None));
    assert_eq!(info.get_completed(), (S_OK, None));
    assert_eq!(info.close(), E_ILLEGAL_STATE_CHANGE);
    assert_eq!(info.get_status(), (S_OK, Started));
    assert_eq!(info.put_completed(Some(3)), Ok(None));
    assert_eq!(info.get_completed(), (S_OK, Some(3)));
    assert_eq!(info.put_completed(None), Err(E_ILLEGAL_DELEGATE_ASSIGNMENT));
    assert_eq!(
        info.start(),
        Completion::Done(Some(Invoke {
            handler: 3,
            status: Completed
        }))
    );
    assert_eq!(info.get_result(), (S_OK, Some(&42)));
    assert_eq!(info.get_completed(), (S_OK, None));
    assert_eq!(info.complete(true), Completion::Done(None));
}

#[test]
fn async_null_handler_consumes_assignment() {
    // async.c: put_Completed assigns NULL, which is distinct from HANDLER_NOT_SET.
    for callback in [success as Callback<u32>, pending] {
        let mut info = AsyncInfo::<u32, u32>::new(callback);
        assert_eq!(info.put_completed(None), Ok(None));
        assert_eq!(info.get_completed(), (S_OK, None));
        assert_eq!(
            info.put_completed(Some(1)),
            Err(E_ILLEGAL_DELEGATE_ASSIGNMENT)
        );
        assert_eq!(info.complete(true), Completion::Done(None));
        assert_eq!(info.put_completed(None), Err(E_ILLEGAL_DELEGATE_ASSIGNMENT));
    }
    let (mut op, _) = AsyncOperation::<u32, u32>::create(Iid::Other(2), success);
    assert_eq!(op.put_completed(None), Ok(None));
    assert_eq!(op.get_completed(), (S_OK, None));
}

#[test]
fn async_pending_does_not_store_result_or_invoke() {
    // async.c: !called_async && hr == STATUS_PENDING returns FALSE before state mutation.
    let (mut op, completion) = AsyncOperation::<u32, u32>::create(Iid::Other(2), pending);
    assert_eq!(completion, Completion::Pending);
    assert_eq!(op.put_completed(Some(5)), Ok(None));
    assert_eq!(op.async_info_mut().start(), Completion::Pending);
    assert_eq!(op.get_completed(), (S_OK, Some(5)));
    assert_eq!(op.async_info().get_error_code(), (S_OK, S_OK));
    assert_eq!(op.get_results(), (E_ILLEGAL_METHOD_CALL, None));
    assert_eq!(
        op.async_info_mut().complete(true),
        Completion::Done(Some(Invoke {
            handler: 5,
            status: Completed
        }))
    );
    assert_eq!(op.get_results(), (STATUS_PENDING, Some(17)));
}

#[test]
fn canceled_and_closed_completion_quirks() {
    // async.c: Cancel only changes Started; complete overwrites Canceled but never Closed.
    let mut info = AsyncInfo::<u32, u32>::new(success);
    assert_eq!(info.cancel(), S_OK);
    assert_eq!(info.cancel(), S_OK);
    assert_eq!(info.get_status(), (S_OK, Canceled));
    assert_eq!(info.get_result(), (E_ILLEGAL_METHOD_CALL, None));
    assert_eq!(
        info.put_completed(Some(1)),
        Ok(Some(Invoke {
            handler: 1,
            status: Canceled
        }))
    );
    assert_eq!(info.complete(true), Completion::Done(None));
    assert_eq!(info.get_status(), (S_OK, Completed));

    let mut info = AsyncInfo::<u32, u32>::new(failure);
    assert_eq!(info.put_completed(Some(9)), Ok(None));
    assert_eq!(info.cancel(), S_OK);
    assert_eq!(info.close(), S_OK);
    assert_eq!(info.get_completed(), (E_ILLEGAL_METHOD_CALL, Some(9)));
    assert_eq!(info.put_completed(None), Err(E_ILLEGAL_METHOD_CALL));
    assert_eq!(
        info.complete(true),
        Completion::Done(Some(Invoke {
            handler: 9,
            status: Closed
        }))
    );
    assert_eq!(info.get_status(), (E_ILLEGAL_METHOD_CALL, Closed));
    assert_eq!(info.get_completed(), (E_ILLEGAL_METHOD_CALL, None));
    assert_eq!(info.get_result(), (E_ILLEGAL_METHOD_CALL, None));
}

#[test]
fn async_error_and_empty_results() {
    // async.c: get_Result copies even on failure; async_inspectable_GetResults only exposes
    // the value if SUCCEEDED(hr). Unlike the Wine test's Windows todo, error gives no value.
    let (mut op, done) = AsyncOperation::<u32, u32>::create(Iid::Other(2), failure);
    assert_eq!(done, Completion::Done(None));
    assert_eq!(op.async_info().get_status(), (S_OK, Error));
    assert_eq!(op.async_info().get_error_code(), (S_OK, E_NOTIMPL));
    assert_eq!(op.async_info().get_result(), (E_NOTIMPL, Some(&99)));
    assert_eq!(op.get_results(), (E_NOTIMPL, None));
    assert_eq!(
        op.put_completed(Some(4)),
        Ok(Some(Invoke {
            handler: 4,
            status: Error
        }))
    );
    assert_eq!(op.async_info_mut().cancel(), S_OK);
    assert_eq!(op.async_info().get_status(), (S_OK, Error));
    assert_eq!(op.async_info_mut().close(), S_OK);
    let (op, _) = AsyncOperation::<u32, u32>::create(Iid::Other(2), empty);
    assert_eq!(op.get_results(), (S_OK, None));
}

#[test]
fn async_action_wrappers() {
    // async.c: async_action_* delegates to the same inner state; GetResults returns hr only.
    let (mut action, completion) = AsyncAction::<u32>::create(action_success);
    assert_eq!(completion, Completion::Done(None));
    assert_eq!(action.get_completed(), (S_OK, None));
    assert_eq!(action.get_results(), S_OK);
    assert_eq!(action.async_info().get_status(), (S_OK, Completed));
    assert_eq!(
        action.put_completed(Some(6)),
        Ok(Some(Invoke {
            handler: 6,
            status: Completed
        }))
    );
    assert_eq!(action.get_iids(), E_NOTIMPL);
    assert_eq!(action.get_trust_level(), E_NOTIMPL);
    assert_eq!(
        ASYNC_ACTION_CLASS_NAME,
        "Windows.Foundation.IAsyncOperation`1<Boolean>"
    );
    assert_eq!(
        action.get_runtime_class_name(),
        Ok(wide("Windows.Foundation.IAsyncOperation`1<Boolean>\0"))
    );
    assert_eq!(action.async_info_mut().close(), S_OK);
    assert_eq!(action.get_results(), E_ILLEGAL_METHOD_CALL);
    assert_eq!(action.get_completed(), (E_ILLEGAL_METHOD_CALL, None));
    assert_eq!(action.put_completed(None), Err(E_ILLEGAL_METHOD_CALL));
    let (action, _) = AsyncAction::<u32>::create(action_failure);
    assert_eq!(action.get_results(), E_NOTIMPL);
    let (mut action, completion) = AsyncAction::<u32>::create(action_pending);
    assert_eq!(completion, Completion::Pending);
    assert_eq!(action.get_results(), E_ILLEGAL_METHOD_CALL);
    assert_eq!(action.put_completed(Some(7)), Ok(None));
    assert_eq!(action.get_completed(), (S_OK, Some(7)));
    assert_eq!(
        action.async_info_mut().complete(true),
        Completion::Done(Some(Invoke {
            handler: 7,
            status: Completed
        }))
    );
}

#[test]
fn collection_interfaces_and_metadata() {
    // main.c: get_radios_async IID tuple; vector.c: the three QueryInterface tables.
    assert_eq!(
        RADIO_VECTOR_IIDS,
        VectorIids {
            vector: Iid::VectorInspectable,
            view: Iid::VectorViewRadio,
            iterable: Iid::IterableRadio,
            iterator: Iid::IteratorRadio
        }
    );
    let vector = Vector::<u32>::new(RADIO_VECTOR_IIDS);
    let view = vector.get_view();
    let iter = view.first();
    assert_eq!(vector.iids(), RADIO_VECTOR_IIDS);
    assert_eq!(view.iids(), RADIO_VECTOR_IIDS);
    for iid in [Iid::Unknown, Iid::Inspectable, Iid::AgileObject] {
        assert_eq!(
            vector.query_interface(iid),
            Ok(CollectionInterface::Primary)
        );
        assert_eq!(view.query_interface(iid), Ok(CollectionInterface::Primary));
        assert_eq!(iter.query_interface(iid), Ok(CollectionInterface::Primary));
    }
    assert_eq!(
        vector.query_interface(Iid::VectorInspectable),
        Ok(CollectionInterface::Primary)
    );
    assert_eq!(
        view.query_interface(Iid::VectorViewRadio),
        Ok(CollectionInterface::Primary)
    );
    assert_eq!(
        iter.query_interface(Iid::IteratorRadio),
        Ok(CollectionInterface::Primary)
    );
    assert_eq!(
        vector.query_interface(Iid::IterableRadio),
        Ok(CollectionInterface::Iterable)
    );
    assert_eq!(
        view.query_interface(Iid::IterableRadio),
        Ok(CollectionInterface::Iterable)
    );
    assert_eq!(iter.query_interface(Iid::IterableRadio), Err(E_NOINTERFACE));
    assert_eq!(vector.query_interface(Iid::Other(0)), Err(E_NOINTERFACE));
    assert_eq!(view.query_interface(Iid::Other(0)), Err(E_NOINTERFACE));
    assert_stub_metadata(&vector);
    assert_stub_metadata(&view);
    assert_stub_metadata(&iter);
}

#[test]
fn vector_mutation_snapshot_and_growth() {
    // vector.c: vector_create, InsertAt, SetAt, RemoveAt, RemoveAtEnd, Clear and GetView.
    let mut vector = Vector::<u32>::new(RADIO_VECTOR_IIDS);
    assert_eq!(vector.size(), 0);
    assert_eq!(vector.capacity(), 0);
    assert_eq!(vector.remove_at_end(), S_OK);
    assert_eq!(vector.insert_at(0, 10), S_OK);
    assert_eq!(vector.capacity(), 32);
    assert_eq!(vector.append(30), S_OK);
    assert_eq!(vector.insert_at(1, 20), S_OK);
    assert_eq!(vector.get_many(0, 99), Ok(vec![10, 20, 30]));
    let view = vector.get_view();
    let iter = vector.first();
    assert_eq!(vector.set_at(0, 11), S_OK);
    assert_eq!(vector.get_at(0), Ok(11));
    assert_eq!(vector.remove_at(1), S_OK);
    assert_eq!(vector.get_many(0, 99), Ok(vec![11, 30]));
    assert_eq!(vector.remove_at_end(), S_OK);
    assert_eq!(vector.clear(), S_OK);
    assert_eq!(vector.capacity(), 0);
    assert_eq!(view.get_many(0, 99), Ok(vec![10, 20, 30]));
    assert_eq!(iter.current(), Ok(10));
    for i in 0..49 {
        assert_eq!(vector.append(i), S_OK);
    }
    assert_eq!(vector.size(), 49);
    assert_eq!(vector.capacity(), 72); // max(32, 0), then 32*3/2=48, then 48*3/2=72.
    assert_eq!(vector.replace_all(&[7, 8, 7]), S_OK);
    assert_eq!(vector.capacity(), 32);
    assert_eq!(vector.index_of(&7), (true, 0));
    assert_eq!(vector.index_of(&8), (true, 1));
    assert_eq!(vector.index_of(&9), (false, 0));
    let view = vector.get_view();
    assert_eq!(view.index_of(&7), (true, 0));
    assert_eq!(view.index_of(&8), (true, 1));
    assert_eq!(view.index_of(&9), (false, 0));
    assert_eq!(vector.replace_all(&[]), S_OK);
    assert_eq!(vector.capacity(), 0);
    assert_eq!(vector.size(), 0);
}

#[test]
fn vector_bounds_and_many() {
    // vector.c: GetAt clears its output on E_BOUNDS; GetMany rejects start >= size,
    // including a zero-length request. Rust Result represents the failed output.
    let mut vector = Vector::<u32>::new(RADIO_VECTOR_IIDS);
    for index in [0, 1, u32::MAX] {
        assert_eq!(vector.get_at(index), Err(E_BOUNDS));
        assert_eq!(vector.set_at(index, 7), E_BOUNDS);
        assert_eq!(vector.remove_at(index), E_BOUNDS);
        assert_eq!(vector.get_many(index, 0), Err(E_BOUNDS));
        assert_eq!(vector.get_view().get_many(index, 1), Err(E_BOUNDS));
    }
    // Documented safety divergence: reference InsertAt has no bounds check.
    assert_eq!(vector.insert_at(1, 1), E_BOUNDS);
    assert_eq!(vector.capacity(), 0);
    assert_eq!(vector.replace_all(&[1, 2, 3]), S_OK);
    for (start, count, expected) in [
        (0, 0, vec![]),
        (0, 2, vec![1, 2]),
        (1, 9, vec![2, 3]),
        (2, u32::MAX, vec![3]),
    ] {
        assert_eq!(vector.get_many(start, count), Ok(expected.clone()));
        assert_eq!(vector.get_view().get_many(start, count), Ok(expected));
    }
    assert_eq!(vector.get_at(3), Err(E_BOUNDS));
    assert_eq!(vector.get_many(3, 0), Err(E_BOUNDS));
    assert_eq!(vector.insert_at(u32::MAX, 4), E_BOUNDS);
    assert_eq!(vector.get_many(0, 4), Ok(vec![1, 2, 3]));
}

#[test]
fn iterator_does_not_advance_on_get_many() {
    // vector.c: iterable_view_First, iterator_get_Current/HasCurrent/MoveNext/GetMany.
    let mut vector = Vector::<u32>::new(RADIO_VECTOR_IIDS);
    let mut empty = vector.first();
    assert!(!empty.has_current());
    assert_eq!(empty.current(), Err(E_BOUNDS));
    assert_eq!(empty.get_many(0), Err(E_BOUNDS));
    assert!(!empty.move_next());
    assert_eq!(empty.index(), 0);
    vector.replace_all(&[10, 20, 30]);
    let mut iter = vector.first();
    assert!(iter.has_current());
    assert_eq!(iter.index(), 0);
    assert_eq!(iter.get_many(2), Ok(vec![10, 20]));
    assert_eq!(iter.current(), Ok(10));
    assert_eq!(iter.index(), 0);
    assert!(iter.move_next());
    assert_eq!(iter.current(), Ok(20));
    assert_eq!(iter.get_many(9), Ok(vec![20, 30]));
    assert!(iter.move_next());
    assert_eq!(iter.current(), Ok(30));
    assert!(!iter.move_next());
    assert!(!iter.move_next());
    assert_eq!(iter.index(), 3);
    assert!(!iter.has_current());
    assert_eq!(iter.current(), Err(E_BOUNDS));
    assert_eq!(iter.get_many(1), Err(E_BOUNDS));
}
