use super::*;

fn clone_value<T: Clone>(value: &T) -> T {
    value.clone()
}

#[test]
fn version_constants_are_pinned() {
    assert!(std::hint::black_box(X3DAUDIO1_VER) == 5);
    assert!(std::hint::black_box(XAUDIO2_VER) == 5);
    assert!(std::hint::black_box(X3DAUDIO_HANDLE_BYTESIZE) == 20);
    let handle: X3dAudioHandle = [0; X3DAUDIO_HANDLE_BYTESIZE];
    assert!(core::mem::size_of_val(&handle) == 20);
}

#[test]
fn calling_conventions_are_cdecl() {
    assert!(LEGACY_INITIALIZE_CALLING_CONVENTION == CallingConvention::Cdecl);
    assert!(CALCULATE_CALLING_CONVENTION == CallingConvention::Cdecl);
    assert!(CallingConvention::Cdecl != CallingConvention::Stdcall);
    let copied = LEGACY_INITIALIZE_CALLING_CONVENTION;
    assert!(clone_value(&copied) == CallingConvention::Cdecl);
}

#[test]
fn export_table_matches_spec() {
    assert!(MODULE_NAME == "x3daudio1_5.dll");
    assert!(EXPORTS.len() == 2);

    let calc = find_by_name("X3DAudioCalculate").unwrap();
    assert!(calc.ordinal == 1);
    assert!(!calc.ordinal_is_explicit);
    assert!(calc.target == "X3DAudioCalculate");
    assert!(calc.forwarder.is_none());
    assert!(calc.calling_convention == "cdecl");
    assert!(calc.args == ["ptr", "ptr", "ptr", "long", "ptr"]);

    let init = find_by_name("X3DAudioInitialize").unwrap();
    assert!(init.ordinal == 2);
    assert!(!init.ordinal_is_explicit);
    assert!(init.target == "LEGACY_X3DAudioInitialize");
    assert!(init.forwarder.is_none());
    assert!(init.calling_convention == "cdecl");
    assert!(init.args == ["long", "float", "ptr"]);

    assert!(calc != init);
    assert!(find_by_name("X3DAudioInitialize8").is_none());
    assert!(find_by_name("LEGACY_X3DAudioInitialize").is_none());
}

#[test]
fn export_table_matches_oracle_pe_when_available() {
    use std::path::PathBuf;

    let project_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let candidates = [
        project_dir
            .join("target/oracle/wine-build/dlls/x3daudio1_5/x86_64-windows/x3daudio1_5.dll"),
        project_dir.join("target/oracle/prefix/drive_c/windows/system32/x3daudio1_5.dll"),
        project_dir.join("target/oracle/prefix/drive_c/windows/syswow64/x3daudio1_5.dll"),
        project_dir.join("target/oracle/c11/prefix/drive_c/windows/system32/x3daudio1_5.dll"),
    ];
    let Some(path) = candidates.into_iter().find(|path| path.is_file()) else {
        eprintln!("x3daudio1_5 oracle PE not present; skipping PE conformance check");
        return;
    };

    let image = std::fs::read(&path)
        .unwrap_or_else(|error| panic!("failed to read oracle PE {}: {error}", path.display()));
    let mut actual = parse_pe_exports(&image)
        .unwrap_or_else(|error| panic!("failed to parse oracle PE {}: {error}", path.display()));
    actual.sort_by(|left, right| left.name.cmp(&right.name));

    assert_eq!(
        actual,
        vec![
            PeExport {
                name: Some("X3DAudioCalculate".to_owned()),
                ordinal: 1,
                forwarder: None,
            },
            PeExport {
                name: Some("X3DAudioInitialize".to_owned()),
                ordinal: 2,
                forwarder: None,
            },
        ],
        "oracle PE export metadata from {}",
        path.display()
    );
}

#[derive(Debug, PartialEq, Eq)]
struct PeExport {
    name: Option<String>,
    ordinal: u32,
    forwarder: Option<String>,
}

#[derive(Clone, Copy)]
struct PeSection {
    virtual_address: u32,
    raw_size: u32,
    raw_offset: u32,
}

fn parse_pe_exports(image: &[u8]) -> Result<Vec<PeExport>, String> {
    let pe_offset = read_u32(image, 0x3c)? as usize;
    if read_bytes(image, pe_offset, 4)? != b"PE\0\0" {
        return Err("invalid PE signature".to_owned());
    }

    let file_header = pe_offset + 4;
    let section_count = read_u16(image, file_header + 2)? as usize;
    let optional_header_size = read_u16(image, file_header + 16)? as usize;
    let optional_header = file_header + 20;
    let optional_magic = read_u16(image, optional_header)?;
    let data_directory_offset = match optional_magic {
        0x10b => 96,
        0x20b => 112,
        _ => {
            return Err(format!(
                "unsupported PE optional-header magic {optional_magic:#x}"
            ))
        }
    };
    if optional_header_size < data_directory_offset + 8 {
        return Err("optional header is too small for the export directory".to_owned());
    }
    let headers_size = read_u32(image, optional_header + 60)?;
    let export_directory = optional_header + data_directory_offset;
    let export_rva = read_u32(image, export_directory)?;
    let export_size = read_u32(image, export_directory + 4)?;
    if export_rva == 0 || export_size == 0 {
        return Err("PE has no export directory".to_owned());
    }
    let export_end = export_rva
        .checked_add(export_size)
        .ok_or_else(|| "export directory RVA range overflows".to_owned())?;

    let section_table = optional_header + optional_header_size;
    let mut sections = Vec::with_capacity(section_count);
    for index in 0..section_count {
        let section = section_table + index * 40;
        sections.push(PeSection {
            virtual_address: read_u32(image, section + 12)?,
            raw_size: read_u32(image, section + 16)?,
            raw_offset: read_u32(image, section + 20)?,
        });
    }

    let directory_offset = rva_to_offset(export_rva, image, headers_size, &sections)?;
    let ordinal_base = read_u32(image, directory_offset + 16)?;
    let function_count = read_u32(image, directory_offset + 20)?;
    let name_count = read_u32(image, directory_offset + 24)?;
    let functions_rva = read_u32(image, directory_offset + 28)?;
    let names_rva = read_u32(image, directory_offset + 32)?;
    let name_ordinals_rva = read_u32(image, directory_offset + 36)?;
    let mut exports = Vec::with_capacity(name_count as usize);
    let mut has_name = vec![false; function_count as usize];

    for index in 0..name_count {
        let name_rva = read_u32_rva(names_rva, index, image, headers_size, &sections)?;
        let function_index =
            read_u16_rva(name_ordinals_rva, index, image, headers_size, &sections)? as u32;
        if function_index >= function_count {
            return Err(format!(
                "named export references function index {function_index}"
            ));
        }
        let ordinal = ordinal_base
            .checked_add(function_index)
            .ok_or_else(|| "export ordinal overflows".to_owned())?;
        let function_rva = read_u32_rva(
            functions_rva,
            function_index,
            image,
            headers_size,
            &sections,
        )?;
        let name = read_c_string_rva(name_rva, image, headers_size, &sections)?;
        let forwarder = if function_rva >= export_rva && function_rva < export_end {
            Some(read_c_string_rva(
                function_rva,
                image,
                headers_size,
                &sections,
            )?)
        } else {
            None
        };
        has_name[function_index as usize] = true;
        exports.push(PeExport {
            name: Some(name),
            ordinal,
            forwarder,
        });
    }

    for index in 0..function_count {
        if has_name[index as usize] {
            continue;
        }
        let function_rva = read_u32_rva(functions_rva, index, image, headers_size, &sections)?;
        if function_rva == 0 {
            continue;
        }
        let ordinal = ordinal_base
            .checked_add(index)
            .ok_or_else(|| "export ordinal overflows".to_owned())?;
        let forwarder = if function_rva >= export_rva && function_rva < export_end {
            Some(read_c_string_rva(
                function_rva,
                image,
                headers_size,
                &sections,
            )?)
        } else {
            None
        };
        exports.push(PeExport {
            name: None,
            ordinal,
            forwarder,
        });
    }

    Ok(exports)
}

fn read_u16(image: &[u8], offset: usize) -> Result<u16, String> {
    let bytes = read_bytes(image, offset, 2)?;
    Ok(u16::from_le_bytes([bytes[0], bytes[1]]))
}

fn read_u32(image: &[u8], offset: usize) -> Result<u32, String> {
    let bytes = read_bytes(image, offset, 4)?;
    Ok(u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
}

fn read_bytes(image: &[u8], offset: usize, length: usize) -> Result<&[u8], String> {
    let end = offset
        .checked_add(length)
        .ok_or_else(|| "PE file offset overflows".to_owned())?;
    image
        .get(offset..end)
        .ok_or_else(|| format!("PE file offset range {offset:#x}..{end:#x} is out of bounds"))
}

fn rva_to_offset(
    rva: u32,
    image: &[u8],
    headers_size: u32,
    sections: &[PeSection],
) -> Result<usize, String> {
    let file_offset = if rva < headers_size {
        rva
    } else {
        let section = sections
            .iter()
            .find(|section| {
                rva >= section.virtual_address && rva - section.virtual_address < section.raw_size
            })
            .ok_or_else(|| format!("RVA {rva:#x} is not backed by a PE section"))?;
        section
            .raw_offset
            .checked_add(rva - section.virtual_address)
            .ok_or_else(|| "PE section file offset overflows".to_owned())?
    };
    let file_offset = file_offset as usize;
    read_bytes(image, file_offset, 1)?;
    Ok(file_offset)
}

fn read_u16_rva(
    base_rva: u32,
    index: u32,
    image: &[u8],
    headers_size: u32,
    sections: &[PeSection],
) -> Result<u16, String> {
    let rva = base_rva
        .checked_add(
            index
                .checked_mul(2)
                .ok_or_else(|| "RVA index overflows".to_owned())?,
        )
        .ok_or_else(|| "RVA overflows".to_owned())?;
    read_u16(image, rva_to_offset(rva, image, headers_size, sections)?)
}

fn read_u32_rva(
    base_rva: u32,
    index: u32,
    image: &[u8],
    headers_size: u32,
    sections: &[PeSection],
) -> Result<u32, String> {
    let rva = base_rva
        .checked_add(
            index
                .checked_mul(4)
                .ok_or_else(|| "RVA index overflows".to_owned())?,
        )
        .ok_or_else(|| "RVA overflows".to_owned())?;
    read_u32(image, rva_to_offset(rva, image, headers_size, sections)?)
}

fn read_c_string_rva(
    rva: u32,
    image: &[u8],
    headers_size: u32,
    sections: &[PeSection],
) -> Result<String, String> {
    let offset = rva_to_offset(rva, image, headers_size, sections)?;
    let tail = image
        .get(offset..)
        .ok_or_else(|| format!("RVA {rva:#x} is outside the PE file"))?;
    let length = tail
        .iter()
        .position(|byte| *byte == 0)
        .ok_or_else(|| format!("unterminated string at RVA {rva:#x}"))?;
    String::from_utf8(tail[..length].to_vec())
        .map_err(|error| format!("invalid UTF-8 string at RVA {rva:#x}: {error}"))
}

#[test]
fn initialize_forwards_to_f3daudio_initialize() {
    let call = legacy_x3daudio_initialize(0x3f, 343.5, 0x1000);
    assert!(
        call == ForwardedCall::F3DAudioInitialize {
            chanmask: 0x3f,
            speed_of_sound: 343.5,
            handle: 0x1000,
        }
    );
    assert!(call.target_name() == "F3DAudioInitialize");
    let copy = call;
    assert!(clone_value(&copy) == call);
}

#[test]
fn calculate_forwards_to_f3daudio_calculate() {
    let call = x3daudio_calculate(0x10, 0x20, 0x30, 0x0001_0003, 0x40);
    assert!(
        call == ForwardedCall::F3DAudioCalculate {
            handle: 0x10,
            listener: 0x20,
            emitter: 0x30,
            flags: 0x0001_0003,
            out: 0x40,
        }
    );
    assert!(call.target_name() == "F3DAudioCalculate");
    assert!(call != legacy_x3daudio_initialize(0, 0.0, 0));
}
