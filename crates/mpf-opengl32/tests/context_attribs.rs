//! Source oracle: Wine 11.22 dlls/win32u/opengl.c:3064-3113 (`win32u_context_create`
//! attribute walk and local normalization). Driver-visible results are covered by
//! dlls/opengl32/tests/opengl.c:3364-3655 and need a GL driver, so they are not here.
//! https://raw.githubusercontent.com/wine-mirror/wine/wine-11.22/dlls/win32u/opengl.c

use mpf_opengl32::context_attribs::{
    ContextAttributeError, ContextAttributes, ERROR_INVALID_PROFILE_ARB,
    WGL_CONTEXT_COMPATIBILITY_PROFILE_BIT_ARB, WGL_CONTEXT_CORE_PROFILE_BIT_ARB,
    WGL_CONTEXT_DEBUG_BIT_ARB, WGL_CONTEXT_ES2_PROFILE_BIT_EXT, WGL_CONTEXT_FLAGS_ARB,
    WGL_CONTEXT_FORWARD_COMPATIBLE_BIT_ARB, WGL_CONTEXT_MAJOR_VERSION_ARB,
    WGL_CONTEXT_MINOR_VERSION_ARB, WGL_CONTEXT_OPENGL_NO_ERROR_ARB, WGL_CONTEXT_PROFILE_MASK_ARB,
};

const COMPAT: i32 = WGL_CONTEXT_COMPATIBILITY_PROFILE_BIT_ARB;
const CORE: i32 = WGL_CONTEXT_CORE_PROFILE_BIT_ARB;

fn parsed(words: &[i32]) -> ContextAttributes {
    ContextAttributes::parse(Some(words)).expect("this attribute list should parse")
}

#[test]
fn null_list_uses_wine_defaults() {
    let attributes = ContextAttributes::parse(None).expect("a null list should parse");
    assert_eq!(attributes.version(), (-1, -1), "unset version sentinel");
    assert_eq!(attributes.flags(), 0, "no flags requested");
    assert_eq!(attributes.profile_mask(), COMPAT, "legacy default profile");
    assert_eq!(attributes.no_error(), 0, "no-error is not requested");
}

#[test]
fn zero_terminator_only_list_matches_a_null_list() {
    assert_eq!(
        parsed(&[0]),
        ContextAttributes::parse(None).expect("a null list should parse"),
        "a list that starts with the terminator should match the null list"
    );
}

#[test]
fn empty_slice_is_not_a_null_list() {
    assert_eq!(
        ContextAttributes::parse(Some(&[])),
        Err(ContextAttributeError::MissingTerminator),
        "a non-null empty slice has no key-position terminator"
    );
}

#[test]
fn unterminated_pairs_report_missing_terminator() {
    assert_eq!(
        ContextAttributes::parse(Some(&[
            WGL_CONTEXT_MAJOR_VERSION_ARB,
            4,
            WGL_CONTEXT_MINOR_VERSION_ARB,
            2
        ])),
        Err(ContextAttributeError::MissingTerminator),
        "a complete pair list without a zero key should be rejected"
    );
}

#[test]
fn dangling_key_reports_its_word_index_and_key() {
    assert_eq!(
        ContextAttributes::parse(Some(&[
            WGL_CONTEXT_MAJOR_VERSION_ARB,
            4,
            WGL_CONTEXT_MINOR_VERSION_ARB
        ])),
        Err(ContextAttributeError::MissingValue {
            index: 2,
            key: WGL_CONTEXT_MINOR_VERSION_ARB,
        }),
        "a final key without a value should report its word index"
    );
}

#[test]
fn terminator_needs_no_value() {
    assert_eq!(
        parsed(&[WGL_CONTEXT_MAJOR_VERSION_ARB, 4, 0]).version(),
        (4, -1),
        "a zero key at the end should terminate without a value"
    );
}

#[test]
fn words_after_the_terminator_are_ignored() {
    assert_eq!(
        parsed(&[
            WGL_CONTEXT_MAJOR_VERSION_ARB,
            4,
            0,
            WGL_CONTEXT_MINOR_VERSION_ARB,
            1
        ])
        .version(),
        (4, -1),
        "a minor version after the terminator should not be read"
    );
    assert_eq!(
        parsed(&[0, WGL_CONTEXT_MAJOR_VERSION_ARB]).version(),
        (-1, -1),
        "a dangling key after the terminator should not be read"
    );
}

#[test]
fn unknown_key_with_value_is_ignored() {
    let attributes = parsed(&[0x1234, 7, 0]);
    assert_eq!(
        attributes.version(),
        (-1, -1),
        "unknown key should not set a version"
    );
    assert_eq!(attributes.flags(), 0, "unknown key should not set flags");
    assert_eq!(
        attributes.profile_mask(),
        COMPAT,
        "unknown key should not set a profile"
    );
}

#[test]
fn dangling_unknown_key_is_still_reported() {
    assert_eq!(
        ContextAttributes::parse(Some(&[0x1234])),
        Err(ContextAttributeError::MissingValue {
            index: 0,
            key: 0x1234,
        }),
        "an unknown key still needs a value to keep the pair walk aligned"
    );
}

#[test]
fn legacy_major_version_resets_to_compatibility_default() {
    assert_eq!(
        parsed(&[
            WGL_CONTEXT_MAJOR_VERSION_ARB,
            1,
            WGL_CONTEXT_PROFILE_MASK_ARB,
            CORE,
            0
        ])
        .version(),
        (-1, -1),
        "a 1.x request should be ignored and the version sentinel restored"
    );
    assert_eq!(
        parsed(&[
            WGL_CONTEXT_MAJOR_VERSION_ARB,
            1,
            WGL_CONTEXT_PROFILE_MASK_ARB,
            CORE,
            0
        ])
        .profile_mask(),
        COMPAT,
        "a legacy request should replace an explicit core profile"
    );
}

#[test]
fn three_one_without_forward_compatibility_is_legacy() {
    let attributes = parsed(&[
        WGL_CONTEXT_MAJOR_VERSION_ARB,
        3,
        WGL_CONTEXT_MINOR_VERSION_ARB,
        1,
        0,
    ]);
    assert_eq!(
        attributes.version(),
        (-1, -1),
        "3.1 without forward compatibility is legacy"
    );
    assert_eq!(
        attributes.profile_mask(),
        COMPAT,
        "legacy requests use the compatibility profile"
    );
}

#[test]
fn three_one_with_forward_compatibility_keeps_its_version() {
    let attributes = parsed(&[
        WGL_CONTEXT_MAJOR_VERSION_ARB,
        3,
        WGL_CONTEXT_MINOR_VERSION_ARB,
        1,
        WGL_CONTEXT_FLAGS_ARB,
        WGL_CONTEXT_FORWARD_COMPATIBLE_BIT_ARB,
        0,
    ]);
    assert_eq!(
        attributes.version(),
        (3, 1),
        "forward compatibility keeps 3.1 from being legacy"
    );
    assert_eq!(
        attributes.flags(),
        WGL_CONTEXT_FORWARD_COMPATIBLE_BIT_ARB,
        "the forward-compatible bit should be retained"
    );
    assert_eq!(
        attributes.profile_mask(),
        COMPAT,
        "3.1 without a profile uses compatibility"
    );
}

#[test]
fn legacy_request_drops_forward_bit_and_keeps_debug_bit() {
    let attributes = parsed(&[
        WGL_CONTEXT_MAJOR_VERSION_ARB,
        2,
        WGL_CONTEXT_FLAGS_ARB,
        WGL_CONTEXT_DEBUG_BIT_ARB | WGL_CONTEXT_FORWARD_COMPATIBLE_BIT_ARB,
        0,
    ]);
    assert_eq!(attributes.version(), (-1, -1), "a 2.x request is legacy");
    assert_eq!(
        attributes.flags(),
        WGL_CONTEXT_DEBUG_BIT_ARB,
        "legacy normalization should clear only the forward-compatible bit"
    );
}

#[test]
fn three_two_without_profile_defaults_to_core() {
    let attributes = parsed(&[
        WGL_CONTEXT_MAJOR_VERSION_ARB,
        3,
        WGL_CONTEXT_MINOR_VERSION_ARB,
        2,
        0,
    ]);
    assert_eq!(attributes.version(), (3, 2), "3.2 is not legacy");
    assert_eq!(
        attributes.profile_mask(),
        CORE,
        "3.2 without a profile defaults to core"
    );
}

#[test]
fn three_two_with_explicit_compatibility_keeps_it() {
    assert_eq!(
        parsed(&[
            WGL_CONTEXT_MAJOR_VERSION_ARB,
            3,
            WGL_CONTEXT_MINOR_VERSION_ARB,
            2,
            WGL_CONTEXT_PROFILE_MASK_ARB,
            COMPAT,
            0,
        ])
        .profile_mask(),
        COMPAT,
        "an explicit compatibility profile should not be replaced"
    );
}

#[test]
fn four_zero_without_profile_defaults_to_core() {
    assert_eq!(
        parsed(&[WGL_CONTEXT_MAJOR_VERSION_ARB, 4, 0]).profile_mask(),
        CORE,
        "major versions above three default to core"
    );
}

#[test]
fn unset_major_with_minor_two_defaults_to_core() {
    assert_eq!(
        parsed(&[WGL_CONTEXT_MINOR_VERSION_ARB, 2, 0]).profile_mask(),
        CORE,
        "minor two or higher defaults to core even without a major version"
    );
}

#[test]
fn unset_major_with_small_minor_keeps_minor_and_defaults_to_compatibility() {
    assert_eq!(
        parsed(&[WGL_CONTEXT_MINOR_VERSION_ARB, 1, 0]).version(),
        (-1, 1),
        "only the minor version should be retained when the major is unset"
    );
    assert_eq!(
        parsed(&[WGL_CONTEXT_MINOR_VERSION_ARB, 1, 0]).profile_mask(),
        COMPAT,
        "a minor below two without a profile defaults to compatibility"
    );
}

#[test]
fn both_core_and_compatibility_bits_are_accepted() {
    assert_eq!(
        parsed(&[
            WGL_CONTEXT_MAJOR_VERSION_ARB,
            4,
            WGL_CONTEXT_PROFILE_MASK_ARB,
            CORE | COMPAT,
            0,
        ])
        .profile_mask(),
        CORE | COMPAT,
        "both supported profile bits should pass local validation"
    );
}

#[test]
fn es_profile_is_rejected_with_wine_error() {
    let error = ContextAttributes::parse(Some(&[
        WGL_CONTEXT_PROFILE_MASK_ARB,
        WGL_CONTEXT_ES2_PROFILE_BIT_EXT,
        0,
    ]))
    .expect_err("an ES profile should be rejected locally");
    assert_eq!(
        error,
        ContextAttributeError::InvalidProfile {
            mask: WGL_CONTEXT_ES2_PROFILE_BIT_EXT,
        },
        "the ES bit should be reported with its original mask"
    );
    assert_eq!(
        error.win32_error(),
        Some(ERROR_INVALID_PROFILE_ARB),
        "Wine reports an invalid profile as ERROR_INVALID_PROFILE_ARB"
    );
}

#[test]
fn unknown_profile_bit_is_rejected() {
    assert_eq!(
        ContextAttributes::parse(Some(&[WGL_CONTEXT_PROFILE_MASK_ARB, 0x8, 0])),
        Err(ContextAttributeError::InvalidProfile { mask: 0x8 }),
        "a bit outside core and compatibility should be rejected"
    );
}

#[test]
fn negative_profile_mask_with_unknown_high_bit_is_rejected() {
    assert_eq!(
        ContextAttributes::parse(Some(&[WGL_CONTEXT_PROFILE_MASK_ARB, i32::MIN, 0])),
        Err(ContextAttributeError::InvalidProfile { mask: i32::MIN }),
        "the sign bit is an unknown profile bit and should be preserved in the error"
    );
}

#[test]
fn profile_error_precedes_legacy_replacement() {
    assert_eq!(
        ContextAttributes::parse(Some(&[
            WGL_CONTEXT_MAJOR_VERSION_ARB,
            1,
            WGL_CONTEXT_PROFILE_MASK_ARB,
            WGL_CONTEXT_ES2_PROFILE_BIT_EXT,
            0,
        ])),
        Err(ContextAttributeError::InvalidProfile {
            mask: WGL_CONTEXT_ES2_PROFILE_BIT_EXT,
        }),
        "validation happens before legacy normalization replaces the profile"
    );
}

#[test]
fn bounds_error_precedes_profile_validation() {
    assert_eq!(
        ContextAttributes::parse(Some(&[
            WGL_CONTEXT_PROFILE_MASK_ARB,
            WGL_CONTEXT_ES2_PROFILE_BIT_EXT,
            WGL_CONTEXT_FLAGS_ARB,
        ])),
        Err(ContextAttributeError::MissingValue {
            index: 2,
            key: WGL_CONTEXT_FLAGS_ARB,
        }),
        "a malformed tail should be reported before the profile is judged"
    );
}

#[test]
fn flags_retain_only_debug_and_forward_compatible_bits() {
    assert_eq!(
        parsed(&[
            WGL_CONTEXT_MAJOR_VERSION_ARB,
            4,
            WGL_CONTEXT_FLAGS_ARB,
            0x1234_0007,
            0
        ])
        .flags(),
        WGL_CONTEXT_DEBUG_BIT_ARB | WGL_CONTEXT_FORWARD_COMPATIBLE_BIT_ARB,
        "unknown flag bits should be masked rather than rejected"
    );
}

#[test]
fn duplicate_keys_use_the_last_value() {
    assert_eq!(
        parsed(&[
            WGL_CONTEXT_MAJOR_VERSION_ARB,
            1,
            WGL_CONTEXT_MAJOR_VERSION_ARB,
            4,
            0
        ])
        .version(),
        (4, -1),
        "a later duplicate key should overwrite the earlier version"
    );
}

#[test]
fn no_error_keeps_the_raw_integer() {
    assert_eq!(
        parsed(&[WGL_CONTEXT_OPENGL_NO_ERROR_ARB, 2, 0]).no_error(),
        2,
        "a nonzero no-error value should not be coerced to a boolean"
    );
    assert_eq!(
        parsed(&[WGL_CONTEXT_OPENGL_NO_ERROR_ARB, -5, 0]).no_error(),
        -5,
        "a negative no-error value should be retained as given"
    );
}

#[test]
fn out_of_range_versions_survive_when_not_replaced() {
    let attributes = parsed(&[
        WGL_CONTEXT_MAJOR_VERSION_ARB,
        -2,
        WGL_CONTEXT_MINOR_VERSION_ARB,
        -7,
        0,
    ]);
    assert_eq!(
        attributes.version(),
        (-2, -7),
        "negative versions are not range-checked"
    );
    assert_eq!(
        attributes.profile_mask(),
        COMPAT,
        "negative versions use the legacy default"
    );
}

#[test]
fn very_high_major_version_defaults_to_core() {
    let attributes = parsed(&[WGL_CONTEXT_MAJOR_VERSION_ARB, 1000, 0]);
    assert_eq!(
        attributes.version(),
        (1000, -1),
        "high versions are not range-checked"
    );
    assert_eq!(
        attributes.profile_mask(),
        CORE,
        "high versions default to core"
    );
}
