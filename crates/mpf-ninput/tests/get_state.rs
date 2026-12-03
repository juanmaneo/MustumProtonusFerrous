use mpf_ninput::{
    create_interaction_context, get_state_interaction_context, InteractionContext, E_HANDLE,
    E_POINTER, INTERACTION_STATE_IDLE, INTERACTION_STATE_MAX, S_OK,
};

fn live_context() -> InteractionContext {
    let mut slot = None;
    assert_eq!(create_interaction_context(Some(&mut slot)), S_OK);
    slot.expect("successful context creation should fill its output slot")
}

#[test]
fn get_state_reports_idle_and_replaces_the_output_value() {
    let context = live_context();
    let mut state = INTERACTION_STATE_MAX;

    assert_eq!(
        get_state_interaction_context(Some(&context), Some(&mut state)),
        S_OK
    );
    assert_eq!(state, INTERACTION_STATE_IDLE);
}

#[test]
fn get_state_rejects_a_null_context_before_a_null_output() {
    let mut state = INTERACTION_STATE_MAX;

    assert_eq!(
        get_state_interaction_context(None, Some(&mut state)),
        E_HANDLE
    );
    assert_eq!(state, INTERACTION_STATE_MAX);
    assert_eq!(get_state_interaction_context(None, None), E_HANDLE);
}

#[test]
fn get_state_requires_an_output_for_a_live_context() {
    let context = live_context();

    assert_eq!(
        get_state_interaction_context(Some(&context), None),
        E_POINTER
    );
}
