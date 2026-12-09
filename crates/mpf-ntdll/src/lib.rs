//! ntdll core: NTSTATUS, RTL unicode strings, heap, critical sections,
//! object handles, and the SEH/panic exception boundary.
//!
//! Mirrors `dlls/ntdll` in the reference Wine tree (see
//! `repos/wine/dlls/ntdll/unicode.c`, `rtlstr.c`, `heap.c`, `sync.c`,
//! `om.c`, `exception.c`).

pub mod atom;
pub mod bitmap;
pub mod critical_section;
pub mod env;
pub mod error;
pub mod exception;
pub mod heap;
pub mod large_int;
pub mod ntstatus;
pub mod object;
pub mod om;
pub mod path;
pub mod rtl;
pub mod rtlstr;
pub mod string;
pub mod sync;
pub mod time;
pub mod unicode;
pub mod unwind;
