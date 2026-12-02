//! The part table of an editable stream (`editstream.c`): `AVIFILE_FindStreamInTable`,
//! `AVIFILE_RemoveStream` and the table half of `IAVIEditStream::Cut`.
//!
//! Wine keeps `EditStreamTable` entries of `(pStream, dwStart, dwLength)` next to the stream's
//! `AVISTREAMINFOW`. The port keeps the entries and the four fields of that info the table code
//! touches: `dwStart`, `dwLength`, `dwEditCount` and the `bDecompress` flag. `S` stands in for the
//! `PAVISTREAM`; its reference counting is left to the owner.

use crate::AviError;

/// One `EditStreamTable` entry: `length` samples starting at sample `start` of `stream`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EditPart<S> {
    /// `pStream`.
    pub stream: S,
    /// `dwStart`.
    pub start: u32,
    /// `dwLength`.
    pub length: u32,
}

/// What `AVIFILE_FindStreamInTable` reports for a position.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EditPosition<S> {
    /// `*ppStream`: the source stream of the part.
    pub stream: S,
    /// `*streamPos`: the position within that source stream.
    pub position: u32,
    /// `*streamNr`: the index of the part in the table.
    pub index: usize,
}

/// The table and the stream info fields it maintains.
#[derive(Clone, Debug)]
pub struct EditTable<S> {
    parts: Vec<EditPart<S>>,
    start: u32,
    length: u32,
    edit_count: u32,
    decompress: bool,
}

impl<S: Clone + PartialEq> EditTable<S> {
    /// `IEditAVIStream::Create` over one source stream: a single part covering `start..start +
    /// length`, with the edit stream's own `dwStart` and `dwLength` copied from it.
    pub fn new(stream: S, start: u32, length: u32) -> Self {
        Self {
            parts: vec![EditPart {
                stream,
                start,
                length,
            }],
            start,
            length,
            edit_count: 0,
            decompress: false,
        }
    }

    /// A table with the given parts. `dwStart` is `start` and `dwLength` is the sum of the part
    /// lengths, wrapping like the `DWORD` it is.
    pub fn from_parts(start: u32, parts: Vec<EditPart<S>>) -> Self {
        let length = parts
            .iter()
            .fold(0u32, |sum, part| sum.wrapping_add(part.length));
        Self {
            parts,
            start,
            length,
            edit_count: 0,
            decompress: false,
        }
    }

    /// The parts in table order.
    pub fn parts(&self) -> &[EditPart<S>] {
        &self.parts
    }

    /// `sInfo.dwStart`: the first sample of the edit stream.
    pub fn start(&self) -> u32 {
        self.start
    }

    /// `sInfo.dwLength` as Wine maintains it. `Cut` does not subtract parts it removes whole, so
    /// this can exceed the sum of the part lengths.
    pub fn length(&self) -> u32 {
        self.length
    }

    /// `sInfo.dwEditCount`: one per completed `Cut`.
    pub fn edit_count(&self) -> u32 {
        self.edit_count
    }

    /// `bDecompress`: set once a part has been cut at its front, after which the edit stream
    /// must return decompressed frames.
    pub fn needs_decompression(&self) -> bool {
        self.decompress
    }

    /// `AVIFILE_FindStreamInTable`: locates `position` of the edit stream in its source parts.
    ///
    /// Positions before `dwStart` are `AVIERR_BADPARAM`. The parts are walked in order, so a
    /// zero-length part is skipped. The position just past the last part is reported only with
    /// `find_sample`, as the end of that part. C reads `pStreams[-1]` there when the table is
    /// empty; the port reports `AVIERR_BADPARAM` instead.
    pub fn find(&self, position: u32, find_sample: bool) -> Result<EditPosition<S>, AviError> {
        if position < self.start {
            return Err(AviError::BadParam);
        }
        let mut offset = position - self.start;
        for (index, part) in self.parts.iter().enumerate() {
            if offset < part.length {
                return Ok(EditPosition {
                    stream: part.stream.clone(),
                    position: part.start.wrapping_add(offset),
                    index,
                });
            }
            offset -= part.length;
        }
        if offset == 0 && find_sample {
            if let Some((index, part)) = self.parts.iter().enumerate().last() {
                return Ok(EditPosition {
                    stream: part.stream.clone(),
                    position: part_end(part),
                    index,
                });
            }
        }
        Err(AviError::BadParam)
    }

    /// The table half of `IAVIEditStream::Cut`: deletes `length` samples from `start`.
    ///
    /// Only `start` is sign-checked; `length` is reinterpreted as a `DWORD`. Each round locates
    /// `start` and removes what lies in that part: the front of it, its tail, the whole part, or a
    /// slice that splits it in two. A whole part is removed through `AVIFILE_RemoveStream`, which
    /// merges the neighbours it leaves adjacent when they continue the same source stream. As in
    /// Wine, the whole-part case leaves `dwLength` unchanged, a failed lookup returns with the
    /// rounds so far applied, and `dwEditCount` grows only on success.
    pub fn cut(&mut self, start: i32, length: i32) -> Result<(), AviError> {
        let mut start = u32::try_from(start).map_err(|_| AviError::BadParam)?;
        let mut remaining = length as u32;
        while remaining > 0 {
            let found = self.find(start, false)?;
            let index = found.index;
            let Some(part) = self.parts.get_mut(index) else {
                return Err(AviError::BadParam);
            };
            let end = part_end(part);
            if part.start == found.position {
                if remaining < part.length {
                    start = start.wrapping_add(remaining);
                    part.start = part.start.wrapping_add(remaining);
                    part.length -= remaining;
                    self.length = self.length.wrapping_sub(remaining);
                    remaining = 0;
                    self.decompress = true;
                } else {
                    remaining -= part.length;
                    self.remove(index);
                }
            } else if end <= found.position.wrapping_add(remaining) {
                let count = end.wrapping_sub(found.position);
                self.length = self.length.wrapping_sub(count);
                remaining = remaining.wrapping_sub(count);
                part.length = found.position.wrapping_sub(part.start);
            } else {
                let tail_start = found.position.wrapping_add(remaining);
                let tail = EditPart {
                    stream: part.stream.clone(),
                    start: tail_start,
                    length: end.wrapping_sub(tail_start),
                };
                part.length = found.position.wrapping_sub(part.start);
                self.parts.insert(index + 1, tail);
                self.length = self.length.wrapping_sub(remaining);
                remaining = 0;
            }
        }
        self.edit_count = self.edit_count.wrapping_add(1);
        Ok(())
    }

    /// `AVIFILE_RemoveStream`: drops part `index`, then merges the parts now at `index - 1` and
    /// `index` while they share a stream and the second starts where the first ends.
    fn remove(&mut self, index: usize) {
        if index >= self.parts.len() {
            return;
        }
        self.parts.remove(index);
        if index == 0 {
            return;
        }
        while let (Some(before), Some(after)) = (self.parts.get(index - 1), self.parts.get(index)) {
            if before.stream != after.stream || part_end(before) != after.start {
                break;
            }
            let added = after.length;
            if let Some(before) = self.parts.get_mut(index - 1) {
                before.length = before.length.wrapping_add(added);
            }
            self.parts.remove(index);
        }
    }
}

/// `EditStreamEnd`: `dwStart + dwLength`, wrapping like the `DWORD` sum.
fn part_end<S>(part: &EditPart<S>) -> u32 {
    part.start.wrapping_add(part.length)
}
