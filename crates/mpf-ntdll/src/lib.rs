//! ntdll core: NTSTATUS, RTL unicode strings, heap, critical sections,
//! object handles, and the SEH/panic exception boundary.
//!
//! Mirrors `dlls/ntdll` in the reference Wine tree (see
//! `repos/wine/dlls/ntdll/unicode.c`, `rtlstr.c`, `heap.c`, `sync.c`,
//! `om.c`, `exception.c`).

pub mod acl;
pub mod alpc;
pub mod atom;
pub mod bitmap;
pub mod change;
pub mod critical_section;
pub mod directory;
pub mod env;
pub mod error;
pub mod exception;
pub mod file;
pub mod heap;
pub mod image;
pub mod info;
pub mod large_int;
pub mod memory;
pub mod ntstatus;
pub mod object;
pub mod om;
pub mod path;
pub mod pipe;
pub mod port;
pub mod rbtree;
pub mod reg;
pub mod rtl;
pub mod rtlstr;
pub mod runtime;
pub mod security;
pub mod sid;
pub mod splay;
pub mod string;
pub mod sync;
pub mod thread;
pub mod threadpool;
pub mod time;
pub mod unicode;
pub mod unwind;
pub mod version;
pub mod virtual_memory;
pub mod wow64;
