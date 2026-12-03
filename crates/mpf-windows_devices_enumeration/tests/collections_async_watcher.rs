use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

use mpf_windows_devices_enumeration::async_info::{
    AsyncOperation, AsyncStatus, CallbackResult, Completion, Invoke, STATUS_PENDING,
};
use mpf_windows_devices_enumeration::factory::DeviceInformationStatics;
use mpf_windows_devices_enumeration::vector::{CollectionInterface, Vector, VectorIids};
use mpf_windows_devices_enumeration::watcher::{QueryState, WatcherStatus};
use mpf_windows_devices_enumeration::{
    InterfaceId, E_BOUNDS, E_ILLEGAL_METHOD_CALL, E_ILLEGAL_STATE_CHANGE, E_INVALIDARG,
    E_NOINTERFACE, E_NOTIMPL, S_OK, TYPE_E_ELEMENTNOTFOUND,
};

const GUID: &str = "{00000000-0000-0000-0000-000000000001}";

fn iids() -> VectorIids {
    VectorIids {
        vector: InterfaceId::VectorInspectable,
        view: InterfaceId::VectorViewDeviceInformation,
        iterable: InterfaceId::IterableDeviceInformation,
        iterator: InterfaceId::IteratorDeviceInformation,
    }
}

#[test]
fn iterator_walks_a_snapshot_and_get_many_does_not_advance() {
    let mut vector = Vector::new(iids());
    assert_eq!(
        vector.insert_at(1, 1),
        E_BOUNDS,
        "insert past size must fail"
    );
    for value in [10, 20, 30] {
        assert_eq!(vector.append(value), S_OK);
    }
    assert_eq!(vector.insert_at(0, 5), S_OK);
    assert_eq!(vector.capacity(), 32, "first growth allocates 32 slots");
    assert_eq!(vector.remove_at_end(), S_OK);
    assert_eq!(vector.set_at(0, 6), S_OK);
    assert_eq!(
        vector.query_interface(InterfaceId::IterableDeviceInformation),
        Ok(CollectionInterface::Iterable)
    );

    let mut iterator = vector.first();
    assert_eq!(
        vector.append(99),
        S_OK,
        "later mutation must not affect snapshot"
    );
    assert_eq!(iterator.get_many(2), Ok(vec![6, 10]));
    assert_eq!(iterator.index(), 0, "get_many must not advance");
    assert_eq!(iterator.current(), Ok(6));
    assert!(iterator.move_next());
    assert!(iterator.move_next());
    assert!(!iterator.move_next());
    assert!(!iterator.move_next(), "move_next stops at the end");
    assert_eq!(iterator.index(), 3);
    assert!(!iterator.has_current());
    assert_eq!(iterator.current(), Err(E_BOUNDS));
    assert_eq!(iterator.get_many(1), Err(E_BOUNDS));
    assert_eq!(
        iterator.query_interface(InterfaceId::IteratorDeviceInformation),
        Ok(CollectionInterface::Primary)
    );
    assert_eq!(
        iterator.query_interface(InterfaceId::DeviceWatcher),
        Err(E_NOINTERFACE)
    );
    assert_eq!(iterator.get_iids(), E_NOTIMPL);
    assert_eq!(iterator.get_runtime_class_name(), E_NOTIMPL);
    assert_eq!(iterator.get_trust_level(), E_NOTIMPL);
    assert_eq!(vector.remove_at_end(), S_OK);
    assert_eq!(vector.get_at(9), Err(E_BOUNDS));
    let view = vector.get_view();
    assert_eq!(view.get_at(9), Err(E_BOUNDS));
    assert_eq!(view.size(), 3);
    assert_eq!(
        view.query_interface(InterfaceId::VectorViewDeviceInformation),
        Ok(CollectionInterface::Primary)
    );
    assert_eq!(
        view.query_interface(InterfaceId::IUnknown),
        Ok(CollectionInterface::Primary)
    );
    assert_eq!(view.first().index(), 0);
}

fn failing(_called_async: bool) -> CallbackResult<u8> {
    CallbackResult {
        hr: E_INVALIDARG,
        value: None,
    }
}

fn pending(called_async: bool) -> CallbackResult<u8> {
    if called_async {
        CallbackResult {
            hr: S_OK,
            value: Some(4),
        }
    } else {
        CallbackResult {
            hr: STATUS_PENDING,
            value: None,
        }
    }
}

#[test]
fn async_operation_reports_errors_cancel_close_and_results() {
    let (operation, completion): (AsyncOperation<u8, u8>, _) = AsyncOperation::create(
        InterfaceId::AsyncOperationDeviceInformationCollection,
        failing,
    );
    assert_eq!(completion, Completion::Done(None));
    assert_eq!(operation.get_results(), (E_INVALIDARG, None));
    assert_eq!(operation.async_info().status(), AsyncStatus::Error);
    assert_eq!(
        operation.query_interface(InterfaceId::AsyncOperationDeviceInformationCollection),
        Ok(mpf_windows_devices_enumeration::async_info::AsyncInterface::Operation)
    );
    assert_eq!(
        operation.query_interface(InterfaceId::AsyncInfo),
        Ok(mpf_windows_devices_enumeration::async_info::AsyncInterface::AsyncInfo)
    );
    assert_eq!(operation.get_iids(), E_NOTIMPL);
    assert_eq!(operation.get_trust_level(), E_NOTIMPL);
    assert_eq!(
        String::from_utf16_lossy(&operation.get_runtime_class_name()),
        format!(
            "{}\0",
            mpf_windows_devices_enumeration::async_info::ASYNC_OPERATION_CLASS_NAME
        )
    );

    let (mut operation, completion): (AsyncOperation<u8, u8>, _) =
        AsyncOperation::create(InterfaceId::AsyncInfo, pending);
    assert_eq!(completion, Completion::Pending);
    assert_eq!(operation.get_results(), (E_ILLEGAL_METHOD_CALL, None));
    assert_eq!(operation.async_info_mut().close(), E_ILLEGAL_STATE_CHANGE);
    assert_eq!(operation.async_info().get_id(), (S_OK, 1));
    assert_eq!(
        operation.async_info().get_status(),
        (S_OK, AsyncStatus::Started)
    );
    assert_eq!(operation.put_completed(Some(1)), Ok(None));
    assert_eq!(operation.get_completed(), (S_OK, Some(1)));
    assert_eq!(operation.async_info_mut().cancel(), S_OK);
    assert_eq!(operation.async_info().get_error_code(), (S_OK, S_OK));
    assert_eq!(
        operation.async_info_mut().complete(true),
        Completion::Done(Some(Invoke {
            handler: 1,
            status: AsyncStatus::Completed
        }))
    );
    assert_eq!(operation.get_results(), (S_OK, Some(4)));
    assert_eq!(operation.async_info_mut().close(), S_OK);
    assert_eq!(operation.async_info().get_id().0, E_ILLEGAL_METHOD_CALL);
    assert_eq!(operation.async_info().get_status().0, E_ILLEGAL_METHOD_CALL);
    assert_eq!(operation.async_info_mut().cancel(), E_ILLEGAL_METHOD_CALL);
    assert_eq!(
        operation.async_info().get_error_code(),
        (E_ILLEGAL_METHOD_CALL, E_ILLEGAL_METHOD_CALL)
    );
    assert_eq!(operation.get_completed().0, E_ILLEGAL_METHOD_CALL);
    assert_eq!(
        operation.async_info_mut().complete(true),
        Completion::Done(None)
    );
    assert_eq!(operation.async_info().status(), AsyncStatus::Closed);
}

#[test]
fn late_handler_is_invoked_immediately_and_null_handler_is_consumed() {
    let (mut operation, _): (AsyncOperation<u8, u8>, _) =
        AsyncOperation::create(InterfaceId::AsyncInfo, failing);
    assert_eq!(
        operation.put_completed(Some(7)),
        Ok(Some(Invoke {
            handler: 7,
            status: AsyncStatus::Error
        }))
    );
    let (mut operation, _): (AsyncOperation<u8, u8>, _) =
        AsyncOperation::create(InterfaceId::AsyncInfo, pending);
    assert_eq!(operation.put_completed(None), Ok(None));
    assert_eq!(operation.get_completed(), (S_OK, None));
}

#[test]
fn find_all_async_completes_with_an_empty_collection() {
    let (mut request, completion) = DeviceInformationStatics
        .find_all_async("", &[])
        .expect("empty filter should be accepted");
    assert_eq!(completion, Completion::Pending);
    assert_eq!(request.property_keys.len(), 2);
    request.operation.async_info_mut().complete(true);
    let (hr, collection) = request.operation.get_results();
    assert_eq!(hr, S_OK);
    assert_eq!(collection.expect("collection").size(), 0);
    assert_eq!(
        DeviceInformationStatics
            .find_all_async("", &["nope".to_owned()])
            .err(),
        Some(TYPE_E_ELEMENTNOTFOUND)
    );
}

#[test]
fn watcher_parses_guid_pid_property_keys() {
    let watch = |property: String| {
        DeviceInformationStatics.create_watcher_with_filter_and_properties("", &[property])
    };
    let comma = watch(format!("{GUID},7")).expect("comma form");
    let colon = watch(format!("{GUID}:7")).expect("colon form");
    assert_eq!(comma.query().property_keys, colon.query().property_keys);
    assert_eq!(comma.query().property_keys.len(), 3);
    let duplicate = DeviceInformationStatics
        .create_watcher_with_filter_and_properties("", &[format!("{GUID},7"), format!("{GUID},7")])
        .expect("duplicates collapse");
    assert_eq!(duplicate.query().property_keys.len(), 3);
    for bad in [
        "{00000000-0000-0000-0000-000000000001".to_owned(),
        format!("{GUID}7"),
        format!("{GUID},x"),
        "{bad},1".to_owned(),
    ] {
        assert_eq!(
            watch(bad.clone()).err(),
            Some(E_INVALIDARG),
            "{bad} must be rejected"
        );
    }
}

#[test]
fn watcher_events_fire_and_handlers_can_be_removed() {
    let mut watcher = DeviceInformationStatics.create_watcher().expect("watcher");
    let stopped = Arc::new(AtomicUsize::new(0));
    let completed = Arc::new(AtomicUsize::new(0));
    let stopped_hits = Arc::clone(&stopped);
    let completed_hits = Arc::clone(&completed);
    let stopped_token = watcher.add_stopped(move |_, _| {
        stopped_hits.fetch_add(1, Ordering::SeqCst);
    });
    let completed_token = watcher.add_enumeration_completed(move |_, _| {
        completed_hits.fetch_add(1, Ordering::SeqCst);
    });
    assert_eq!(watcher.stopped_handler_count(), 1);
    assert_eq!(watcher.enumeration_completed_handler_count(), 1);

    assert_eq!(watcher.start(), S_OK);
    watcher.query_state_changed(QueryState::EnumerationCompleted);
    assert_eq!(watcher.status(), WatcherStatus::EnumerationCompleted);
    assert_eq!(watcher.stop(), S_OK);
    watcher.query_state_changed(QueryState::Closed);
    assert_eq!(watcher.status(), WatcherStatus::Stopped);
    assert_eq!(completed.load(Ordering::SeqCst), 1);
    assert_eq!(stopped.load(Ordering::SeqCst), 1);

    assert_eq!(watcher.remove_stopped(stopped_token), S_OK);
    assert_eq!(watcher.remove_enumeration_completed(completed_token), S_OK);
    assert_eq!(watcher.stopped_handler_count(), 0);
    assert_eq!(watcher.enumeration_completed_handler_count(), 0);
    watcher.query_state_changed(QueryState::Closed);
    assert_eq!(
        stopped.load(Ordering::SeqCst),
        1,
        "removed handler must not fire"
    );
}
