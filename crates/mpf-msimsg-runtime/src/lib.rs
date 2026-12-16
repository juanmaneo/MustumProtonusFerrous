//! Native packaging contract for Wine 11.22's no-entry `msimsg.dll`, commit
//! `9f8c4ae4d35c7ff4153267aba9618c026f5f5583`.
//!
//! `cargo xtask msimsg-dll` builds `target/msimsg-runtime/msimsg.dll` (x64);
//! `--target i686-pc-windows-gnu` builds the `i686/` lane. There is no Rust
//! Windows code, CRT, entry point, export, or imported DLL. Unlike `vga`, the
//! image retains IMAGE_FILE_DLL and uses CUI subsystem 6.0, OS version 4.0.
//!
//! The sole resource comes from source-owned `msimsg.rc`. Wine's makedep uses
//! `wrc -u`; `tools/wrc/parser.{l,y}` therefore emits UTF-16LE raw data even
//! though the original RC literal is narrow. Both explicit NUL WORDs count
//! toward its 268-byte size. There is no VERSIONINFO resource. Native loader
//! parity requires the separate live Wine oracle, not these contract tests.

pub const MODULE: &str = "msimsg.dll";
pub const WINE_COMMIT: &str = "9f8c4ae4d35c7ff4153267aba9618c026f5f5583";
pub const RESOURCE_SOURCE: &str = include_str!("../msimsg.rc");
pub const RESOURCE_TYPE: u16 = 10;
pub const RESOURCE_ID: u16 = 1703;
pub const RESOURCE_LANGUAGE: u16 = 0x0409;
pub const RESOURCE_SIZE: usize = 268;
pub const REBOOT_PROMPT: &str = "You must simulate a Windows reboot to complete the installation of [2]. Click Yes to do this now or No if you want to restart later.";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn source_owned_resource_preserves_the_pinned_wrc_u_contract() {
        assert_eq!(MODULE, "msimsg.dll");
        assert_eq!(
            (RESOURCE_TYPE, RESOURCE_ID, RESOURCE_LANGUAGE),
            (10, 1703, 0x0409)
        );
        assert!(RESOURCE_SOURCE.contains(WINE_COMMIT));
        assert!(RESOURCE_SOURCE.contains("LANGUAGE 9, 1"));
        assert!(RESOURCE_SOURCE.contains(&format!("1703 RCDATA {{ L\"{REBOOT_PROMPT}\\0\\0\" }}")));
        assert_eq!(
            (REBOOT_PROMPT.encode_utf16().count() + 2) * 2,
            RESOURCE_SIZE
        );
        assert!(!RESOURCE_SOURCE.contains("VERSIONINFO"));
        assert!(!RESOURCE_SOURCE.contains("#include"));
    }
}
