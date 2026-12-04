use super::*;
use std::path::{Path, PathBuf};

#[test]
fn export_metadata_matches_wine_spec() {
    assert!(MODULE_NAME == "x3daudio1_4.dll");
    assert!(EXPORTS.len() == 2);

    let calculate = find_by_name("X3DAudioCalculate").unwrap();
    assert!(calculate.ordinal == 1);
    assert!(calculate.explicit_ordinal.is_none());
    assert!(calculate.spec_target.is_none());
    assert!(calculate.forwarder.is_none());
    assert!(calculate.calling_convention == "cdecl");
    assert!(calculate.args == ["ptr", "ptr", "ptr", "long", "ptr"]);

    let initialize = find_by_name("X3DAudioInitialize").unwrap();
    assert!(initialize.ordinal == 2);
    assert!(initialize.explicit_ordinal.is_none());
    assert!(initialize.spec_target == Some("LEGACY_X3DAudioInitialize"));
    assert!(initialize.forwarder.is_none());
    assert!(initialize.calling_convention == "cdecl");
    assert!(initialize.args == ["long", "float", "ptr"]);

    assert!(find_by_name("LEGACY_X3DAudioInitialize").is_none());
    assert!(find_by_name("X3DAudioInitialize8").is_none());
}

#[test]
fn exports_conform_to_oracle_pe_when_available() {
    let Some(path) = oracle_pe_path() else {
        eprintln!("Skipping PE conformance check: no x3daudio1_4 PE found in target/oracle");
        return;
    };

    let image = std::fs::read(&path)
        .unwrap_or_else(|error| panic!("could not read oracle PE {}: {error}", path.display()));
    let pe = parse_pe_exports(&image)
        .unwrap_or_else(|error| panic!("could not parse oracle PE {}: {error}", path.display()));

    assert_eq!(pe.module_name, MODULE_NAME, "{}", path.display());
    assert_eq!(pe.number_of_functions, EXPORTS.len(), "{}", path.display());
    assert_eq!(pe.entries.len(), EXPORTS.len(), "{}", path.display());
    for expected in &EXPORTS {
        let actual = pe
            .entries
            .iter()
            .find(|entry| entry.name == expected.name)
            .unwrap_or_else(|| panic!("missing export {} in {}", expected.name, path.display()));
        assert_eq!(
            actual.ordinal,
            u32::from(expected.ordinal),
            "{}",
            path.display()
        );
        assert_eq!(
            actual.forwarder.as_deref(),
            expected.forwarder,
            "{}",
            path.display()
        );
    }
}

fn oracle_pe_path() -> Option<PathBuf> {
    if let Some(path) = std::env::var_os("X3DAUDIO1_4_PE") {
        let path = PathBuf::from(path);
        assert!(
            path.is_file(),
            "X3DAUDIO1_4_PE is not a file: {}",
            path.display()
        );
        return Some(path);
    }

    let crate_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    let candidates = [
        "../../target/oracle/wine-build/dlls/x3daudio1_4/x86_64-windows/x3daudio1_4.dll",
        "../../target/oracle/prefix/drive_c/windows/system32/x3daudio1_4.dll",
        "../../target/oracle/prefix/drive_c/windows/syswow64/x3daudio1_4.dll",
    ];
    candidates
        .iter()
        .map(|relative| crate_dir.join(relative))
        .find(|path| path.is_file())
}

struct PeExports {
    module_name: String,
    number_of_functions: usize,
    entries: Vec<PeExport>,
}

struct PeExport {
    name: String,
    ordinal: u32,
    forwarder: Option<String>,
}

struct Section {
    virtual_address: u32,
    virtual_size: u32,
    raw_size: u32,
    raw_offset: u32,
}

fn parse_pe_exports(image: &[u8]) -> Result<PeExports, String> {
    if image.get(..2) != Some(b"MZ") {
        return Err("missing DOS signature".into());
    }
    let pe_offset = usize::try_from(read_u32(image, 0x3c)?)
        .map_err(|_| "PE header offset does not fit this platform")?;
    if bytes_at(image, pe_offset, 4)? != b"PE\0\0" {
        return Err("missing PE signature".into());
    }

    let coff = pe_offset + 4;
    let section_count = usize::from(read_u16(image, coff + 2)?);
    let optional_size = usize::from(read_u16(image, coff + 16)?);
    let optional = coff + 20;
    let magic = read_u16(image, optional)?;
    let (directory_offset, directory_count_offset) = match magic {
        0x10b => (96usize, 92usize),
        0x20b => (112usize, 108usize),
        other => return Err(format!("unsupported optional-header magic {other:#x}")),
    };
    if read_u32(image, optional + directory_count_offset)? == 0 {
        return Err("PE has no data directories".into());
    }
    let export_rva = read_u32(image, optional + directory_offset)?;
    let export_size = read_u32(image, optional + directory_offset + 4)?;
    if export_rva == 0 || export_size == 0 {
        return Err("PE has no export directory".into());
    }

    let size_of_headers = read_u32(image, optional + 60)?;
    let section_table = optional
        .checked_add(optional_size)
        .ok_or("section-table offset overflow")?;
    let mut sections = Vec::with_capacity(section_count);
    for index in 0..section_count {
        let offset = section_table
            .checked_add(index.checked_mul(40).ok_or("section offset overflow")?)
            .ok_or("section-table offset overflow")?;
        sections.push(Section {
            virtual_size: read_u32(image, offset + 8)?,
            virtual_address: read_u32(image, offset + 12)?,
            raw_size: read_u32(image, offset + 16)?,
            raw_offset: read_u32(image, offset + 20)?,
        });
    }

    let export_directory = rva_to_offset(image, export_rva, size_of_headers, &sections)?;
    let module_name_rva = read_u32(image, export_directory + 12)?;
    let module_name_offset = rva_to_offset(image, module_name_rva, size_of_headers, &sections)?;
    let module_name = read_c_string(image, module_name_offset)?;
    let ordinal_base = read_u32(image, export_directory + 16)?;
    let number_of_functions = usize::try_from(read_u32(image, export_directory + 20)?)
        .map_err(|_| "function count does not fit this platform")?;
    let number_of_names = usize::try_from(read_u32(image, export_directory + 24)?)
        .map_err(|_| "name count does not fit this platform")?;
    let functions_rva = read_u32(image, export_directory + 28)?;
    let names_rva = read_u32(image, export_directory + 32)?;
    let ordinals_rva = read_u32(image, export_directory + 36)?;
    if number_of_functions > image.len() / 4 || number_of_names > image.len() / 4 {
        return Err("unreasonable PE export count".into());
    }

    let mut entries = Vec::with_capacity(number_of_names);
    for index in 0..number_of_names {
        let name_slot = rva_to_offset(
            image,
            names_rva
                .checked_add(u32::try_from(index).map_err(|_| "name index overflow")? * 4)
                .ok_or("name-table RVA overflow")?,
            size_of_headers,
            &sections,
        )?;
        let name_rva = read_u32(image, name_slot)?;
        let name_offset = rva_to_offset(image, name_rva, size_of_headers, &sections)?;
        let name = read_c_string(image, name_offset)?;

        let ordinal_slot = rva_to_offset(
            image,
            ordinals_rva
                .checked_add(u32::try_from(index).map_err(|_| "ordinal index overflow")? * 2)
                .ok_or("ordinal-table RVA overflow")?,
            size_of_headers,
            &sections,
        )?;
        let function_index = usize::from(read_u16(image, ordinal_slot)?);
        if function_index >= number_of_functions {
            return Err(format!("export {name} refers to an invalid function index"));
        }
        let function_slot = rva_to_offset(
            image,
            functions_rva
                .checked_add(
                    u32::try_from(function_index)
                        .map_err(|_| "function index overflow")?
                        .checked_mul(4)
                        .ok_or("function-table RVA overflow")?,
                )
                .ok_or("function-table RVA overflow")?,
            size_of_headers,
            &sections,
        )?;
        let function_rva = read_u32(image, function_slot)?;
        if function_rva == 0 {
            return Err(format!("export {name} has an empty function RVA"));
        }
        let forwarder_end = export_rva
            .checked_add(export_size)
            .ok_or("export-directory range overflow")?;
        let forwarder = if (export_rva..forwarder_end).contains(&function_rva) {
            let offset = rva_to_offset(image, function_rva, size_of_headers, &sections)?;
            Some(read_c_string(image, offset)?)
        } else {
            None
        };
        let ordinal = ordinal_base
            .checked_add(u32::try_from(function_index).map_err(|_| "function index overflow")?)
            .ok_or("export ordinal overflow")?;
        entries.push(PeExport {
            name,
            ordinal,
            forwarder,
        });
    }

    Ok(PeExports {
        module_name,
        number_of_functions,
        entries,
    })
}

fn rva_to_offset(
    image: &[u8],
    rva: u32,
    size_of_headers: u32,
    sections: &[Section],
) -> Result<usize, String> {
    if rva < size_of_headers {
        let offset = usize::try_from(rva).map_err(|_| "header RVA does not fit this platform")?;
        if offset >= image.len() {
            return Err("header RVA points outside the PE file".into());
        }
        return Ok(offset);
    }
    for section in sections {
        let span = section.virtual_size.max(section.raw_size);
        let section_end = section
            .virtual_address
            .checked_add(span)
            .ok_or("section virtual range overflow")?;
        if (section.virtual_address..section_end).contains(&rva) {
            let delta = rva - section.virtual_address;
            if delta >= section.raw_size {
                return Err("RVA refers to uninitialized section data".into());
            }
            let offset = section
                .raw_offset
                .checked_add(delta)
                .ok_or("section file offset overflow")?;
            let offset = usize::try_from(offset)
                .map_err(|_| "section file offset does not fit this platform")?;
            if offset >= image.len() {
                return Err("section RVA points outside the PE file".into());
            }
            return Ok(offset);
        }
    }
    Err(format!("RVA {rva:#x} is not mapped by a PE section"))
}

fn read_c_string(image: &[u8], offset: usize) -> Result<String, String> {
    let tail = image
        .get(offset..)
        .ok_or_else(|| format!("string offset {offset:#x} is outside the PE"))?;
    let end = tail
        .iter()
        .position(|byte| *byte == 0)
        .ok_or("unterminated PE export string")?;
    String::from_utf8(tail[..end].to_vec()).map_err(|_| "PE export string is not UTF-8".into())
}

fn read_u16(image: &[u8], offset: usize) -> Result<u16, String> {
    let bytes = bytes_at(image, offset, 2)?;
    Ok(u16::from_le_bytes([bytes[0], bytes[1]]))
}

fn read_u32(image: &[u8], offset: usize) -> Result<u32, String> {
    let bytes = bytes_at(image, offset, 4)?;
    Ok(u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
}

fn bytes_at(image: &[u8], offset: usize, length: usize) -> Result<&[u8], String> {
    let end = offset
        .checked_add(length)
        .ok_or("PE file offset overflow")?;
    image
        .get(offset..end)
        .ok_or_else(|| format!("PE data range {offset:#x}..{end:#x} is out of bounds"))
}

#[test]
fn source_helpers_preserve_x3daudio_v4_forwarding_contract() {
    assert!(std::hint::black_box(X3DAUDIO1_VER) == 4);
    assert!(std::hint::black_box(XAUDIO2_VER) == 4);
    assert!(std::hint::black_box(X3DAUDIO_HANDLE_BYTESIZE) == 20);
    assert!(std::hint::black_box(LEGACY_INITIALIZE_CALLING_CONVENTION) == CallingConvention::Cdecl);
    assert!(std::hint::black_box(CALCULATE_CALLING_CONVENTION) == CallingConvention::Cdecl);

    assert!(
        legacy_x3daudio_initialize(0x3, 343.5, 0x1000)
            == ForwardedCall::F3DAudioInitialize {
                chanmask: 0x3,
                speed_of_sound: 343.5,
                handle: 0x1000,
            }
    );
    assert!(
        x3daudio_calculate(0x1000, 0x2000, 0x3000, 0x1, 0x4000)
            == ForwardedCall::F3DAudioCalculate {
                handle: 0x1000,
                listener: 0x2000,
                emitter: 0x3000,
                flags: 0x1,
                out: 0x4000,
            }
    );
}
