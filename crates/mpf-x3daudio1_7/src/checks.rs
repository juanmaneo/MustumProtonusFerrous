use super::*;
use std::path::Path;

#[test]
fn export_metadata_matches_the_wine_spec() {
    assert_eq!(MODULE_NAME, "x3daudio1_7.dll");
    assert_eq!(
        EXPORTS,
        [
            ExportEntry {
                name: "X3DAudioCalculate",
                spec_ordinal: None,
                ordinal: 1,
                target: "X3DAudioCalculate",
                forwarder: None,
                calling_convention: "cdecl",
                args: &["ptr", "ptr", "ptr", "long", "ptr"],
            },
            ExportEntry {
                name: "X3DAudioInitialize",
                spec_ordinal: None,
                ordinal: 2,
                target: "LEGACY_X3DAudioInitialize",
                forwarder: None,
                calling_convention: "cdecl",
                args: &["long", "float", "ptr"],
            },
        ]
    );

    assert_eq!(find_by_name("X3DAudioCalculate"), Some(&EXPORTS[0]));
    assert_eq!(find_by_name("X3DAudioInitialize"), Some(&EXPORTS[1]));
    assert_eq!(find_by_name("X3DAudioInitialize8"), None);
    assert_eq!(find_by_name("LEGACY_X3DAudioInitialize"), None);
}

#[derive(Debug, PartialEq, Eq)]
struct PeExport {
    name: String,
    ordinal: u32,
    forwarder: Option<String>,
}

#[derive(Debug)]
struct PeExports {
    module_name: String,
    function_count: u32,
    exports: Vec<PeExport>,
}

#[derive(Clone, Copy)]
struct Section {
    virtual_address: u32,
    virtual_size: u32,
    raw_offset: u32,
    raw_size: u32,
}

fn bytes_at(data: &[u8], offset: usize, length: usize) -> Result<&[u8], String> {
    let end = offset
        .checked_add(length)
        .ok_or_else(|| "file offset overflow".to_owned())?;
    data.get(offset..end)
        .ok_or_else(|| format!("file range {offset:#x}..{end:#x} is out of bounds"))
}

fn u16_at(data: &[u8], offset: usize) -> Result<u16, String> {
    Ok(u16::from_le_bytes(
        bytes_at(data, offset, 2)?.try_into().unwrap(),
    ))
}

fn u32_at(data: &[u8], offset: usize) -> Result<u32, String> {
    Ok(u32::from_le_bytes(
        bytes_at(data, offset, 4)?.try_into().unwrap(),
    ))
}

fn offset_for_rva(rva: u32, size_of_headers: u32, sections: &[Section]) -> Result<usize, String> {
    if rva < size_of_headers {
        return Ok(rva as usize);
    }

    for section in sections {
        let extent = section.virtual_size.max(section.raw_size);
        let end = section
            .virtual_address
            .checked_add(extent)
            .ok_or_else(|| "section RVA range overflow".to_owned())?;
        if (section.virtual_address..end).contains(&rva) {
            let delta = rva - section.virtual_address;
            if delta >= section.raw_size {
                return Err(format!("RVA {rva:#x} has no raw file data"));
            }
            return section
                .raw_offset
                .checked_add(delta)
                .map(|offset| offset as usize)
                .ok_or_else(|| "section file offset overflow".to_owned());
        }
    }

    Err(format!("RVA {rva:#x} is outside PE headers and sections"))
}

fn c_string_at_rva(
    data: &[u8],
    rva: u32,
    size_of_headers: u32,
    sections: &[Section],
) -> Result<String, String> {
    let offset = offset_for_rva(rva, size_of_headers, sections)?;
    let tail = data
        .get(offset..)
        .ok_or_else(|| format!("string RVA {rva:#x} is outside the file"))?;
    let end = tail
        .iter()
        .position(|byte| *byte == 0)
        .ok_or_else(|| format!("string at RVA {rva:#x} is not NUL-terminated"))?;
    std::str::from_utf8(&tail[..end])
        .map(str::to_owned)
        .map_err(|error| format!("string at RVA {rva:#x} is not UTF-8: {error}"))
}

fn read_pe_exports(path: &Path) -> Result<PeExports, String> {
    let data = std::fs::read(path).map_err(|error| format!("{}: {error}", path.display()))?;
    let pe_offset = u32_at(&data, 0x3c)? as usize;
    if bytes_at(&data, pe_offset, 4)? != b"PE\0\0" {
        return Err("missing PE signature".to_owned());
    }

    let section_count = u16_at(&data, pe_offset + 6)? as usize;
    let optional_header_size = u16_at(&data, pe_offset + 20)? as usize;
    let optional_header = pe_offset + 24;
    let data_directory_offset = match u16_at(&data, optional_header)? {
        0x10b => 96,
        0x20b => 112,
        magic => return Err(format!("unsupported PE optional-header magic {magic:#x}")),
    };
    let size_of_headers = u32_at(&data, optional_header + 60)?;
    let export_directory = optional_header + data_directory_offset;
    let export_rva = u32_at(&data, export_directory)?;
    let export_size = u32_at(&data, export_directory + 4)?;
    if export_rva == 0 || export_size < 40 {
        return Err("PE has no complete export directory".to_owned());
    }
    let export_end = export_rva
        .checked_add(export_size)
        .ok_or_else(|| "export directory RVA range overflow".to_owned())?;

    let sections_offset = optional_header + optional_header_size;
    let mut sections = Vec::with_capacity(section_count);
    for index in 0..section_count {
        let offset = sections_offset + index * 40;
        sections.push(Section {
            virtual_size: u32_at(&data, offset + 8)?,
            virtual_address: u32_at(&data, offset + 12)?,
            raw_size: u32_at(&data, offset + 16)?,
            raw_offset: u32_at(&data, offset + 20)?,
        });
    }

    let export_offset = offset_for_rva(export_rva, size_of_headers, &sections)?;
    let module_name_rva = u32_at(&data, export_offset + 12)?;
    let ordinal_base = u32_at(&data, export_offset + 16)?;
    let function_count = u32_at(&data, export_offset + 20)?;
    let name_count = u32_at(&data, export_offset + 24)?;
    let functions_offset = offset_for_rva(
        u32_at(&data, export_offset + 28)?,
        size_of_headers,
        &sections,
    )?;
    let names_offset = offset_for_rva(
        u32_at(&data, export_offset + 32)?,
        size_of_headers,
        &sections,
    )?;
    let name_ordinals_offset = offset_for_rva(
        u32_at(&data, export_offset + 36)?,
        size_of_headers,
        &sections,
    )?;

    let mut exports = Vec::with_capacity(name_count as usize);
    for index in 0..name_count as usize {
        let name_rva = u32_at(&data, names_offset + index * 4)?;
        let name = c_string_at_rva(&data, name_rva, size_of_headers, &sections)?;
        let function_index = u16_at(&data, name_ordinals_offset + index * 2)? as usize;
        if function_index >= function_count as usize {
            return Err(format!(
                "export {name} has invalid function index {function_index}"
            ));
        }
        let function_rva = u32_at(&data, functions_offset + function_index * 4)?;
        let forwarder = if (export_rva..export_end).contains(&function_rva) {
            Some(c_string_at_rva(
                &data,
                function_rva,
                size_of_headers,
                &sections,
            )?)
        } else {
            None
        };
        let ordinal = ordinal_base
            .checked_add(function_index as u32)
            .ok_or_else(|| "export ordinal overflow".to_owned())?;
        exports.push(PeExport {
            name,
            ordinal,
            forwarder,
        });
    }
    exports.sort_by(|left, right| left.name.cmp(&right.name));

    Ok(PeExports {
        module_name: c_string_at_rva(&data, module_name_rva, size_of_headers, &sections)?,
        function_count,
        exports,
    })
}

#[test]
fn available_oracle_pe_exports_match_metadata() {
    let project_root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let oracle_paths = [
        "target/oracle/wine-build/dlls/x3daudio1_7/x86_64-windows/x3daudio1_7.dll",
        "target/oracle/prefix/drive_c/windows/system32/x3daudio1_7.dll",
        "target/oracle/prefix/drive_c/windows/syswow64/x3daudio1_7.dll",
    ];
    let mut found_oracle = false;

    for relative_path in oracle_paths {
        let path = project_root.join(relative_path);
        if !path.is_file() {
            continue;
        }
        found_oracle = true;
        let pe = read_pe_exports(&path).unwrap_or_else(|error| panic!("{error}"));
        assert_eq!(pe.module_name, MODULE_NAME, "{}", path.display());
        assert_eq!(
            pe.function_count as usize,
            EXPORTS.len(),
            "{}",
            path.display()
        );
        assert_eq!(pe.exports.len(), EXPORTS.len(), "{}", path.display());

        let mut expected: Vec<_> = EXPORTS
            .iter()
            .map(|entry| PeExport {
                name: entry.name.to_owned(),
                ordinal: u32::from(entry.ordinal),
                forwarder: entry.forwarder.map(str::to_owned),
            })
            .collect();
        expected.sort_by(|left, right| left.name.cmp(&right.name));
        assert_eq!(pe.exports, expected, "{}", path.display());
    }

    if !found_oracle {
        eprintln!("No x3daudio1_7.dll PE found under target/oracle; PE conformance check skipped");
    }
}

#[test]
fn source_helpers_preserve_x3daudio_v7_forwarding_contract() {
    assert!(std::hint::black_box(X3DAUDIO1_VER) == 7);
    assert!(std::hint::black_box(XAUDIO2_VER) == 7);
    assert!(std::hint::black_box(X3DAUDIO_HANDLE_BYTESIZE) == 20);
    assert!(std::hint::black_box(LEGACY_INITIALIZE_CALLING_CONVENTION) == CallingConvention::Cdecl);
    assert!(std::hint::black_box(CALCULATE_CALLING_CONVENTION) == CallingConvention::Cdecl);

    let initialize = legacy_x3daudio_initialize(0x3, 343.5, 0x1000);
    assert!(initialize.target_name() == "F3DAudioInitialize");
    assert!(
        initialize
            == ForwardedCall::F3DAudioInitialize {
                chanmask: 0x3,
                speed_of_sound: 343.5,
                handle: 0x1000,
            }
    );

    let calculate = x3daudio_calculate(0x1000, 0x2000, 0x3000, 0x1, 0x4000);
    assert!(calculate.target_name() == "F3DAudioCalculate");
    assert!(
        calculate
            == ForwardedCall::F3DAudioCalculate {
                handle: 0x1000,
                listener: 0x2000,
                emitter: 0x3000,
                flags: 0x1,
                out: 0x4000,
            }
    );
}
