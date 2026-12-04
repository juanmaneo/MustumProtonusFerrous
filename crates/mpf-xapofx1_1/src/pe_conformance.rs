use super::{ExportEntry, EXPORTS, MODULE_NAME};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

#[derive(Debug, PartialEq, Eq)]
struct PeExport {
    name: Option<String>,
    ordinal: u32,
    forwarder: Option<String>,
}

#[derive(Debug)]
struct PeExports {
    module_name: String,
    exports: Vec<PeExport>,
}

#[test]
fn oracle_pe_exports_match_spec_metadata() {
    let crate_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let oracle_dir = crate_dir.join("../..").join("target/oracle");
    if !oracle_dir.is_dir() {
        eprintln!(
            "skipping PE conformance: no target/oracle directory at {}",
            oracle_dir.display()
        );
        return;
    }

    let mut oracle_files = Vec::new();
    collect_oracle_dlls(&oracle_dir, &mut oracle_files)
        .unwrap_or_else(|error| panic!("failed to scan {}: {error}", oracle_dir.display()));
    oracle_files.sort();
    if oracle_files.is_empty() {
        eprintln!(
            "skipping PE conformance: no {} found under {}",
            MODULE_NAME,
            oracle_dir.display()
        );
        return;
    }

    let expected: Vec<_> = EXPORTS.iter().map(expected_export).collect();
    for path in oracle_files {
        let bytes = fs::read(&path)
            .unwrap_or_else(|error| panic!("failed to read oracle PE {}: {error}", path.display()));
        let actual = parse_exports(&bytes).unwrap_or_else(|error| {
            panic!("failed to parse oracle PE {}: {error}", path.display())
        });
        assert_eq!(
            actual.module_name,
            MODULE_NAME,
            "PE export-directory module name differs in {}",
            path.display()
        );
        assert_eq!(
            actual.exports,
            expected,
            "PE export names, ordinals, or forwarders differ in {}",
            path.display()
        );
    }
}

fn expected_export(entry: &ExportEntry) -> PeExport {
    PeExport {
        name: Some(entry.name.to_owned()),
        ordinal: entry.ordinal,
        forwarder: entry.forwarder.map(str::to_owned),
    }
}

fn collect_oracle_dlls(directory: &Path, output: &mut Vec<PathBuf>) -> io::Result<()> {
    for entry in fs::read_dir(directory)? {
        let entry = entry?;
        let path = entry.path();
        let file_type = entry.file_type()?;
        if file_type.is_dir() {
            collect_oracle_dlls(&path, output)?;
        } else if file_type.is_file()
            && path
                .file_name()
                .and_then(|name| name.to_str())
                .is_some_and(|name| name.eq_ignore_ascii_case(MODULE_NAME))
        {
            output.push(path);
        }
    }
    Ok(())
}

fn parse_exports(bytes: &[u8]) -> Result<PeExports, String> {
    let pe_offset = u32_at(bytes, 0x3c)? as usize;
    if slice_at(bytes, pe_offset, 4)? != b"PE\0\0" {
        return Err("invalid PE signature".to_owned());
    }

    let coff_offset = pe_offset + 4;
    let section_count = u16_at(bytes, coff_offset + 2)? as usize;
    let optional_size = u16_at(bytes, coff_offset + 16)? as usize;
    let optional_offset = coff_offset + 20;
    slice_at(bytes, optional_offset, optional_size)?;
    let magic = u16_at(bytes, optional_offset)?;
    let (directory_count_offset, directory_table_offset) = match magic {
        0x10b => (92, 96),
        0x20b => (108, 112),
        _ => {
            return Err(format!(
                "unsupported PE optional-header magic 0x{magic:04x}"
            ))
        }
    };
    if u32_at(bytes, optional_offset + directory_count_offset)? == 0 {
        return Err("PE has no data directories".to_owned());
    }
    let export_directory_rva = u32_at(bytes, optional_offset + directory_table_offset)?;
    let export_directory_size = u32_at(bytes, optional_offset + directory_table_offset + 4)?;
    if export_directory_rva == 0 || export_directory_size < 40 {
        return Err("PE has no valid export directory".to_owned());
    }
    let size_of_headers = u32_at(bytes, optional_offset + 60)?;

    let section_table_offset = optional_offset + optional_size;
    let mut sections = Vec::with_capacity(section_count);
    for index in 0..section_count {
        let offset = section_table_offset + index * 40;
        sections.push(Section {
            virtual_size: u32_at(bytes, offset + 8)?,
            virtual_address: u32_at(bytes, offset + 12)?,
            raw_size: u32_at(bytes, offset + 16)?,
            raw_offset: u32_at(bytes, offset + 20)?,
        });
    }

    let export_offset = rva_to_offset(export_directory_rva, size_of_headers, &sections)?;
    let module_name_rva = u32_at(bytes, export_offset + 12)?;
    let ordinal_base = u32_at(bytes, export_offset + 16)?;
    let function_count = u32_at(bytes, export_offset + 20)? as usize;
    let name_count = u32_at(bytes, export_offset + 24)? as usize;
    let functions_rva = u32_at(bytes, export_offset + 28)?;
    let names_rva = u32_at(bytes, export_offset + 32)?;
    let name_ordinals_rva = u32_at(bytes, export_offset + 36)?;
    let export_end = export_directory_rva
        .checked_add(export_directory_size)
        .ok_or_else(|| "export-directory range overflows".to_owned())?;

    let mut names_by_function = vec![Vec::new(); function_count];
    for index in 0..name_count {
        let name_rva = u32_at_rva(bytes, names_rva, index, 4, size_of_headers, &sections)?;
        let ordinal_index = u16_at_rva(
            bytes,
            name_ordinals_rva,
            index,
            2,
            size_of_headers,
            &sections,
        )? as usize;
        let names = names_by_function
            .get_mut(ordinal_index)
            .ok_or_else(|| format!("name ordinal index {ordinal_index} exceeds function table"))?;
        names.push(read_c_string_rva(
            bytes,
            name_rva,
            size_of_headers,
            &sections,
        )?);
    }

    let mut exports = Vec::new();
    for (index, names) in names_by_function.iter().enumerate() {
        let function_rva = u32_at_rva(bytes, functions_rva, index, 4, size_of_headers, &sections)?;
        if function_rva == 0 {
            continue;
        }
        let ordinal = ordinal_base
            .checked_add(index as u32)
            .ok_or_else(|| "export ordinal overflows".to_owned())?;
        let forwarder = if function_rva >= export_directory_rva && function_rva < export_end {
            Some(read_c_string_rva(
                bytes,
                function_rva,
                size_of_headers,
                &sections,
            )?)
        } else {
            None
        };
        if names.is_empty() {
            exports.push(PeExport {
                name: None,
                ordinal,
                forwarder,
            });
        } else {
            for name in names {
                exports.push(PeExport {
                    name: Some(name.clone()),
                    ordinal,
                    forwarder: forwarder.clone(),
                });
            }
        }
    }
    exports.sort_by(|left, right| {
        left.ordinal
            .cmp(&right.ordinal)
            .then_with(|| left.name.cmp(&right.name))
    });

    Ok(PeExports {
        module_name: read_c_string_rva(bytes, module_name_rva, size_of_headers, &sections)?,
        exports,
    })
}

#[derive(Clone, Copy)]
struct Section {
    virtual_size: u32,
    virtual_address: u32,
    raw_size: u32,
    raw_offset: u32,
}

fn rva_to_offset(rva: u32, size_of_headers: u32, sections: &[Section]) -> Result<usize, String> {
    if rva < size_of_headers {
        return Ok(rva as usize);
    }
    for section in sections {
        let extent = section.virtual_size.max(section.raw_size);
        let section_end = section
            .virtual_address
            .checked_add(extent)
            .ok_or_else(|| "section virtual range overflows".to_owned())?;
        if rva >= section.virtual_address && rva < section_end {
            let delta = rva - section.virtual_address;
            if delta >= section.raw_size {
                return Err(format!("RVA 0x{rva:x} is in uninitialized section data"));
            }
            return section
                .raw_offset
                .checked_add(delta)
                .map(|offset| offset as usize)
                .ok_or_else(|| "section raw offset overflows".to_owned());
        }
    }
    Err(format!("RVA 0x{rva:x} is not mapped by a PE section"))
}

fn u32_at_rva(
    bytes: &[u8],
    base_rva: u32,
    index: usize,
    element_size: u32,
    size_of_headers: u32,
    sections: &[Section],
) -> Result<u32, String> {
    let rva = indexed_rva(base_rva, index, element_size)?;
    u32_at(bytes, rva_to_offset(rva, size_of_headers, sections)?)
}

fn u16_at_rva(
    bytes: &[u8],
    base_rva: u32,
    index: usize,
    element_size: u32,
    size_of_headers: u32,
    sections: &[Section],
) -> Result<u16, String> {
    let rva = indexed_rva(base_rva, index, element_size)?;
    u16_at(bytes, rva_to_offset(rva, size_of_headers, sections)?)
}

fn indexed_rva(base_rva: u32, index: usize, element_size: u32) -> Result<u32, String> {
    let index = u32::try_from(index).map_err(|_| "PE table index overflows".to_owned())?;
    base_rva
        .checked_add(
            index
                .checked_mul(element_size)
                .ok_or_else(|| "PE table offset overflows".to_owned())?,
        )
        .ok_or_else(|| "PE table RVA overflows".to_owned())
}

fn read_c_string_rva(
    bytes: &[u8],
    rva: u32,
    size_of_headers: u32,
    sections: &[Section],
) -> Result<String, String> {
    let offset = rva_to_offset(rva, size_of_headers, sections)?;
    let remainder = bytes
        .get(offset..)
        .ok_or_else(|| format!("string RVA 0x{rva:x} is outside the PE"))?;
    let end = remainder
        .iter()
        .position(|byte| *byte == 0)
        .ok_or_else(|| format!("string at RVA 0x{rva:x} is not NUL-terminated"))?;
    String::from_utf8(remainder[..end].to_vec())
        .map_err(|_| format!("string at RVA 0x{rva:x} is not UTF-8"))
}

fn u16_at(bytes: &[u8], offset: usize) -> Result<u16, String> {
    let value = slice_at(bytes, offset, 2)?;
    Ok(u16::from_le_bytes([value[0], value[1]]))
}

fn u32_at(bytes: &[u8], offset: usize) -> Result<u32, String> {
    let value = slice_at(bytes, offset, 4)?;
    Ok(u32::from_le_bytes([value[0], value[1], value[2], value[3]]))
}

fn slice_at(bytes: &[u8], offset: usize, length: usize) -> Result<&[u8], String> {
    let end = offset
        .checked_add(length)
        .ok_or_else(|| "PE file offset overflows".to_owned())?;
    bytes
        .get(offset..end)
        .ok_or_else(|| format!("PE file range {offset}..{end} is out of bounds"))
}
