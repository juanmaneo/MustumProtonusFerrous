use mpf_windows_devices_enumeration::async_info::{
    AsyncInfo, AsyncInterface, AsyncOperation, AsyncStatus, CallbackResult, Completion, Invoke,
    STATUS_PENDING,
};
use mpf_windows_devices_enumeration::{
    InterfaceId, E_ILLEGAL_DELEGATE_ASSIGNMENT, E_ILLEGAL_METHOD_CALL, E_INVALIDARG, E_NOINTERFACE,
    S_OK,
};

fn completed(_called_async: bool) -> CallbackResult<u32> {
    CallbackResult {
        hr: S_OK,
        value: Some(41),
    }
}

fn failed_with_value(_called_async: bool) -> CallbackResult<u32> {
    CallbackResult {
        hr: E_INVALIDARG,
        value: Some(99),
    }
}

fn pending_for_sync(called_async: bool) -> CallbackResult<u32> {
    if called_async {
        CallbackResult {
            hr: STATUS_PENDING,
            value: Some(7),
        }
    } else {
        CallbackResult {
            hr: STATUS_PENDING,
            value: None,
        }
    }
}

#[test]
fn public_async_info_exposes_interface_result_and_one_shot_completion_behavior() {
    let mut info = AsyncInfo::<u32, u8>::new(completed);
    assert_eq!(info.status(), AsyncStatus::Started);
    assert_eq!(info.get_result(), (E_ILLEGAL_METHOD_CALL, None));
    for iid in [
        InterfaceId::IUnknown,
        InterfaceId::IInspectable,
        InterfaceId::AgileObject,
        InterfaceId::AsyncInfoImpl,
    ] {
        assert_eq!(info.query_interface(iid), Ok(AsyncInterface::AsyncInfoImpl));
    }
    assert_eq!(
        info.query_interface(InterfaceId::AsyncInfo),
        Ok(AsyncInterface::AsyncInfo)
    );
    assert_eq!(
        info.query_interface(InterfaceId::DeviceWatcher),
        Err(E_NOINTERFACE)
    );

    assert_eq!(info.start(), Completion::Done(None));
    assert_eq!(info.status(), AsyncStatus::Completed);
    assert_eq!(info.get_result(), (S_OK, Some(&41)));
    assert_eq!(info.get_id(), (S_OK, 1));
    assert_eq!(info.get_status(), (S_OK, AsyncStatus::Completed));
    assert_eq!(info.get_error_code(), (S_OK, S_OK));
    assert_eq!(
        info.put_completed(Some(5)),
        Ok(Some(Invoke {
            handler: 5,
            status: AsyncStatus::Completed,
        }))
    );
    assert_eq!(info.get_completed(), (S_OK, None));
    assert_eq!(info.put_completed(None), Err(E_ILLEGAL_DELEGATE_ASSIGNMENT));
}

#[test]
fn public_async_operation_keeps_failed_callback_hresult_but_hides_its_result() {
    let (operation, completion): (AsyncOperation<u32, ()>, _) = AsyncOperation::create(
        InterfaceId::AsyncOperationDeviceInformation,
        failed_with_value,
    );
    assert_eq!(completion, Completion::Done(None));
    assert_eq!(
        operation.async_info().get_result(),
        (E_INVALIDARG, Some(&99))
    );
    assert_eq!(operation.get_results(), (E_INVALIDARG, None));
    assert_eq!(
        operation.query_interface(InterfaceId::AsyncOperationDeviceInformation),
        Ok(AsyncInterface::Operation)
    );
    assert_eq!(
        operation.query_interface(InterfaceId::AsyncInfoImpl),
        Ok(AsyncInterface::AsyncInfoImpl)
    );
    assert_eq!(
        operation.query_interface(InterfaceId::ActivationFactory),
        Err(E_NOINTERFACE)
    );
}

#[test]
fn public_async_completion_distinguishes_sync_pending_from_async_pending() {
    let mut info = AsyncInfo::<u32, ()>::new(pending_for_sync);
    assert_eq!(info.start(), Completion::Pending);
    assert_eq!(info.status(), AsyncStatus::Started);
    assert_eq!(info.get_error_code(), (S_OK, S_OK));

    assert_eq!(info.complete(true), Completion::Done(None));
    assert_eq!(info.status(), AsyncStatus::Completed);
    assert_eq!(info.get_result(), (STATUS_PENDING, Some(&7)));
    assert_eq!(info.close(), S_OK);
    assert_eq!(info.status(), AsyncStatus::Closed);
    assert_eq!(info.complete(true), Completion::Done(None));
    assert_eq!(info.status(), AsyncStatus::Closed);
    assert_eq!(info.put_completed(Some(())), Err(E_ILLEGAL_METHOD_CALL));
}
