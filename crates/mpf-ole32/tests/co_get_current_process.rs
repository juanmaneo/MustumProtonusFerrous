//! `CoGetCurrentProcess` from Wine's `dlls/ole32/tests/compobj.c`, through the public API.

use mpf_ole32::co_get_current_process;

#[test]
fn identifier_is_nonzero_and_stable_on_the_current_thread() {
    let id = co_get_current_process();

    assert_ne!(id, 0);
    assert_eq!(co_get_current_process(), id);
}

#[test]
fn each_thread_gets_a_distinct_identifier() {
    let current_thread_id = co_get_current_process();
    let other_thread_id = std::thread::spawn(|| {
        let id = co_get_current_process();
        assert_ne!(id, 0);
        assert_eq!(co_get_current_process(), id);
        id
    })
    .join()
    .unwrap();

    assert_ne!(current_thread_id, other_thread_id);
}
