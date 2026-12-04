//! Conformance cases copied from Wine 11.22's `test_ScriptLayout`.

use super::{script_layout, ScriptLayoutError};

const LEVELS: [[u8; 10]; 15] = [
    [0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
    [1, 1, 1, 1, 1, 1, 1, 1, 1, 1],
    [2, 2, 2, 2, 2, 2, 2, 2, 2, 2],
    [3, 3, 3, 3, 3, 3, 3, 3, 3, 3],
    [0, 0, 0, 0, 0, 1, 1, 1, 1, 1],
    [1, 1, 1, 2, 2, 2, 1, 1, 1, 1],
    [2, 2, 2, 1, 1, 1, 2, 2, 2, 2],
    [0, 0, 1, 1, 2, 2, 1, 1, 0, 0],
    [1, 1, 2, 2, 3, 3, 2, 2, 1, 1],
    [0, 0, 1, 1, 2, 2, 1, 1, 0, 1],
    [1, 0, 1, 2, 2, 1, 2, 1, 0, 1],
    [1, 2, 0, 0, 0, 0, 0, 0, 0, 0],
    [2, 2, 2, 0, 0, 0, 0, 0, 0, 0],
    [2, 2, 2, 4, 4, 4, 1, 1, 0, 0],
    [1, 2, 3, 0, 3, 2, 1, 0, 0, 0],
];

const EXPECTED_VISUAL_TO_LOGICAL: [[i32; 10]; 15] = [
    [0, 1, 2, 3, 4, 5, 6, 7, 8, 9],
    [9, 8, 7, 6, 5, 4, 3, 2, 1, 0],
    [0, 1, 2, 3, 4, 5, 6, 7, 8, 9],
    [9, 8, 7, 6, 5, 4, 3, 2, 1, 0],
    [0, 1, 2, 3, 4, 9, 8, 7, 6, 5],
    [9, 8, 7, 6, 3, 4, 5, 2, 1, 0],
    [6, 7, 8, 9, 5, 4, 3, 0, 1, 2],
    [0, 1, 7, 6, 4, 5, 3, 2, 8, 9],
    [9, 8, 2, 3, 5, 4, 6, 7, 1, 0],
    [0, 1, 7, 6, 4, 5, 3, 2, 8, 9],
    [0, 1, 7, 6, 5, 3, 4, 2, 8, 9],
    [1, 0, 2, 3, 4, 5, 6, 7, 8, 9],
    [0, 1, 2, 3, 4, 5, 6, 7, 8, 9],
    [7, 6, 0, 1, 2, 3, 4, 5, 8, 9],
    [1, 2, 0, 3, 6, 4, 5, 7, 8, 9],
];

const EXPECTED_LOGICAL_TO_VISUAL: [[i32; 10]; 15] = [
    [0, 1, 2, 3, 4, 5, 6, 7, 8, 9],
    [9, 8, 7, 6, 5, 4, 3, 2, 1, 0],
    [0, 1, 2, 3, 4, 5, 6, 7, 8, 9],
    [9, 8, 7, 6, 5, 4, 3, 2, 1, 0],
    [0, 1, 2, 3, 4, 9, 8, 7, 6, 5],
    [9, 8, 7, 4, 5, 6, 3, 2, 1, 0],
    [7, 8, 9, 6, 5, 4, 0, 1, 2, 3],
    [0, 1, 7, 6, 4, 5, 3, 2, 8, 9],
    [9, 8, 2, 3, 5, 4, 6, 7, 1, 0],
    [0, 1, 7, 6, 4, 5, 3, 2, 8, 9],
    [0, 1, 7, 5, 6, 4, 3, 2, 8, 9],
    [1, 0, 2, 3, 4, 5, 6, 7, 8, 9],
    [0, 1, 2, 3, 4, 5, 6, 7, 8, 9],
    [2, 3, 4, 5, 6, 7, 1, 0, 8, 9],
    [2, 0, 1, 3, 5, 6, 4, 7, 8, 9],
];

#[test]
fn wine_script_layout_conformance_vectors() {
    for case in 0..LEVELS.len() {
        let mut visual_to_logical = [-1; 10];
        let mut logical_to_visual = [-1; 10];
        script_layout(
            Some(&LEVELS[case]),
            LEVELS[case].len(),
            Some(&mut visual_to_logical),
            Some(&mut logical_to_visual),
        )
        .unwrap();

        assert_eq!(
            visual_to_logical, EXPECTED_VISUAL_TO_LOGICAL[case],
            "case {case}"
        );
        assert_eq!(
            logical_to_visual, EXPECTED_LOGICAL_TO_VISUAL[case],
            "case {case}"
        );
    }
}

#[test]
fn script_layout_matches_wine_argument_validation() {
    let mut output = [0; 2];

    assert_eq!(
        script_layout(None, 2, Some(&mut output), None),
        Err(ScriptLayoutError::InvalidArgument),
    );
    assert_eq!(
        script_layout(Some(&[0, 1]), 2, None, None),
        Err(ScriptLayoutError::InvalidArgument),
    );
    assert_eq!(
        script_layout(Some(&[0]), 2, Some(&mut output), None),
        Err(ScriptLayoutError::InvalidArgument),
    );
    assert_eq!(
        script_layout(Some(&[0, 1]), 2, Some(&mut output[..1]), None),
        Err(ScriptLayoutError::InvalidArgument),
    );
}

#[test]
fn script_layout_can_return_one_map_and_preserves_output_tails() {
    let levels = [0, 1, 1, 0];
    let mut visual_to_logical = [-1; 6];

    script_layout(
        Some(&levels),
        levels.len(),
        Some(&mut visual_to_logical),
        None,
    )
    .unwrap();

    assert_eq!(visual_to_logical, [0, 2, 1, 3, -1, -1]);
}
