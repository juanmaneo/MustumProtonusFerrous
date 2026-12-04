use super::*;

#[test]
fn shared_source_helpers_follow_the_module_version() {
    assert_eq!(std::hint::black_box(X3DAUDIO1_VER), 2);
    assert_eq!(std::hint::black_box(XAUDIO2_VER), 2);
    assert_eq!(std::hint::black_box(X3DAUDIO_HANDLE_BYTESIZE), 20);
    assert!(module_calling_convention() == CallingConvention::Stdcall);
    assert_eq!(module_calculate_symbol(), "LEGACY_X3DAudioCalculate");

    let handle = [0x5a; X3DAUDIO_HANDLE_BYTESIZE];
    assert!(
        legacy_x3daudio_initialize(0x3, X3DAUDIO_SPEED_OF_SOUND, handle)
            == ForwardedCall::F3DAudioInitialize {
                chanmask: 0x3,
                speed_of_sound: X3DAUDIO_SPEED_OF_SOUND,
                handle,
            }
    );
    assert!(
        legacy_x3daudio_calculate(handle, 0x1000, 0x2000, X3DAUDIO_CALCULATE_MATRIX, 0x3000)
            == ForwardedCall::F3DAudioCalculate {
                handle,
                listener: 0x1000,
                emitter: 0x2000,
                flags: X3DAUDIO_CALCULATE_MATRIX,
                out: 0x3000,
            }
    );
}
use std::fs;
use std::path::{Path, PathBuf};

#[test]
fn exports_match_the_wine_spec_metadata() {
    assert_eq!(MODULE_NAME, "x3daudio1_2.dll");
    let expected = [
        (
            1,
            "_X3DAudioCalculate@20",
            "i386",
            5,
            "LEGACY_X3DAudioCalculate",
        ),
        (
            2,
            "_X3DAudioInitialize@12",
            "i386",
            3,
            "LEGACY_X3DAudioInitialize",
        ),
        (
            1,
            "X3DAudioCalculate",
            "!i386",
            5,
            "LEGACY_X3DAudioCalculate",
        ),
        (
            2,
            "X3DAudioInitialize",
            "!i386",
            3,
            "LEGACY_X3DAudioInitialize",
        ),
    ];

    assert_eq!(EXPORTS.len(), expected.len());
    for (entry, (ordinal, name, arch, arg_count, implementation)) in EXPORTS.iter().zip(expected) {
        assert_eq!(entry.ordinal, ordinal);
        assert_eq!(entry.name, name);
        assert_eq!(entry.calling_convention, "stdcall");
        assert_eq!(entry.arch, arch);
        assert_eq!(entry.arg_count, arg_count);
        assert_eq!(entry.implementation, implementation);
        assert_eq!(entry.pe_forwarder, None);
        assert_eq!(find_by_name(name), Some(entry));
    }
    assert!(find_by_name("X3DAudioMissing").is_none());
}

#[derive(Debug, PartialEq, Eq)]
struct PeExport {
    ordinal: u16,
    name: String,
    forwarder: Option<String>,
}

#[derive(Debug)]
struct PeImage {
    machine: u16,
    dll_name: String,
    function_count: u32,
    exports: Vec<PeExport>,
}

#[derive(Debug)]
struct Section {
    virtual_address: u32,
    raw_size: u32,
    raw_offset: u32,
}

fn bytes_at(bytes: &[u8], offset: usize, length: usize) -> Result<&[u8], String> {
    let end = offset
        .checked_add(length)
        .ok_or_else(|| format!("file offset overflow at {offset:#x}"))?;
    bytes
        .get(offset..end)
        .ok_or_else(|| format!("file range {offset:#x}..{end:#x} is out of bounds"))
}

fn u16_at(bytes: &[u8], offset: usize) -> Result<u16, String> {
    let value = bytes_at(bytes, offset, 2)?;
    Ok(u16::from_le_bytes([value[0], value[1]]))
}

fn u32_at(bytes: &[u8], offset: usize) -> Result<u32, String> {
    let value = bytes_at(bytes, offset, 4)?;
    Ok(u32::from_le_bytes([value[0], value[1], value[2], value[3]]))
}

fn to_usize(value: u32, description: &str) -> Result<usize, String> {
    usize::try_from(value).map_err(|_| format!("{description} does not fit this platform"))
}

fn rva_to_offset(
    bytes: &[u8],
    rva: u32,
    length: usize,
    headers_size: u32,
    sections: &[Section],
) -> Result<usize, String> {
    if rva < headers_size {
        let offset = to_usize(rva, "header RVA")?;
        bytes_at(bytes, offset, length)?;
        return Ok(offset);
    }

    for section in sections {
        let Some(delta) = rva.checked_sub(section.virtual_address) else {
            continue;
        };
        if delta >= section.raw_size {
            continue;
        }
        let delta = to_usize(delta, "section RVA offset")?;
        let raw_size = to_usize(section.raw_size, "section raw size")?;
        if length > raw_size - delta {
            continue;
        }
        let offset = to_usize(section.raw_offset, "section file offset")?
            .checked_add(delta)
            .ok_or_else(|| "section file offset overflow".to_owned())?;
        bytes_at(bytes, offset, length)?;
        return Ok(offset);
    }

    Err(format!("RVA {rva:#x} is not backed by PE file data"))
}

fn c_string_at_rva(
    bytes: &[u8],
    rva: u32,
    headers_size: u32,
    sections: &[Section],
) -> Result<String, String> {
    let offset = rva_to_offset(bytes, rva, 1, headers_size, sections)?;
    let remaining = bytes
        .get(offset..)
        .ok_or_else(|| format!("string RVA {rva:#x} is out of bounds"))?;
    let length = remaining
        .iter()
        .position(|byte| *byte == 0)
        .ok_or_else(|| format!("unterminated string at RVA {rva:#x}"))?;
    let value = &remaining[..length];
    let value =
        std::str::from_utf8(value).map_err(|_| format!("non-UTF-8 string at RVA {rva:#x}"))?;
    Ok(value.to_owned())
}

fn parse_pe_exports(bytes: &[u8]) -> Result<PeImage, String> {
    if bytes_at(bytes, 0, 2)? != b"MZ" {
        return Err("missing DOS signature".to_owned());
    }
    let pe_offset = to_usize(u32_at(bytes, 0x3c)?, "PE header offset")?;
    if bytes_at(bytes, pe_offset, 4)? != b"PE\0\0" {
        return Err("missing PE signature".to_owned());
    }

    let machine = u16_at(bytes, pe_offset + 4)?;
    let section_count = usize::from(u16_at(bytes, pe_offset + 6)?);
    let optional_header_size = usize::from(u16_at(bytes, pe_offset + 20)?);
    let optional_header = pe_offset
        .checked_add(24)
        .ok_or_else(|| "optional-header offset overflow".to_owned())?;
    let optional_header_end = optional_header
        .checked_add(optional_header_size)
        .ok_or_else(|| "optional-header size overflow".to_owned())?;
    let magic = u16_at(bytes, optional_header)?;
    let directory_offset = match magic {
        0x10b => 96usize,
        0x20b => 112usize,
        _ => return Err(format!("unsupported optional-header magic {magic:#x}")),
    };
    if directory_offset + 8 > optional_header_size {
        return Err("optional header has no export data directory".to_owned());
    }

    let headers_size = u32_at(bytes, optional_header + 60)?;
    let export_directory = optional_header + directory_offset;
    let export_rva = u32_at(bytes, export_directory)?;
    let export_size = u32_at(bytes, export_directory + 4)?;
    if export_rva == 0 || export_size == 0 {
        return Err("PE has no export directory".to_owned());
    }

    let section_table = optional_header_end;
    let mut sections = Vec::with_capacity(section_count);
    for index in 0..section_count {
        let offset = section_table
            .checked_add(
                index
                    .checked_mul(40)
                    .ok_or_else(|| "section-table offset overflow".to_owned())?,
            )
            .ok_or_else(|| "section-table offset overflow".to_owned())?;
        sections.push(Section {
            virtual_address: u32_at(bytes, offset + 12)?,
            raw_size: u32_at(bytes, offset + 16)?,
            raw_offset: u32_at(bytes, offset + 20)?,
        });
    }

    let export_offset = rva_to_offset(bytes, export_rva, 40, headers_size, &sections)?;
    let dll_name_rva = u32_at(bytes, export_offset + 12)?;
    let ordinal_base = u32_at(bytes, export_offset + 16)?;
    let function_count = u32_at(bytes, export_offset + 20)?;
    let name_count = u32_at(bytes, export_offset + 24)?;
    let functions_rva = u32_at(bytes, export_offset + 28)?;
    let names_rva = u32_at(bytes, export_offset + 32)?;
    let name_ordinals_rva = u32_at(bytes, export_offset + 36)?;
    let function_count_usize = to_usize(function_count, "export function count")?;
    let name_count_usize = to_usize(name_count, "export name count")?;

    let functions_length = function_count_usize
        .checked_mul(4)
        .ok_or_else(|| "export address table size overflow".to_owned())?;
    let names_length = name_count_usize
        .checked_mul(4)
        .ok_or_else(|| "export name table size overflow".to_owned())?;
    let ordinals_length = name_count_usize
        .checked_mul(2)
        .ok_or_else(|| "export ordinal table size overflow".to_owned())?;
    let functions_offset = rva_to_offset(
        bytes,
        functions_rva,
        functions_length,
        headers_size,
        &sections,
    )?;
    let names_offset = rva_to_offset(bytes, names_rva, names_length, headers_size, &sections)?;
    let ordinals_offset = rva_to_offset(
        bytes,
        name_ordinals_rva,
        ordinals_length,
        headers_size,
        &sections,
    )?;
    let export_end = export_rva
        .checked_add(export_size)
        .ok_or_else(|| "export directory range overflow".to_owned())?;

    let mut exports = Vec::with_capacity(name_count_usize);
    for index in 0..name_count_usize {
        let name_rva = u32_at(bytes, names_offset + index * 4)?;
        let function_index = u32::from(u16_at(bytes, ordinals_offset + index * 2)?);
        if function_index >= function_count {
            return Err(format!("export name {index} has invalid function index"));
        }
        let ordinal = ordinal_base
            .checked_add(function_index)
            .ok_or_else(|| "export ordinal overflow".to_owned())?;
        let ordinal = u16::try_from(ordinal)
            .map_err(|_| format!("export ordinal {ordinal} does not fit in 16 bits"))?;
        let function_index = to_usize(function_index, "export function index")?;
        let function_rva = u32_at(bytes, functions_offset + function_index * 4)?;
        let forwarder = if (export_rva..export_end).contains(&function_rva) {
            Some(c_string_at_rva(
                bytes,
                function_rva,
                headers_size,
                &sections,
            )?)
        } else {
            None
        };
        exports.push(PeExport {
            ordinal,
            name: c_string_at_rva(bytes, name_rva, headers_size, &sections)?,
            forwarder,
        });
    }
    exports.sort_by_key(|export| export.ordinal);

    Ok(PeImage {
        machine,
        dll_name: c_string_at_rva(bytes, dll_name_rva, headers_size, &sections)?,
        function_count,
        exports,
    })
}

fn oracle_pe_candidates() -> Vec<PathBuf> {
    let oracle = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/oracle");
    vec![
        oracle.join("wine-build/dlls/x3daudio1_2/x86_64-windows/x3daudio1_2.dll"),
        oracle.join("prefix/drive_c/windows/system32/x3daudio1_2.dll"),
        oracle.join("prefix/drive_c/windows/syswow64/x3daudio1_2.dll"),
    ]
}

#[test]
fn available_oracle_pe_exports_match_names_ordinals_and_forwarders() {
    let available: Vec<_> = oracle_pe_candidates()
        .into_iter()
        .filter(|path| path.is_file())
        .collect();
    if available.is_empty() {
        eprintln!("skipping PE conformance check: no x3daudio1_2.dll oracle PE found");
        return;
    }

    for path in available {
        let bytes = fs::read(&path)
            .unwrap_or_else(|error| panic!("failed to read oracle PE {}: {error}", path.display()));
        let image = parse_pe_exports(&bytes)
            .unwrap_or_else(|error| panic!("invalid oracle PE {}: {error}", path.display()));
        assert_eq!(image.dll_name, MODULE_NAME, "{}", path.display());

        let arch = if image.machine == 0x014c {
            "i386"
        } else {
            "!i386"
        };
        let expected: Vec<_> = EXPORTS
            .iter()
            .filter(|entry| entry.arch == arch)
            .map(|entry| (entry.ordinal, entry.name, entry.pe_forwarder))
            .collect();
        let actual: Vec<_> = image
            .exports
            .iter()
            .map(|entry| {
                (
                    entry.ordinal,
                    entry.name.as_str(),
                    entry.forwarder.as_deref(),
                )
            })
            .collect();

        assert_eq!(
            image.function_count as usize,
            expected.len(),
            "{}",
            path.display()
        );
        assert_eq!(actual, expected, "{}", path.display());
    }
}
