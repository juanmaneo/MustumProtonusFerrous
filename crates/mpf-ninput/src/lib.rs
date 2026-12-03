//! ninput subset for MPF: the handle and property logic of `dlls/ninput` interaction contexts.
//!
//! Reference Wine's `dlls/ninput/main.c` has bodies for 12 of the 31 entries in
//! `ninput.spec`; the other 19 are spec-only stubs with no C body. Seven of the 12
//! hold real state or argument-check logic with no input device, window, or live
//! injection state. They are ported here: the interaction context is a plain value
//! that the caller owns.
//!
//! Ported (table tests against a verbatim Wine C oracle, see the tests):
//! - `CreateInteractionContext` as `create_interaction_context`: the null out-slot
//!   check, and a new context with both properties set to TRUE.
//! - `DestroyInteractionContext` as `destroy_interaction_context`: the null handle
//!   check. The context is owned, so destroying it consumes the value.
//! - `GetPropertyInteractionContext` as `get_property_interaction_context`: the
//!   handle and value checks, the `UI_FEEDBACK` and `FILTER_POINTERS` reads, and
//!   `E_INVALIDARG` for any other property.
//! - `SetPropertyInteractionContext` as `set_property_interaction_context`: the
//!   handle check, the TRUE/FALSE check on `UI_FEEDBACK` and `FILTER_POINTERS`,
//!   and `E_INVALIDARG` for any other property.
//! - `GetInteractionConfigurationInteractionContext` and
//!   `SetInteractionConfigurationInteractionContext` as the matching get/set
//!   functions: the Wine argument checks and per-`INTERACTION_ID` flag storage.
//! - `GetStateInteractionContext` as `get_state_interaction_context`: the Wine
//!   handle/output checks and its constant `IDLE` result. Wine ignores `pointer_info`,
//!   so the Rust API does not include that unused argument.
//!
//! `MEASUREMENT_UNITS` is the one property that the C body does not handle. Both
//! functions keep its Wine result: a get writes 0 and returns `E_NOTIMPL`, and a
//! set returns `E_NOTIMPL` without storing anything. Nothing is implemented for it.
//!
//! Skipped (24 of 31 spec entries):
//! - 19 spec-only entries with no body in `main.c`: nothing to port.
//! - 5 bodies that log `FIXME` and only check a handle or arguments before returning
//!   a constant (or `E_NOTIMPL` for `ProcessInertiaInteractionContext`):
//!   `BufferPointerPacketsInteractionContext`, `RegisterOutputCallbackInteractionContext`,
//!   `ProcessBufferedPacketsInteractionContext`, `ProcessInertiaInteractionContext`,
//!   and the undocumented ordinal 2502 (`NINPUT_2502`).
//!
//! Divergences from the C bodies:
//! - `E_OUTOFMEMORY` is not returned. Rust aborts on allocation failure, and the
//!   `calloc` failure path has no equivalent here.
//! - A `HINTERACTIONCONTEXT` that is destroyed twice, or used after destroy, is a
//!   use-after-free in C. The owned value makes both impossible to write.
//! - Overwriting a live handle in the out-slot leaks the old context in C. Here the
//!   old context is dropped.
//! - The `FIXME`, `WARN` and `TRACE` logging is not modelled.

/// `S_OK`.
pub const S_OK: i32 = 0;
/// `E_NOTIMPL`: the result for `INTERACTION_CONTEXT_PROPERTY_MEASUREMENT_UNITS`.
pub const E_NOTIMPL: i32 = 0x8000_4001u32 as i32;
/// `E_POINTER`: returned for a null out-slot or null value pointer.
pub const E_POINTER: i32 = 0x8000_4003u32 as i32;
/// `E_HANDLE`: returned for a null context handle.
pub const E_HANDLE: i32 = 0x8007_0006u32 as i32;
/// `E_INVALIDARG`: returned for an unknown property, or a value that is not a `BOOL`.
pub const E_INVALIDARG: i32 = 0x8007_0057u32 as i32;

/// `INTERACTION_CONTEXT_PROPERTY_MEASUREMENT_UNITS`: not handled by the C body.
pub const INTERACTION_CONTEXT_PROPERTY_MEASUREMENT_UNITS: u32 = 1;
/// `INTERACTION_CONTEXT_PROPERTY_INTERACTION_UI_FEEDBACK`.
pub const INTERACTION_CONTEXT_PROPERTY_INTERACTION_UI_FEEDBACK: u32 = 2;
/// `INTERACTION_CONTEXT_PROPERTY_FILTER_POINTERS`.
pub const INTERACTION_CONTEXT_PROPERTY_FILTER_POINTERS: u32 = 3;

/// `INTERACTION_ID_NONE`.
pub const INTERACTION_ID_NONE: u32 = 0;
/// `INTERACTION_ID_MANIPULATION`.
pub const INTERACTION_ID_MANIPULATION: u32 = 1;
/// `INTERACTION_ID_TAP`.
pub const INTERACTION_ID_TAP: u32 = 2;
/// `INTERACTION_ID_SECONDARY_TAP`.
pub const INTERACTION_ID_SECONDARY_TAP: u32 = 3;
/// `INTERACTION_ID_HOLD`.
pub const INTERACTION_ID_HOLD: u32 = 4;
/// `INTERACTION_ID_DRAG`.
pub const INTERACTION_ID_DRAG: u32 = 5;
/// `INTERACTION_ID_CROSS_SLIDE`.
pub const INTERACTION_ID_CROSS_SLIDE: u32 = 6;

/// `INTERACTION_CONFIGURATION_FLAG_NONE`.
pub const INTERACTION_CONFIGURATION_FLAG_NONE: u32 = 0;
/// `INTERACTION_CONFIGURATION_FLAG_MANIPULATION`.
pub const INTERACTION_CONFIGURATION_FLAG_MANIPULATION: u32 = 0x0000_0001;
/// `INTERACTION_CONFIGURATION_FLAG_MANIPULATION_TRANSLATION_X`.
pub const INTERACTION_CONFIGURATION_FLAG_MANIPULATION_TRANSLATION_X: u32 = 0x0000_0002;
/// `INTERACTION_CONFIGURATION_FLAG_MANIPULATION_TRANSLATION_Y`.
pub const INTERACTION_CONFIGURATION_FLAG_MANIPULATION_TRANSLATION_Y: u32 = 0x0000_0004;
/// `INTERACTION_CONFIGURATION_FLAG_MANIPULATION_SCALING`.
pub const INTERACTION_CONFIGURATION_FLAG_MANIPULATION_SCALING: u32 = 0x0000_0010;
/// `INTERACTION_CONFIGURATION_FLAG_MANIPULATION_TRANSLATION_INERTIA`.
pub const INTERACTION_CONFIGURATION_FLAG_MANIPULATION_TRANSLATION_INERTIA: u32 = 0x0000_0020;
/// `INTERACTION_CONFIGURATION_FLAG_MANIPULATION_SCALING_INERTIA`.
pub const INTERACTION_CONFIGURATION_FLAG_MANIPULATION_SCALING_INERTIA: u32 = 0x0000_0080;
/// `INTERACTION_CONFIGURATION_FLAG_TAP`.
pub const INTERACTION_CONFIGURATION_FLAG_TAP: u32 = 0x0000_0001;
/// `INTERACTION_CONFIGURATION_FLAG_MAX`.
pub const INTERACTION_CONFIGURATION_FLAG_MAX: u32 = 0xFFFF_FFFF;

/// `INTERACTION_STATE_IDLE`.
///
/// Wine's `GetStateInteractionContext` implementation always reports this state.
pub const INTERACTION_STATE_IDLE: u32 = 0;
/// `INTERACTION_STATE_IN_INTERACTION`.
pub const INTERACTION_STATE_IN_INTERACTION: u32 = 1;
/// `INTERACTION_STATE_POSSIBLE_DOUBLE_TAP`.
pub const INTERACTION_STATE_POSSIBLE_DOUBLE_TAP: u32 = 2;
/// `INTERACTION_STATE_MAX`.
pub const INTERACTION_STATE_MAX: u32 = 0xFFFF_FFFF;

const FALSE: u32 = 0;
const TRUE: u32 = 1;
const CONFIGURATION_COUNT: usize = INTERACTION_ID_CROSS_SLIDE as usize;

/// An interaction context: the state behind a `HINTERACTIONCONTEXT`.
///
/// The value is owned and not `Clone`, so each context has one owner. Dropping it
/// is `DestroyInteractionContext`.
#[derive(Debug)]
pub struct InteractionContext {
    filter_pointers: bool,
    ui_feedback: bool,
    config_flags: [u32; CONFIGURATION_COUNT],
}

/// `INTERACTION_CONTEXT_CONFIGURATION`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InteractionContextConfiguration {
    /// The `INTERACTION_ID` to get or set.
    pub interaction_id: u32,
    /// The `INTERACTION_CONFIGURATION_FLAGS` value for `interaction_id`.
    pub enable: u32,
}

impl InteractionContext {
    /// The state `CreateInteractionContext` gives a new context.
    fn new() -> Self {
        Self {
            filter_pointers: true,
            ui_feedback: true,
            config_flags: [INTERACTION_CONFIGURATION_FLAG_NONE; CONFIGURATION_COUNT],
        }
    }
}

/// `CreateInteractionContext`: stores a new context in `out` and returns `S_OK`.
///
/// A `None` out-slot returns `E_POINTER`. A context that was already in the slot is
/// dropped when it is overwritten.
pub fn create_interaction_context(out: Option<&mut Option<InteractionContext>>) -> i32 {
    let Some(out) = out else {
        return E_POINTER;
    };
    *out = Some(InteractionContext::new());
    S_OK
}

/// `DestroyInteractionContext`: releases `handle`. `None` returns `E_HANDLE`.
pub fn destroy_interaction_context(handle: Option<InteractionContext>) -> i32 {
    match handle {
        Some(_context) => S_OK,
        None => E_HANDLE,
    }
}

/// `GetStateInteractionContext`: writes the interaction state and returns the status.
///
/// Wine checks the handle before the output pointer and always writes
/// [`INTERACTION_STATE_IDLE`]. Its `pointer_info` parameter is ignored, so it is omitted
/// from this safe API. A missing output returns `E_POINTER` without writing anything.
pub fn get_state_interaction_context(
    handle: Option<&InteractionContext>,
    state: Option<&mut u32>,
) -> i32 {
    if handle.is_none() {
        return E_HANDLE;
    }
    let Some(state) = state else {
        return E_POINTER;
    };
    *state = INTERACTION_STATE_IDLE;
    S_OK
}

/// `GetPropertyInteractionContext`: writes the property into `value` and returns the status.
///
/// The handle is checked before the value pointer, and the value pointer before the
/// property. A `None` value is `E_POINTER` for any property. Only an unknown property
/// (`E_INVALIDARG`) leaves `value` untouched.
pub fn get_property_interaction_context(
    handle: Option<&InteractionContext>,
    property: u32,
    value: Option<&mut u32>,
) -> i32 {
    let Some(context) = handle else {
        return E_HANDLE;
    };
    let Some(value) = value else {
        return E_POINTER;
    };
    match property {
        INTERACTION_CONTEXT_PROPERTY_MEASUREMENT_UNITS => {
            *value = 0;
            E_NOTIMPL
        }
        INTERACTION_CONTEXT_PROPERTY_INTERACTION_UI_FEEDBACK => {
            *value = u32::from(context.ui_feedback);
            S_OK
        }
        INTERACTION_CONTEXT_PROPERTY_FILTER_POINTERS => {
            *value = u32::from(context.filter_pointers);
            S_OK
        }
        _ => E_INVALIDARG,
    }
}

/// `SetPropertyInteractionContext`: stores `value` for `property` and returns the status.
///
/// `UI_FEEDBACK` and `FILTER_POINTERS` accept only `FALSE` (0) and `TRUE` (1). Any other
/// word is `E_INVALIDARG`, and nothing is stored. `MEASUREMENT_UNITS` returns
/// `E_NOTIMPL` and stores nothing.
pub fn set_property_interaction_context(
    handle: Option<&mut InteractionContext>,
    property: u32,
    value: u32,
) -> i32 {
    let Some(context) = handle else {
        return E_HANDLE;
    };
    match property {
        INTERACTION_CONTEXT_PROPERTY_MEASUREMENT_UNITS => E_NOTIMPL,
        INTERACTION_CONTEXT_PROPERTY_INTERACTION_UI_FEEDBACK => match bool_from_word(value) {
            Some(flag) => {
                context.ui_feedback = flag;
                S_OK
            }
            None => E_INVALIDARG,
        },
        INTERACTION_CONTEXT_PROPERTY_FILTER_POINTERS => match bool_from_word(value) {
            Some(flag) => {
                context.filter_pointers = flag;
                S_OK
            }
            None => E_INVALIDARG,
        },
        _ => E_INVALIDARG,
    }
}

/// `SetInteractionConfigurationInteractionContext`: stores flags by interaction id.
///
/// `count` controls how many entries from `configuration` are used. A shorter Rust
/// slice is treated like an invalid argument because there is no safe equivalent of
/// reading past the end of a C array.
pub fn set_interaction_configuration_interaction_context(
    handle: Option<&mut InteractionContext>,
    count: u32,
    configuration: Option<&[InteractionContextConfiguration]>,
) -> i32 {
    let Some(context) = handle else {
        return E_HANDLE;
    };
    if count == 0 {
        return E_INVALIDARG;
    }
    let Some(configuration) = configuration else {
        return E_POINTER;
    };
    let Some(configuration) = configuration.get(..count as usize) else {
        return E_INVALIDARG;
    };

    if configuration
        .iter()
        .any(|entry| !is_valid_interaction_id(entry.interaction_id))
    {
        return E_INVALIDARG;
    }

    for entry in configuration {
        context.config_flags[config_index(entry.interaction_id)] = entry.enable;
    }

    S_OK
}

/// `GetInteractionConfigurationInteractionContext`: reads flags by interaction id.
///
/// `count` controls how many entries from `configuration` are validated and filled.
/// A zero count succeeds before checking the output pointer, matching Wine.
pub fn get_interaction_configuration_interaction_context(
    handle: Option<&InteractionContext>,
    count: u32,
    configuration: Option<&mut [InteractionContextConfiguration]>,
) -> i32 {
    let Some(context) = handle else {
        return E_HANDLE;
    };
    if count == 0 {
        return S_OK;
    }
    let Some(configuration) = configuration else {
        return E_POINTER;
    };
    let Some(configuration) = configuration.get_mut(..count as usize) else {
        return E_INVALIDARG;
    };

    if configuration
        .iter()
        .any(|entry| !is_valid_interaction_id(entry.interaction_id))
    {
        return E_INVALIDARG;
    }

    for entry in configuration {
        entry.enable = context.config_flags[config_index(entry.interaction_id)];
    }

    S_OK
}

/// The `BOOL` value of a word: `FALSE` and `TRUE` only. The whole word is compared.
fn bool_from_word(value: u32) -> Option<bool> {
    match value {
        FALSE => Some(false),
        TRUE => Some(true),
        _ => None,
    }
}

fn is_valid_interaction_id(interaction_id: u32) -> bool {
    (INTERACTION_ID_MANIPULATION..=INTERACTION_ID_CROSS_SLIDE).contains(&interaction_id)
}

fn config_index(interaction_id: u32) -> usize {
    (interaction_id - 1) as usize
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The value the oracle harness starts its output slot with.
    const SENTINEL: u32 = 0xA5A5_A5A5;

    /// `(ui_feedback, filter_pointers)` read back through `get_property_interaction_context`.
    type State = Option<(u32, u32)>;

    /// `(id, out-slot present, status, state of the created context)`.
    type CreateCase = (&'static str, bool, i32, State);
    /// `(id, handle live, status)`.
    type DestroyCase = (&'static str, bool, i32);
    /// `(id, handle live, property, value pointer present, status, out, state)`.
    type GetCase = (&'static str, bool, u32, bool, i32, u32, State);
    /// `(id, handle live, property, value, status, state)`.
    type SetCase = (&'static str, bool, u32, u32, i32, State);

    fn config(interaction_id: u32, enable: u32) -> InteractionContextConfiguration {
        InteractionContextConfiguration {
            interaction_id,
            enable,
        }
    }

    fn live_context() -> Option<InteractionContext> {
        let mut slot = None;
        assert_eq!(create_interaction_context(Some(&mut slot)), S_OK);
        slot
    }

    fn read_state(context: Option<&InteractionContext>) -> State {
        let context = context?;
        let (mut ui, mut filter) = (SENTINEL, SENTINEL);
        assert_eq!(
            get_property_interaction_context(
                Some(context),
                INTERACTION_CONTEXT_PROPERTY_INTERACTION_UI_FEEDBACK,
                Some(&mut ui),
            ),
            S_OK
        );
        assert_eq!(
            get_property_interaction_context(
                Some(context),
                INTERACTION_CONTEXT_PROPERTY_FILTER_POINTERS,
                Some(&mut filter),
            ),
            S_OK
        );
        Some((ui, filter))
    }

    #[test]
    fn create_matches_wine_oracle() {
        // Rows C01 and C02 of target/canon/ninput/out.txt.
        let cases: [CreateCase; 2] = [
            ("C01", false, E_POINTER, None),
            ("C02", true, S_OK, Some((1, 1))),
        ];
        for (id, has_slot, expected, state) in cases {
            let mut slot = None;
            let hr = create_interaction_context(if has_slot { Some(&mut slot) } else { None });
            assert_eq!(hr, expected, "{id}");
            assert_eq!(read_state(slot.as_ref()), state, "{id}");
        }
    }

    #[test]
    fn create_overwrites_a_slot_that_holds_a_context() {
        // Rust-only: the C body overwrites the slot too. The old context is dropped here.
        let mut slot = live_context();
        assert_eq!(
            set_property_interaction_context(
                slot.as_mut(),
                INTERACTION_CONTEXT_PROPERTY_FILTER_POINTERS,
                FALSE,
            ),
            S_OK
        );
        assert_eq!(read_state(slot.as_ref()), Some((1, 0)));
        assert_eq!(create_interaction_context(Some(&mut slot)), S_OK);
        assert_eq!(read_state(slot.as_ref()), Some((1, 1)));
    }

    #[test]
    fn destroy_matches_wine_oracle() {
        // Rows D01 and D02 of target/canon/ninput/out.txt.
        let cases: [DestroyCase; 2] = [("D01", false, E_HANDLE), ("D02", true, S_OK)];
        for (id, live, expected) in cases {
            let handle = if live { live_context() } else { None };
            assert_eq!(destroy_interaction_context(handle), expected, "{id}");
        }
    }

    #[test]
    fn get_property_matches_wine_oracle() {
        // Rows G01 to G15 of target/canon/ninput/out.txt. The state is read after the call.
        let cases: [GetCase; 15] = [
            ("G01", false, 2, true, E_HANDLE, SENTINEL, None),
            ("G02", false, 2, false, E_HANDLE, SENTINEL, None),
            ("G03", true, 2, false, E_POINTER, SENTINEL, Some((1, 1))),
            ("G04", true, 1, true, E_NOTIMPL, 0, Some((1, 1))),
            ("G05", true, 2, true, S_OK, 1, Some((1, 1))),
            ("G06", true, 3, true, S_OK, 1, Some((1, 1))),
            ("G07", true, 0, true, E_INVALIDARG, SENTINEL, Some((1, 1))),
            ("G08", true, 4, true, E_INVALIDARG, SENTINEL, Some((1, 1))),
            (
                "G09",
                true,
                0xFFFF_FFFF,
                true,
                E_INVALIDARG,
                SENTINEL,
                Some((1, 1)),
            ),
            ("G10", false, 1, true, E_HANDLE, SENTINEL, None),
            ("G11", false, 0, false, E_HANDLE, SENTINEL, None),
            ("G12", true, 0, false, E_POINTER, SENTINEL, Some((1, 1))),
            ("G13", true, 1, false, E_POINTER, SENTINEL, Some((1, 1))),
            ("G14", true, 5, true, E_INVALIDARG, SENTINEL, Some((1, 1))),
            ("G15", true, 2, false, E_POINTER, SENTINEL, Some((1, 1))),
        ];
        for (id, live, property, has_value, expected, expected_out, state) in cases {
            let context = if live { live_context() } else { None };
            let mut out = SENTINEL;
            let value = if has_value { Some(&mut out) } else { None };
            let hr = get_property_interaction_context(context.as_ref(), property, value);
            assert_eq!(hr, expected, "{id}");
            assert_eq!(out, expected_out, "{id}");
            assert_eq!(read_state(context.as_ref()), state, "{id}");
        }
    }

    #[test]
    fn set_property_matches_wine_oracle() {
        // Rows S01 to S17 of target/canon/ninput/out.txt. The state is read after the call.
        let cases: [SetCase; 17] = [
            ("S01", false, 2, 1, E_HANDLE, None),
            ("S02", true, 2, 0, S_OK, Some((0, 1))),
            ("S03", true, 2, 1, S_OK, Some((1, 1))),
            ("S04", true, 2, 2, E_INVALIDARG, Some((1, 1))),
            ("S05", true, 2, 4_294_967_295, E_INVALIDARG, Some((1, 1))),
            ("S06", true, 3, 0, S_OK, Some((1, 0))),
            ("S07", true, 3, 1, S_OK, Some((1, 1))),
            ("S08", true, 3, 2, E_INVALIDARG, Some((1, 1))),
            ("S09", true, 1, 0, E_NOTIMPL, Some((1, 1))),
            ("S10", true, 1, 1, E_NOTIMPL, Some((1, 1))),
            ("S11", true, 0, 1, E_INVALIDARG, Some((1, 1))),
            ("S12", true, 4, 0, E_INVALIDARG, Some((1, 1))),
            ("S13", true, 0xFFFF_FFFF, 1, E_INVALIDARG, Some((1, 1))),
            ("S14", false, 0, 0, E_HANDLE, None),
            ("S15", true, 3, 42, E_INVALIDARG, Some((1, 1))),
            ("S16", true, 2, 2_147_483_648, E_INVALIDARG, Some((1, 1))),
            ("S17", false, 1, 1, E_HANDLE, None),
        ];
        for (id, live, property, value, expected, state) in cases {
            let mut context = if live { live_context() } else { None };
            let hr = set_property_interaction_context(context.as_mut(), property, value);
            assert_eq!(hr, expected, "{id}");
            assert_eq!(read_state(context.as_ref()), state, "{id}");
        }
    }

    #[test]
    fn set_property_compares_the_whole_word() {
        // Rust-only: a BOOL is compared as a full u32, so a set low byte is not TRUE.
        for value in [0x100, 0x0100_0001, 0x8000_0001] {
            let mut context = live_context();
            assert_eq!(
                set_property_interaction_context(
                    context.as_mut(),
                    INTERACTION_CONTEXT_PROPERTY_INTERACTION_UI_FEEDBACK,
                    value,
                ),
                E_INVALIDARG
            );
            assert_eq!(read_state(context.as_ref()), Some((1, 1)));
        }
    }

    #[test]
    fn interaction_configuration_matches_wine_tests() {
        // Mirrors target/wine/dlls/ninput/tests/ninput.c:test_configuration().
        let mut context = live_context();
        let mut output = [config(INTERACTION_ID_MANIPULATION, SENTINEL)];

        assert_eq!(
            get_interaction_configuration_interaction_context(None, 1, Some(&mut output)),
            E_HANDLE
        );
        assert_eq!(
            get_interaction_configuration_interaction_context(
                context.as_ref(),
                0,
                Some(&mut output)
            ),
            S_OK
        );
        assert_eq!(
            get_interaction_configuration_interaction_context(context.as_ref(), 1, None),
            E_POINTER
        );

        output[0] = config(INTERACTION_ID_NONE, SENTINEL);
        assert_eq!(
            get_interaction_configuration_interaction_context(
                context.as_ref(),
                1,
                Some(&mut output)
            ),
            E_INVALIDARG
        );
        output[0] = config(INTERACTION_ID_CROSS_SLIDE + 1, SENTINEL);
        assert_eq!(
            get_interaction_configuration_interaction_context(
                context.as_ref(),
                1,
                Some(&mut output)
            ),
            E_INVALIDARG
        );

        for id in INTERACTION_ID_MANIPULATION..=INTERACTION_ID_CROSS_SLIDE {
            output[0] = config(id, SENTINEL);
            assert_eq!(
                get_interaction_configuration_interaction_context(
                    context.as_ref(),
                    1,
                    Some(&mut output)
                ),
                S_OK,
                "id {id}"
            );
            assert_eq!(
                output[0],
                config(id, INTERACTION_CONFIGURATION_FLAG_NONE),
                "id {id}"
            );
        }

        assert_eq!(
            set_interaction_configuration_interaction_context(None, 0, None),
            E_HANDLE
        );
        assert_eq!(
            set_interaction_configuration_interaction_context(context.as_mut(), 0, None),
            E_INVALIDARG
        );
        assert_eq!(
            set_interaction_configuration_interaction_context(context.as_mut(), 1, None),
            E_POINTER
        );

        let mut input = [config(
            INTERACTION_ID_NONE,
            INTERACTION_CONFIGURATION_FLAG_NONE,
        )];
        assert_eq!(
            set_interaction_configuration_interaction_context(context.as_mut(), 1, Some(&input)),
            E_INVALIDARG
        );
        input[0] = config(
            INTERACTION_ID_CROSS_SLIDE + 1,
            INTERACTION_CONFIGURATION_FLAG_NONE,
        );
        assert_eq!(
            set_interaction_configuration_interaction_context(context.as_mut(), 1, Some(&input)),
            E_INVALIDARG
        );

        input[0] = config(
            INTERACTION_ID_MANIPULATION,
            INTERACTION_CONFIGURATION_FLAG_MAX,
        );
        assert_eq!(
            set_interaction_configuration_interaction_context(context.as_mut(), 1, Some(&input)),
            S_OK
        );
        output[0] = config(INTERACTION_ID_MANIPULATION, SENTINEL);
        assert_eq!(
            get_interaction_configuration_interaction_context(
                context.as_ref(),
                1,
                Some(&mut output)
            ),
            S_OK
        );
        assert_eq!(output[0].enable, INTERACTION_CONFIGURATION_FLAG_MAX);

        let test_config = [
            config(
                INTERACTION_ID_MANIPULATION,
                INTERACTION_CONFIGURATION_FLAG_MANIPULATION
                    | INTERACTION_CONFIGURATION_FLAG_MANIPULATION_TRANSLATION_X
                    | INTERACTION_CONFIGURATION_FLAG_MANIPULATION_TRANSLATION_Y
                    | INTERACTION_CONFIGURATION_FLAG_MANIPULATION_SCALING
                    | INTERACTION_CONFIGURATION_FLAG_MANIPULATION_TRANSLATION_INERTIA
                    | INTERACTION_CONFIGURATION_FLAG_MANIPULATION_SCALING_INERTIA,
            ),
            config(INTERACTION_ID_TAP, INTERACTION_CONFIGURATION_FLAG_TAP),
        ];
        assert_eq!(
            set_interaction_configuration_interaction_context(
                context.as_mut(),
                test_config.len() as u32,
                Some(&test_config),
            ),
            S_OK
        );

        output[0] = config(INTERACTION_ID_MANIPULATION, SENTINEL);
        assert_eq!(
            get_interaction_configuration_interaction_context(
                context.as_ref(),
                1,
                Some(&mut output)
            ),
            S_OK
        );
        assert_eq!(output[0], test_config[0]);

        let mut output_pair = [
            config(INTERACTION_ID_TAP, SENTINEL),
            config(INTERACTION_ID_MANIPULATION, SENTINEL),
        ];
        assert_eq!(
            get_interaction_configuration_interaction_context(
                context.as_ref(),
                output_pair.len() as u32,
                Some(&mut output_pair),
            ),
            S_OK
        );
        assert_eq!(output_pair, [test_config[1], test_config[0]]);

        output[0] = config(INTERACTION_ID_DRAG, SENTINEL);
        assert_eq!(
            get_interaction_configuration_interaction_context(
                context.as_ref(),
                1,
                Some(&mut output)
            ),
            S_OK
        );
        assert_eq!(
            output[0],
            config(INTERACTION_ID_DRAG, INTERACTION_CONFIGURATION_FLAG_NONE)
        );
    }

    #[test]
    fn interaction_configuration_validation_order_matches_wine() {
        let mut context = live_context();
        let mut output = [config(INTERACTION_ID_MANIPULATION, SENTINEL)];

        assert_eq!(
            get_interaction_configuration_interaction_context(context.as_ref(), 0, None),
            S_OK
        );
        assert_eq!(
            set_interaction_configuration_interaction_context(
                context.as_mut(),
                2,
                Some(&[
                    config(INTERACTION_ID_TAP, INTERACTION_CONFIGURATION_FLAG_TAP),
                    config(INTERACTION_ID_NONE, INTERACTION_CONFIGURATION_FLAG_MAX),
                ]),
            ),
            E_INVALIDARG
        );

        output[0] = config(INTERACTION_ID_TAP, SENTINEL);
        assert_eq!(
            get_interaction_configuration_interaction_context(
                context.as_ref(),
                1,
                Some(&mut output)
            ),
            S_OK
        );
        assert_eq!(
            output[0],
            config(INTERACTION_ID_TAP, INTERACTION_CONFIGURATION_FLAG_NONE)
        );
    }

    #[test]
    fn get_reads_back_what_set_stored() {
        // Rust-only round trip: each setting is read back as the last value stored.
        let mut context = live_context();
        let setting = [
            (INTERACTION_CONTEXT_PROPERTY_FILTER_POINTERS, FALSE),
            (INTERACTION_CONTEXT_PROPERTY_INTERACTION_UI_FEEDBACK, FALSE),
            (INTERACTION_CONTEXT_PROPERTY_FILTER_POINTERS, TRUE),
        ];
        for (property, value) in setting {
            assert_eq!(
                set_property_interaction_context(context.as_mut(), property, value),
                S_OK
            );
        }
        assert_eq!(read_state(context.as_ref()), Some((0, 1)));
    }

    #[test]
    fn handle_is_checked_before_value_and_property() {
        // Rust-only: a null handle wins over a null value and an unknown property.
        let mut out = SENTINEL;
        assert_eq!(
            get_property_interaction_context(None, 99, Some(&mut out)),
            E_HANDLE
        );
        assert_eq!(out, SENTINEL);
        assert_eq!(get_property_interaction_context(None, 99, None), E_HANDLE);
        assert_eq!(set_property_interaction_context(None, 99, 7), E_HANDLE);
    }

    #[test]
    fn bool_from_word_accepts_only_false_and_true() {
        assert_eq!(bool_from_word(FALSE), Some(false));
        assert_eq!(bool_from_word(TRUE), Some(true));
        assert_eq!(bool_from_word(2), None);
        assert_eq!(bool_from_word(u32::MAX), None);
    }

    #[test]
    fn status_codes_match_winerror() {
        assert_eq!(E_NOTIMPL as u32, 0x8000_4001);
        assert_eq!(E_POINTER as u32, 0x8000_4003);
        assert_eq!(E_HANDLE as u32, 0x8007_0006);
        assert_eq!(E_INVALIDARG as u32, 0x8007_0057);
    }
}
