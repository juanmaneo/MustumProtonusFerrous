//! In-memory file system for the `VerInstallFileA` tests. The `winnt.h` and
//! `winerror.h` values below are the ones the reference uses.
#![allow(dead_code)]

use std::collections::BTreeMap;

use mpf_version::VersionFileSystem;

pub const FILE_ATTRIBUTE_READONLY: u32 = 0x1;
pub const ERROR_FILE_NOT_FOUND: u32 = 2;
pub const ERROR_ACCESS_DENIED: u32 = 5;
pub const ERROR_SHARING_VIOLATION: u32 = 32;

const FFI_OFFSET: usize = 0x14;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FakeFile {
    pub attributes: u32,
    pub version_block: Option<Vec<u8>>,
}

/// A narrow version block of `len` bytes whose `VS_FIXEDFILEINFO` sits at `0x14`.
pub fn version_block_of_len(
    len: usize,
    file_version_ms: u32,
    file_version_ls: u32,
    file_type: u32,
    file_subtype: u32,
) -> Vec<u8> {
    let mut block = vec![0u8; len];
    let words = [
        0xfeef_04bd,
        0x0001_0000,
        file_version_ms,
        file_version_ls,
        0x0001_0000,
        1,
        0,
        0,
        4,
        file_type,
        file_subtype,
        0,
        0,
    ];
    put_words(&mut block, FFI_OFFSET, &words);
    block[..2].copy_from_slice(&(len as u16).to_le_bytes());
    block
}

pub fn version_block(
    file_version_ms: u32,
    file_version_ls: u32,
    file_type: u32,
    file_subtype: u32,
) -> Vec<u8> {
    version_block_of_len(
        72,
        file_version_ms,
        file_version_ls,
        file_type,
        file_subtype,
    )
}

pub fn put_words(block: &mut [u8], at: usize, words: &[u32]) {
    for (i, word) in words.iter().enumerate() {
        block[at + 4 * i..at + 4 * i + 4].copy_from_slice(&word.to_le_bytes());
    }
}

/// Records every call that a test may need to inspect. Files are replaced on
/// create and move, so `delete_attempts` shows the order of cleanup.
#[derive(Default)]
pub struct FakeFs {
    pub files: BTreeMap<Vec<u8>, FakeFile>,
    pub lz_result: i32,
    pub fail_create: bool,
    pub delete_errors: BTreeMap<Vec<u8>, u32>,
    pub move_error: Option<u32>,
    pub temp_names: u32,
    pub copies: u32,
    pub delete_attempts: Vec<Vec<u8>>,
    pub version_capacities: Vec<u32>,
}

impl FakeFs {
    pub fn with_file(
        mut self,
        path: &[u8],
        attributes: u32,
        version_block: Option<Vec<u8>>,
    ) -> Self {
        self.files.insert(
            path.to_vec(),
            FakeFile {
                attributes,
                version_block,
            },
        );
        self
    }

    pub fn contains(&self, path: &[u8]) -> bool {
        self.files.contains_key(path)
    }

    pub fn block_of(&self, path: &[u8]) -> Option<&[u8]> {
        self.files.get(path)?.version_block.as_deref()
    }
}

impl VersionFileSystem for FakeFs {
    fn can_open_source(&mut self, path: &[u8]) -> bool {
        self.files.contains_key(path)
    }

    fn file_attributes(&mut self, path: &[u8]) -> Option<u32> {
        self.files.get(path).map(|file| file.attributes)
    }

    fn temp_file_name(&mut self, dir: &[u8]) -> Vec<u8> {
        self.temp_names += 1;
        let mut name = dir.to_vec();
        name.extend_from_slice(format!("\\ver{}.tmp", self.temp_names).as_bytes());
        self.files.insert(name.clone(), FakeFile::default());
        name
    }

    fn create_file(&mut self, path: &[u8]) -> bool {
        if self.fail_create {
            return false;
        }
        self.files.insert(path.to_vec(), FakeFile::default());
        true
    }

    fn lz_copy(&mut self, source: &[u8], dest: &[u8]) -> i32 {
        self.copies += 1;
        let block = self
            .files
            .get(source)
            .and_then(|file| file.version_block.clone());
        self.files.entry(dest.to_vec()).or_default().version_block = block;
        self.lz_result
    }

    fn version_info_block(&mut self, path: &[u8], capacity: u32) -> Option<Vec<u8>> {
        self.version_capacities.push(capacity);
        let block = self.files.get(path)?.version_block.as_ref()?;
        let len = block.len().min(capacity as usize);
        Some(block[..len].to_vec())
    }

    fn delete_file(&mut self, path: &[u8]) -> Result<(), u32> {
        self.delete_attempts.push(path.to_vec());
        if let Some(error) = self.delete_errors.get(path) {
            return Err(*error);
        }
        match self.files.remove(path) {
            Some(_) => Ok(()),
            None => Err(ERROR_FILE_NOT_FOUND),
        }
    }

    fn move_file(&mut self, from: &[u8], to: &[u8]) -> Result<(), u32> {
        if let Some(error) = self.move_error {
            return Err(error);
        }
        let file = self.files.remove(from).ok_or(ERROR_FILE_NOT_FOUND)?;
        self.files.insert(to.to_vec(), file);
        Ok(())
    }
}
