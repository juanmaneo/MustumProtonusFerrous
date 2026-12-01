//! Tests for the ported userconsentverifier logic.
//!
//! "verifier.c:N" cites an expectation in Wine's
//! `dlls/windows.security.credentials.ui.userconsentverifier/tests/verifier.c`. "main.c:N" and
//! "async.c:N" cite the reference function an expectation is read from.

use super::*;
use crate::AsyncStatus::{Canceled, Closed, Completed, Error, Started};

const HANDLER: HandlerId = HandlerId(7);
const OTHER_HANDLER: HandlerId = HandlerId(8);

/// `check_verifier_async_` (verifier.c:82-131), restricted to the non-broken branches.
fn check_verifier_async(
    op: &AvailabilityOperation,
    expect_id: u32,
    expect_status: u32,
    expect_hr: Hresult,
    expect_result: u32,
) {
    // verifier.c:92-93: IAsyncInfo is available.
    assert_eq!(
        op.query_interface(Interface::IAsyncInfo),
        Ok(AsyncInterface::AsyncInfo)
    );
    let info = op.info();
    let open_hr = if expect_status < 4 {
        S_OK
    } else {
        E_ILLEGAL_METHOD_CALL
    };

    // verifier.c:95-99.
    assert_eq!(info.get_id(), (open_hr, expect_id));
    // verifier.c:101-105.
    let (hr, status) = info.get_status();
    assert_eq!((hr, status as u32), (open_hr, expect_status));
    // verifier.c:107-113.
    let expect_error = if expect_status < 4 {
        expect_hr
    } else {
        E_ILLEGAL_METHOD_CALL
    };
    assert_eq!(info.get_error_code(), (open_hr, expect_error));
    // verifier.c:117-130.
    let (hr, result) = op.get_results();
    if expect_status == Completed as u32 || expect_status == Error as u32 {
        assert_eq!((hr, result), (expect_hr, expect_result));
    } else {
        assert_eq!(hr, E_ILLEGAL_METHOD_CALL);
    }
}

/// `test_UserConsentVerifierStatics` (verifier.c:201-280), with the handler stored before the
/// threadpool work runs.
#[test]
fn reference_test_handler_before_completion() {
    // verifier.c:216-221.
    let factory = dll_get_activation_factory("Windows.Security.Credentials.UI.UserConsentVerifier")
        .expect("factory");
    // verifier.c:228-229.
    assert!(factory.query_interface(Interface::IUnknown).is_ok());
    assert!(factory.query_interface(Interface::IInspectable).is_ok());
    // verifier.c:231-232.
    assert_eq!(
        factory.query_interface(Interface::IUserConsentVerifierStatics),
        Ok(FactoryInterface::Statics)
    );

    // verifier.c:236-237.
    let mut op = factory.check_availability_async();
    // verifier.c:239-243.
    for iid in [
        Interface::IUnknown,
        Interface::IInspectable,
        Interface::IAgileObject,
        Interface::IAsyncInfo,
        Interface::IAsyncOperationUserConsentVerifierAvailability,
    ] {
        assert!(op.query_interface(iid).is_ok(), "{iid:?}");
    }
    // verifier.c:244 compares with wcscmp, which stops at the embedded NUL.
    let name = op.get_runtime_class_name();
    assert_eq!(
        name.split('\0').next(),
        Some("Windows.Foundation.IAsyncOperation`1<Windows.Security.Credentials.UI.UserConsentVerifierAvailability>")
    );

    // verifier.c:246-248.
    assert_eq!(op.get_completed(), (S_OK, None));
    // verifier.c:251-252: the work has not run yet, so the handler is stored.
    assert_eq!(op.put_completed(Some(HANDLER)), Ok(None));
    assert_eq!(op.get_completed(), (S_OK, Some(HANDLER)));
    // verifier.c:253-259: the handler is invoked once, with Completed.
    assert_eq!(
        op.info_mut().run_pending_work(),
        WorkOutcome::Ran {
            invoked: Some(Invocation {
                handler: HANDLER,
                status: Completed,
            }),
        }
    );
    assert_eq!(op.get_completed(), (S_OK, None));
    finish_reference_test(op);
}

/// The same reference test, with the threadpool work finishing before `put_Completed`.
#[test]
fn reference_test_handler_after_completion() {
    let mut op = UserConsentVerifierStatics.check_availability_async();
    assert_eq!(
        op.info_mut().run_pending_work(),
        WorkOutcome::Ran { invoked: None }
    );
    // verifier.c:251-259: put_Completed invokes the handler at once (async.c:125-136).
    assert_eq!(
        op.put_completed(Some(HANDLER)),
        Ok(Some(Invocation {
            handler: HANDLER,
            status: Completed,
        }))
    );
    finish_reference_test(op);
}

/// verifier.c:260-276.
fn finish_reference_test(mut op: AvailabilityOperation) {
    // verifier.c:261-265.
    assert_eq!(
        op.put_completed(Some(OTHER_HANDLER)),
        Err(E_ILLEGAL_DELEGATE_ASSIGNMENT)
    );
    // verifier.c:267-270.
    assert_eq!(op.info_mut().cancel(), S_OK);
    // verifier.c:271.
    check_verifier_async(
        &op,
        1,
        Completed as u32,
        S_OK,
        UserConsentVerifierAvailability::DeviceNotPresent as u32,
    );
    // verifier.c:272-273.
    assert_eq!(op.info_mut().close(), S_OK);
    // verifier.c:274.
    check_verifier_async(&op, 1, 4, S_OK, 0);
    assert_eq!(op.info_mut().run_pending_work(), WorkOutcome::NotQueued);
}

#[test]
fn activation_factory_dispatch() {
    // main.c:172-185: exact wcscmp match, otherwise CLASS_E_CLASSNOTAVAILABLE.
    assert_eq!(
        dll_get_activation_factory(RUNTIME_CLASS_USER_CONSENT_VERIFIER),
        Ok(UserConsentVerifierStatics)
    );
    for name in [
        "",
        "Windows.Security.Credentials.UI",
        "windows.security.credentials.ui.userconsentverifier",
        "Windows.Security.Credentials.UI.UserConsentVerifier ",
        "Windows.Security.Credentials.UI.UserConsentVerifierStatics",
        "\0Windows.Security.Credentials.UI.UserConsentVerifier",
    ] {
        assert_eq!(
            dll_get_activation_factory(name),
            Err(CLASS_E_CLASSNOTAVAILABLE),
            "{name:?}"
        );
    }
    // wcscmp stops at an embedded NUL.
    assert_eq!(
        dll_get_activation_factory("Windows.Security.Credentials.UI.UserConsentVerifier\0junk"),
        Ok(UserConsentVerifierStatics)
    );
    // main.c:166-170.
    assert_eq!(dll_get_class_object(), CLASS_E_CLASSNOTAVAILABLE);
    // libs/winecrt0/dll_canunload.c: always S_FALSE.
    assert_eq!(dll_can_unload_now(), S_FALSE);
}

#[test]
fn factory_interfaces_and_stubs() {
    let factory = UserConsentVerifierStatics;
    // main.c:45-63.
    for iid in [
        Interface::IUnknown,
        Interface::IInspectable,
        Interface::IActivationFactory,
    ] {
        assert_eq!(
            factory.query_interface(iid),
            Ok(FactoryInterface::ActivationFactory)
        );
    }
    for iid in [
        Interface::IAgileObject,
        Interface::IAsyncInfo,
        Interface::IAsyncInfoImpl,
        Interface::IAsyncOperationUserConsentVerifierAvailability,
        Interface::Other,
    ] {
        assert_eq!(factory.query_interface(iid), Err(E_NOINTERFACE), "{iid:?}");
    }
    // main.c:82-104 and 136-141.
    assert_eq!(factory.get_iids(), E_NOTIMPL);
    assert_eq!(factory.get_runtime_class_name(), E_NOTIMPL);
    assert_eq!(factory.get_trust_level(), E_NOTIMPL);
    assert_eq!(factory.activate_instance(), E_NOTIMPL);
    assert_eq!(factory.request_verification_async("Verify"), E_NOTIMPL);
}

#[test]
fn availability_callback() {
    // main.c:121-128.
    assert_eq!(
        check_availability_async(false),
        CallbackResult {
            hr: STATUS_PENDING,
            value: None,
        }
    );
    assert_eq!(
        check_availability_async(true),
        CallbackResult {
            hr: S_OK,
            value: Some(1),
        }
    );
}

#[test]
fn operation_interfaces_and_stubs() {
    let op = UserConsentVerifierStatics.check_availability_async();
    // async.c:389-405 forwards unknown IIDs to async.c:57-81.
    assert_eq!(
        op.query_interface(Interface::IAsyncInfoImpl),
        Ok(AsyncInterface::AsyncInfoImpl)
    );
    for iid in [
        Interface::IActivationFactory,
        Interface::IUserConsentVerifierStatics,
        Interface::Other,
    ] {
        assert_eq!(op.query_interface(iid), Err(E_NOINTERFACE), "{iid:?}");
    }
    // async.c:57-81: the inner object answers IUnknown with itself.
    let info = op.info();
    for iid in [
        Interface::IUnknown,
        Interface::IInspectable,
        Interface::IAgileObject,
        Interface::IAsyncInfoImpl,
    ] {
        assert_eq!(info.query_interface(iid), Ok(AsyncInterface::AsyncInfoImpl));
    }
    assert_eq!(
        info.query_interface(Interface::IAsyncInfo),
        Ok(AsyncInterface::AsyncInfo)
    );
    assert_eq!(
        info.query_interface(Interface::IAsyncOperationUserConsentVerifierAvailability),
        Err(E_NOINTERFACE)
    );
    // async.c:432-449.
    assert_eq!(op.get_iids(), E_NOTIMPL);
    assert_eq!(op.get_trust_level(), E_NOTIMPL);
    // async.c:440-442: ARRAY_SIZE counts the terminator, 101 characters + 1.
    let name = op.get_runtime_class_name();
    assert_eq!(name.len(), 102);
    assert!(name.ends_with("Availability>\0"));
}

#[test]
fn started_operation_state() {
    let mut op = UserConsentVerifierStatics.check_availability_async();
    // async.c:211-221: the synchronous call is pending, so the work is submitted.
    assert!(op.info().has_pending_work());
    // async.c:239-282 on a started operation; hr is 0 from calloc.
    check_verifier_async(&op, 1, Started as u32, S_OK, 0);
    assert_eq!(op.info().get_result(), (E_ILLEGAL_METHOD_CALL, None));
    // async.c:304-305.
    assert_eq!(op.info_mut().close(), E_ILLEGAL_STATE_CHANGE);
    assert_eq!(op.info().get_status(), (S_OK, Started));
}

#[test]
fn cancel_then_late_handler_then_completion() {
    let mut op = UserConsentVerifierStatics.check_availability_async();
    // async.c:291-292.
    assert_eq!(op.info_mut().cancel(), S_OK);
    check_verifier_async(&op, 1, Canceled as u32, S_OK, 0);
    // async.c:125: Canceled > Started, so the handler is invoked at once.
    assert_eq!(
        op.put_completed(Some(HANDLER)),
        Ok(Some(Invocation {
            handler: HANDLER,
            status: Canceled,
        }))
    );
    // async.c:188: completion overwrites Canceled. The slot is NULL, so nothing is invoked.
    assert_eq!(
        op.info_mut().run_pending_work(),
        WorkOutcome::Ran { invoked: None }
    );
    check_verifier_async(&op, 1, Completed as u32, S_OK, 1);
    assert_eq!(op.info_mut().run_pending_work(), WorkOutcome::NotQueued);
}

#[test]
fn handler_invoked_with_closed_status() {
    let mut op = UserConsentVerifierStatics.check_availability_async();
    assert_eq!(op.put_completed(Some(HANDLER)), Ok(None));
    assert_eq!(op.info_mut().cancel(), S_OK);
    // async.c:306-311: a canceled operation can be closed.
    assert_eq!(op.info_mut().close(), S_OK);
    // async.c:152-153: the call fails but the handler is still returned.
    assert_eq!(op.get_completed(), (E_ILLEGAL_METHOD_CALL, Some(HANDLER)));
    // async.c:121.
    assert_eq!(
        op.put_completed(Some(OTHER_HANDLER)),
        Err(E_ILLEGAL_METHOD_CALL)
    );
    // async.c:294.
    assert_eq!(op.info_mut().cancel(), E_ILLEGAL_METHOD_CALL);
    // async.c:188-200: Closed is kept and passed to the handler.
    assert_eq!(
        op.info_mut().run_pending_work(),
        WorkOutcome::Ran {
            invoked: Some(Invocation {
                handler: HANDLER,
                status: Closed,
            }),
        }
    );
    check_verifier_async(&op, 1, Closed as u32, S_OK, 0);
    assert_eq!(op.info().get_result(), (E_ILLEGAL_METHOD_CALL, None));
    // async.c:306: closing twice succeeds.
    assert_eq!(op.info_mut().close(), S_OK);
}

#[test]
fn null_handler_occupies_the_slot() {
    let mut op = UserConsentVerifierStatics.check_availability_async();
    // async.c:123: storing NULL succeeds.
    assert_eq!(op.put_completed(None), Ok(None));
    assert_eq!(op.get_completed(), (S_OK, None));
    // async.c:122: NULL is not HANDLER_NOT_SET.
    assert_eq!(
        op.put_completed(Some(HANDLER)),
        Err(E_ILLEGAL_DELEGATE_ASSIGNMENT)
    );
    assert_eq!(
        op.info_mut().run_pending_work(),
        WorkOutcome::Ran { invoked: None }
    );
    // A NULL handler on a finished operation is stored without an invocation.
    let mut done = AvailabilityOperation::create(sync_available);
    assert_eq!(done.put_completed(None), Ok(None));
    assert_eq!(done.put_completed(None), Err(E_ILLEGAL_DELEGATE_ASSIGNMENT));
}

fn sync_available(_called_async: bool) -> CallbackResult {
    CallbackResult {
        hr: S_OK,
        value: Some(UserConsentVerifierAvailability::DisabledByPolicy as u32),
    }
}

fn sync_failure(_called_async: bool) -> CallbackResult {
    CallbackResult {
        hr: E_NOTIMPL,
        value: None,
    }
}

fn always_pending(_called_async: bool) -> CallbackResult {
    CallbackResult {
        hr: STATUS_PENDING,
        value: Some(4),
    }
}

#[test]
fn synchronous_completion() {
    // async.c:186-187 and 218: no STATUS_PENDING, so no work is submitted.
    let mut op = AvailabilityOperation::create(sync_available);
    assert!(!op.info().has_pending_work());
    assert_eq!(op.info_mut().run_pending_work(), WorkOutcome::NotQueued);
    check_verifier_async(&op, 1, Completed as u32, S_OK, 3);
    assert_eq!(
        op.put_completed(Some(HANDLER)),
        Ok(Some(Invocation {
            handler: HANDLER,
            status: Completed,
        }))
    );
}

#[test]
fn failing_callback() {
    // async.c:188: FAILED(hr) gives Error.
    let mut op = AvailabilityOperation::create(sync_failure);
    check_verifier_async(&op, 1, Error as u32, E_NOTIMPL, 0);
    assert_eq!(op.info().get_result(), (E_NOTIMPL, None));
    // async.c:295: Cancel leaves a finished status alone.
    assert_eq!(op.info_mut().cancel(), S_OK);
    assert_eq!(op.info().get_status(), (S_OK, Error));
    assert_eq!(
        op.put_completed(Some(HANDLER)),
        Ok(Some(Invocation {
            handler: HANDLER,
            status: Error,
        }))
    );
    assert_eq!(op.info_mut().close(), S_OK);
    check_verifier_async(&op, 1, Closed as u32, E_NOTIMPL, 0);
}

#[test]
fn pending_from_threadpool_completes() {
    // async.c:186: only the synchronous call can stay pending. STATUS_PENDING succeeds.
    let mut op = AvailabilityOperation::create(always_pending);
    assert!(op.info().has_pending_work());
    assert_eq!(
        op.info_mut().run_pending_work(),
        WorkOutcome::Ran { invoked: None }
    );
    assert!(!op.info().has_pending_work());
    check_verifier_async(&op, 1, Completed as u32, STATUS_PENDING, 4);
    assert_eq!(op.info().get_result(), (STATUS_PENDING, Some(4)));
}

#[test]
fn interface_ids() {
    // include/unknwn.idl, inspectable.idl, objidlbase.idl, activation.idl, asyncinfo.idl,
    // windows.security.credentials.ui.idl and async_private.idl.
    let expected = [
        (
            Interface::IUnknown,
            Some("00000000-0000-0000-c000-000000000046"),
        ),
        (
            Interface::IInspectable,
            Some("af86e2e0-b12d-4c6a-9c5a-d7aa65101e90"),
        ),
        (
            Interface::IAgileObject,
            Some("94ea2b94-e9cc-49e0-c0ff-ee64ca8f5b90"),
        ),
        (
            Interface::IActivationFactory,
            Some("00000035-0000-0000-c000-000000000046"),
        ),
        (
            Interface::IUserConsentVerifierStatics,
            Some("af4f3f91-564c-4ddc-b8b5-973447627c65"),
        ),
        (
            Interface::IAsyncInfo,
            Some("00000036-0000-0000-c000-000000000046"),
        ),
        (
            Interface::IAsyncInfoImpl,
            Some("d81ab70d-82e0-481c-983d-401225d98a2c"),
        ),
        (
            Interface::IAsyncOperationUserConsentVerifierAvailability,
            None,
        ),
        (Interface::Other, None),
    ];
    for (iid, uuid) in expected {
        assert_eq!(iid.iid(), uuid, "{iid:?}");
    }
}

#[test]
fn enum_values() {
    // include/asyncinfo.idl and async.c:30.
    assert_eq!(
        [Started, Completed, Canceled, Error, Closed].map(|s| s as u32),
        [0, 1, 2, 3, 4]
    );
    // include/windows.security.credentials.ui.idl:62-69.
    let availability = [
        UserConsentVerifierAvailability::Available,
        UserConsentVerifierAvailability::DeviceNotPresent,
        UserConsentVerifierAvailability::NotConfiguredForUser,
        UserConsentVerifierAvailability::DisabledByPolicy,
        UserConsentVerifierAvailability::DeviceBusy,
    ];
    for (raw, value) in availability.into_iter().enumerate() {
        let raw = u32::try_from(raw).expect("small index");
        assert_eq!(value as u32, raw);
        assert_eq!(UserConsentVerifierAvailability::from_raw(raw), Some(value));
    }
    assert_eq!(UserConsentVerifierAvailability::from_raw(5), None);
    assert_eq!(UserConsentVerifierAvailability::from_raw(u32::MAX), None);
    // include/windows.security.credentials.ui.idl:48-57.
    assert_eq!(
        [
            UserConsentVerificationResult::Verified,
            UserConsentVerificationResult::DeviceNotPresent,
            UserConsentVerificationResult::NotConfiguredForUser,
            UserConsentVerificationResult::DisabledByPolicy,
            UserConsentVerificationResult::DeviceBusy,
            UserConsentVerificationResult::RetriesExhausted,
            UserConsentVerificationResult::Canceled,
        ]
        .map(|r| r as u32),
        [0, 1, 2, 3, 4, 5, 6]
    );
}

#[test]
fn hresult_values() {
    // include/winerror.h and include/winnt.h.
    assert_eq!(
        [
            S_OK,
            S_FALSE,
            E_ILLEGAL_STATE_CHANGE,
            E_ILLEGAL_METHOD_CALL,
            E_ILLEGAL_DELEGATE_ASSIGNMENT,
            E_NOTIMPL,
            E_NOINTERFACE,
            CLASS_E_CLASSNOTAVAILABLE,
            STATUS_PENDING,
        ]
        .map(|hr| hr as u32),
        [
            0,
            1,
            0x8000_000D,
            0x8000_000E,
            0x8000_0018,
            0x8000_4001,
            0x8000_4002,
            0x8004_0111,
            0x103,
        ]
    );
    assert!(failed(E_NOTIMPL));
    assert!(!failed(S_FALSE));
    assert!(!failed(STATUS_PENDING));
}

#[test]
fn debug_formatting() {
    let op = UserConsentVerifierStatics.check_availability_async();
    let text = format!(
        "{op:?} {:?} {:?} {:?} {:?}",
        FactoryInterface::Statics,
        WorkOutcome::NotQueued,
        UserConsentVerificationResult::Canceled,
        UserConsentVerifierAvailability::DeviceBusy,
    );
    assert!(text.contains("Started"));
    assert!(text.contains("NotSet"));
}
