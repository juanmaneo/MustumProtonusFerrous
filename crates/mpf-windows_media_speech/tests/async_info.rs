use mpf_windows_media_speech::async_info::{AsyncInfo, AsyncStatus};
use mpf_windows_media_speech::{HResult, E_ILLEGAL_METHOD_CALL, E_NOTIMPL, STATUS_PENDING, S_OK};
use std::cell::RefCell;
use std::rc::Rc;

#[test]
fn start_waits_only_for_pending_hresult() {
    let mut delayed = AsyncInfo::<bool>::new();
    let pending: fn(bool) -> (HResult, Option<bool>) = |called_async| {
        assert!(
            !called_async,
            "start must invoke the initial callback synchronously"
        );
        (STATUS_PENDING, None)
    };
    assert!(delayed.start(pending), "pending must request continuation");
    assert_eq!(
        delayed.status(),
        (S_OK, AsyncStatus::Started),
        "pending must leave the operation started"
    );

    let mut immediate = AsyncInfo::<bool>::new();
    let completed: fn(bool) -> (HResult, Option<bool>) = |called_async| {
        assert!(
            !called_async,
            "start must invoke the initial callback synchronously"
        );
        (S_OK, Some(true))
    };
    assert!(
        !immediate.start(completed),
        "success must not request continuation"
    );
    assert_eq!(
        immediate.get_result(),
        Ok(Some(&true)),
        "immediate success must publish the result"
    );
}

#[test]
fn start_with_immediate_failure_completes_with_error() {
    let mut op = AsyncInfo::<()>::new();
    assert!(
        !op.start(|called_async| {
            assert!(
                !called_async,
                "start must invoke the initial callback synchronously"
            );
            (E_NOTIMPL, None)
        }),
        "failure must not request continuation"
    );
    assert_eq!(
        op.status(),
        (S_OK, AsyncStatus::Error),
        "failure must yield Error status"
    );
    assert_eq!(
        op.get_result(),
        Err(E_NOTIMPL),
        "get_result must surface the failure HRESULT"
    );
}

#[test]
fn start_pending_then_finish_with_success_completes_operation() {
    let mut op = AsyncInfo::<u32>::new();
    assert!(op.start(|_| (STATUS_PENDING, None)));
    op.finish(|| (S_OK, Some(7)));
    assert_eq!(
        op.status(),
        (S_OK, AsyncStatus::Completed),
        "finish must complete the operation"
    );
    assert_eq!(
        op.get_result(),
        Ok(Some(&7)),
        "finish must publish the result"
    );
}

#[test]
fn error_completion_sets_error_status_and_notifies_installed_handler() {
    let seen = Rc::new(RefCell::new(Vec::new()));
    let observed = seen.clone();
    let mut op = AsyncInfo::<u32>::new();
    assert_eq!(
        op.put_completed(Some(Box::new(move |status, _| {
            observed.borrow_mut().push(status);
        }))),
        S_OK
    );
    op.complete(E_NOTIMPL, None);
    assert_eq!(
        op.status(),
        (S_OK, AsyncStatus::Error),
        "error HRESULT must yield Error status"
    );
    assert_eq!(
        op.error_code(),
        (S_OK, E_NOTIMPL),
        "error_code must report the HRESULT"
    );
    assert_eq!(
        op.get_result(),
        Err(E_NOTIMPL),
        "get_result must surface the HRESULT"
    );
    assert_eq!(
        op.get_completed(),
        (S_OK, false),
        "invoked handler is consumed"
    );
    assert_eq!(
        *seen.borrow(),
        [AsyncStatus::Error],
        "handler must observe Error status"
    );
}

#[test]
fn handler_installed_after_error_completion_runs_immediately() {
    let seen = Rc::new(RefCell::new(Vec::new()));
    let observed = seen.clone();
    let mut op = AsyncInfo::<()>::new();
    op.complete(E_NOTIMPL, None);
    assert_eq!(
        op.put_completed(Some(Box::new(move |status, op| {
            assert_eq!(op.get_result(), Err(E_NOTIMPL));
            observed.borrow_mut().push(status);
        }))),
        S_OK
    );
    assert_eq!(
        *seen.borrow(),
        [AsyncStatus::Error],
        "late handler must run with Error status"
    );
    assert_eq!(
        op.put_completed(None),
        mpf_windows_media_speech::E_ILLEGAL_DELEGATE_ASSIGNMENT,
        "the late handler was the one allowed assignment"
    );
}

#[test]
fn canceled_operation_rejects_result_until_closed() {
    let mut op = AsyncInfo::<()>::new();
    assert_eq!(op.cancel(), S_OK);
    assert_eq!(op.cancel(), S_OK, "cancel is idempotent");
    assert_eq!(op.status(), (S_OK, AsyncStatus::Canceled));
    assert_eq!(op.get_result(), Err(E_ILLEGAL_METHOD_CALL));
    assert_eq!(op.close(), S_OK, "Canceled operations may be closed");
    assert_eq!(
        op.cancel(),
        E_ILLEGAL_METHOD_CALL,
        "closed operations reject cancel"
    );
    assert_eq!(op.put_completed(None), E_ILLEGAL_METHOD_CALL);
    assert_eq!(op.get_completed(), (E_ILLEGAL_METHOD_CALL, false));
}

#[test]
fn completion_after_close_keeps_closed_status_and_hides_result() {
    let mut op = AsyncInfo::<u32>::new();
    assert_eq!(op.cancel(), S_OK);
    assert_eq!(op.close(), S_OK);
    op.complete(E_NOTIMPL, Some(1));
    assert_eq!(
        op.status(),
        (E_ILLEGAL_METHOD_CALL, AsyncStatus::Closed),
        "completion after close must keep Closed"
    );
    assert_eq!(
        op.error_code(),
        (E_ILLEGAL_METHOD_CALL, E_ILLEGAL_METHOD_CALL),
        "closed operations hide their error code"
    );
    assert_eq!(
        op.get_result(),
        Err(E_ILLEGAL_METHOD_CALL),
        "closed operations hide results"
    );
}
