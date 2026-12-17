//! Native packaging contract for Wine 11.22's data-only `apisetschema.dll`,
//! commit `9f8c4ae4d35c7ff4153267aba9618c026f5f5583`.
//!
//! `cargo xtask apisetschema-dll` builds `target/apisetschema-runtime/apisetschema.dll`
//! (x64); `--target i686-pc-windows-gnu` builds the `i686/` lane. Wine builds
//! the DLL from `apisetschema.spec` alone with `-Wb,--data-only`: no code,
//! entry point, export, import or resource. Its whole behavior is the
//! `.apiset` section (ApiSetSchema version 6) that ntdll's `load_apiset_dll`
//! maps and publishes as `PEB::ApiSetMap`, which the loader then uses to
//! resolve every `api-ms-*`/`ext-ms-*` DLL name.
//!
//! - `apisetschema.spec` is the pinned Wine source, byte for byte.
//! - [`section`] runs the `mpf-apisetschema` port of winebuild's
//!   `parse_spec_apiset` and `output_apiset_section` over it.
//! - [`coff_object`] wraps the section in a one-section COFF object, as
//!   winebuild's `flush_output_to_section(".apiset", -1, 0x40000040)` does
//!   for the linker.

pub const MODULE: &str = "apisetschema.dll";
pub const WINE_COMMIT: &str = "9f8c4ae4d35c7ff4153267aba9618c026f5f5583";
pub const SPEC: &[u8] = include_bytes!("../apisetschema.spec");
/// The section name ntdll compares with all 8 bytes.
pub const SECTION_NAME: [u8; 8] = *b".apiset\0";
/// `IMAGE_SCN_CNT_INITIALIZED_DATA | IMAGE_SCN_MEM_READ`.
pub const SECTION_CHARACTERISTICS: u32 = 0x4000_0040;
/// `IMAGE_SCN_ALIGN_4BYTES`, object files only.
const ALIGN_4: u32 = 0x0030_0000;
pub const MACHINE_AMD64: u16 = 0x8664;
pub const MACHINE_I386: u16 = 0x014c;

type Result<T> = std::result::Result<T, String>;

/// The `.apiset` section bytes for `apisetschema.spec`.
pub fn section() -> Result<Vec<u8>> {
    let schema = mpf_apisetschema::Schema::parse_spec(SPEC)
        .map_err(|e| format!("apisetschema.spec: {e:?}"))?;
    Ok(schema.section())
}

/// A COFF object holding only the `.apiset` section: no symbols, relocations
/// or line numbers.
pub fn coff_object(machine: u16) -> Result<Vec<u8>> {
    if machine != MACHINE_AMD64 && machine != MACHINE_I386 {
        return Err(format!("unsupported machine {machine:#06x}"));
    }
    let data = section()?;
    let size = u32::try_from(data.len()).map_err(|_| "section too large")?;
    let mut out = Vec::with_capacity(60 + data.len());
    out.extend(machine.to_le_bytes());
    out.extend(1u16.to_le_bytes()); // NumberOfSections
    out.extend([0u8; 12]); // TimeDateStamp, PointerToSymbolTable, NumberOfSymbols
    out.extend(0u16.to_le_bytes()); // SizeOfOptionalHeader
    out.extend(0u16.to_le_bytes()); // Characteristics
    out.extend(SECTION_NAME);
    out.extend([0u8; 8]); // VirtualSize, VirtualAddress
    out.extend(size.to_le_bytes());
    out.extend(60u32.to_le_bytes()); // PointerToRawData
    out.extend([0u8; 12]); // relocations, line numbers and their counts
    out.extend((SECTION_CHARACTERISTICS | ALIGN_4).to_le_bytes());
    out.extend(data);
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dword(b: &[u8], i: usize) -> u32 {
        u32::from_le_bytes(b[4 * i..4 * i + 4].try_into().unwrap())
    }

    #[test]
    fn section_is_a_version_6_namespace_of_672_entries() {
        let s = section().unwrap();
        assert_eq!(s.len(), 0x14450);
        assert_eq!(dword(&s, 0), 6);
        assert_eq!(dword(&s, 1) as usize, s.len());
        assert_eq!(dword(&s, 2), 0);
        assert_eq!(dword(&s, 3), 672);
        assert_eq!(dword(&s, 4), 0x1c);
        assert_eq!(dword(&s, 6), 31);
        assert_eq!(dword(&s, 5) as usize, s.len() - 672 * 8);
    }

    #[test]
    fn spec_copy_matches_the_portable_record_table() {
        assert_eq!(
            SPEC.split(|&b| b == b'\n')
                .filter(|l| !l.is_empty())
                .count(),
            672
        );
        assert_eq!(
            section().unwrap(),
            mpf_apisetschema::apisetschema().section()
        );
    }

    #[test]
    fn coff_object_has_one_aligned_read_only_data_section() {
        for machine in [MACHINE_AMD64, MACHINE_I386] {
            let o = coff_object(machine).unwrap();
            let s = section().unwrap();
            assert_eq!(u16::from_le_bytes([o[0], o[1]]), machine);
            assert_eq!(u16::from_le_bytes([o[2], o[3]]), 1);
            assert_eq!(&o[20..28], b".apiset\0");
            assert_eq!(dword(&o[20..], 4) as usize, s.len());
            assert_eq!(dword(&o[20..], 5), 60);
            assert_eq!(dword(&o[20..], 9), 0x4030_0040);
            assert_eq!(&o[60..], &s[..]);
        }
        assert!(coff_object(0xaa64).is_err());
    }
}
