//! Checks the complete PE export table in the supplied x86 and x86-64 Wine images.

use mpf_winbio::{ArchitectureInfo, ARCHITECTURES, EXPORTS};
use std::fs;
use std::path::Path;

#[derive(Debug, Eq, PartialEq)]
struct NamedExport {
    ordinal: u32,
    name: String,
}

#[derive(Debug)]
struct PeInventory {
    machine: u16,
    optional_header_magic: u16,
    ordinal_base: u32,
    function_count: usize,
    exports: Vec<NamedExport>,
}

#[derive(Clone, Copy, Debug)]
struct Section {
    virtual_address: u32,
    virtual_size: u32,
    raw_size: u32,
    raw_pointer: u32,
}

#[test]
fn x86_and_x86_64_images_have_the_same_complete_ordinal_inventory() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let x86 = root.join("target/oracle/prefix/drive_c/windows/syswow64/winbio.dll");
    let x86_64 = root.join("target/oracle/wine-build/dlls/winbio/x86_64-windows/winbio.dll");

    assert_image_matches(&x86, ARCHITECTURES[0]);
    assert_image_matches(&x86_64, ARCHITECTURES[1]);
}

fn assert_image_matches(path: &Path, expected_architecture: ArchitectureInfo) {
    assert!(
        path.is_file(),
        "required PE oracle image is missing: {}",
        path.display()
    );
    let bytes = fs::read(path).unwrap_or_else(|error| {
        panic!("failed to read PE oracle image {}: {error}", path.display())
    });
    let inventory = parse_pe_inventory(&bytes)
        .unwrap_or_else(|error| panic!("failed to parse {}: {error}", path.display()));

    assert_eq!(
        inventory.machine,
        expected_architecture.machine,
        "{}",
        path.display()
    );
    assert_eq!(
        inventory.optional_header_magic,
        expected_architecture.optional_header_magic,
        "{}",
        path.display()
    );
    assert_eq!(
        inventory.ordinal_base,
        u32::from(expected_architecture.ordinal_base),
        "{}",
        path.display()
    );
    assert_eq!(
        inventory.function_count,
        expected_architecture.function_count,
        "{}",
        path.display()
    );
    assert_eq!(
        inventory.exports.len(),
        expected_architecture.named_export_count,
        "{}",
        path.display()
    );

    let expected: Vec<_> = EXPORTS
        .iter()
        .map(|export| NamedExport {
            ordinal: u32::from(export.ordinal),
            name: export.name.to_owned(),
        })
        .collect();
    assert_eq!(inventory.exports, expected, "{}", path.display());
}

fn parse_pe_inventory(bytes: &[u8]) -> Result<PeInventory, String> {
    if bytes.get(..2) != Some(b"MZ") {
        return Err("missing DOS MZ signature".to_owned());
    }
    let pe_offset = usize::try_from(read_u32(bytes, 0x3c)?)
        .map_err(|_| "PE header offset is not representable".to_owned())?;
    if read_slice(bytes, pe_offset, 4)? != b"PE\0\0" {
        return Err("missing PE signature".to_owned());
    }

    let coff_offset = pe_offset + 4;
    let machine = read_u16(bytes, coff_offset)?;
    let section_count = usize::from(read_u16(bytes, coff_offset + 2)?);
    let optional_header_size = usize::from(read_u16(bytes, coff_offset + 16)?);
    let optional_header_offset = coff_offset + 20;
    let optional_header_magic = read_u16(bytes, optional_header_offset)?;
    let export_directory_offset = match optional_header_magic {
        0x010b => optional_header_offset + 96,
        0x020b => optional_header_offset + 112,
        value => return Err(format!("unsupported optional-header magic 0x{value:04x}")),
    };
    let export_rva = read_u32(bytes, export_directory_offset)?;
    if export_rva == 0 {
        return Err("PE image has no export directory".to_owned());
    }

    let section_table_offset = optional_header_offset + optional_header_size;
    let mut sections = Vec::with_capacity(section_count);
    for index in 0..section_count {
        let offset = section_table_offset + index * 40;
        sections.push(Section {
            virtual_size: read_u32(bytes, offset + 8)?,
            virtual_address: read_u32(bytes, offset + 12)?,
            raw_size: read_u32(bytes, offset + 16)?,
            raw_pointer: read_u32(bytes, offset + 20)?,
        });
    }

    let export_offset = rva_to_offset(export_rva, &sections)?;
    let ordinal_base = read_u32(bytes, export_offset + 16)?;
    let function_count = usize::try_from(read_u32(bytes, export_offset + 20)?)
        .map_err(|_| "export function count is not representable".to_owned())?;
    let name_count = usize::try_from(read_u32(bytes, export_offset + 24)?)
        .map_err(|_| "export name count is not representable".to_owned())?;
    let names_rva = read_u32(bytes, export_offset + 32)?;
    let name_ordinals_rva = read_u32(bytes, export_offset + 36)?;
    let names_offset = rva_to_offset(names_rva, &sections)?;
    let name_ordinals_offset = rva_to_offset(name_ordinals_rva, &sections)?;

    let mut exports = Vec::with_capacity(name_count);
    for index in 0..name_count {
        let name_rva = read_u32(bytes, names_offset + index * 4)?;
        let name_offset = rva_to_offset(name_rva, &sections)?;
        let name = read_c_string(bytes, name_offset)?;
        let function_index = u32::from(read_u16(bytes, name_ordinals_offset + index * 2)?);
        if function_index as usize >= function_count {
            return Err(format!("name {name:?} refers beyond the function table"));
        }
        let ordinal = ordinal_base
            .checked_add(function_index)
            .ok_or_else(|| "export ordinal overflow".to_owned())?;
        exports.push(NamedExport { ordinal, name });
    }
    exports.sort_by_key(|export| export.ordinal);

    Ok(PeInventory {
        machine,
        optional_header_magic,
        ordinal_base,
        function_count,
        exports,
    })
}

fn rva_to_offset(rva: u32, sections: &[Section]) -> Result<usize, String> {
    for section in sections {
        let extent = section.virtual_size.max(section.raw_size);
        let Some(end) = section.virtual_address.checked_add(extent) else {
            continue;
        };
        if rva >= section.virtual_address && rva < end {
            let delta = rva - section.virtual_address;
            if delta >= section.raw_size {
                return Err(format!("RVA 0x{rva:x} is not backed by section data"));
            }
            let file_offset = section
                .raw_pointer
                .checked_add(delta)
                .ok_or_else(|| "RVA file offset overflow".to_owned())?;
            return usize::try_from(file_offset)
                .map_err(|_| "RVA file offset is not representable".to_owned());
        }
    }
    Err(format!("RVA 0x{rva:x} does not map to a PE section"))
}

fn read_c_string(bytes: &[u8], offset: usize) -> Result<String, String> {
    let tail = bytes
        .get(offset..)
        .ok_or_else(|| format!("string offset 0x{offset:x} is outside the image"))?;
    let end = tail
        .iter()
        .position(|byte| *byte == 0)
        .ok_or_else(|| format!("unterminated export name at 0x{offset:x}"))?;
    String::from_utf8(tail[..end].to_vec())
        .map_err(|error| format!("export name at 0x{offset:x} is not UTF-8: {error}"))
}

fn read_u16(bytes: &[u8], offset: usize) -> Result<u16, String> {
    let value = read_slice(bytes, offset, 2)?;
    Ok(u16::from_le_bytes([value[0], value[1]]))
}

fn read_u32(bytes: &[u8], offset: usize) -> Result<u32, String> {
    let value = read_slice(bytes, offset, 4)?;
    Ok(u32::from_le_bytes([value[0], value[1], value[2], value[3]]))
}

fn read_slice(bytes: &[u8], offset: usize, length: usize) -> Result<&[u8], String> {
    let end = offset
        .checked_add(length)
        .ok_or_else(|| "PE image offset overflow".to_owned())?;
    bytes
        .get(offset..end)
        .ok_or_else(|| format!("truncated PE image at offset 0x{offset:x}"))
}
