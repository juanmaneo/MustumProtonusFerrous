//! Compares the modeled forwarders with the real x86-64 Wine PE export directory.

use std::path::PathBuf;

use mpf_shfolder::{Export, EXPORTS, MODULE_NAME};

#[derive(Debug, PartialEq, Eq)]
struct PeExport {
    names: Vec<String>,
    ordinal: u32,
    forwarder: Option<String>,
}

#[derive(Debug, PartialEq, Eq)]
struct PeInventory {
    module_name: String,
    exports: Vec<PeExport>,
}

#[derive(Clone, Copy)]
struct Section {
    virtual_address: u32,
    raw_offset: u32,
    raw_size: u32,
}

#[test]
fn modeled_exports_match_the_built_wine_pe_exactly() {
    let repo_root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let dll = repo_root.join("target/oracle/wine-build/dlls/shfolder/x86_64-windows/shfolder.dll");
    let bytes = std::fs::read(&dll).unwrap_or_else(|error| {
        panic!("could not read Wine PE fixture {}: {error}", dll.display())
    });
    let actual =
        parse_pe_exports(&bytes).expect("Wine shfolder.dll should have a valid PE export table");

    assert_eq!(actual.module_name, MODULE_NAME);
    let expected = expected_inventory(&EXPORTS);
    assert_eq!(actual.exports, expected);
}

fn expected_inventory(exports: &[Export]) -> Vec<PeExport> {
    let mut expected: Vec<_> = exports
        .iter()
        .map(|export| PeExport {
            names: vec![export.name.to_owned()],
            ordinal: export.ordinal,
            forwarder: Some(export.forward.to_owned()),
        })
        .collect();
    expected.sort_by_key(|export| export.ordinal);
    expected
}

fn parse_pe_exports(bytes: &[u8]) -> Result<PeInventory, String> {
    if checked_slice(bytes, 0, 2, "DOS signature")? != b"MZ" {
        return Err("missing MZ signature".to_owned());
    }
    let pe_offset = usize::try_from(read_u32(bytes, 0x3c, "PE header offset")?)
        .map_err(|_| "PE header offset does not fit this platform".to_owned())?;
    if checked_slice(bytes, pe_offset, 4, "PE signature")? != b"PE\0\0" {
        return Err("missing PE signature".to_owned());
    }

    let file_header = checked_add(pe_offset, 4, "COFF file header")?;
    let machine = read_u16(bytes, file_header, "COFF machine")?;
    if machine != 0x8664 {
        return Err(format!(
            "expected x86-64 machine 0x8664, got {machine:#06x}"
        ));
    }
    let section_count = usize::from(read_u16(
        bytes,
        checked_add(file_header, 2, "section count field")?,
        "section count",
    )?);
    let optional_size = usize::from(read_u16(
        bytes,
        checked_add(file_header, 16, "optional-header size field")?,
        "optional-header size",
    )?);
    let optional_header = checked_add(file_header, 20, "optional header")?;
    if read_u16(bytes, optional_header, "optional-header magic")? != 0x20b {
        return Err("expected a PE32+ optional header".to_owned());
    }
    if optional_size < 120 {
        return Err(format!(
            "optional header is too short for export directory: {optional_size} bytes"
        ));
    }
    let size_of_headers = read_u32(
        bytes,
        checked_add(optional_header, 60, "SizeOfHeaders field")?,
        "SizeOfHeaders",
    )?;
    let directory_count = read_u32(
        bytes,
        checked_add(optional_header, 108, "number-of-directories field")?,
        "number of data directories",
    )?;
    if directory_count == 0 {
        return Err("PE has no data directories".to_owned());
    }
    let export_directory_entry = checked_add(optional_header, 112, "export data-directory entry")?;
    let export_rva = read_u32(bytes, export_directory_entry, "export directory RVA")?;
    let export_size = read_u32(
        bytes,
        checked_add(export_directory_entry, 4, "export directory size field")?,
        "export directory size",
    )?;
    if export_rva == 0 || export_size < 40 {
        return Err(format!(
            "invalid export data directory RVA={export_rva:#x}, size={export_size}"
        ));
    }

    let section_table = checked_add(optional_header, optional_size, "section table")?;
    let section_bytes = section_count
        .checked_mul(40)
        .ok_or_else(|| "section table size overflow".to_owned())?;
    checked_slice(bytes, section_table, section_bytes, "section table")?;
    let mut sections = Vec::with_capacity(section_count);
    for index in 0..section_count {
        let header = checked_add(
            section_table,
            index
                .checked_mul(40)
                .ok_or_else(|| "section header offset overflow".to_owned())?,
            "section header",
        )?;
        sections.push(Section {
            virtual_address: read_u32(
                bytes,
                checked_add(header, 12, "section virtual-address field")?,
                "section virtual address",
            )?,
            raw_size: read_u32(
                bytes,
                checked_add(header, 16, "section raw-size field")?,
                "section raw size",
            )?,
            raw_offset: read_u32(
                bytes,
                checked_add(header, 20, "section raw-offset field")?,
                "section raw offset",
            )?,
        });
    }

    let rva_offset = |rva| rva_to_offset(bytes, rva, size_of_headers, &sections);
    let export_offset = rva_offset(export_rva)?;
    checked_slice(bytes, export_offset, 40, "export directory")?;
    let module_name_rva = read_u32(
        bytes,
        checked_add(export_offset, 12, "export name field")?,
        "export DLL-name RVA",
    )?;
    let ordinal_base = read_u32(
        bytes,
        checked_add(export_offset, 16, "ordinal base field")?,
        "ordinal base",
    )?;
    let function_count = read_u32(
        bytes,
        checked_add(export_offset, 20, "function count field")?,
        "number of functions",
    )?;
    let name_count = read_u32(
        bytes,
        checked_add(export_offset, 24, "name count field")?,
        "number of names",
    )?;
    let functions_rva = read_u32(
        bytes,
        checked_add(export_offset, 28, "function table field")?,
        "function table RVA",
    )?;
    let names_rva = read_u32(
        bytes,
        checked_add(export_offset, 32, "name table field")?,
        "name table RVA",
    )?;
    let name_ordinals_rva = read_u32(
        bytes,
        checked_add(export_offset, 36, "name-ordinal table field")?,
        "name-ordinal table RVA",
    )?;

    let functions_offset = array_offset(
        bytes,
        &rva_offset,
        functions_rva,
        function_count,
        4,
        "export address table",
    )?;
    let names_offset = array_offset(
        bytes,
        &rva_offset,
        names_rva,
        name_count,
        4,
        "export name table",
    )?;
    let name_ordinals_offset = array_offset(
        bytes,
        &rva_offset,
        name_ordinals_rva,
        name_count,
        2,
        "export name-ordinal table",
    )?;
    let function_count = usize::try_from(function_count)
        .map_err(|_| "function count does not fit this platform".to_owned())?;
    let name_count = usize::try_from(name_count)
        .map_err(|_| "name count does not fit this platform".to_owned())?;
    let mut names_by_function = vec![Vec::new(); function_count];
    for name_index in 0..name_count {
        let name_rva = read_u32(
            bytes,
            checked_add(
                names_offset,
                name_index
                    .checked_mul(4)
                    .ok_or_else(|| "name-table index overflow".to_owned())?,
                "export name entry",
            )?,
            "export name RVA",
        )?;
        let function_index = usize::from(read_u16(
            bytes,
            checked_add(
                name_ordinals_offset,
                name_index
                    .checked_mul(2)
                    .ok_or_else(|| "name-ordinal index overflow".to_owned())?,
                "export name-ordinal entry",
            )?,
            "export name ordinal index",
        )?);
        let names = names_by_function.get_mut(function_index).ok_or_else(|| {
            format!("name ordinal index {function_index} exceeds function count {function_count}")
        })?;
        names.push(read_c_string(bytes, rva_offset(name_rva)?, "export name")?);
    }

    let export_end = export_rva
        .checked_add(export_size)
        .ok_or_else(|| "export directory RVA range overflow".to_owned())?;
    let mut exports = Vec::new();
    for (function_index, names_for_function) in names_by_function.iter_mut().enumerate() {
        let function_rva = read_u32(
            bytes,
            checked_add(
                functions_offset,
                function_index
                    .checked_mul(4)
                    .ok_or_else(|| "function-table index overflow".to_owned())?,
                "export address entry",
            )?,
            "export function RVA",
        )?;
        if function_rva == 0 {
            if !names_for_function.is_empty() {
                return Err(format!(
                    "named export ordinal index {function_index} has a zero function RVA"
                ));
            }
            continue;
        }
        let ordinal = ordinal_base
            .checked_add(
                u32::try_from(function_index)
                    .map_err(|_| "function index exceeds u32".to_owned())?,
            )
            .ok_or_else(|| "export ordinal overflow".to_owned())?;
        let forwarder = if function_rva >= export_rva && function_rva < export_end {
            Some(read_c_string(
                bytes,
                rva_offset(function_rva)?,
                "export forwarder",
            )?)
        } else {
            None
        };
        let mut names = std::mem::take(names_for_function);
        names.sort();
        exports.push(PeExport {
            names,
            ordinal,
            forwarder,
        });
    }
    exports.sort_by_key(|export| export.ordinal);

    Ok(PeInventory {
        module_name: read_c_string(bytes, rva_offset(module_name_rva)?, "export DLL name")?,
        exports,
    })
}

fn array_offset<F>(
    bytes: &[u8],
    rva_offset: &F,
    rva: u32,
    count: u32,
    element_size: usize,
    label: &str,
) -> Result<usize, String>
where
    F: Fn(u32) -> Result<usize, String>,
{
    if count == 0 {
        return Ok(0);
    }
    let count =
        usize::try_from(count).map_err(|_| format!("{label} count does not fit this platform"))?;
    let byte_len = count
        .checked_mul(element_size)
        .ok_or_else(|| format!("{label} size overflow"))?;
    let offset = rva_offset(rva)?;
    checked_slice(bytes, offset, byte_len, label)?;
    Ok(offset)
}

fn rva_to_offset(
    bytes: &[u8],
    rva: u32,
    size_of_headers: u32,
    sections: &[Section],
) -> Result<usize, String> {
    if rva < size_of_headers {
        let offset =
            usize::try_from(rva).map_err(|_| "header RVA does not fit this platform".to_owned())?;
        checked_slice(bytes, offset, 1, "header RVA")?;
        return Ok(offset);
    }
    for section in sections {
        let Some(delta) = rva.checked_sub(section.virtual_address) else {
            continue;
        };
        if delta >= section.raw_size {
            continue;
        }
        let offset = section
            .raw_offset
            .checked_add(delta)
            .ok_or_else(|| "section RVA-to-file offset overflow".to_owned())?;
        let offset = usize::try_from(offset)
            .map_err(|_| "section file offset does not fit this platform".to_owned())?;
        checked_slice(bytes, offset, 1, "section RVA")?;
        return Ok(offset);
    }
    Err(format!("RVA {rva:#x} does not map to file data"))
}

fn read_c_string(bytes: &[u8], offset: usize, label: &str) -> Result<String, String> {
    let tail = bytes
        .get(offset..)
        .ok_or_else(|| format!("{label} offset {offset:#x} is outside the file"))?;
    let length = tail
        .iter()
        .position(|byte| *byte == 0)
        .ok_or_else(|| format!("{label} is not NUL-terminated"))?;
    String::from_utf8(tail[..length].to_vec())
        .map_err(|error| format!("{label} is not UTF-8/ASCII: {error}"))
}

fn read_u16(bytes: &[u8], offset: usize, label: &str) -> Result<u16, String> {
    let data = checked_slice(bytes, offset, 2, label)?;
    Ok(u16::from_le_bytes([data[0], data[1]]))
}

fn read_u32(bytes: &[u8], offset: usize, label: &str) -> Result<u32, String> {
    let data = checked_slice(bytes, offset, 4, label)?;
    Ok(u32::from_le_bytes([data[0], data[1], data[2], data[3]]))
}

fn checked_add(offset: usize, amount: usize, label: &str) -> Result<usize, String> {
    offset
        .checked_add(amount)
        .ok_or_else(|| format!("{label} offset overflow"))
}

fn checked_slice<'a>(
    bytes: &'a [u8],
    offset: usize,
    length: usize,
    label: &str,
) -> Result<&'a [u8], String> {
    let end = checked_add(offset, length, label)?;
    bytes
        .get(offset..end)
        .ok_or_else(|| format!("{label} range {offset:#x}..{end:#x} is outside the file"))
}
