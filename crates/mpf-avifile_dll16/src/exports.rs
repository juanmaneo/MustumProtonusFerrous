//! Data exports declared by `dlls/avifile.dll16/avifile.dll16.spec` as `variable` entries.
//!
//! Each constant holds the four 32-bit words of the spec's parenthesized list, in order. Winebuild
//! emits every word as a little-endian `.long`, so the words form the standard GUID bytes.

pub const IID_IAVISTREAM: [u32; 4] = [0x0002_0021, 0x0000_0000, 0x0000_00c0, 0x4600_0000];
pub const IID_IAVIFILE: [u32; 4] = [0x0002_0020, 0x0000_0000, 0x0000_00c0, 0x4600_0000];
pub const IID_IAVIEDITSTREAM: [u32; 4] = [0x0002_0024, 0x0000_0000, 0x0000_00c0, 0x4600_0000];
pub const IID_IGETFRAME: [u32; 4] = [0x0002_0023, 0x0000_0000, 0x0000_00c0, 0x4600_0000];
pub const CLSID_AVISIMPLEUNMARSHAL: [u32; 4] = [0x0002_0009, 0x0000_0000, 0x0000_00c0, 0x4600_0000];
