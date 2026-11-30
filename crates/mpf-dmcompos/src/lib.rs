//! Portable behavior from Wine 11.22's `dlls/dmcompos`.
//!
//! This crate models the deterministic parts of the DLL without COM pointers, reference counting,
//! allocation, or `IStream`: class-factory routing, interface availability, track method results,
//! the chord-map descriptor fields accepted by `ParseDescriptor`, and composer input checks.
//!
//! The actual COM objects, cloning/loading side effects, and RIFF stream traversal are not modeled.

mod chordmap;
mod classes;
mod composer;
mod tracks;

pub use chordmap::{
    chordmap_get_scale, parse_chordmap_descriptor, ChordMapDescriptor, DescriptorChunk,
    DMUS_OBJ_CLASS, DMUS_OBJ_OBJECT,
};
pub use classes::{
    class_factory_query_interface, create_instance, dll_can_unload_now, dll_get_class_object,
    dll_register_server, dll_unregister_server, ComInterface, Factory,
    CLASSID_DIRECT_MUSIC_CHORD_MAP, CLASSID_DIRECT_MUSIC_CHORD_MAP_TRACK,
    CLASSID_DIRECT_MUSIC_COMPOSER, CLASSID_DIRECT_MUSIC_SIGNPOST_TRACK,
    CLASSID_DIRECT_MUSIC_TEMPLATE, IID_CLASS_FACTORY, IID_UNKNOWN,
};
pub use composer::{
    compose_segment_from_template, composer_stub_result, ComposePlan, ComposerOperation,
};
pub use tracks::{
    chordmap_track, signpost_track, ChordMapTrackMethod, SignPostTrackMethod,
    GUID_IDIRECT_MUSIC_CHORD_MAP,
};

/// A Windows `GUID`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Guid {
    pub data1: u32,
    pub data2: u16,
    pub data3: u16,
    pub data4: [u8; 8],
}

/// `HRESULT`.
pub type Hresult = i32;

pub const S_OK: Hresult = 0;
pub const S_FALSE: Hresult = 1;
pub const E_POINTER: Hresult = 0x8000_4003_u32 as Hresult;
pub const E_NOTIMPL: Hresult = 0x8000_4001_u32 as Hresult;
pub const E_NOINTERFACE: Hresult = 0x8000_4002_u32 as Hresult;
pub const E_INVALIDARG: Hresult = 0x8007_0057_u32 as Hresult;
pub const E_OUTOFMEMORY: Hresult = 0x8007_000e_u32 as Hresult;
pub const CLASS_E_NOAGGREGATION: Hresult = 0x8004_0110_u32 as Hresult;
pub const CLASS_E_CLASSNOTAVAILABLE: Hresult = 0x8004_0111_u32 as Hresult;

/// `DMUS_E_TYPE_UNSUPPORTED`.
pub const DMUS_E_TYPE_UNSUPPORTED: Hresult = 0x8878_1164_u32 as Hresult;
/// `DMUS_E_GET_UNSUPPORTED`.
pub const DMUS_E_GET_UNSUPPORTED: Hresult = 0x8878_1124_u32 as Hresult;
/// `DMUS_E_SET_UNSUPPORTED`.
pub const DMUS_E_SET_UNSUPPORTED: Hresult = 0x8878_1123_u32 as Hresult;
/// `DMUS_E_NOT_FOUND`.
pub const DMUS_E_NOT_FOUND: Hresult = 0x8878_1161_u32 as Hresult;
/// `DMUS_E_CHUNKNOTFOUND`.
pub const DMUS_E_CHUNKNOTFOUND: Hresult = 0x8878_101e_u32 as Hresult;

#[cfg(test)]
mod edge_checks;
#[cfg(test)]
mod oracle_checks;
