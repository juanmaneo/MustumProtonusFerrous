//! Allocation-free, host-testable parts of the raw installer.
#![cfg_attr(not(windows), allow(dead_code))]

use core::ptr;

pub const MAX_PATH: usize = 260;
pub const VIFF_FORCEINSTALL: u32 = 0x0001;
pub const VIFF_DONTDELETEOLD: u32 = 0x0002;
pub const VIF_TEMPFILE: u32 = 0x0001;
pub const VIF_MISMATCH: u32 = 0x0002;
pub const VIF_SRCOLD: u32 = 0x0004;
pub const VIF_DIFFTYPE: u32 = 0x0020;
pub const VIF_WRITEPROT: u32 = 0x0040;
pub const VIF_OUTOFSPACE: u32 = 0x0100;
pub const VIF_ACCESSVIOLATION: u32 = 0x0200;
pub const VIF_SHARINGVIOLATION: u32 = 0x0400;
pub const VIF_CANNOTCREATE: u32 = 0x0800;
pub const VIF_CANNOTDELETE: u32 = 0x1000;
pub const VIF_CANNOTRENAME: u32 = 0x2000;
pub const VIF_CANNOTDELETECUR: u32 = 0x4000;
pub const VIF_OUTOFMEMORY: u32 = 0x8000;
pub const VIF_CANNOTREADSRC: u32 = 0x0001_0000;
pub const VIF_BUFFTOOSMALL: u32 = 0x0004_0000;
pub const INVALID_FILE_ATTRIBUTES: u32 = u32::MAX;
pub const FILE_ATTRIBUTE_READONLY: u32 = 1;

#[repr(C)]
pub struct OfStruct {
    c_bytes: u8,
    fixed_disk: u8,
    error: u16,
    reserved1: u16,
    reserved2: u16,
    path: [u8; 128],
}

impl OfStruct {
    pub const fn new() -> Self {
        Self {
            c_bytes: 0,
            fixed_disk: 0,
            error: 0,
            reserved1: 0,
            reserved2: 0,
            path: [0; 128],
        }
    }
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct FixedFileInfo {
    pub signature: u32,
    pub struct_version: u32,
    pub file_version_ms: u32,
    pub file_version_ls: u32,
    pub product_version_ms: u32,
    pub product_version_ls: u32,
    pub file_flags_mask: u32,
    pub file_flags: u32,
    pub file_os: u32,
    pub file_type: u32,
    pub file_subtype: u32,
    pub file_date_ms: u32,
    pub file_date_ls: u32,
}

pub fn error_to_vif(error: u32) -> u32 {
    match error {
        5 => VIF_ACCESSVIOLATION,
        32 => VIF_SHARINGVIOLATION,
        _ => 0,
    }
}

pub fn lz_error_to_vif(result: i32) -> u32 {
    match result {
        -1 | -3 | -7 | -8 => VIF_CANNOTREADSRC,
        -2 | -4 => VIF_OUTOFSPACE,
        -5 | -6 => VIF_OUTOFMEMORY,
        _ => 0,
    }
}

pub fn compare_versions(destination: &FixedFileInfo, source: &FixedFileInfo) -> u32 {
    let mut flags = 0;
    if (destination.file_version_ms, destination.file_version_ls)
        > (source.file_version_ms, source.file_version_ls)
    {
        flags |= VIF_MISMATCH | VIF_SRCOLD;
    }
    if destination.file_type != source.file_type || destination.file_subtype != source.file_subtype
    {
        flags |= VIF_MISMATCH | VIF_DIFFTYPE;
    }
    flags
}

/// The public A ABI cannot discover actual backing size; its unsafe caller
/// promises the extra NUL byte when capacity equals tail length. W supplies its
/// allocation's real size, so that same reference bug cannot corrupt our heap.
pub fn temp_name_fits(capacity: u32, tail_len: usize, backing: Option<usize>) -> bool {
    capacity as usize >= tail_len && backing.is_none_or(|size| tail_len < size)
}

#[derive(Clone, Copy)]
pub struct PathBuffer {
    pub bytes: [u8; MAX_PATH],
}

impl PathBuffer {
    /// # Safety
    /// Non-null inputs must be readable through the first NUL or MAX_PATH
    /// bytes, whichever comes first. Inputs must not overlap this new buffer.
    pub unsafe fn join(directory: *const u8, filename: *const u8) -> Option<Self> {
        unsafe {
            let directory_len = bounded_len(directory)?;
            let filename_len = bounded_len(filename)?;
            let len = directory_len.checked_add(1)?.checked_add(filename_len)?;
            if len >= MAX_PATH {
                return None;
            }
            let mut path = Self {
                bytes: [0; MAX_PATH],
            };
            ptr::copy_nonoverlapping(directory, path.bytes.as_mut_ptr(), directory_len);
            path.bytes[directory_len] = b'\\';
            ptr::copy_nonoverlapping(
                filename,
                path.bytes.as_mut_ptr().add(directory_len + 1),
                filename_len,
            );
            Some(path)
        }
    }

    pub fn len(&self) -> Option<usize> {
        self.bytes.iter().position(|&byte| byte == 0)
    }

    pub fn tail_offset(&self, len: usize) -> usize {
        self.bytes[..len]
            .iter()
            .rposition(|&byte| byte == b'\\')
            .unwrap_or(0)
    }
}

/// # Safety
/// A non-null pointer must be readable through the first NUL or MAX_PATH
/// bytes, whichever comes first. Null and unsupported lengths return None.
pub unsafe fn bounded_len(text: *const u8) -> Option<usize> {
    if text.is_null() {
        return None;
    }
    (0..MAX_PATH).find(|&index| unsafe { text.add(index).read() == 0 })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn native_layouts_are_fixed_width_not_pointer_sized() {
        assert_eq!(core::mem::size_of::<OfStruct>(), 136);
        assert_eq!(core::mem::align_of::<OfStruct>(), 2);
        assert_eq!(core::mem::size_of::<FixedFileInfo>(), 52);
        assert_eq!(core::mem::align_of::<FixedFileInfo>(), 4);
    }

    #[test]
    fn native_error_switches_preserve_ignored_errors() {
        assert_eq!(error_to_vif(5), VIF_ACCESSVIOLATION);
        assert_eq!(error_to_vif(32), VIF_SHARINGVIOLATION);
        assert_eq!(error_to_vif(2), 0);
        for error in [-1, -3, -7, -8] {
            assert_eq!(lz_error_to_vif(error), VIF_CANNOTREADSRC);
        }
        for error in [-2, -4] {
            assert_eq!(lz_error_to_vif(error), VIF_OUTOFSPACE);
        }
        for error in [-5, -6] {
            assert_eq!(lz_error_to_vif(error), VIF_OUTOFMEMORY);
        }
        for value in [0, 1, i32::MAX, -9, i32::MIN] {
            assert_eq!(lz_error_to_vif(value), 0);
        }
    }

    #[test]
    fn version_comparison_does_not_validate_signatures_or_products() {
        let destination = FixedFileInfo {
            file_version_ms: 2,
            file_version_ls: 0,
            file_type: 1,
            file_subtype: 7,
            signature: 0,
            ..FixedFileInfo::default()
        };
        let mut source = destination;
        source.signature = u32::MAX;
        source.product_version_ms = 99;
        assert_eq!(compare_versions(&destination, &source), 0);
        source.file_version_ms = 1;
        source.file_version_ls = u32::MAX;
        source.file_subtype = 8;
        assert_eq!(
            compare_versions(&destination, &source),
            VIF_MISMATCH | VIF_SRCOLD | VIF_DIFFTYPE
        );
    }

    #[test]
    fn joined_paths_keep_reference_separators_and_require_room_for_nul() {
        let path =
            unsafe { PathBuffer::join(c"C:\\src\\".as_ptr().cast(), c"file".as_ptr().cast()) }
                .unwrap();
        assert_eq!(&path.bytes[..path.len().unwrap() + 1], b"C:\\src\\\\file\0");
        assert_eq!(
            &path.bytes[path.tail_offset(path.len().unwrap())..path.len().unwrap()],
            b"\\file"
        );
        let filename = [0];
        let mut directory = [b'x'; MAX_PATH];
        directory[257] = 0;
        assert_eq!(
            unsafe { PathBuffer::join(directory.as_ptr(), filename.as_ptr()) }
                .unwrap()
                .len(),
            Some(258)
        );
        directory[257] = b'x';
        directory[258] = 0;
        assert_eq!(
            unsafe { PathBuffer::join(directory.as_ptr(), filename.as_ptr()) }
                .unwrap()
                .len(),
            Some(259)
        );
        directory[258] = b'x';
        directory[259] = 0;
        assert!(unsafe { PathBuffer::join(directory.as_ptr(), filename.as_ptr()) }.is_none());
        directory[259] = b'x';
        assert_eq!(unsafe { bounded_len(directory.as_ptr()) }, None);
        assert_eq!(unsafe { bounded_len(ptr::null()) }, None);
    }

    #[test]
    fn a_equality_uses_caller_backing_but_w_must_not_overrun_its_allocation() {
        assert!(!temp_name_fits(8, 9, None));
        assert!(temp_name_fits(9, 9, None));
        assert!(!temp_name_fits(9, 9, Some(9)));
        assert!(temp_name_fits(9, 9, Some(10)));
        assert!(temp_name_fits(10, 9, Some(10)));
        assert!(!temp_name_fits(0, 0, Some(0)));
    }
}
