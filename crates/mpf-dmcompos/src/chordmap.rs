use crate::{Guid, Hresult, CLASSID_DIRECT_MUSIC_CHORD_MAP, DMUS_E_CHUNKNOTFOUND, E_POINTER, S_OK};

pub const DMUS_OBJ_OBJECT: u32 = 0x001;
pub const DMUS_OBJ_CLASS: u32 = 0x002;

/// Descriptor chunks abstracted after RIFF framing and chunk sizes have been checked by `IStream`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DescriptorChunk {
    /// `DMUS_FOURCC_GUID_CHUNK`; the only descriptor field this class accepts.
    Guid(Guid),
    /// `FOURCC_DLID` is ignored because `dmobj_parsedescriptor` is called with `DMUS_OBJ_OBJECT`,
    /// without `DMUS_OBJ_GUID_DLID`.
    Dlid(Guid),
    /// Any other chunk (category, version, name, INFO/UNFO lists, and so on).
    Other,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ChordMapDescriptor {
    pub valid_data: u32,
    pub class: Guid,
    pub object: Option<Guid>,
}

/// Pure model of `IDirectMusicObject::ParseDescriptor` for the chord-map class.
///
/// The caller represents the outer RIFF/type check explicitly. The detailed stream walk, malformed
/// chunk errors, and conversion of chunk payload bytes are not represented; each supplied chunk is
/// treated as a successfully decoded entry. Wine clears the descriptor, accepts GUID chunks as the
/// object ID, ignores other metadata, then adds the immutable class field.
pub fn parse_chordmap_descriptor(
    stream_present: bool,
    descriptor_present: bool,
    is_chordmap_riff: bool,
    chunks: &[DescriptorChunk],
) -> Result<ChordMapDescriptor, Hresult> {
    if !stream_present || !descriptor_present {
        return Err(E_POINTER);
    }
    if !is_chordmap_riff {
        return Err(DMUS_E_CHUNKNOTFOUND);
    }

    let mut descriptor = ChordMapDescriptor {
        valid_data: DMUS_OBJ_CLASS,
        class: CLASSID_DIRECT_MUSIC_CHORD_MAP,
        object: None,
    };
    for chunk in chunks {
        if let DescriptorChunk::Guid(guid) = chunk {
            descriptor.object = Some(*guid);
            descriptor.valid_data |= DMUS_OBJ_OBJECT;
        }
    }
    Ok(descriptor)
}

/// Wine's `IDirectMusicChordMap::GetScale` stub returns `S_OK`, including for a NULL output.
pub const fn chordmap_get_scale() -> Hresult {
    S_OK
}
