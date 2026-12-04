//! Conformance checks against available Wine-built xapofx1_5 PE images.
//!
//! These tests inspect export-directory bytes only; they do not load or call the DLL.

use super::*;
use std::convert::TryInto;
use std::path::Path;

const ORACLE_PES: &[&str] = &[
    "../../target/oracle/wine-build/dlls/xapofx1_5/x86_64-windows/xapofx1_5.dll",
    "../../target/oracle/prefix/drive_c/windows/system32/xapofx1_5.dll",
    "../../target/oracle/prefix/drive_c/windows/syswow64/xapofx1_5.dll",
];

#[derive(Debug, PartialEq, Eq)]
struct PeExport {
    ordinal: u32,
    name: Option<String>,
    target: PeTarget,
}

#[derive(Debug, PartialEq, Eq)]
enum PeTarget {
    Missing,
    Code,
    Forwarder(String),
}

#[derive(Debug)]
struct PeExportTable {
    machine: u16,
    module_name: String,
    ordinal_base: u32,
    function_count: usize,
    named_export_count: usize,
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
    let length = u64::try_from(length).map_err(|_| "RVA length overflow".to_owned())?;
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
        if u64::from(delta) + length <= u64::from(section.raw_size) {
            let offset = section
                .raw_pointer
                .checked_add(delta)
                .ok_or_else(|| "section file offset overflow".to_owned())?;
            return usize::try_from(offset)
                .map_err(|_| "file offset does not fit usize".to_owned());
        }
    }

    Err(format!(
        "RVA range {rva:#x}+{length:#x} is not backed by PE data"
    ))
}

fn read_c_string(
    bytes: &[u8],
    rva: u32,
    headers_size: u32,
    sections: &[Section],
) -> Result<String, String> {
    let mut value = Vec::new();
    for index in 0..bytes.len() {
        let index = u32::try_from(index).map_err(|_| "string RVA offset overflow".to_owned())?;
        let current_rva = rva
            .checked_add(index)
            .ok_or_else(|| "string RVA overflow".to_owned())?;
        let offset = rva_to_offset(current_rva, 1, headers_size, sections)?;
        let byte = checked_slice(bytes, offset, 1)?[0];
        if byte == 0 {
            return String::from_utf8(value).map_err(|error| format!("invalid PE string: {error}"));
        }
        value.push(byte);
    }
    Err(format!("unterminated PE string at RVA {rva:#x}"))
}

fn parse_pe_exports(bytes: &[u8]) -> Result<PeExportTable, String> {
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
    let machine = read_u16(bytes, coff_offset)?;
    let section_count = usize::from(read_u16(bytes, coff_offset + 2)?);
    let optional_size = usize::from(read_u16(bytes, coff_offset + 16)?);
    let optional_offset = coff_offset
        .checked_add(20)
        .ok_or_else(|| "optional-header offset overflow".to_owned())?;
    let optional = checked_slice(bytes, optional_offset, optional_size)?;
    let (directory_count_offset, directories_offset) = match read_u16(optional, 0)? {
        0x10b => (92usize, 96usize),
        0x20b => (108usize, 112usize),
        magic => return Err(format!("unsupported optional-header magic {magic:#x}")),
    };
    if optional.len() < directories_offset + 8 || read_u32(optional, directory_count_offset)? == 0 {
        return Err("optional header has no export data directory".to_owned());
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
        .ok_or_else(|| "section-table offset overflow".to_owned())?;
    let section_table_size = section_count
        .checked_mul(40)
        .ok_or_else(|| "section-table size overflow".to_owned())?;
    let section_table = checked_slice(bytes, section_table_offset, section_table_size)?;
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
    let module_name_rva = read_u32(directory, 12)?;
    let ordinal_base = read_u32(directory, 16)?;
    let function_count = usize::try_from(read_u32(directory, 20)?)
        .map_err(|_| "function count does not fit usize".to_owned())?;
    let named_export_count = usize::try_from(read_u32(directory, 24)?)
        .map_err(|_| "name count does not fit usize".to_owned())?;
    let functions_rva = read_u32(directory, 28)?;
    let names_rva = read_u32(directory, 32)?;
    let ordinals_rva = read_u32(directory, 36)?;
    if named_export_count > function_count {
        return Err("more named exports than function slots".to_owned());
    }

    let functions_size = function_count
        .checked_mul(4)
        .ok_or_else(|| "export address table size overflow".to_owned())?;
    let names_size = named_export_count
        .checked_mul(4)
        .ok_or_else(|| "export name table size overflow".to_owned())?;
    let ordinals_size = named_export_count
        .checked_mul(2)
        .ok_or_else(|| "export ordinal table size overflow".to_owned())?;
    let functions_offset = rva_to_offset(functions_rva, functions_size, headers_size, &sections)?;
    let names_offset = rva_to_offset(names_rva, names_size, headers_size, &sections)?;
    let ordinals_offset = rva_to_offset(ordinals_rva, ordinals_size, headers_size, &sections)?;
    checked_slice(bytes, functions_offset, functions_size)?;
    checked_slice(bytes, names_offset, names_size)?;
    checked_slice(bytes, ordinals_offset, ordinals_size)?;

    let module_name = read_c_string(bytes, module_name_rva, headers_size, &sections)?;
    let mut export_names = vec![None; function_count];
    for index in 0..named_export_count {
        let name_rva = read_u32(bytes, names_offset + index * 4)?;
        let ordinal_index = usize::from(read_u16(bytes, ordinals_offset + index * 2)?);
        if ordinal_index >= function_count || export_names[ordinal_index].is_some() {
            return Err("invalid or duplicate export name ordinal".to_owned());
        }
        export_names[ordinal_index] =
            Some(read_c_string(bytes, name_rva, headers_size, &sections)?);
    }

    let mut exports = Vec::with_capacity(function_count);
    for (index, name) in export_names.into_iter().enumerate() {
        let function_rva = read_u32(bytes, functions_offset + index * 4)?;
        let ordinal = ordinal_base
            .checked_add(u32::try_from(index).map_err(|_| "export index overflow".to_owned())?)
            .ok_or_else(|| "export ordinal overflow".to_owned())?;
        let target = if function_rva == 0 {
            PeTarget::Missing
        } else if (export_rva..export_end).contains(&function_rva) {
            PeTarget::Forwarder(read_c_string(bytes, function_rva, headers_size, &sections)?)
        } else {
            PeTarget::Code
        };
        exports.push(PeExport {
            ordinal,
            name,
            target,
        });
    }

    Ok(PeExportTable {
        machine,
        module_name,
        ordinal_base,
        function_count,
        named_export_count,
        exports,
    })
}

fn assert_pe_matches_model(path: &Path, bytes: &[u8]) {
    let pe = parse_pe_exports(bytes)
        .unwrap_or_else(|error| panic!("parse oracle PE {}: {error}", path.display()));
    assert!(matches!(pe.machine, 0x014c | 0x8664), "PE machine");
    assert_eq!(
        pe.module_name,
        MODULE_NAME,
        "{} module name",
        path.display()
    );
    assert_eq!(pe.ordinal_base, 1, "{} ordinal base", path.display());
    assert_eq!(
        pe.function_count,
        EXPORTS.len(),
        "{} function count",
        path.display()
    );
    assert_eq!(
        pe.named_export_count,
        EXPORTS.len(),
        "{} named export count",
        path.display()
    );
    assert_eq!(
        pe.exports.len(),
        EXPORTS.len(),
        "{} export slots",
        path.display()
    );

    for actual in &pe.exports {
        let expected = find_by_ordinal(actual.ordinal).unwrap_or_else(|| {
            panic!(
                "unexpected PE ordinal {} in {}",
                actual.ordinal,
                path.display()
            )
        });
        assert_eq!(
            actual.name.as_deref(),
            Some(expected.name),
            "PE ordinal {} name",
            actual.ordinal
        );
        let expected_target = match expected.target {
            ExportTarget::Code => PeTarget::Code,
            ExportTarget::Forwarder(target) => PeTarget::Forwarder(target.to_owned()),
        };
        assert_eq!(
            actual.target, expected_target,
            "PE ordinal {} target",
            actual.ordinal
        );
    }
}

#[test]
fn available_oracle_pe_exports_match_the_spec_metadata() {
    let manifest_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut checked = 0;
    for relative_path in ORACLE_PES {
        let path = manifest_dir.join(relative_path);
        let bytes = match std::fs::read(&path) {
            Ok(bytes) => bytes,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => continue,
            Err(error) => panic!("read oracle PE {}: {error}", path.display()),
        };
        assert_pe_matches_model(&path, &bytes);
        checked += 1;
    }
    if checked == 0 {
        eprintln!("no xapofx1_5 oracle PE found; PE conformance check skipped");
    }
}
