//! Wine 11.22 `dlls/version/version.c`, without its debug-only CRT calls.
//! Native handles stay open across the same calls and branches as the source.
#![allow(non_snake_case, clippy::too_many_arguments)]

use core::{ffi::c_void, ptr};

use crate::{imports::*, logic::*};

#[derive(Clone, Copy)]
struct InstallArgs {
    flags: u32,
    srcfilename: *const u8,
    destfilename: *const u8,
    srcdir: *const u8,
    destdir: *const u8,
    curdir: *const u8,
    tmpfile: *mut u8,
    tmpfilelen: *mut u32,
}

/// Raw `VerInstallFileA`; `version.def` supplies its public PE name and ordinal.
///
/// # Safety
/// Every input string used by the selected branch must be a readable C string.
/// `tmpfilelen` must be readable/writable when the mismatch branch uses it.
/// `tmpfile` must be readable as a C string when FORCEINSTALL uses it, and must
/// have actual writable backing for every output byte, including the NUL.
/// In particular Wine accepts capacity == strlen(temp_tail), then writes
/// strlen(temp_tail) + 1 bytes. The caller must provide that extra backing byte;
/// the advertised capacity is not itself a sufficient backing-size contract.
/// No Rust slice of the advertised capacity is constructed here.
#[unsafe(no_mangle)]
pub unsafe extern "system" fn mpf_VerInstallFileA(
    flags: u32,
    srcfilename: *const u8,
    destfilename: *const u8,
    srcdir: *const u8,
    destdir: *const u8,
    curdir: *const u8,
    tmpfile: *mut u8,
    tmpfilelen: *mut u32,
) -> u32 {
    unsafe {
        install_a(
            InstallArgs {
                flags,
                srcfilename,
                destfilename,
                srcdir,
                destdir,
                curdir,
                tmpfile,
                tmpfilelen,
            },
            None,
        )
    }
}

/// `backing` is known only for W's private ANSI temporary buffer. The exported
/// A ABI instead has the caller-backing precondition documented above.
unsafe fn install_a(args: InstallArgs, backing: Option<usize>) -> u32 {
    unsafe {
        if args.srcdir.is_null() || args.srcfilename.is_null() {
            return VIF_CANNOTREADSRC;
        }
        let Some(mut srcfn) = PathBuffer::join(args.srcdir, args.srcfilename) else {
            return VIF_CANNOTREADSRC;
        };
        let pdest = if args.destdir.is_null() || args.destdir.read() == 0 {
            args.srcdir
        } else {
            args.destdir
        };
        let Some(destfn) = PathBuffer::join(pdest, args.destfilename) else {
            return VIF_CANNOTCREATE;
        };
        // Preflight only: no extra native calls or last-error changes. Refuse an
        // unsupported stale-copy path before any destructive filesystem work.
        let current = if args.flags & VIFF_DONTDELETEOLD == 0
            && !args.curdir.is_null()
            && args.curdir.read() != 0
        {
            match PathBuffer::join(args.curdir, args.destfilename) {
                Some(path) => Some(path),
                None => return VIF_CANNOTDELETECUR,
            }
        } else {
            None
        };
        let mut ofs = OfStruct::new();
        let hfsrc = (LZOpenFileA)(srcfn.bytes.as_mut_ptr(), &mut ofs, 0 /* OF_READ */);
        if hfsrc < 0 {
            return VIF_CANNOTREADSRC;
        }
        let result = install_with_source(
            args,
            backing,
            pdest,
            &destfn,
            current.as_ref(),
            hfsrc,
            &mut ofs,
        );
        // All returns after opening the source, including FORCEINSTALL reuse,
        // close exactly this original LZ handle, after other cleanup is done.
        (LZClose)(hfsrc);
        result
    }
}

unsafe fn install_with_source(
    args: InstallArgs,
    backing: Option<usize>,
    pdest: *const u8,
    destfn: &PathBuffer,
    current: Option<&PathBuffer>,
    hfsrc: i32,
    ofs: &mut OfStruct,
) -> u32 {
    unsafe {
        let mut tmpfn = *destfn;
        let attr = (GetFileAttributesA)(tmpfn.bytes.as_ptr());
        if attr != INVALID_FILE_ATTRIBUTES && attr & FILE_ATTRIBUTE_READONLY != 0 {
            return VIF_WRITEPROT;
        }

        let mut attr = INVALID_FILE_ATTRIBUTES;
        if args.flags & VIFF_FORCEINSTALL != 0 && args.tmpfile.read() != 0 {
            let Some(reused) = PathBuffer::join(pdest, args.tmpfile) else {
                return VIF_CANNOTCREATE;
            };
            tmpfn = reused;
            attr = (GetFileAttributesA)(tmpfn.bytes.as_ptr());
        }
        // Only the new-temp branch can lead to a version mismatch. A reused
        // temp requires FORCEINSTALL, which skips version checks altogether.
        let mut tmplast = 0;
        if attr == INVALID_FILE_ATTRIBUTES {
            // Wine intentionally ignores the return. On failure its existing
            // tmpfn can still be used; retain that behavior when NUL-terminated.
            (GetTempFileNameA)(pdest, c"ver".as_ptr().cast(), 0, tmpfn.bytes.as_mut_ptr());
            let Some(len) = tmpfn.len() else {
                return VIF_CANNOTCREATE;
            };
            tmplast = tmpfn.tail_offset(len);
            let hfdst = (OpenFile)(tmpfn.bytes.as_ptr(), ofs, 0x1000 /* OF_CREATE */);
            if hfdst == -1 {
                return VIF_CANNOTCREATE;
            }
            let copied = (LZCopy)(hfsrc, hfdst);
            (_lclose)(hfdst);
            let failure = lz_error_to_vif(copied);
            if failure != 0 {
                // Wine leaves the temporary file on these early failures.
                return failure;
            }
        }

        let mut xret = if args.flags & VIFF_FORCEINSTALL == 0 {
            version_status(destfn.bytes.as_ptr(), tmpfn.bytes.as_ptr())
        } else {
            0
        };
        if xret != 0 {
            // tmpfn was bounded after GetTempFileNameA, and no intervening API
            // modifies it. No output buffer is read on this non-force branch.
            let Some(len) = tmpfn.len() else {
                return xret | VIF_CANNOTCREATE;
            };
            let tail_len = len - tmplast;
            let capacity = args.tmpfilelen.read_unaligned();
            if !temp_name_fits(capacity, tail_len, backing) {
                xret |= VIF_BUFFTOOSMALL;
                (DeleteFileA)(tmpfn.bytes.as_ptr());
            } else {
                ptr::copy_nonoverlapping(
                    tmpfn.bytes.as_ptr().add(tmplast),
                    args.tmpfile,
                    tail_len + 1,
                );
                args.tmpfilelen.write_unaligned((tail_len + 1) as u32);
                xret |= VIF_TEMPFILE;
            }
        } else {
            if (GetFileAttributesA)(destfn.bytes.as_ptr()) != INVALID_FILE_ATTRIBUTES
                && (DeleteFileA)(destfn.bytes.as_ptr()) == 0
            {
                xret |= error_to_vif((GetLastError)()) | VIF_CANNOTDELETE;
                (DeleteFileA)(tmpfn.bytes.as_ptr());
                return xret;
            }
            if let Some(curfn) = current {
                if (lstrcmpiA)(args.curdir, pdest) != 0
                    && (GetFileAttributesA)(curfn.bytes.as_ptr()) != INVALID_FILE_ATTRIBUTES
                    && (DeleteFileA)(curfn.bytes.as_ptr()) == 0
                {
                    xret |= error_to_vif((GetLastError)()) | VIF_CANNOTDELETECUR;
                }
            }
            if (MoveFileA)(tmpfn.bytes.as_ptr(), destfn.bytes.as_ptr()) == 0 {
                xret |= error_to_vif((GetLastError)()) | VIF_CANNOTRENAME;
                (DeleteFileA)(tmpfn.bytes.as_ptr());
            }
        }
        xret
    }
}

/// Native allocation flags and sizes match Wine. Initialization is deliberate:
/// a successful truncated/malformed native version read must not make Rust read
/// indeterminate bytes, and W must not read Wine's uninitialized scratch buffer.
unsafe fn allocate(size: usize) -> *mut u8 {
    unsafe {
        let buffer = (HeapAlloc)((GetProcessHeap)(), 0, size).cast::<u8>();
        if !buffer.is_null() {
            ptr::write_bytes(buffer, 0, size);
        }
        buffer
    }
}

unsafe fn release(buffer: *mut u8) {
    unsafe { (HeapFree)((GetProcessHeap)(), 0, buffer.cast()) };
}

struct VersionInfo {
    buffer: *mut u8,
    fixed: FixedFileInfo,
}

unsafe fn fetch_versioninfo(filename: *const u8) -> Option<VersionInfo> {
    unsafe {
        let mut alloclen = 1000u32;
        let mut buffer = allocate(alloclen as usize);
        if buffer.is_null() {
            return None;
        }
        loop {
            if (GetFileVersionInfoA)(filename, 0, alloclen, buffer.cast()) == 0 {
                release(buffer);
                return None;
            }
            let declared = u32::from(buffer.cast::<u16>().read_unaligned());
            if alloclen < declared {
                alloclen = declared;
                release(buffer);
                buffer = allocate(alloclen as usize);
                if buffer.is_null() {
                    return None;
                }
            } else {
                let offset = if buffer.add(0x14).cast::<u32>().read_unaligned() == 0x004f_0049 {
                    0x28
                } else {
                    0x14
                };
                // Every allocation is >= 1000 bytes, enough for either fixed
                // structure. A bad signature is only a warning in Wine: do not
                // reject it or substitute a different resource interpretation.
                let fixed = buffer.add(offset).cast::<FixedFileInfo>().read_unaligned();
                return Some(VersionInfo { buffer, fixed });
            }
        }
    }
}

unsafe fn version_status(destination: *const u8, temporary: *const u8) -> u32 {
    unsafe {
        let Some(dest) = fetch_versioninfo(destination) else {
            return 0;
        };
        let result = if let Some(source) = fetch_versioninfo(temporary) {
            let result = compare_versions(&dest.fixed, &source.fixed);
            let mut translation1: *mut c_void = ptr::null_mut();
            let mut translation2: *mut c_void = ptr::null_mut();
            let mut len1 = 40;
            let mut len2 = 40;
            let key = c"\\VarFileInfo\\Translation".as_ptr().cast();
            // These calls are observable even though Wine's language comparison
            // is still a FIXME. Preserve the native short-circuit and ordering.
            if (VerQueryValueA)(dest.buffer.cast(), key, &mut translation1, &mut len1) != 0 {
                (VerQueryValueA)(source.buffer.cast(), key, &mut translation2, &mut len2);
            }
            release(source.buffer);
            result
        } else {
            VIF_MISMATCH | VIF_SRCOLD
        };
        release(dest.buffer);
        result
    }
}

/// Raw `VerInstallFileW`, including Wine's ACP conversions and cleanup order.
///
/// # Safety
/// Non-null input strings must be readable NUL-terminated UTF-16. `tmpfilelen`
/// must be readable/writable, and `tmpfile` must be writable for its advertised
/// number of UTF-16 units (native conversion also permits sizing with count 0).
/// The caller's temporary name is intentionally NOT an input to this wrapper.
///
/// Unlike Wine, the private ANSI scratch is initialized empty. Thus successful
/// W installs deterministically convert an empty string (normally length 1),
/// and FORCEINSTALL never reuses heap garbage or the caller's temporary name.
/// W never writes past its actual private allocation on A's equality boundary.
#[unsafe(no_mangle)]
pub unsafe extern "system" fn mpf_VerInstallFileW(
    flags: u32,
    srcfilename: *const u16,
    destfilename: *const u16,
    srcdir: *const u16,
    destdir: *const u16,
    curdir: *const u16,
    tmpfile: *mut u16,
    tmpfilelen: *mut u32,
) -> u32 {
    unsafe {
        // Conversion order is srcfile, srcdir, destfile, destdir, curdir, not
        // parameter order. Null strings skip both conversion and allocation.
        let inputs = [srcfilename, srcdir, destfilename, destdir, curdir];
        let failures = [
            VIF_CANNOTREADSRC,
            VIF_CANNOTREADSRC,
            VIF_CANNOTCREATE,
            VIF_CANNOTCREATE,
            VIF_CANNOTDELETECUR,
        ];
        let mut converted = [ptr::null_mut(); 5];
        let mut ret = 0;
        for index in 0..inputs.len() {
            if !inputs[index].is_null() && ret == 0 {
                (converted[index], ret) = convert_wide(inputs[index], failures[index]);
            }
        }
        let mut scratch = ptr::null_mut();
        let mut len = 0;
        if ret == 0 {
            // The reference truncates this multiplication to UINT. Refuse wrap
            // instead of allocating a smaller buffer than the stated capacity.
            if let Some(bytes) = tmpfilelen.read_unaligned().checked_mul(2) {
                len = bytes;
                scratch = allocate(len as usize);
                if scratch.is_null() {
                    ret = VIF_OUTOFMEMORY;
                }
            } else {
                ret = VIF_OUTOFMEMORY;
            }
        }
        // HeapAlloc(0) still occurs, but its zero-sized result is never read by
        // Rust or a native string API. A local empty string supplies that case.
        let mut empty = 0u8;
        let scratch_text = if len == 0 { &mut empty } else { scratch };
        if ret == 0 {
            ret = install_a(
                InstallArgs {
                    flags,
                    srcfilename: converted[0],
                    destfilename: converted[2],
                    srcdir: converted[1],
                    destdir: converted[3],
                    curdir: converted[4],
                    tmpfile: scratch_text,
                    tmpfilelen: &mut len,
                },
                Some(if len == 0 { 1 } else { len as usize }),
            );
        }
        if ret == 0 {
            let units = (MultiByteToWideChar)(
                0, /* CP_ACP */
                0,
                scratch_text,
                -1,
                tmpfile,
                tmpfilelen.read_unaligned() as i32,
            );
            tmpfilelen.write_unaligned(units as u32);
        } else if ret & VIF_BUFFTOOSMALL != 0 {
            // Deliberately retain Wine's byte-count passthrough, not a corrected
            // UTF-16 size, and do not copy an ANSI VIF_TEMPFILE name back to W.
            tmpfilelen.write_unaligned(len);
        }
        // Even null frees and their position relative to conversions are part
        // of the native call sequence; do not substitute Drop-based cleanup.
        release(converted[0]);
        release(converted[1]);
        release(converted[2]);
        release(converted[3]);
        release(scratch);
        release(converted[4]);
        ret
    }
}

unsafe fn convert_wide(text: *const u16, failure: u32) -> (*mut u8, u32) {
    unsafe {
        let len = (WideCharToMultiByte)(
            0, /* CP_ACP */
            0,
            text,
            -1,
            ptr::null_mut(),
            0,
            ptr::null(),
            ptr::null_mut(),
        );
        let buffer = allocate(len as usize);
        if buffer.is_null() {
            return (buffer, VIF_OUTOFMEMORY);
        }
        let written = (WideCharToMultiByte)(
            0, /* CP_ACP */
            0,
            text,
            -1,
            buffer,
            len,
            ptr::null(),
            ptr::null_mut(),
        );
        if len == 0 || written == 0 {
            // Wine would pass an uninitialized/zero-sized result to A. Keep the
            // allocation for ordered cleanup but fail the affected operation.
            (buffer, failure)
        } else {
            (buffer, 0)
        }
    }
}
