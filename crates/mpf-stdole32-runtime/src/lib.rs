//! Source-derived payload for Wine's data-only `stdole32.tlb` module.
//!
//! Reference: Wine commit `9f8c4ae4d35c7ff4153267aba9618c026f5f5583`,
//! `dlls/stdole32.tlb/std_ole_v1.idl`, `tools/widl/typelib.c`, and
//! `tools/widl/write_sltg.c`. The IDL is retained verbatim in `data/` with its
//! copyright and license. This is a fixed-library serializer, not an IDL compiler.
//!
//! Both PE wrapper architectures use this same Win32 payload (`--oldtlb --win32`).
//! Record sizes, zero field offsets, intrinsic typedef encodings, and reserved
//! fields deliberately follow WIDL, rather than C layout or an idealized typelib.
//! PE packaging, registration/version resources, and native runtime verification
//! are separate from this generator. No installed binaries or build scripts are
//! used to produce the payload.

#![forbid(unsafe_code)]

mod sltg;

pub mod resources;

/// Exact upstream source pin for the IDL and serializer behavior.
pub const WINE_COMMIT: &str = "9f8c4ae4d35c7ff4153267aba9618c026f5f5583";

/// Pinned IDL, including its original copyright and LGPL notice.
pub const IDL_SOURCE: &str = include_str!("../data/std_ole_v1.idl");

/// Size of the complete SLTG payload, including the trailing 68 bytes outside
/// the last block-directory entry's declared length.
pub const TYPELIB_SIZE: usize = 4078;

/// Payload-relative bytes that pinned WIDL's `add_name()` can leave uninitialized.
///
/// These are the first two alignment bytes after `GUID`, `bstrSource`, and
/// `wFlags`. The final alignment byte is explicitly initialized upstream, as are
/// all other padding/constants. This generator always writes zero here too.
/// Differential tests may mask only these six bytes of a reference payload;
/// they are not semantic fields. Offsets are regression-checked against the
/// generated name table, not used by the serializer.
pub const POTENTIALLY_UNINITIALIZED_NAME_PADDING: [usize; 6] =
    [0xbb3, 0xbb4, 0xc93, 0xc94, 0xeb3, 0xeb4];

/// Generate the Win32 SLTG typelib shared by the x86 and x64 PE wrappers.
///
/// The closed, typed model is transcribed from the pinned IDL, with host tests
/// checking every declaration against that source. Lengths, member offsets,
/// local references, metadata, and name-table entries are serialized from the
/// model; the result is not an embedded binary image.
pub fn typelib() -> Vec<u8> {
    sltg::generate()
}
