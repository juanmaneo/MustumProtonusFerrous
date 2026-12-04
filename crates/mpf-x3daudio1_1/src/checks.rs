use super::*;

#[test]
fn shared_source_helpers_follow_the_module_version() {
    assert_eq!(std::hint::black_box(X3DAUDIO1_VER), 1);
    assert_eq!(std::hint::black_box(XAUDIO2_VER), 1);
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
use std::{fs, path::Path};

#[test]
fn export_table_matches_wine_spec() {
    let expected: [(u16, &str, Option<&str>, usize, &str); 4] = [
        (
            1,
            "_X3DAudioCalculate@20",
            Some("i386"),
            5,
            "LEGACY_X3DAudioCalculate",
        ),
        (
            2,
            "_X3DAudioInitialize@12",
            Some("i386"),
            3,
            "LEGACY_X3DAudioInitialize",
        ),
        (
            1,
            "X3DAudioCalculate",
            Some("!i386"),
            5,
            "LEGACY_X3DAudioCalculate",
        ),
        (
            2,
            "X3DAudioInitialize",
            Some("!i386"),
            3,
            "LEGACY_X3DAudioInitialize",
        ),
    ];

    assert_eq!(MODULE_NAME, "x3daudio1_1.dll");
    assert_eq!(EXPORTS.len(), expected.len());
    for (entry, (ordinal, name, arch, arg_count, target)) in EXPORTS.iter().zip(expected) {
        assert_eq!(entry.ordinal, ordinal);
        assert_eq!(entry.name, name);
        assert_eq!(entry.calling_convention, "stdcall");
        assert_eq!(entry.arch, arch);
        assert_eq!(entry.arg_count, arg_count);
        assert_eq!(entry.target, target);
        assert_eq!(entry.forwarder, None);
        assert_eq!(find_by_name(name), Some(entry));
    }
    assert_eq!(find_by_name("X3DAudioMissing"), None);
}

#[test]
fn exports_match_available_oracle_pes() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let oracle_paths = [
        "target/oracle/wine-build/dlls/x3daudio1_1/x86_64-windows/x3daudio1_1.dll",
        "target/oracle/prefix/drive_c/windows/system32/x3daudio1_1.dll",
        "target/oracle/prefix/drive_c/windows/syswow64/x3daudio1_1.dll",
    ];

    let mut checked = 0;
    for relative_path in oracle_paths {
        let path = root.join(relative_path);
        if !path.is_file() {
            continue;
        }
        checked += 1;

        let bytes = fs::read(&path)
            .unwrap_or_else(|error| panic!("could not read oracle PE {}: {error}", path.display()));
        let image = parse_pe_exports(&bytes).unwrap_or_else(|error| {
            panic!("could not parse oracle PE {}: {error}", path.display())
        });
        assert_eq!(
            image.module_name,
            MODULE_NAME,
            "oracle PE {}",
            path.display()
        );

        let arch = match image.machine {
            0x014c => "i386",
            0x8664 => "!i386",
            machine => panic!(
                "unsupported oracle PE machine 0x{machine:04x} in {}",
                path.display()
            ),
        };
        let mut expected: Vec<_> = EXPORTS
            .iter()
            .filter(|entry| entry.arch == Some(arch))
            .map(|entry| PeExport {
                ordinal: u32::from(entry.ordinal),
                name: entry.name.to_owned(),
                forwarder: entry.forwarder.map(str::to_owned),
            })
            .collect();
        expected.sort_by(|left, right| left.name.cmp(&right.name));

        assert_eq!(
            image.function_count,
            expected.len(),
            "oracle PE {}",
            path.display()
        );
        let mut actual = image.exports;
        actual.sort_by(|left, right| left.name.cmp(&right.name));
        assert_eq!(actual, expected, "oracle PE {}", path.display());
    }

    if checked == 0 {
        eprintln!(
            "no x3daudio1_1 PE oracle found under target/oracle; export conformance check skipped"
        );
    }
}

#[derive(Debug, PartialEq, Eq)]
struct PeExport {
    ordinal: u32,
    name: String,
    forwarder: Option<String>,
}

struct PeImage {
    machine: u16,
    module_name: String,
    function_count: usize,
    exports: Vec<PeExport>,
}

struct Section {
    virtual_address: u32,
    virtual_size: u32,
    raw_offset: u32,
    raw_size: u32,
}

fn parse_pe_exports(bytes: &[u8]) -> Result<PeImage, String> {
    let pe_offset = u32_at(bytes, 0x3c)? as usize;
    if bytes_at(bytes, pe_offset, 4)? != b"PE\0\0" {
        return Err("missing PE signature".to_owned());
    }

    let coff = checked_add(pe_offset, 4)?;
    let machine = u16_at(bytes, coff)?;
    let section_count = u16_at(bytes, checked_add(coff, 2)?)? as usize;
    let optional_size = u16_at(bytes, checked_add(coff, 16)?)? as usize;
    let optional = checked_add(coff, 20)?;
    let magic = u16_at(bytes, optional)?;
    let (directory_offset, directory_count_offset) = match magic {
        0x010b => (96, 92),
        0x020b => (112, 108),
        _ => return Err(format!("unsupported optional-header magic 0x{magic:04x}")),
    };
    if optional_size < directory_offset + 8 {
        return Err("optional header has no export data directory".to_owned());
    }
    if u32_at(bytes, checked_add(optional, directory_count_offset)?)? == 0 {
        return Err("PE has no data directories".to_owned());
    }

    let export_directory = checked_add(optional, directory_offset)?;
    let export_rva = u32_at(bytes, export_directory)?;
    let export_size = u32_at(bytes, checked_add(export_directory, 4)?)?;
    if export_rva == 0 || export_size == 0 {
        return Err("PE has no export directory".to_owned());
    }

    let size_of_headers = u32_at(bytes, checked_add(optional, 60)?)?;
    let section_headers = checked_add(optional, optional_size)?;
    let mut sections = Vec::with_capacity(section_count);
    for index in 0..section_count {
        let section = checked_add(section_headers, index * 40)?;
        sections.push(Section {
            virtual_size: u32_at(bytes, checked_add(section, 8)?)?,
            virtual_address: u32_at(bytes, checked_add(section, 12)?)?,
            raw_size: u32_at(bytes, checked_add(section, 16)?)?,
            raw_offset: u32_at(bytes, checked_add(section, 20)?)?,
        });
    }

    let export = rva_offset(bytes, export_rva, size_of_headers, &sections)?;
    let module_name_rva = u32_at(bytes, checked_add(export, 12)?)?;
    let ordinal_base = u32_at(bytes, checked_add(export, 16)?)?;
    let function_count = u32_at(bytes, checked_add(export, 20)?)?;
    let name_count = u32_at(bytes, checked_add(export, 24)?)?;
    let functions_rva = u32_at(bytes, checked_add(export, 28)?)?;
    let names_rva = u32_at(bytes, checked_add(export, 32)?)?;
    let name_ordinals_rva = u32_at(bytes, checked_add(export, 36)?)?;

    if function_count != name_count {
        return Err(format!(
            "expected every export to be named, found {function_count} functions and {name_count} names"
        ));
    }
    let module_name = c_string_at_rva(bytes, module_name_rva, size_of_headers, &sections)?;
    let export_end = u64::from(export_rva) + u64::from(export_size);
    let mut exports = Vec::with_capacity(name_count as usize);

    for name_index in 0..name_count {
        let name_entry_rva = indexed_rva(names_rva, name_index, 4)?;
        let name_rva = u32_at(
            bytes,
            rva_offset(bytes, name_entry_rva, size_of_headers, &sections)?,
        )?;
        let ordinal_entry_rva = indexed_rva(name_ordinals_rva, name_index, 2)?;
        let function_index = u32::from(u16_at(
            bytes,
            rva_offset(bytes, ordinal_entry_rva, size_of_headers, &sections)?,
        )?);
        if function_index >= function_count {
            return Err(format!(
                "export name index {function_index} exceeds function table"
            ));
        }

        let function_entry_rva = indexed_rva(functions_rva, function_index, 4)?;
        let function_rva = u32_at(
            bytes,
            rva_offset(bytes, function_entry_rva, size_of_headers, &sections)?,
        )?;
        let ordinal = ordinal_base
            .checked_add(function_index)
            .ok_or_else(|| "export ordinal overflow".to_owned())?;
        let forwarder = if u64::from(function_rva) >= u64::from(export_rva)
            && u64::from(function_rva) < export_end
        {
            Some(c_string_at_rva(
                bytes,
                function_rva,
                size_of_headers,
                &sections,
            )?)
        } else {
            None
        };

        exports.push(PeExport {
            ordinal,
            name: c_string_at_rva(bytes, name_rva, size_of_headers, &sections)?,
            forwarder,
        });
    }

    Ok(PeImage {
        machine,
        module_name,
        function_count: function_count as usize,
        exports,
    })
}

fn bytes_at(bytes: &[u8], offset: usize, length: usize) -> Result<&[u8], String> {
    let end = checked_add(offset, length)?;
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

fn checked_add(left: usize, right: usize) -> Result<usize, String> {
    left.checked_add(right)
        .ok_or_else(|| "PE file offset overflow".to_owned())
}

fn indexed_rva(base: u32, index: u32, entry_size: u32) -> Result<u32, String> {
    base.checked_add(
        index
            .checked_mul(entry_size)
            .ok_or_else(|| "PE export table index overflow".to_owned())?,
    )
    .ok_or_else(|| "PE export RVA overflow".to_owned())
}

fn rva_offset(
    bytes: &[u8],
    rva: u32,
    size_of_headers: u32,
    sections: &[Section],
) -> Result<usize, String> {
    if rva < size_of_headers {
        return Ok(rva as usize);
    }

    for section in sections {
        let span = section.virtual_size.max(section.raw_size);
        let Some(delta) = rva.checked_sub(section.virtual_address) else {
            continue;
        };
        if delta >= span {
            continue;
        }
        if delta >= section.raw_size {
            return Err(format!("RVA {rva:#x} has no corresponding file data"));
        }
        let offset = section
            .raw_offset
            .checked_add(delta)
            .ok_or_else(|| "PE section offset overflow".to_owned())? as usize;
        bytes_at(bytes, offset, 1)?;
        return Ok(offset);
    }

    Err(format!("RVA {rva:#x} is outside PE sections"))
}

fn c_string_at_rva(
    bytes: &[u8],
    rva: u32,
    size_of_headers: u32,
    sections: &[Section],
) -> Result<String, String> {
    let offset = rva_offset(bytes, rva, size_of_headers, sections)?;
    let remaining = bytes
        .get(offset..)
        .ok_or_else(|| format!("string offset {offset:#x} is out of bounds"))?;
    let terminator = remaining
        .iter()
        .position(|byte| *byte == 0)
        .ok_or_else(|| format!("unterminated PE string at RVA {rva:#x}"))?;
    std::str::from_utf8(&remaining[..terminator])
        .map(str::to_owned)
        .map_err(|error| format!("invalid UTF-8 in PE string at RVA {rva:#x}: {error}"))
}
