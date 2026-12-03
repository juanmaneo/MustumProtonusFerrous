//! Safe conformance checks against the x86-64 oracle PE's export directory.
//!
//! This reads the PE bytes only; no DLL exports are loaded or called.

use super::*;
use std::convert::TryInto;
use std::fs;
use std::path::PathBuf;

const ORACLE_PE: &str = "../../target/oracle/wine-build/dlls/icmp/x86_64-windows/icmp.dll";

#[derive(Debug, PartialEq, Eq)]
struct PeExport {
    ordinal: u16,
    name: String,
    forwarder: String,
}

#[derive(Debug, PartialEq, Eq)]
struct PeExportTable {
    module_name: String,
    ordinal_base: u16,
    exports: Vec<PeExport>,
}

#[derive(Clone, Copy)]
struct Section {
    virtual_address: u32,
    raw_size: u32,
    raw_pointer: u32,
}

fn checked_slice(bytes: &[u8], offset: usize, length: usize) -> Result<&[u8], String> {
    let end = offset
        .checked_add(length)
        .ok_or_else(|| "file offset overflow".to_owned())?;
    bytes
        .get(offset..end)
        .ok_or_else(|| format!("file range {offset:#x}..{end:#x} is out of bounds"))
}

fn read_u16(bytes: &[u8], offset: usize) -> Result<u16, String> {
    Ok(u16::from_le_bytes(
        checked_slice(bytes, offset, 2)?
            .try_into()
            .expect("two-byte slice"),
    ))
}

fn read_u32(bytes: &[u8], offset: usize) -> Result<u32, String> {
    Ok(u32::from_le_bytes(
        checked_slice(bytes, offset, 4)?
            .try_into()
            .expect("four-byte slice"),
    ))
}

fn rva_to_offset(
    rva: u32,
    length: usize,
    headers_size: u32,
    sections: &[Section],
) -> Result<usize, String> {
    let length = u64::try_from(length).map_err(|_| "RVA range length overflow".to_owned())?;
    let end = u64::from(rva) + length;

    if rva < headers_size {
        if end <= u64::from(headers_size) {
            return usize::try_from(rva).map_err(|_| "header RVA does not fit usize".to_owned());
        }
        return Err("RVA range crosses the PE headers boundary".to_owned());
    }

    for section in sections {
        let Some(delta) = rva.checked_sub(section.virtual_address) else {
            continue;
        };
        let section_end = u64::from(delta) + length;
        if section_end <= u64::from(section.raw_size) {
            let file_offset = section
                .raw_pointer
                .checked_add(delta)
                .ok_or_else(|| "section file offset overflow".to_owned())?;
            return usize::try_from(file_offset)
                .map_err(|_| "section file offset does not fit usize".to_owned());
        }
    }

    Err(format!(
        "RVA range {rva:#x}+{length:#x} is not backed by PE data"
    ))
}

fn read_c_string(
    bytes: &[u8],
    rva: u32,
    max_length: u32,
    headers_size: u32,
    sections: &[Section],
) -> Result<String, String> {
    let mut value = Vec::new();
    for index in 0..max_length {
        let current_rva = rva
            .checked_add(index)
            .ok_or_else(|| "string RVA overflow".to_owned())?;
        let offset = rva_to_offset(current_rva, 1, headers_size, sections)?;
        let byte = checked_slice(bytes, offset, 1)?[0];
        if byte == 0 {
            return String::from_utf8(value)
                .map_err(|error| format!("non-UTF-8 PE string: {error}"));
        }
        value.push(byte);
    }
    Err(format!("unterminated PE string at RVA {rva:#x}"))
}

fn read_pe_exports(bytes: &[u8]) -> Result<PeExportTable, String> {
    if checked_slice(bytes, 0, 2)? != b"MZ" {
        return Err("missing DOS signature".to_owned());
    }
    let pe_offset = usize::try_from(read_u32(bytes, 0x3c)?)
        .map_err(|_| "PE header offset does not fit usize".to_owned())?;
    if checked_slice(bytes, pe_offset, 4)? != b"PE\0\0" {
        return Err("missing PE signature".to_owned());
    }

    let coff_offset = pe_offset
        .checked_add(4)
        .ok_or_else(|| "COFF header offset overflow".to_owned())?;
    if read_u16(bytes, coff_offset)? != 0x8664 {
        return Err("oracle PE is not x86-64".to_owned());
    }
    let section_count = usize::from(read_u16(bytes, coff_offset + 2)?);
    let optional_size = usize::from(read_u16(bytes, coff_offset + 16)?);
    let optional_offset = coff_offset
        .checked_add(20)
        .ok_or_else(|| "optional header offset overflow".to_owned())?;
    let optional = checked_slice(bytes, optional_offset, optional_size)?;
    let magic = read_u16(optional, 0)?;
    let (directory_count_offset, directories_offset) = match magic {
        0x20b => (108usize, 112usize),
        0x10b => (92usize, 96usize),
        _ => return Err(format!("unsupported PE optional-header magic {magic:#x}")),
    };
    if optional.len() < directories_offset + 8 {
        return Err("optional header has no export data directory".to_owned());
    }
    if read_u32(optional, directory_count_offset)? == 0 {
        return Err("PE has no data directories".to_owned());
    }
    let export_rva = read_u32(optional, directories_offset)?;
    let export_size = read_u32(optional, directories_offset + 4)?;
    if export_rva == 0 || export_size < 40 {
        return Err("PE has no complete export directory".to_owned());
    }
    let export_end = export_rva
        .checked_add(export_size)
        .ok_or_else(|| "export directory RVA range overflow".to_owned())?;
    let headers_size = read_u32(optional, 60)?;

    let section_table_offset = optional_offset
        .checked_add(optional_size)
        .ok_or_else(|| "section table offset overflow".to_owned())?;
    let section_table_length = section_count
        .checked_mul(40)
        .ok_or_else(|| "section table size overflow".to_owned())?;
    let section_table = checked_slice(bytes, section_table_offset, section_table_length)?;
    let mut sections = Vec::with_capacity(section_count);
    for index in 0..section_count {
        let offset = index * 40;
        sections.push(Section {
            virtual_address: read_u32(section_table, offset + 12)?,
            raw_size: read_u32(section_table, offset + 16)?,
            raw_pointer: read_u32(section_table, offset + 20)?,
        });
    }

    let export_offset = rva_to_offset(export_rva, 40, headers_size, &sections)?;
    let directory = checked_slice(bytes, export_offset, 40)?;
    let dll_name_rva = read_u32(directory, 12)?;
    let ordinal_base = read_u32(directory, 16)?;
    let function_count = usize::try_from(read_u32(directory, 20)?)
        .map_err(|_| "export function count does not fit usize".to_owned())?;
    let name_count = usize::try_from(read_u32(directory, 24)?)
        .map_err(|_| "export name count does not fit usize".to_owned())?;
    let functions_rva = read_u32(directory, 28)?;
    let names_rva = read_u32(directory, 32)?;
    let ordinals_rva = read_u32(directory, 36)?;
    if function_count == 0 || name_count != function_count {
        return Err("icmp PE must have one name for every export address".to_owned());
    }

    let functions_length = function_count
        .checked_mul(4)
        .ok_or_else(|| "export address table size overflow".to_owned())?;
    let names_length = name_count
        .checked_mul(4)
        .ok_or_else(|| "export name table size overflow".to_owned())?;
    let ordinals_length = name_count
        .checked_mul(2)
        .ok_or_else(|| "export ordinal table size overflow".to_owned())?;
    let functions_offset = rva_to_offset(functions_rva, functions_length, headers_size, &sections)?;
    let names_offset = rva_to_offset(names_rva, names_length, headers_size, &sections)?;
    let ordinals_offset = rva_to_offset(ordinals_rva, ordinals_length, headers_size, &sections)?;
    checked_slice(bytes, functions_offset, functions_length)?;
    checked_slice(bytes, names_offset, names_length)?;
    checked_slice(bytes, ordinals_offset, ordinals_length)?;

    let module_name = read_c_string(bytes, dll_name_rva, 260, headers_size, &sections)?;
    let mut export_names: Vec<Option<String>> = vec![None; function_count];
    for index in 0..name_count {
        let name_rva = read_u32(bytes, names_offset + index * 4)?;
        let ordinal_index = usize::from(read_u16(bytes, ordinals_offset + index * 2)?);
        if ordinal_index >= function_count || export_names[ordinal_index].is_some() {
            return Err("invalid or duplicate export name ordinal".to_owned());
        }
        export_names[ordinal_index] = Some(read_c_string(
            bytes,
            name_rva,
            512,
            headers_size,
            &sections,
        )?);
    }

    let ordinal_base = u16::try_from(ordinal_base)
        .map_err(|_| "export ordinal base does not fit u16".to_owned())?;
    let mut exports = Vec::with_capacity(function_count);
    for (index, name) in export_names.into_iter().enumerate() {
        let name = name.ok_or_else(|| format!("export address slot {index} has no name"))?;
        let function_rva = read_u32(bytes, functions_offset + index * 4)?;
        if function_rva < export_rva || function_rva >= export_end {
            return Err(format!("export {name} is not a forwarder string"));
        }
        let ordinal = u32::from(ordinal_base)
            .checked_add(u32::try_from(index).map_err(|_| "export index overflow".to_owned())?)
            .ok_or_else(|| "export ordinal overflow".to_owned())?;
        let ordinal =
            u16::try_from(ordinal).map_err(|_| "export ordinal does not fit u16".to_owned())?;
        exports.push(PeExport {
            ordinal,
            name,
            forwarder: read_c_string(
                bytes,
                function_rva,
                export_end - function_rva,
                headers_size,
                &sections,
            )?,
        });
    }

    Ok(PeExportTable {
        module_name,
        ordinal_base,
        exports,
    })
}

#[test]
fn oracle_pe_exports_match_safe_forwarder_model() {
    let oracle_path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(ORACLE_PE);
    let bytes = fs::read(&oracle_path)
        .unwrap_or_else(|error| panic!("read oracle PE {}: {error}", oracle_path.display()));
    let pe = read_pe_exports(&bytes).expect("parse icmp oracle PE export directory");
    let model = exports();

    assert_eq!(pe.module_name, ICMP_DLL_NAME);
    assert_eq!(pe.ordinal_base, ICMP_ORDINAL_BASE);
    assert_eq!(pe.exports.len(), ICMP_EXPORT_COUNT);
    assert_eq!(model.len(), ICMP_EXPORT_COUNT);

    for (index, actual) in pe.exports.iter().enumerate() {
        let expected_ordinal = ICMP_ORDINAL_BASE + index as u16;
        assert_eq!(actual.ordinal, expected_ordinal);
        let expected = export_by_ordinal(actual.ordinal).expect("ordinal is modeled");
        assert_eq!(
            actual.name, expected.name,
            "ordinal {} name",
            actual.ordinal
        );
        assert_eq!(
            actual.forwarder, expected.forward,
            "{} forwarder",
            actual.name
        );

        let by_name = export_by_name(&actual.name).expect("PE name is modeled");
        assert_eq!(by_name.ordinal, actual.ordinal);
        assert_eq!(by_name.forward, actual.forwarder);
        let target = by_name
            .forward_target()
            .expect("model target is structured");
        assert_eq!(target.module, "iphlpapi");
        assert_eq!(target.symbol, actual.name);
    }

    assert_eq!(export_by_name("not_an_icmp_export"), None);
    assert_eq!(export_by_name("icmpclosehandle"), None);
    assert_eq!(export_by_ordinal(0), None);
    assert_eq!(
        export_by_ordinal(ICMP_ORDINAL_BASE + ICMP_EXPORT_COUNT as u16),
        None
    );
}
