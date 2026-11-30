//! Public-API tests for `IAsyncAction::GetResults` (`async_action_GetResults` in Wine's
//! `dlls/coremessaging/async.c`, lines 612-624).

use mpf_coremessaging::{
    shutdown_queue_async, AsyncInfo, AsyncStatus, CallbackResult, Completion,
    E_ILLEGAL_METHOD_CALL, E_ILLEGAL_STATE_CHANGE, STATUS_PENDING, S_OK,
};

const E_FAIL: i32 = 0x8000_4005u32 as i32;

fn sync_ok_with_value(_called_async: bool) -> CallbackResult {
    CallbackResult {
        hr: S_OK,
        value: Some(true),
    }
}

fn sync_fail(_called_async: bool) -> CallbackResult {
    CallbackResult {
        hr: E_FAIL,
        value: Some(true),
    }
}

fn pending_then_ok(called_async: bool) -> CallbackResult {
    let hr = if called_async { S_OK } else { STATUS_PENDING };
    CallbackResult { hr, value: None }
}

#[test]
fn action_get_results_fails_until_completed_or_error() {
    let mut op = AsyncInfo::new(pending_then_ok);
    assert_eq!(op.start(), Completion::Pending);
    assert_eq!(op.action_get_results(), E_ILLEGAL_METHOD_CALL);

    assert_eq!(op.complete(true), Completion::Done { invoked: None });
    assert_eq!(op.get_status(), (S_OK, AsyncStatus::Completed));
    assert_eq!(op.action_get_results(), S_OK);
}

#[test]
fn action_get_results_returns_only_the_hresult_for_a_completed_value() {
    let mut op = AsyncInfo::new(sync_ok_with_value);
    assert_eq!(op.start(), Completion::Done { invoked: None });
    assert_eq!(op.get_results(), (S_OK, true));
    assert_eq!(op.action_get_results(), S_OK);
}

#[test]
fn action_get_results_returns_the_failure_hresult() {
    let mut op = AsyncInfo::new(sync_fail);
    assert_eq!(op.start(), Completion::Done { invoked: None });
    assert_eq!(op.get_status(), (S_OK, AsyncStatus::Error));
    assert_eq!(op.action_get_results(), E_FAIL);
}

#[test]
fn action_get_results_fails_after_cancel_or_close() {
    let mut op = AsyncInfo::new(pending_then_ok);
    assert_eq!(op.start(), Completion::Pending);
    assert_eq!(op.cancel(), S_OK);
    assert_eq!(op.get_status(), (S_OK, AsyncStatus::Canceled));
    assert_eq!(op.action_get_results(), E_ILLEGAL_METHOD_CALL);

    let mut op = AsyncInfo::new(sync_ok_with_value);
    op.start();
    assert_eq!(op.close(), S_OK);
    assert_eq!(op.action_get_results(), E_ILLEGAL_METHOD_CALL);
}

#[test]
fn action_get_results_on_shutdown_queue_operation() {
    let mut op = shutdown_queue_async(true).expect("shutdown_queue_async accepts an out pointer");
    assert_eq!(op.close(), E_ILLEGAL_STATE_CHANGE);
    assert_eq!(op.action_get_results(), E_ILLEGAL_METHOD_CALL);

    assert_eq!(op.complete(true), Completion::Done { invoked: None });
    assert_eq!(op.action_get_results(), S_OK);
}
