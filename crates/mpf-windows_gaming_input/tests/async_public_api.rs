use mpf_windows_gaming_input::async_op::{AsyncOperation, EventHandlers, Status, TokenSource};
use mpf_windows_gaming_input::{
    E_FAIL, E_ILLEGAL_DELEGATE_ASSIGNMENT, E_ILLEGAL_METHOD_CALL, E_ILLEGAL_STATE_CHANGE,
    E_INVALIDARG, S_OK,
};

#[test]
fn string_operation_full_lifecycle() {
    let mut op = AsyncOperation::<String>::new();
    assert_eq!(op.id(), (S_OK, 1));
    assert_eq!(op.status(), (S_OK, Status::Started));
    assert_eq!(op.error_code(), (S_OK, S_OK));
    assert_eq!(op.results(), Err(E_ILLEGAL_METHOD_CALL));
    assert_eq!(op.close(), E_ILLEGAL_STATE_CHANGE);
    assert_eq!(op.put_completed(true), Ok(false));
    assert_eq!(op.completed(), (S_OK, true));
    assert_eq!(op.put_completed(true), Err(E_ILLEGAL_DELEGATE_ASSIGNMENT));
    assert!(op.complete(S_OK, "ok".to_string()));
    assert_eq!(op.completed(), (S_OK, false));
    assert_eq!(op.results(), Ok((S_OK, "ok".to_string())));
    assert_eq!(op.cancel(), S_OK);
    assert_eq!(op.close(), S_OK);
    assert_eq!(op.close(), S_OK);
    assert_eq!(op.cancel(), E_ILLEGAL_METHOD_CALL);
    assert_eq!(op.put_completed(true), Err(E_ILLEGAL_METHOD_CALL));
    assert_eq!(op.id(), (E_ILLEGAL_METHOD_CALL, 1));
    assert_eq!(op.completed(), (E_ILLEGAL_METHOD_CALL, false));
    assert_eq!(
        op.error_code(),
        (E_ILLEGAL_METHOD_CALL, E_ILLEGAL_METHOD_CALL)
    );
    assert_eq!(op.results(), Err(E_ILLEGAL_METHOD_CALL));
}

#[test]
fn string_operation_error_cancel_and_late_handlers() {
    let mut failed = AsyncOperation::<String>::default();
    assert!(!failed.complete(E_FAIL, "bad".to_string()));
    assert_eq!(failed.status(), (S_OK, Status::Error));
    assert_eq!(failed.error_code(), (S_OK, E_FAIL));
    assert_eq!(failed.put_completed(true), Ok(true));
    assert_eq!(
        failed.put_completed(false),
        Err(E_ILLEGAL_DELEGATE_ASSIGNMENT)
    );

    let mut null = AsyncOperation::<String>::new();
    assert_eq!(null.put_completed(false), Ok(false));
    let mut canceled = AsyncOperation::<String>::new();
    assert_eq!(canceled.cancel(), S_OK);
    assert_eq!(canceled.status(), (S_OK, Status::Canceled));
    assert_eq!(canceled.close(), S_OK);

    let mut closed_first = AsyncOperation::<String>::new();
    assert_eq!(closed_first.cancel(), S_OK);
    assert_eq!(closed_first.close(), S_OK);
    assert!(!closed_first.complete(S_OK, String::new()));
    assert_eq!(
        closed_first.status(),
        (E_ILLEGAL_METHOD_CALL, Status::Closed)
    );
}

#[test]
fn event_handlers_with_owned_values() {
    let mut tokens = TokenSource::default();
    let mut handlers = EventHandlers::<String>::new();
    assert_eq!(handlers.append(&mut tokens, None), Err(E_INVALIDARG));
    let first = handlers
        .append(&mut tokens, Some("a".into()))
        .expect("first token");
    let second = handlers
        .append(&mut tokens, Some("b".into()))
        .expect("second token");
    assert_eq!((first, second), (1, 2));
    assert_eq!(handlers.remove(99), S_OK);
    assert_eq!(handlers.snapshot(), ["a", "b"]);
    assert_eq!(handlers.remove(first), S_OK);
    assert_eq!(handlers.snapshot(), ["b"]);
}
