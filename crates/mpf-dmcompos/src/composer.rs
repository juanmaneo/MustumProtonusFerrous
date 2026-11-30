use crate::{Hresult, E_INVALIDARG, E_POINTER, S_OK};

/// `IDirectMusicComposer::ComposeSegmentFromTemplate` delegates cloning after checking these
/// prerequisites. The plan captures the exact `Clone(template, -1, 0, segment)` call.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ComposePlan {
    pub clone_start_time: i32,
    pub clone_track_group: u32,
}

/// Pure model of the checks in `ComposeSegmentFromTemplate`.
///
/// `style_is_null` / `chord_map_is_null` indicate whether the corresponding template track must be
/// found. Stream/segment `GetTrack` and `Clone` calls themselves are outside the portable model.
pub fn compose_segment_from_template(
    segment_out_present: bool,
    template_present: bool,
    style_is_null: bool,
    template_has_style_track: bool,
    chord_map_is_null: bool,
    template_has_chord_map_track: bool,
) -> Result<ComposePlan, Hresult> {
    if !segment_out_present {
        return Err(E_POINTER);
    }
    if !template_present {
        return Err(E_INVALIDARG);
    }
    if style_is_null && !template_has_style_track {
        return Err(E_INVALIDARG);
    }
    if chord_map_is_null && !template_has_chord_map_track {
        return Err(E_INVALIDARG);
    }
    Ok(ComposePlan {
        clone_start_time: -1,
        clone_track_group: 0,
    })
}

/// The other composer methods are stubs returning `S_OK` in Wine 11.22.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ComposerOperation {
    ComposeSegmentFromShape,
    ComposeTransition,
    AutoTransition,
    ComposeTemplateFromShape,
    ChangeChordMap,
}

pub const fn composer_stub_result(_operation: ComposerOperation) -> Hresult {
    S_OK
}
