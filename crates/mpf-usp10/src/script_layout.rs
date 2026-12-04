//! Portable `ScriptLayout` index mapping from Wine's Uniscribe `usp10.c`.

use crate::bidi::{bidi_reorder_l2v_level, bidi_reorder_v2l_level};

/// Invalid input to [`script_layout`]. Wine reports this as `E_INVALIDARG`.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ScriptLayoutError {
    InvalidArgument,
}

/// Maps logical runs to visual order and/or visual runs back to logical order.
///
/// This is the portable behavior of Wine's `ScriptLayout`: at least one output
/// map and the levels array are required, and each supplied slice must contain
/// at least `runs` entries. Only the first `runs` entries of each output are
/// written. Invalid pointer/length combinations map to Wine's `E_INVALIDARG`.
///
/// `visual_to_logical` corresponds to Wine's `vistolog` output, while
/// `logical_to_visual` corresponds to `logtovis`.
pub fn script_layout(
    levels: Option<&[u8]>,
    runs: usize,
    visual_to_logical: Option<&mut [i32]>,
    logical_to_visual: Option<&mut [i32]>,
) -> Result<(), ScriptLayoutError> {
    let Some(levels) = levels else {
        return Err(ScriptLayoutError::InvalidArgument);
    };
    if visual_to_logical.is_none() && logical_to_visual.is_none() {
        return Err(ScriptLayoutError::InvalidArgument);
    }
    if runs > i32::MAX as usize || levels.len() < runs {
        return Err(ScriptLayoutError::InvalidArgument);
    }
    if visual_to_logical
        .as_ref()
        .is_some_and(|output| output.len() < runs)
        || logical_to_visual
            .as_ref()
            .is_some_and(|output| output.len() < runs)
    {
        return Err(ScriptLayoutError::InvalidArgument);
    }

    if let Some(output) = visual_to_logical {
        reorder_map(levels, runs, output, false);
    }
    if let Some(output) = logical_to_visual {
        reorder_map(levels, runs, output, true);
    }

    Ok(())
}

fn reorder_map(levels: &[u8], runs: usize, output: &mut [i32], inverse: bool) {
    for (index, value) in output[..runs].iter_mut().enumerate() {
        *value = index as i32;
    }

    let mut start = 0;
    while start < runs {
        let consumed = if inverse {
            bidi_reorder_l2v_level(
                0,
                &mut output[start..],
                &levels[start..],
                runs - start,
                false,
            )
        } else {
            bidi_reorder_v2l_level(
                0,
                &mut output[start..],
                &levels[start..],
                runs - start,
                false,
            )
        };
        debug_assert!(consumed > 0);
        start += consumed;
    }
}
