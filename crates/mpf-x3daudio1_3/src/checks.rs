use super::*;
use std::{fs, path::Path};

#[test]
fn export_table_matches_wine_spec_metadata() {
    assert_eq!(MODULE_NAME, "x3daudio1_3.dll");
    assert_eq!(EXPORTS.len(), 2);

    let expected = [
        (
            "X3DAudioCalculate",
            None,
            Some(1),
            "cdecl",
            None,
            &["ptr", "ptr", "ptr", "long", "ptr"][..],
            "X3DAudioCalculate",
            None,
        ),
        (
            "X3DAudioInitialize",
            None,
            Some(2),
            "cdecl",
            None,
            &["long", "float", "ptr"][..],
            "LEGACY_X3DAudioInitialize",
            None,
        ),
    ];

    for (entry, expected) in EXPORTS.iter().zip(expected) {
        assert_eq!(entry.name, expected.0);
        assert_eq!(entry.ordinal, expected.1);
        assert_eq!(entry.pe_ordinal, expected.2);
        assert_eq!(entry.calling_convention, expected.3);
        assert_eq!(entry.arch, expected.4);
        assert_eq!(entry.args, expected.5);
        assert_eq!(entry.target, expected.6);
        assert_eq!(entry.forwarder, expected.7);
        assert_eq!(find_by_name(entry.name), Some(entry));
    }

    assert!(find_by_name("LEGACY_X3DAudioInitialize").is_none());
    assert!(find_by_name("X3DAudioMissing").is_none());
}

#[test]
fn available_oracle_pes_match_export_names_ordinals_and_forwarders() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let candidates = [
        root.join("../../target/oracle/wine-build/dlls/x3daudio1_3/x86_64-windows/x3daudio1_3.dll"),
        root.join("../../target/oracle/prefix/drive_c/windows/system32/x3daudio1_3.dll"),
        root.join("../../target/oracle/prefix/drive_c/windows/syswow64/x3daudio1_3.dll"),
    ];
    let mut checked = 0;

    for path in candidates.iter().filter(|path| path.is_file()) {
        let bytes = fs::read(path)
            .unwrap_or_else(|error| panic!("could not read oracle PE {}: {error}", path.display()));
        let pe_exports = parse_pe_exports(&bytes).unwrap_or_else(|error| {
            panic!("could not parse oracle PE {}: {error}", path.display())
        });

        assert_eq!(
            pe_exports.function_count as usize,
            EXPORTS.len(),
            "unexpected number of PE exports in {}",
            path.display()
        );
        assert_eq!(
            pe_exports.entries.len(),
            EXPORTS.len(),
            "unexpected number of named PE exports in {}",
            path.display()
        );

        for (actual, expected) in pe_exports.entries.iter().zip(EXPORTS.iter()) {
            assert_eq!(
                actual.name,
                expected.name,
                "PE export in {}",
                path.display()
            );
            assert_eq!(
                expected.pe_ordinal.map(u32::from),
                Some(actual.ordinal),
                "PE ordinal for {} in {}",
                actual.name,
                path.display()
            );
            assert_eq!(
                actual.forwarder.as_deref(),
                expected.forwarder,
                "PE forwarder for {} in {}",
                actual.name,
                path.display()
            );
        }
        checked += 1;
    }

    if checked == 0 {
        eprintln!("no x3daudio1_3 oracle PE found; PE conformance check skipped");
    }
}

#[derive(Debug)]
struct PeExport {
    name: String,
    ordinal: u32,
    forwarder: Option<String>,
}

#[derive(Debug)]
struct PeExports {
    function_count: u32,
    entries: Vec<PeExport>,
}

#[derive(Debug)]
struct Section {
    virtual_address: u32,
    raw_size: u32,
    raw_offset: u32,
}

fn parse_pe_exports(bytes: &[u8]) -> Result<PeExports, String> {
    if checked_slice(bytes, 0, 2)? != b"MZ" {
        return Err("missing DOS signature".into());
    }
    let pe_offset = read_u32(bytes, 0x3c)? as usize;
    if checked_slice(bytes, pe_offset, 4)? != b"PE\0\0" {
        return Err("missing PE signature".into());
    }

    let section_count = read_u16(bytes, pe_offset + 6)? as usize;
    let optional_header_size = read_u16(bytes, pe_offset + 20)? as usize;
    let optional_header = pe_offset + 24;
    let optional_magic = read_u16(bytes, optional_header)?;
    let data_directory_offset = match optional_magic {
        0x10b => 96,
        0x20b => 112,
        other => return Err(format!("unsupported optional-header magic {other:#x}")),
    };
    if optional_header_size < data_directory_offset + 8 {
        return Err("optional header does not contain an export directory entry".into());
    }

    let export_rva = read_u32(bytes, optional_header + data_directory_offset)?;
    let export_size = read_u32(bytes, optional_header + data_directory_offset + 4)?;
    if export_rva == 0 || export_size == 0 {
        return Err("PE has no export directory".into());
    }
    let headers_size = read_u32(bytes, optional_header + 60)?;

    let section_table = optional_header + optional_header_size;
    let mut sections = Vec::with_capacity(section_count);
    for index in 0..section_count {
        let offset = section_table + index * 40;
        sections.push(Section {
            virtual_address: read_u32(bytes, offset + 12)?,
            raw_size: read_u32(bytes, offset + 16)?,
            raw_offset: read_u32(bytes, offset + 20)?,
        });
    }
    let layout = PeLayout {
        headers_size,
        sections,
    };

    let export_offset = rva_to_offset(bytes, export_rva, &layout)?;
    checked_slice(bytes, export_offset, 40)?;
    let ordinal_base = read_u32(bytes, export_offset + 16)?;
    let function_count = read_u32(bytes, export_offset + 20)?;
    let name_count = read_u32(bytes, export_offset + 24)?;
    let functions_rva = read_u32(bytes, export_offset + 28)?;
    let names_rva = read_u32(bytes, export_offset + 32)?;
    let name_ordinals_rva = read_u32(bytes, export_offset + 36)?;
    let export_end = export_rva
        .checked_add(export_size)
        .ok_or_else(|| "export directory range overflows".to_owned())?;

    let mut entries = Vec::with_capacity(name_count as usize);
    for index in 0..name_count {
        let name_rva = read_u32(
            bytes,
            rva_to_offset(bytes, indexed_rva(names_rva, index, 4)?, &layout)?,
        )?;
        let name = read_c_string(bytes, rva_to_offset(bytes, name_rva, &layout)?)?;
        let ordinal_index = read_u16(
            bytes,
            rva_to_offset(bytes, indexed_rva(name_ordinals_rva, index, 2)?, &layout)?,
        )? as u32;
        if ordinal_index >= function_count {
            return Err(format!("export {name} has an out-of-range ordinal index"));
        }
        let function_rva = read_u32(
            bytes,
            rva_to_offset(
                bytes,
                indexed_rva(functions_rva, ordinal_index, 4)?,
                &layout,
            )?,
        )?;
        let forwarder = if (export_rva..export_end).contains(&function_rva) {
            Some(read_c_string(
                bytes,
                rva_to_offset(bytes, function_rva, &layout)?,
            )?)
        } else {
            None
        };
        let ordinal = ordinal_base
            .checked_add(ordinal_index)
            .ok_or_else(|| "export ordinal overflows".to_owned())?;
        entries.push(PeExport {
            name,
            ordinal,
            forwarder,
        });
    }

    Ok(PeExports {
        function_count,
        entries,
    })
}

struct PeLayout {
    headers_size: u32,
    sections: Vec<Section>,
}

fn rva_to_offset(bytes: &[u8], rva: u32, layout: &PeLayout) -> Result<usize, String> {
    if rva < layout.headers_size {
        let offset = rva as usize;
        checked_slice(bytes, offset, 1)?;
        return Ok(offset);
    }

    for section in &layout.sections {
        let Some(delta) = rva.checked_sub(section.virtual_address) else {
            continue;
        };
        if delta < section.raw_size {
            let offset = section
                .raw_offset
                .checked_add(delta)
                .ok_or_else(|| "section file offset overflows".to_owned())?
                as usize;
            checked_slice(bytes, offset, 1)?;
            return Ok(offset);
        }
    }
    Err(format!("RVA {rva:#x} is not backed by PE file data"))
}

fn indexed_rva(base: u32, index: u32, entry_size: u32) -> Result<u32, String> {
    base.checked_add(
        index
            .checked_mul(entry_size)
            .ok_or_else(|| "export table index overflows".to_owned())?,
    )
    .ok_or_else(|| "export table RVA overflows".to_owned())
}

fn read_c_string(bytes: &[u8], offset: usize) -> Result<String, String> {
    let remaining = bytes
        .get(offset..)
        .ok_or_else(|| format!("string offset {offset:#x} is outside the PE"))?;
    let end = remaining
        .iter()
        .position(|byte| *byte == 0)
        .ok_or_else(|| format!("unterminated string at PE offset {offset:#x}"))?;
    String::from_utf8(remaining[..end].to_vec())
        .map_err(|error| format!("non-UTF-8 export string: {error}"))
}

fn read_u16(bytes: &[u8], offset: usize) -> Result<u16, String> {
    let value = checked_slice(bytes, offset, 2)?;
    Ok(u16::from_le_bytes([value[0], value[1]]))
}

fn read_u32(bytes: &[u8], offset: usize) -> Result<u32, String> {
    let value = checked_slice(bytes, offset, 4)?;
    Ok(u32::from_le_bytes([value[0], value[1], value[2], value[3]]))
}

fn checked_slice(bytes: &[u8], offset: usize, length: usize) -> Result<&[u8], String> {
    let end = offset
        .checked_add(length)
        .ok_or_else(|| "PE file offset overflows".to_owned())?;
    bytes
        .get(offset..end)
        .ok_or_else(|| format!("PE data range {offset:#x}..{end:#x} is out of bounds"))
}

#[test]
fn source_helpers_preserve_x3daudio_v3_forwarding_contract() {
    assert!(std::hint::black_box(X3DAUDIO1_VER) == 3);
    assert!(std::hint::black_box(XAUDIO2_VER) == 3);
    assert!(std::hint::black_box(X3DAUDIO_HANDLE_BYTESIZE) == 20);
    assert!(module_calling_convention() == CallingConvention::Cdecl);
    assert!(module_calculate_symbol() == "X3DAudioCalculate");

    let handle = [0x5a; X3DAUDIO_HANDLE_BYTESIZE];
    assert!(
        legacy_x3daudio_initialize(0x3, 343.5, handle)
            == ForwardedCall::F3DAudioInitialize {
                chanmask: 0x3,
                speed_of_sound: 343.5,
                handle,
            }
    );
    assert!(
        x3daudio_calculate(handle, 0x1000, 0x2000, 0x1, 0x3000)
            == ForwardedCall::F3DAudioCalculate {
                handle,
                listener: 0x1000,
                emitter: 0x2000,
                flags: 0x1,
                out: 0x3000,
            }
    );
}
