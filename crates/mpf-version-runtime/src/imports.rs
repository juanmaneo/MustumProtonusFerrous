//! Explicit IAT imports avoid name collisions between native implementations
//! and our re-export aliases. No import library for version.dll is used.
#![allow(non_upper_case_globals)]

use crate::logic::OfStruct;
use core::ffi::c_void;

macro_rules! imports {
    ($($name:ident($($arg:ty),* $(,)?) $(-> $ret:ty)?;)+) => {
        unsafe extern "system" {
            $(
                #[link_name = concat!("__imp_", stringify!($name))]
                pub static $name: unsafe extern "system" fn($($arg),*) $(-> $ret)?;
            )+
        }
    };
}

// Supplied by kernelbase-imports.def; none resolve through our own exports.
imports! {
    DeleteFileA(*const u8) -> i32;
    GetFileAttributesA(*const u8) -> u32;
    GetFileVersionInfoA(*const u8, u32, u32, *mut c_void) -> i32;
    GetLastError() -> u32;
    GetProcessHeap() -> *mut c_void;
    GetTempFileNameA(*const u8, *const u8, u32, *mut u8) -> u32;
    HeapAlloc(*mut c_void, u32, usize) -> *mut c_void;
    HeapFree(*mut c_void, u32, *mut c_void) -> i32;
    MultiByteToWideChar(u32, u32, *const u8, i32, *mut u16, i32) -> i32;
    VerQueryValueA(*const c_void, *const u8, *mut *mut c_void, *mut u32) -> i32;
    WideCharToMultiByte(u32, u32, *const u16, i32, *mut u8, i32, *const u8, *mut i32) -> i32;
    lstrcmpiA(*const u8, *const u8) -> i32;
}

// These Wine helpers live in kernel32, not kernelbase (nor an MPF model).
imports! {
    DisableThreadLibraryCalls(*mut c_void) -> i32;
    LZOpenFileA(*mut u8, *mut OfStruct, u16) -> i32;
    LZCopy(i32, i32) -> i32;
    LZClose(i32);
    OpenFile(*const u8, *mut OfStruct, u32) -> i32;
    _lclose(i32) -> i32;
    MoveFileA(*const u8, *const u8) -> i32;
}
