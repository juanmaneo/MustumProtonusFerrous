//! Packaging metadata for Wine's data-only `dpnaddr.dll`.
//!
//! The definition follows Wine 11.22 `dlls/dpnaddr/{dpnaddr.spec,Makefile.in}`
//! at commit `9f8c4ae4d35c7ff4153267aba9618c026f5f5583`. The resource
//! reproduces the installed Wine 11.22 version data.
//!
//! `cargo xtask dpnaddr-dll --target x86_64-pc-windows-gnu` builds
//! `target/dpnaddr-runtime/dpnaddr.dll`; the `i686-pc-windows-gnu` target
//! builds `target/dpnaddr-runtime/i686/dpnaddr.dll`. The builder needs the
//! matching MinGW windres, its preprocessor, and `lld-link`; no Rust target
//! library is needed. This crate provides no executable DLL code.
//!
//! The loader resolves the forward through `dpnet.dll`; the dpnet port is
//! pending, and this DLL does not supply its behavior or guarantee resolution.
