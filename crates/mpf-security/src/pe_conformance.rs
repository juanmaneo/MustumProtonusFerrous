//! Conformance checks against the requested oracle `security.dll` PE export directory.
//!
//! The parser is deliberately read-only and uses checked byte slices; it does not load the PE or
//! invoke any of its forward targets.

use super::*;
use std::path::Path;

const ORACLE_DLL: &str = "../../target/oracle/wine-build/dlls/security/x86_64-windows/security.dll";

#[derive(Debug)]
struct PeExport {
    name: String,
    ordinal: u16,
    forward: String,
}

#[derive(Debug)]
struct PeExports {
    dll_name: String,
    ordinal_base: u32,
    function_count: usize,
    name_count: usize,
    exports: Vec<PeExport>,
}

#[derive(Clone, Copy)]
struct Section {
    virtual_address: u32,
    raw_size: u32,
    raw_offset: u32,
}

#[test]
fn source_declarations_and_aliases_match_the_oracle_pe() {
    let oracle_path = Path::new(env!("CARGO_MANIFEST_DIR")).join(ORACLE_DLL);
    let image = std::fs::read(&oracle_path)
        .unwrap_or_else(|error| panic!("read oracle PE {}: {error}", oracle_path.display()));
    let pe = parse_pe_exports(&image).expect("parse oracle security.dll exports");

    assert_eq!(pe.dll_name, MODULE);
    assert_eq!(pe.ordinal_base, 1);
    assert_eq!(pe.function_count, EXPORTS.len());
    assert_eq!(pe.name_count, EXPORTS.len());
    assert_eq!(pe.exports.len(), EXPORTS.len());
    assert_eq!(EXPORT_ALIASES.len(), EXPORTS.len());

    for declaration in &EXPORTS {
        let actual = pe
            .exports
            .iter()
            .find(|actual| actual.name == declaration.name)
            .unwrap_or_else(|| panic!("{} missing from oracle PE", declaration.name));
        assert_eq!(
            actual.ordinal, declaration.ordinal,
            "{} ordinal",
            declaration.name
        );
        assert_eq!(
            actual.forward, declaration.forward,
            "{} forwarder",
            declaration.name
        );

        let (target_dll, target_name) =
            split_forward(declaration.forward).expect("every security.spec export is a forwarder");
        let alias = resolve_export_alias(declaration.name).expect("declaration has alias");
        assert_eq!(alias.export_name, actual.name);
        assert_eq!(alias.ordinal, actual.ordinal);
        assert_eq!(alias.target_dll, target_dll);
        assert_eq!(alias.target_name, target_name);
        assert_eq!(
            resolve_export_alias_by_ordinal(actual.ordinal),
            Some(alias),
            "ordinal {} resolves to the same alias",
            actual.ordinal
        );
    }

    for actual in &pe.exports {
        assert!(
            export_by_name(&actual.name).is_some(),
            "unexpected oracle PE export {}",
            actual.name
        );
    }
}

fn parse_pe_exports(image: &[u8]) -> Result<PeExports, String> {
    if checked_slice(image, 0, 2)? != b"MZ" {
        return Err("missing DOS MZ signature".into());
    }
    let pe_offset = usize::try_from(read_u32(image, 0x3c)?)
        .map_err(|_| "PE header offset does not fit this platform")?;
    if checked_slice(image, pe_offset, 4)? != b"PE\0\0" {
        return Err("missing PE signature".into());
    }

    let coff_offset = pe_offset.checked_add(4).ok_or("COFF offset overflow")?;
    let machine = read_u16(image, coff_offset)?;
    if machine != 0x8664 {
        return Err(format!("expected x86-64 PE machine, got {machine:#06x}"));
    }
    let section_count = usize::from(read_u16(image, coff_offset + 2)?);
    let optional_header_size = usize::from(read_u16(image, coff_offset + 16)?);
    let optional_offset = coff_offset
        .checked_add(20)
        .ok_or("optional header offset overflow")?;
    if read_u16(image, optional_offset)? != 0x020b {
        return Err("expected PE32+ optional header".into());
    }
    if optional_header_size < 120 {
        return Err("PE32+ optional header does not contain the export data directory".into());
    }

    let export_rva = read_u32(image, optional_offset + 112)?;
    let export_size = read_u32(image, optional_offset + 116)?;
    if export_rva == 0 || export_size == 0 {
        return Err("PE has no export directory".into());
    }

    let section_table = optional_offset
        .checked_add(optional_header_size)
        .ok_or("section table offset overflow")?;
    let mut sections = Vec::with_capacity(section_count);
    for index in 0..section_count {
        let offset = section_table
            .checked_add(index.checked_mul(40).ok_or("section index overflow")?)
            .ok_or("section header offset overflow")?;
        checked_slice(image, offset, 40)?;
        sections.push(Section {
            virtual_address: read_u32(image, offset + 12)?,
            raw_size: read_u32(image, offset + 16)?,
            raw_offset: read_u32(image, offset + 20)?,
        });
    }

    let export_offset = rva_to_offset(export_rva, &sections, image)?;
    checked_slice(image, export_offset, 40)?;
    let dll_name_rva = read_u32(image, export_offset + 12)?;
    let ordinal_base = read_u32(image, export_offset + 16)?;
    let function_count = usize::try_from(read_u32(image, export_offset + 20)?)
        .map_err(|_| "function count does not fit this platform")?;
    let name_count = usize::try_from(read_u32(image, export_offset + 24)?)
        .map_err(|_| "name count does not fit this platform")?;
    let functions_rva = read_u32(image, export_offset + 28)?;
    let names_rva = read_u32(image, export_offset + 32)?;
    let ordinals_rva = read_u32(image, export_offset + 36)?;
    if function_count != name_count {
        return Err(format!(
            "{} functions but {} named exports",
            function_count, name_count
        ));
    }

    let mut seen_function = vec![false; function_count];
    let mut exports = Vec::with_capacity(name_count);
    let export_end = export_rva
        .checked_add(export_size)
        .ok_or("export directory range overflow")?;
    for name_index in 0..name_count {
        let name_table_entry = add_rva(
            names_rva,
            u32::try_from(name_index)
                .map_err(|_| "name index does not fit an RVA")?
                .checked_mul(4)
                .ok_or("name table offset overflow")?,
        )?;
        let name_rva = read_u32_at_rva(image, &sections, name_table_entry)?;
        let name = read_c_string_at_rva(image, &sections, name_rva)?;

        let ordinal_entry = add_rva(
            ordinals_rva,
            u32::try_from(name_index)
                .map_err(|_| "ordinal index does not fit an RVA")?
                .checked_mul(2)
                .ok_or("ordinal table offset overflow")?,
        )?;
        let function_index = usize::from(read_u16_at_rva(image, &sections, ordinal_entry)?);
        let seen = seen_function
            .get_mut(function_index)
            .ok_or_else(|| format!("{} has an out-of-range function index", name))?;
        if *seen {
            return Err(format!("duplicate ordinal index for {name}"));
        }
        *seen = true;

        let function_entry = add_rva(
            functions_rva,
            u32::try_from(function_index)
                .map_err(|_| "function index does not fit an RVA")?
                .checked_mul(4)
                .ok_or("function table offset overflow")?,
        )?;
        let forward_rva = read_u32_at_rva(image, &sections, function_entry)?;
        if !(export_rva..export_end).contains(&forward_rva) {
            return Err(format!("{name} is not a PE forwarder"));
        }
        let forward = read_c_string_at_rva(image, &sections, forward_rva)?;
        let ordinal = ordinal_base
            .checked_add(u32::try_from(function_index).map_err(|_| "ordinal index overflow")?)
            .ok_or("export ordinal overflow")?;
        exports.push(PeExport {
            name,
            ordinal: u16::try_from(ordinal).map_err(|_| "export ordinal does not fit u16")?,
            forward,
        });
    }
    if seen_function.iter().any(|seen| !seen) {
        return Err("PE export address table contains an unnamed function".into());
    }

    Ok(PeExports {
        dll_name: read_c_string_at_rva(image, &sections, dll_name_rva)?,
        ordinal_base,
        function_count,
        name_count,
        exports,
    })
}

fn checked_slice(image: &[u8], offset: usize, length: usize) -> Result<&[u8], String> {
    let end = offset.checked_add(length).ok_or("PE byte range overflow")?;
    image
        .get(offset..end)
        .ok_or_else(|| format!("PE byte range {offset:#x}..{end:#x} is out of bounds"))
}

fn read_u16(image: &[u8], offset: usize) -> Result<u16, String> {
    let bytes = checked_slice(image, offset, 2)?;
    Ok(u16::from_le_bytes([bytes[0], bytes[1]]))
}

fn read_u32(image: &[u8], offset: usize) -> Result<u32, String> {
    let bytes = checked_slice(image, offset, 4)?;
    Ok(u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
}

fn add_rva(rva: u32, offset: u32) -> Result<u32, String> {
    rva.checked_add(offset).ok_or("PE RVA overflow".into())
}

fn rva_to_offset(rva: u32, sections: &[Section], image: &[u8]) -> Result<usize, String> {
    for section in sections {
        let Some(delta) = rva.checked_sub(section.virtual_address) else {
            continue;
        };
        if delta >= section.raw_size {
            continue;
        }
        let raw_offset = section
            .raw_offset
            .checked_add(delta)
            .ok_or("PE raw offset overflow")?;
        let offset =
            usize::try_from(raw_offset).map_err(|_| "PE offset does not fit this platform")?;
        if offset < image.len() {
            return Ok(offset);
        }
    }
    Err(format!("RVA {rva:#x} is not backed by PE section data"))
}

fn read_u16_at_rva(image: &[u8], sections: &[Section], rva: u32) -> Result<u16, String> {
    read_u16(image, rva_to_offset(rva, sections, image)?)
}

fn read_u32_at_rva(image: &[u8], sections: &[Section], rva: u32) -> Result<u32, String> {
    read_u32(image, rva_to_offset(rva, sections, image)?)
}

fn read_c_string_at_rva(image: &[u8], sections: &[Section], rva: u32) -> Result<String, String> {
    let offset = rva_to_offset(rva, sections, image)?;
    let tail = image
        .get(offset..)
        .ok_or_else(|| format!("string RVA {rva:#x} is out of bounds"))?;
    let length = tail
        .iter()
        .position(|byte| *byte == 0)
        .ok_or_else(|| format!("unterminated string at RVA {rva:#x}"))?;
    String::from_utf8(tail[..length].to_vec())
        .map_err(|_| format!("non-UTF-8 string at RVA {rva:#x}"))
}
