//! Headless port of Wine's `dlls/avifil32`, the AVI file and stream library.
//!
//! Most of the component is COM objects over files, codecs, the registry and dialogs:
//! `IAVIFile`, `IAVIStream`, the edit and get-frame streams, the save dialog and the clipboard.
//! Only parts of its deterministic byte and value logic are ported. Some oracle tests compare the
//! port with Wine's C code built from the same source with sanitizers.
//!
//! Ported:
//! - `ReadExtraChunk`, `WriteExtraChunk` and the deterministic data handling of
//!   `ReadChunkIntoExtra` and `FindChunkAndKeepExtras` (`extrachunk.c`): [`ExtraChunks::read_chunk`],
//!   [`ExtraChunks::write_chunk`] and [`ExtraChunks::read_chunk_data`].
//! - `AVIFILE_CLSIDFromString` (`api.c`): [`clsid_from_str`].
//! - `AVIStreamSampleToTime` and `AVIStreamTimeToSample` (`api.c`): [`sample_to_time`] and
//!   [`time_to_sample`], over the four fields of [`StreamTiming`] that they read.
//! - `AVISaveOptionsFree` (`api.c`): [`save_options_free`].
//! - `AVIBuildFilterW` (`api.c`): [`build_filter`], using supplied registry data and English resources.
//! - Editable-stream table lookup and cut (`editstream.c`): [`EditTable`].
//!
//! Where the C code has undefined behavior, the port picks a result:
//! - A zero `dwScale` makes `AVIStreamSampleToTime` divide by zero, which traps in C. The port
//!   returns -1, as it does for an unusable stream.
//! - A float that overflows the `LONG` result saturates, and NaN becomes 0. C's cast is undefined
//!   here; on x86-64 it gives `INT_MIN` and so differs for some inputs.
//! - Empty `WriteExtraChunk` data returns `BadSize` instead of tripping Wine's assertion; malformed
//!   stored records return `InvalidData` instead of being read out of bounds.
//!
//! Skipped:
//! - MMIO-dependent traversal in `FindChunkAndKeepExtras` (`extrachunk.c`): the port accepts the
//!   already-decoded chunk sequence rather than an `HMMIO` handle.
//! - `AVIFILE_GetFileHandlerByExtension`, real registry access, localization and `AVIBuildFilterA`
//!   (`api.c`). [`build_filter`] consumes supplied values rather than accessing the registry.
//! - The NULL-stream and `IAVIStream::Info` failure checks of the two stream conversions: they
//!   belong to the COM layer that calls [`sample_to_time`] and [`time_to_sample`].
//! - The other `api.c` exports, and the rest of `editstream.c`, `avifile.c`, `getframe.c`,
//!   `icmstream.c`, `acmstream.c`, `wavfile.c` and `tmpfile.c`: COM, files, codecs and dialogs.
//! - `DllMain`, the class factory (`factory.c`) and the registration script (`avifile.rgs`): COM
//!   and registry.
//! - The `AVIERR_MEMORY` path of `WriteExtraChunk`: a `Vec` aborts on allocation failure instead of
//!   returning an error.

mod build_filter;
mod clsid;
mod edit_table;
mod error;
mod save_options;
mod stream_time;

pub use build_filter::{build_filter, FilterError, FilterExtension, FilterRegistry};
pub use edit_table::{EditPart, EditPosition, EditTable};
pub use error::AviError;
pub use save_options::{save_options_free, CompressOptions, AVICOMPRESSF_VALID};

#[cfg(test)]
mod edge_checks;
#[cfg(test)]
mod oracle_checks;

pub use clsid::{clsid_from_str, Clsid};
pub use stream_time::{sample_to_time, time_to_sample, StreamTiming};

/// An `HRESULT` as its raw 32 bits. Wine's signed `HRESULT` values have the same bits.
pub type HResult = u32;

/// A chunk id: the four characters of a `FOURCC`, read as a little-endian `DWORD`.
pub type FourCc = u32;

/// `AVIERR_NODATA`: the requested chunk is not in the store.
pub const AVIERR_NODATA: HResult = 0x8004_4073;

/// `CO_E_CLASSSTRING`: the CLSID string is malformed.
pub const CO_E_CLASSSTRING: HResult = 0x8004_01F3;

/// Bytes in a record header: the `ckid` and `size` `DWORD`s.
const HEADER_LEN: usize = 8;

/// The extra-chunk block of an `EXTRACHUNKS`, managed by `ReadExtraChunk` and `WriteExtraChunk`
/// (`extrachunk.c`).
///
/// Wine keeps the chunks in one heap block of `(ckid, size, data)` records, each header two
/// `DWORD`s. This port keeps the same records in a `Vec<u8>`, with the `DWORD`s little-endian as on
/// x86.
#[derive(Default)]
pub struct ExtraChunks {
    records: Vec<u8>,
}

impl ExtraChunks {
    /// `WriteExtraChunk`: appends a record holding `data` under `ckid`.
    ///
    /// C asserts `size > 0`; the port returns `AVIERR_BADSIZE` for an empty block or one larger
    /// than a `DWORD` instead of trapping.
    pub fn write_chunk(&mut self, ckid: FourCc, data: &[u8]) -> Result<(), AviError> {
        let size = u32::try_from(data.len()).map_err(|_| AviError::BadSize)?;
        if size == 0 {
            return Err(AviError::BadSize);
        }
        self.records.extend_from_slice(&ckid.to_le_bytes());
        self.records.extend_from_slice(&size.to_le_bytes());
        self.records.extend_from_slice(data);
        Ok(())
    }

    /// `ReadChunkIntoExtra`: retains a decoded chunk's payload, including RIFF word alignment.
    ///
    /// When `is_padding` is true, the chunk is omitted like `JUNK` and `padd` in
    /// `FindChunkAndKeepExtras`. `is_requested` marks the chunk that ended the search; it is not
    /// retained, since Wine returns as soon as that chunk is found.
    pub fn read_chunk_data(
        &mut self,
        ckid: FourCc,
        data: &[u8],
        is_padding: bool,
        is_requested: bool,
    ) -> Result<(), AviError> {
        if is_padding || is_requested {
            return Ok(());
        }

        let size = u32::try_from(data.len()).map_err(|_| AviError::BadSize)?;
        let padding = (size & 1) as usize;
        self.records.extend_from_slice(&ckid.to_le_bytes());
        self.records.extend_from_slice(&size.to_le_bytes());
        self.records.extend_from_slice(data);
        self.records.resize(self.records.len() + padding, 0);
        Ok(())
    }

    /// `ReadExtraChunk`: finds the first record with id `ckid`.
    ///
    /// When `dst` is given, copies the first `dst.len()` bytes of the chunk into it. Returns the
    /// chunk's full size, or `AVIERR_NODATA` when no record has that id.
    pub fn read_chunk(&self, ckid: FourCc, dst: Option<&mut [u8]>) -> Result<u32, AviError> {
        let mut pos = 0;
        while pos < self.records.len() {
            let header = self
                .records
                .get(pos..pos + HEADER_LEN)
                .ok_or(AviError::InvalidData)?;
            let id = u32::from_le_bytes([header[0], header[1], header[2], header[3]]);
            let size = u32::from_le_bytes([header[4], header[5], header[6], header[7]]);
            let data = pos + HEADER_LEN;
            let payload = self
                .records
                .get(data..data + size as usize)
                .ok_or(AviError::InvalidData)?;
            if id == ckid {
                if let Some(dst) = dst {
                    let n = dst.len().min(payload.len());
                    dst[..n].copy_from_slice(&payload[..n]);
                }
                return Ok(size);
            }
            pos = data + size as usize;
        }
        Err(AviError::NoData)
    }
}
