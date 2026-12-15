//! Explicit IAT imports avoid name collisions between native implementations
//! and our re-export aliases. No import library for version.dll is used.
#![allow(non_upper_case_globals)]

use crate::logic::OfStruct;
use core::ffi::c_void;

macro_rules! imports {
    ($($name:ident($($arg:ty),* $(,)?) $(-> $ret:ty)? => $bytes:literal;)+) => {
        unsafe extern "system" {
            $(
                #[cfg_attr(target_arch = "x86_64", link_name = concat!("__imp_", stringify!($name)))]
                // LLVM adds the leading COFF underscore to this Rust static.
                #[cfg_attr(target_arch = "x86", link_name = concat!("_imp__", stringify!($name), "@", stringify!($bytes)))]
                pub static $name: unsafe extern "system" fn($($arg),*) $(-> $ret)?;
            )+
        }
    };
}

// Supplied by kernelbase-imports[-i686].def; none resolve through our own exports.
// Each trailing value is the i686 stdcall argument size in bytes.
imports! {
    DeleteFileA(*const u8) -> i32 => 4;
    GetFileAttributesA(*const u8) -> u32 => 4;
    GetFileVersionInfoA(*const u8, u32, u32, *mut c_void) -> i32 => 16;
    GetLastError() -> u32 => 0;
    GetProcessHeap() -> *mut c_void => 0;
    GetTempFileNameA(*const u8, *const u8, u32, *mut u8) -> u32 => 16;
    HeapAlloc(*mut c_void, u32, usize) -> *mut c_void => 12;
    HeapFree(*mut c_void, u32, *mut c_void) -> i32 => 12;
    MultiByteToWideChar(u32, u32, *const u8, i32, *mut u16, i32) -> i32 => 24;
    VerQueryValueA(*const c_void, *const u8, *mut *mut c_void, *mut u32) -> i32 => 16;
    WideCharToMultiByte(u32, u32, *const u16, i32, *mut u8, i32, *const u8, *mut i32) -> i32 => 32;
    lstrcmpiA(*const u8, *const u8) -> i32 => 8;
}

// These Wine helpers live in kernel32, not kernelbase (nor an MPF model).
imports! {
    DisableThreadLibraryCalls(*mut c_void) -> i32 => 4;
    LZOpenFileA(*mut u8, *mut OfStruct, u16) -> i32 => 12;
    LZCopy(i32, i32) -> i32 => 8;
    LZClose(i32) => 4;
    OpenFile(*const u8, *mut OfStruct, u32) -> i32 => 12;
    _lclose(i32) -> i32 => 4;
    MoveFileA(*const u8, *const u8) -> i32 => 8;
}
