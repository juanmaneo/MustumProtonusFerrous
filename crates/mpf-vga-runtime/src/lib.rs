//! Packaging contract for Wine 11.22's data-only `vga.dll` at commit
//! `9f8c4ae4d35c7ff4153267aba9618c026f5f5583`.
//!
//! `cargo xtask vga-dll` builds `target/vga-runtime/vga.dll` (x64);
//! `--target i686-pc-windows-gnu` builds `target/vga-runtime/i686/vga.dll`.
//! The builder uses source-owned `vga.rc`, matching MinGW windres and lld-link,
//! with checked PE normalization. No Windows Rust libraries, CRT, DLL entry
//! point, exports, imports or executable code are needed. This is a native-
//! subsystem resource image with IMAGE_FILE_DLL clear, not a VGA driver.
//!
//! The resource follows `dlls/vga/Makefile.in`, `tools/makedep.c` and
//! `include/common.ver`; winebuild's data-only/native behavior is specified by
//! `tools/winebuild/{main,spec32}.c`. Runtime parity requires the separate live
//! loader/resource oracle; these constants are not conformance evidence.

pub const MODULE: &str = "vga.dll";
pub const WINE_COMMIT: &str = "9f8c4ae4d35c7ff4153267aba9618c026f5f5583";
pub const VERSION: [u16; 4] = [6, 1, 7600, 16385];
pub const VERSION_RESOURCE: &str = include_str!("../vga.rc");

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn source_owned_resource_has_pinned_version_and_identity() {
        assert_eq!(MODULE, "vga.dll");
        assert_eq!(VERSION, [6, 1, 7600, 16385]);
        assert!(VERSION_RESOURCE.contains(WINE_COMMIT));
        for field in [
            "LANGUAGE 0, 0",
            "FILEVERSION 6,1,7600,16385",
            "PRODUCTVERSION 6,1,7600,16385",
            "FILETYPE 0x2L",
            "VALUE \"FileDescription\", \"Wine vga\"",
            "VALUE \"ProductName\", \"Wine 11.22\"",
            "VALUE \"InternalName\", \"vga.dll\"",
            "VALUE \"OriginalFilename\", \"vga.dll\"",
            "VALUE \"Translation\", 0x0409, 1200",
        ] {
            assert!(VERSION_RESOURCE.contains(field), "missing {field}");
        }
        assert!(!VERSION_RESOURCE.contains("RCDATA"));
        assert!(!VERSION_RESOURCE.contains("#include"));
    }
}
