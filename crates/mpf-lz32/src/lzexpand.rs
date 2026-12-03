//! Port of the SZDD decompressor in `dlls/kernel32/lzexpand.c` that `lz32.dll` forwards to.

#[cfg(unix)]
use std::ffi::OsString;
use std::fs::File;
use std::io::{self, BufReader, Read, Seek, SeekFrom};
#[cfg(unix)]
use std::os::unix::ffi::{OsStrExt, OsStringExt};
use std::path::{Path, PathBuf};

use thiserror::Error;

const MAGIC: [u8; 8] = [b'S', b'Z', b'D', b'D', 0x88, 0xf0, 0x27, 0x33];
const HEADER_LEN: usize = 14;
const TABLE_SIZE: usize = 0x1000;
const TABLE_START: usize = 0xff0;

/// Errors of the LZ routines.
#[derive(Debug, Error)]
#[non_exhaustive]
pub enum LzError {
    /// The underlying stream failed.
    #[error("I/O error: {0}")]
    Io(#[from] io::Error),
    /// The SZDD header names a compression type other than `A`.
    #[error("unknown LZ algorithm {0:#04x}")]
    UnknownAlgorithm(u8),
    /// Neither the requested path nor its compressed twin could be opened.
    #[error("could not open requested file ({original}) or compressed twin ({fallback})")]
    OpenFallback {
        /// Failure opening the requested file.
        original: io::Error,
        /// Failure opening the compressed twin.
        #[source]
        fallback: io::Error,
    },
    /// The SZDD header's last character is not ASCII; Wine would emit that raw ANSI byte, which a
    /// `&str` name cannot hold.
    #[error("SZDD last character {0:#04x} is not ASCII")]
    NonAsciiLastChar(u8),
    /// A seek landed outside the decompressed length.
    #[error("seek outside the decompressed data")]
    SeekOutOfRange,
}

struct Header {
    last_char: u8,
    real_length: u32,
}

/// Reads the SZDD header; `None` when the stream is not SZDD. Leaves the stream after the header
/// for SZDD input.
fn read_header<R: Read + Seek>(reader: &mut R) -> Result<Option<Header>, LzError> {
    reader.seek(SeekFrom::Start(0))?;
    let mut buf = Vec::with_capacity(HEADER_LEN);
    reader
        .by_ref()
        .take(HEADER_LEN as u64)
        .read_to_end(&mut buf)?;
    if buf.len() < HEADER_LEN || buf[..MAGIC.len()] != MAGIC {
        reader.seek(SeekFrom::Start(0))?;
        return Ok(None);
    }
    if buf[8] != b'A' {
        return Err(LzError::UnknownAlgorithm(buf[8]));
    }
    Ok(Some(Header {
        last_char: buf[9],
        real_length: u32::from_le_bytes([buf[10], buf[11], buf[12], buf[13]]),
    }))
}

struct State {
    real_length: u64,
    current: u64,
    wanted: u64,
    table: [u8; TABLE_SIZE],
    table_pos: usize,
    string_len: u8,
    string_pos: usize,
    byte_type: u16,
}

impl State {
    fn new(real_length: u32) -> Self {
        State {
            real_length: u64::from(real_length),
            current: 0,
            wanted: 0,
            table: [b' '; TABLE_SIZE],
            table_pos: TABLE_START,
            string_len: 0,
            string_pos: 0,
            byte_type: 0,
        }
    }

    fn reset(&mut self) {
        *self = State::new(0)
            .with_length(self.real_length)
            .with_wanted(self.wanted);
    }

    fn with_length(mut self, length: u64) -> Self {
        self.real_length = length;
        self
    }

    fn with_wanted(mut self, wanted: u64) -> Self {
        self.wanted = wanted;
        self
    }
}

fn next_byte<R: Read>(input: &mut R) -> io::Result<Option<u8>> {
    let mut byte = [0u8];
    Ok((input.read(&mut byte)? == 1).then_some(byte[0]))
}

impl State {
    /// One step of `DECOMPRESS_ONE_BYTE`; `None` at the end of the compressed data.
    fn decompress_one<R: Read>(&mut self, input: &mut R) -> io::Result<Option<u8>> {
        let byte = if self.string_len > 0 {
            let byte = self.table[self.string_pos];
            self.string_pos = (self.string_pos + 1) & 0xfff;
            self.string_len -= 1;
            byte
        } else {
            if self.byte_type & 0x100 == 0 {
                let Some(flags) = next_byte(input)? else {
                    return Ok(None);
                };
                self.byte_type = u16::from(flags) | 0xff00;
            }
            let byte = if self.byte_type & 1 != 0 {
                let Some(literal) = next_byte(input)? else {
                    return Ok(None);
                };
                literal
            } else {
                let (Some(b1), Some(b2)) = (next_byte(input)?, next_byte(input)?) else {
                    return Ok(None);
                };
                self.string_pos = usize::from(b1) | (usize::from(b2 & 0xf0) << 4);
                self.string_len = (b2 & 0x0f) + 2;
                let byte = self.table[self.string_pos];
                self.string_pos = (self.string_pos + 1) & 0xfff;
                byte
            };
            self.byte_type >>= 1;
            byte
        };
        self.table[self.table_pos] = byte;
        self.table_pos = (self.table_pos + 1) & 0xfff;
        self.current += 1;
        Ok(Some(byte))
    }
}

/// A reader that expands SZDD data and passes any other data through (`LZInit`, `LZRead`,
/// `LZSeek`, `LZCopy` via [`std::io::copy`]).
pub struct LzReader<R: Read + Seek> {
    inner: BufReader<R>,
    state: Option<State>,
}

impl<R: Read + Seek> std::fmt::Debug for LzReader<R> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("LzReader")
            .field("compressed", &self.state.is_some())
            .finish()
    }
}

impl<R: Read + Seek> LzReader<R> {
    /// Detects the SZDD header like `LZInit`.
    ///
    /// # Errors
    /// [`LzError::UnknownAlgorithm`] for an SZDD header that is not type `A`; [`LzError::Io`]
    /// when the stream fails.
    pub fn new(reader: R) -> Result<Self, LzError> {
        let mut inner = BufReader::new(reader);
        let state = read_header(&mut inner)?.map(|header| State::new(header.real_length));
        Ok(LzReader { inner, state })
    }
}

/// `LZEXPAND_MangleName`: the compressed twin of a file name (`a.txt` -> `a.tx_`, `a.c` ->
/// `a.c_`, `a` -> `a._`). Both `/` and `\\` end the directory part, unlike Wine, which only
/// knows `\\`, because host paths use `/`.
#[cfg(unix)]
fn mangle_name(name: &Path) -> Option<PathBuf> {
    // Byte-wise like Wine's `strrchr`/`strlen`: the last byte is replaced, never a whole character.
    let mut out = name.as_os_str().as_bytes().to_vec();
    let base_start = out
        .iter()
        .rposition(|byte| matches!(byte, b'/' | b'\\'))
        .map_or(0, |index| index + 1);
    match out[base_start..].iter().position(|byte| *byte == b'.') {
        Some(dot) => {
            if out.len() - (base_start + dot + 1) < 3 {
                out.push(b'_');
            } else if let Some(last) = out.last_mut() {
                *last = b'_';
            }
        }
        None => out.extend_from_slice(b"._"),
    }
    Some(PathBuf::from(OsString::from_vec(out)))
}

#[cfg(not(unix))]
fn mangle_name(path: &Path) -> Option<PathBuf> {
    // Keep the UTF-8 fallback where native paths cannot represent arbitrary bytes.
    let name = path.to_str()?;
    let base_start = name.rfind(['/', '\\']).map_or(0, |index| index + 1);
    let mut out = name.to_owned();
    match name[base_start..].find('.') {
        Some(dot) => {
            if name.len() - (base_start + dot + 1) >= 3 {
                out.pop();
            }
            out.push('_');
        }
        None => out.push_str("._"),
    }
    Some(PathBuf::from(out))
}

impl LzReader<File> {
    /// Port of `LZOpenFileA` with `OF_READ`: opens `path`, or its compressed twin
    /// (`file.tx_`) when `path` does not open, then detects SZDD like `LZInit`.
    ///
    /// # Errors
    /// Returns [`LzError::OpenFallback`] if both opens fail, or [`LzError::Io`] for
    /// other I/O failures. Unsupported SZDD algorithms are opened as raw files.
    pub fn open(path: impl AsRef<Path>) -> Result<Self, LzError> {
        let path = path.as_ref();
        let file = match File::open(path) {
            Ok(file) => file,
            Err(original) => match mangle_name(path) {
                Some(twin) => File::open(twin)
                    .map_err(|fallback| LzError::OpenFallback { original, fallback })?,
                None => return Err(original.into()),
            },
        };
        let mut inner = BufReader::new(file);
        let state = match read_header(&mut inner) {
            Ok(header) => header.map(|header| State::new(header.real_length)),
            Err(LzError::UnknownAlgorithm(_)) => {
                inner.rewind()?;
                None
            }
            Err(err) => return Err(err),
        };
        Ok(Self { inner, state })
    }
}

impl<R: Read + Seek> Read for LzReader<R> {
    fn read(&mut self, out: &mut [u8]) -> io::Result<usize> {
        let Some(state) = self.state.as_mut() else {
            return self.inner.read(out);
        };
        if state.current > state.wanted {
            self.inner.seek(SeekFrom::Start(HEADER_LEN as u64))?;
            state.reset();
        }
        while state.current < state.wanted {
            if state.decompress_one(&mut self.inner)?.is_none() {
                return Ok(0);
            }
        }
        let mut count = 0;
        for slot in out.iter_mut() {
            let Some(byte) = state.decompress_one(&mut self.inner)? else {
                break;
            };
            state.wanted += 1;
            *slot = byte;
            count += 1;
        }
        Ok(count)
    }
}

impl<R: Read + Seek> Seek for LzReader<R> {
    fn seek(&mut self, pos: SeekFrom) -> io::Result<u64> {
        let Some(state) = self.state.as_mut() else {
            return self.inner.seek(pos);
        };
        let target = match pos {
            SeekFrom::Start(offset) => i128::from(offset),
            SeekFrom::Current(offset) => i128::from(state.wanted) + i128::from(offset),
            SeekFrom::End(offset) => i128::from(state.real_length) + i128::from(offset),
        };
        let wanted = u64::try_from(target)
            .ok()
            .filter(|wanted| *wanted <= state.real_length)
            .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, LzError::SeekOutOfRange))?;
        state.wanted = wanted;
        Ok(wanted)
    }
}

/// Port of `GetExpandedNameA`: the file name with the SZDD last character restored, read from
/// the header in `file`. Non-SZDD input returns `name` unchanged.
///
/// # Errors
/// [`LzError::Io`] from reading the header, or [`LzError::NonAsciiLastChar`] if restoring the
/// suffix would require decoding a non-ASCII byte without a specified code page.
/// An unknown algorithm leaves `name` unchanged.
pub fn expanded_name<R: Read + Seek>(name: &str, mut file: R) -> Result<String, LzError> {
    let header = match read_header(&mut file) {
        Ok(Some(header)) => header,
        // Wine treats an unknown algorithm like a non-LZ file: the name is returned as is.
        Ok(None) | Err(LzError::UnknownAlgorithm(_)) => return Ok(name.to_owned()),
        Err(err) => return Err(err),
    };
    let base_start = name.rfind(['/', '\\', ':']).map_or(0, |index| index + 1);
    let base = &name[base_start..];
    if base.is_empty() {
        return Ok(name.to_owned());
    }
    let lowercase = name
        .chars()
        .rev()
        .find(char::is_ascii_alphabetic)
        .is_none_or(|c| c.is_ascii_lowercase());
    let mut out = name.to_owned();
    if let Some(dot) = base.find('.') {
        let dot = base_start + dot;
        if dot + 1 == out.len() {
            out.truncate(dot);
        } else if out.ends_with('_') {
            // Only here is the header byte used, so only here must it be representable.
            if !header.last_char.is_ascii() {
                return Err(LzError::NonAsciiLastChar(header.last_char));
            }
            let last = char::from(header.last_char);
            out.pop();
            out.push(if lowercase {
                last.to_ascii_lowercase()
            } else {
                last.to_ascii_uppercase()
            });
        }
    }
    Ok(out)
}
