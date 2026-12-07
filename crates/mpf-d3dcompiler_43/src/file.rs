//! `D3DReadFileToBlob` and `D3DWriteBlobToFile` from Wine's `blob.c`: a blob's bytes to and
//! from a file, with no DXBC parsing.

use std::fs::File;
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};

use crate::blob::Blob;
use crate::hresult::{hresult_from_io, E_FAIL};

/// Errors of [`read_file_to_blob`] and [`write_blob_to_file`]. Each carries the path it failed on.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum FileError {
    /// The file could not be opened.
    #[error("cannot open {}", path.display())]
    Open {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
    /// The file was opened but could not be read.
    #[error("cannot read {}", path.display())]
    Read {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
    /// The blob could not be written to the file.
    #[error("cannot write {}", path.display())]
    Write {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
}

impl FileError {
    /// The HRESULT Wine returns for this failure: `HRESULT_FROM_WIN32` of the open error for
    /// [`FileError::Open`] (see `hresult_from_io`), and `E_FAIL` for reads and writes.
    #[must_use]
    pub fn hresult(&self) -> u32 {
        match self {
            Self::Open { source, .. } => hresult_from_io(source.kind()),
            Self::Read { .. } | Self::Write { .. } => E_FAIL,
        }
    }
}

/// Reads the whole of `filename` into a blob. An empty file gives an empty blob.
///
/// # Errors
///
/// Returns [`FileError::Open`] if the file cannot be opened, and [`FileError::Read`] if reading
/// it fails (for example, when `filename` is a directory).
pub fn read_file_to_blob(filename: impl AsRef<Path>) -> Result<Blob, FileError> {
    let file_path = filename.as_ref();
    let mut file = File::open(file_path).map_err(|source| FileError::Open {
        path: file_path.to_path_buf(),
        source,
    })?;
    let mut bytes = Vec::new();
    file.read_to_end(&mut bytes)
        .map_err(|source| FileError::Read {
            path: file_path.to_path_buf(),
            source,
        })?;
    Ok(Blob::from_vec(bytes))
}

/// Writes the bytes of `blob` to `filename`. With `overwrite` an existing file is truncated,
/// otherwise the file must not exist yet.
///
/// # Errors
///
/// Returns [`FileError::Open`] if the file cannot be created (an existing file with
/// `overwrite == false` included), and [`FileError::Write`] if writing fails.
pub fn write_blob_to_file(
    blob: &Blob,
    filename: impl AsRef<Path>,
    overwrite: bool,
) -> Result<(), FileError> {
    let file_path = filename.as_ref();
    let opened = if overwrite {
        File::create(file_path)
    } else {
        File::create_new(file_path)
    };
    let mut file = opened.map_err(|source| FileError::Open {
        path: file_path.to_path_buf(),
        source,
    })?;
    file.write_all(blob.as_bytes())
        .map_err(|source| FileError::Write {
            path: file_path.to_path_buf(),
            source,
        })
}
