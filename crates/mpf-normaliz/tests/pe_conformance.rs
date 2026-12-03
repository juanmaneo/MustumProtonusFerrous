//! Compare the complete Rust export/forwarder model with the Wine-built normaliz.dll PE.

use mpf_normaliz::{
    find_export, find_export_by_ordinal, forward_target, forward_target_by_ordinal, forwarder,
    forwarder_by_ordinal, ordinal, EXPORTS, ORDINAL_BASE,
};
use std::convert::TryInto;

const ORACLE_PATH: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../target/oracle/wine-build/dlls/normaliz/x86_64-windows/normaliz.dll"
);

#[derive(Clone, Copy)]
struct Section {
    virtual_address: u32,
    raw_size: u32,
    raw_offset: u32,
}

struct PeExports {
    ordinal_base: u32,
    number_of_functions: u32,
    number_of_names: u32,
    entries: Vec<PeExport>,
}

struct PeExport {
    name: String,
    ordinal: u32,
    forwarder: Option<String>,
}

fn u16_at(data: &[u8], offset: usize) -> Result<u16, String> {
    let bytes = data
        .get(offset..offset.checked_add(2).ok_or("offset overflow")?)
        .ok_or_else(|| format!("u16 at file offset {offset:#x} is out of bounds"))?;
    Ok(u16::from_le_bytes(
        bytes.try_into().map_err(|_| "invalid u16 slice")?,
    ))
}

fn u32_at(data: &[u8], offset: usize) -> Result<u32, String> {
    let bytes = data
        .get(offset..offset.checked_add(4).ok_or("offset overflow")?)
        .ok_or_else(|| format!("u32 at file offset {offset:#x} is out of bounds"))?;
    Ok(u32::from_le_bytes(
        bytes.try_into().map_err(|_| "invalid u32 slice")?,
    ))
}

fn rva_location(
    data: &[u8],
    rva: u32,
    size_of_headers: u32,
    sections: &[Section],
) -> Result<(usize, usize), String> {
    let (offset, available) = if rva < size_of_headers {
        let offset = usize::try_from(rva).map_err(|_| "header RVA does not fit usize")?;
        (
            offset,
            usize::try_from(size_of_headers - rva).map_err(|_| "header size overflow")?,
        )
    } else {
        let section = sections
            .iter()
            .find(|section| {
                rva >= section.virtual_address && rva - section.virtual_address < section.raw_size
            })
            .ok_or_else(|| format!("RVA {rva:#x} is not backed by file data"))?;
        let delta = rva - section.virtual_address;
        let offset = section
            .raw_offset
            .checked_add(delta)
            .ok_or("section file offset overflow")?;
        let available = section.raw_size - delta;
        (
            usize::try_from(offset).map_err(|_| "section offset does not fit usize")?,
            usize::try_from(available).map_err(|_| "section size does not fit usize")?,
        )
    };
    let file_available = data.len().saturating_sub(offset);
    let available = available.min(file_available);
    if available == 0 {
        return Err(format!("RVA {rva:#x} maps past the end of the file"));
    }
    Ok((offset, available))
}

fn u16_at_rva(
    data: &[u8],
    rva: u32,
    size_of_headers: u32,
    sections: &[Section],
) -> Result<u16, String> {
    let (offset, available) = rva_location(data, rva, size_of_headers, sections)?;
    if available < 2 {
        return Err(format!("u16 at RVA {rva:#x} crosses its mapped range"));
    }
    u16_at(data, offset)
}

fn u32_at_rva(
    data: &[u8],
    rva: u32,
    size_of_headers: u32,
    sections: &[Section],
) -> Result<u32, String> {
    let (offset, available) = rva_location(data, rva, size_of_headers, sections)?;
    if available < 4 {
        return Err(format!("u32 at RVA {rva:#x} crosses its mapped range"));
    }
    u32_at(data, offset)
}

fn c_string_at_rva(
    data: &[u8],
    rva: u32,
    size_of_headers: u32,
    sections: &[Section],
) -> Result<String, String> {
    let (offset, available) = rva_location(data, rva, size_of_headers, sections)?;
    let bytes = &data[offset..offset + available];
    let end = bytes
        .iter()
        .position(|byte| *byte == 0)
        .ok_or_else(|| format!("string at RVA {rva:#x} is not NUL-terminated"))?;
    String::from_utf8(bytes[..end].to_vec())
        .map_err(|_| format!("string at RVA {rva:#x} is not UTF-8"))
}

fn indexed_rva(base: u32, index: u32, element_size: u32) -> Result<u32, String> {
    base.checked_add(
        index
            .checked_mul(element_size)
            .ok_or("export table index overflow")?,
    )
    .ok_or_else(|| "export table RVA overflow".to_owned())
}

fn parse_exports(data: &[u8]) -> Result<PeExports, String> {
    if data.get(..2) != Some(b"MZ") {
        return Err("missing DOS MZ signature".to_owned());
    }
    let pe_offset = usize::try_from(u32_at(data, 0x3c)?).map_err(|_| "PE offset overflow")?;
    if data.get(pe_offset..pe_offset + 4) != Some(b"PE\0\0") {
        return Err("missing PE signature".to_owned());
    }

    let coff = pe_offset
        .checked_add(4)
        .ok_or("COFF header offset overflow")?;
    let section_count = u16_at(data, coff + 2)?;
    let optional_size = usize::from(u16_at(data, coff + 16)?);
    let optional = coff
        .checked_add(20)
        .ok_or("optional header offset overflow")?;
    let magic = u16_at(data, optional)?;
    let (directory_offset, directory_count_offset) = match magic {
        0x10b => (96usize, 92usize),
        0x20b => (112usize, 108usize),
        other => return Err(format!("unsupported PE optional-header magic {other:#x}")),
    };
    if optional_size < directory_offset + 8 {
        return Err("optional header does not include the export directory entry".to_owned());
    }
    let directory_count = u32_at(data, optional + directory_count_offset)?;
    if directory_count == 0 {
        return Err("PE has no data directories".to_owned());
    }
    let export_rva = u32_at(data, optional + directory_offset)?;
    let export_size = u32_at(data, optional + directory_offset + 4)?;
    if export_rva == 0 || export_size < 40 {
        return Err("PE has no complete export directory".to_owned());
    }
    let export_end = export_rva
        .checked_add(export_size)
        .ok_or("export directory RVA range overflow")?;
    let size_of_headers = u32_at(data, optional + 60)?;

    let section_table = optional
        .checked_add(optional_size)
        .ok_or("section table offset overflow")?;
    let mut sections = Vec::with_capacity(usize::from(section_count));
    for index in 0..usize::from(section_count) {
        let header = section_table
            .checked_add(index.checked_mul(40).ok_or("section index overflow")?)
            .ok_or("section header offset overflow")?;
        sections.push(Section {
            virtual_address: u32_at(data, header + 12)?,
            raw_size: u32_at(data, header + 16)?,
            raw_offset: u32_at(data, header + 20)?,
        });
    }

    let (export_offset, export_available) =
        rva_location(data, export_rva, size_of_headers, &sections)?;
    if export_available < 40 {
        return Err("export directory crosses its mapped range".to_owned());
    }
    let ordinal_base = u32_at(data, export_offset + 16)?;
    let number_of_functions = u32_at(data, export_offset + 20)?;
    let number_of_names = u32_at(data, export_offset + 24)?;
    let functions_rva = u32_at(data, export_offset + 28)?;
    let names_rva = u32_at(data, export_offset + 32)?;
    let ordinals_rva = u32_at(data, export_offset + 36)?;

    let mut entries = Vec::with_capacity(
        usize::try_from(number_of_names).map_err(|_| "export count does not fit usize")?,
    );
    for name_index in 0..number_of_names {
        let name_rva = u32_at_rva(
            data,
            indexed_rva(names_rva, name_index, 4)?,
            size_of_headers,
            &sections,
        )?;
        let name = c_string_at_rva(data, name_rva, size_of_headers, &sections)?;
        let function_index = u32::from(u16_at_rva(
            data,
            indexed_rva(ordinals_rva, name_index, 2)?,
            size_of_headers,
            &sections,
        )?);
        if function_index >= number_of_functions {
            return Err(format!("name {name:?} has an invalid function-table index"));
        }
        let function_rva = u32_at_rva(
            data,
            indexed_rva(functions_rva, function_index, 4)?,
            size_of_headers,
            &sections,
        )?;
        let ordinal = ordinal_base
            .checked_add(function_index)
            .ok_or("export ordinal overflow")?;
        let forwarder = if (export_rva..export_end).contains(&function_rva) {
            Some(c_string_at_rva(
                data,
                function_rva,
                size_of_headers,
                &sections,
            )?)
        } else {
            None
        };
        entries.push(PeExport {
            name,
            ordinal,
            forwarder,
        });
    }

    Ok(PeExports {
        ordinal_base,
        number_of_functions,
        number_of_names,
        entries,
    })
}

#[test]
fn wine_built_pe_exports_match_the_complete_rust_model() {
    let bytes =
        std::fs::read(ORACLE_PATH).expect("Wine-built normaliz.dll oracle must be readable");
    let pe =
        parse_exports(&bytes).expect("Wine-built normaliz.dll must have a valid PE export table");

    assert_eq!(pe.ordinal_base, u32::from(ORDINAL_BASE));
    assert_eq!(pe.number_of_functions as usize, EXPORTS.len());
    assert_eq!(pe.number_of_names as usize, EXPORTS.len());
    assert_eq!(pe.entries.len(), EXPORTS.len());

    for (index, export) in EXPORTS.iter().enumerate() {
        let expected_ordinal = ordinal(export.name).expect("every model export has an ordinal");
        let expected_forwarder = format!("{}.{}", export.forward_module, export.forward_name);
        assert_eq!(
            expected_ordinal,
            ORDINAL_BASE + index as u16,
            "ordinal order of {}",
            export.name
        );
        assert_eq!(find_export(export.name), Some(*export));
        assert_eq!(find_export_by_ordinal(expected_ordinal), Some(*export));
        assert_eq!(
            forward_target(export.name),
            Some((export.forward_module, export.forward_name))
        );
        assert_eq!(
            forward_target_by_ordinal(expected_ordinal),
            Some((export.forward_module, export.forward_name))
        );
        assert_eq!(
            forwarder(export.name).as_deref(),
            Some(expected_forwarder.as_str())
        );
        assert_eq!(
            forwarder_by_ordinal(expected_ordinal).as_deref(),
            Some(expected_forwarder.as_str())
        );

        let actual = pe
            .entries
            .iter()
            .find(|entry| entry.name == export.name)
            .unwrap_or_else(|| panic!("Wine PE is missing export {}", export.name));
        assert_eq!(
            actual.ordinal,
            u32::from(expected_ordinal),
            "ordinal of {}",
            export.name
        );
        assert_eq!(
            actual.forwarder.as_deref(),
            Some(expected_forwarder.as_str()),
            "forwarder of {}",
            export.name
        );
    }

    for actual in &pe.entries {
        assert!(
            find_export(&actual.name).is_some(),
            "Rust model is missing Wine PE export {}",
            actual.name
        );
    }
}
