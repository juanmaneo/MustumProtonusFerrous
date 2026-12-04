use super::*;

#[test]
fn version_constants_are_pinned() {
    assert_eq!(std::hint::black_box(X3DAUDIO1_VER), 6);
    assert_eq!(std::hint::black_box(XAUDIO2_VER), 6);
    assert_eq!(std::hint::black_box(X3DAUDIO_HANDLE_BYTESIZE), 20);
    let handle: X3dAudioHandle = [0; X3DAUDIO_HANDLE_BYTESIZE];
    assert_eq!(core::mem::size_of_val(&handle), 20);
}

#[test]
fn calling_conventions_are_cdecl() {
    assert_eq!(
        LEGACY_INITIALIZE_CALLING_CONVENTION,
        CallingConvention::Cdecl
    );
    assert_eq!(CALCULATE_CALLING_CONVENTION, CallingConvention::Cdecl);
    assert_ne!(CallingConvention::Cdecl, CallingConvention::Stdcall);
    fn cloned<T: Clone>(value: &T) -> T {
        T::clone(value)
    }

    let copied = LEGACY_INITIALIZE_CALLING_CONVENTION;
    assert_eq!(cloned(&copied), CallingConvention::Cdecl);
}

#[test]
fn export_table_matches_spec() {
    assert_eq!(MODULE_NAME, "x3daudio1_6.dll");
    assert_eq!(EXPORTS.len(), 2);

    let calc = find_by_name("X3DAudioCalculate").unwrap();
    assert_eq!(calc.spec_ordinal, SpecOrdinal::Automatic);
    assert_eq!(calc.pe_ordinal, 1);
    assert_eq!(
        calc.target,
        ExportTarget::Implementation("X3DAudioCalculate")
    );
    assert_eq!(calc.calling_convention, "cdecl");
    assert_eq!(calc.args, ["ptr", "ptr", "ptr", "long", "ptr"]);

    let init = find_by_name("X3DAudioInitialize").unwrap();
    assert_eq!(init.spec_ordinal, SpecOrdinal::Automatic);
    assert_eq!(init.pe_ordinal, 2);
    assert_eq!(
        init.target,
        ExportTarget::Implementation("LEGACY_X3DAudioInitialize")
    );
    assert_eq!(init.calling_convention, "cdecl");
    assert_eq!(init.args, ["long", "float", "ptr"]);

    assert_ne!(calc, init);
    assert!(find_by_name("X3DAudioInitialize8").is_none());
    assert!(find_by_name("LEGACY_X3DAudioInitialize").is_none());
}

#[test]
fn initialize_call_model_matches_shared_wine_source() {
    let call = legacy_x3daudio_initialize(0x3f, 343.5, 0x1000);
    assert_eq!(
        call,
        ForwardedCall::F3DAudioInitialize {
            chanmask: 0x3f,
            speed_of_sound: 343.5,
            handle: 0x1000,
        }
    );
    assert_eq!(call.target_name(), "F3DAudioInitialize");
    fn cloned<T: Clone>(value: &T) -> T {
        T::clone(value)
    }

    let copy = call;
    assert_eq!(cloned(&copy), call);
}

#[test]
fn calculate_call_model_matches_shared_wine_source() {
    let call = x3daudio_calculate(0x10, 0x20, 0x30, 0x0001_0003, 0x40);
    assert_eq!(
        call,
        ForwardedCall::F3DAudioCalculate {
            handle: 0x10,
            listener: 0x20,
            emitter: 0x30,
            flags: 0x0001_0003,
            out: 0x40,
        }
    );
    assert_eq!(call.target_name(), "F3DAudioCalculate");
    assert_ne!(call, legacy_x3daudio_initialize(0, 0.0, 0));
}

#[test]
fn available_oracle_pes_match_export_metadata() {
    const ORACLE_PES: &[&str] = &[
        "target/oracle/wine-build/dlls/x3daudio1_6/x86_64-windows/x3daudio1_6.dll",
        "target/oracle/wine-build/dlls/x3daudio1_6/i386-windows/x3daudio1_6.dll",
        "target/oracle/prefix/drive_c/windows/system32/x3daudio1_6.dll",
        "target/oracle/prefix/drive_c/windows/syswow64/x3daudio1_6.dll",
    ];

    let manifest_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let workspace_root = manifest_dir
        .parent()
        .and_then(std::path::Path::parent)
        .expect("crate should be located at workspace_root/crates/name");
    let mut checked = 0;

    for relative_path in ORACLE_PES {
        let path = workspace_root.join(relative_path);
        if !path.exists() {
            continue;
        }

        let bytes = std::fs::read(&path)
            .unwrap_or_else(|error| panic!("could not read oracle PE {}: {error}", path.display()));
        let mut actual = parse_pe_exports(&bytes).unwrap_or_else(|error| {
            panic!("could not parse oracle PE {}: {error}", path.display())
        });
        actual.entries.sort_by_key(|entry| entry.ordinal);

        assert_eq!(actual.module_name, MODULE_NAME, "{}", path.display());
        assert_eq!(
            actual.function_count as usize,
            EXPORTS.len(),
            "{}",
            path.display()
        );
        assert_eq!(actual.entries.len(), EXPORTS.len(), "{}", path.display());

        let expected: Vec<_> = EXPORTS
            .iter()
            .map(|entry| PeExport {
                name: entry.name.to_owned(),
                ordinal: entry.pe_ordinal,
                forwarder: match entry.target {
                    ExportTarget::Implementation(_) => None,
                    ExportTarget::Forwarder(name) => Some(name.to_owned()),
                },
            })
            .collect();
        assert_eq!(actual.entries, expected, "{}", path.display());
        checked += 1;
    }

    if checked == 0 {
        eprintln!("x3daudio1_6 oracle PE not present; skipping binary conformance assertions");
    }
}

#[derive(Debug, PartialEq, Eq)]
struct PeExport {
    name: String,
    ordinal: u16,
    forwarder: Option<String>,
}

struct ParsedExports {
    module_name: String,
    function_count: u32,
    entries: Vec<PeExport>,
}

#[derive(Clone, Copy)]
struct PeSection {
    virtual_size: u32,
    virtual_address: u32,
    raw_size: u32,
    raw_offset: u32,
}

fn read_u16(bytes: &[u8], offset: usize) -> Result<u16, &'static str> {
    let end = offset.checked_add(2).ok_or("offset overflow")?;
    let value = bytes.get(offset..end).ok_or("truncated 16-bit field")?;
    Ok(u16::from_le_bytes([value[0], value[1]]))
}

fn read_u32(bytes: &[u8], offset: usize) -> Result<u32, &'static str> {
    let end = offset.checked_add(4).ok_or("offset overflow")?;
    let value = bytes.get(offset..end).ok_or("truncated 32-bit field")?;
    Ok(u32::from_le_bytes([value[0], value[1], value[2], value[3]]))
}

fn checked_table(
    bytes: &[u8],
    offset: usize,
    count: usize,
    element_size: usize,
) -> Result<(), &'static str> {
    let byte_len = count
        .checked_mul(element_size)
        .ok_or("table size overflow")?;
    let end = offset
        .checked_add(byte_len)
        .ok_or("table offset overflow")?;
    bytes
        .get(offset..end)
        .map(|_| ())
        .ok_or("truncated export table")
}

fn rva_to_offset(
    rva: u32,
    size_of_headers: u32,
    sections: &[PeSection],
    bytes: &[u8],
) -> Option<usize> {
    if rva < size_of_headers {
        let offset = rva as usize;
        return (offset <= bytes.len()).then_some(offset);
    }

    for section in sections {
        let span = section.virtual_size.max(section.raw_size);
        let end = section.virtual_address.checked_add(span)?;
        if rva >= section.virtual_address && rva < end {
            let delta = rva - section.virtual_address;
            if delta >= section.raw_size {
                return None;
            }
            let offset = section.raw_offset.checked_add(delta)? as usize;
            return (offset <= bytes.len()).then_some(offset);
        }
    }

    None
}

fn c_string_at_rva(
    bytes: &[u8],
    rva: u32,
    size_of_headers: u32,
    sections: &[PeSection],
) -> Result<String, &'static str> {
    let offset = rva_to_offset(rva, size_of_headers, sections, bytes)
        .ok_or("string RVA is not backed by the PE file")?;
    let tail = bytes
        .get(offset..)
        .ok_or("string offset is outside the PE file")?;
    let end = tail
        .iter()
        .position(|&byte| byte == 0)
        .ok_or("unterminated PE string")?;
    std::str::from_utf8(&tail[..end])
        .map(str::to_owned)
        .map_err(|_| "PE export string is not UTF-8")
}

fn parse_pe_exports(bytes: &[u8]) -> Result<ParsedExports, &'static str> {
    if read_u16(bytes, 0)? != 0x5a4d {
        return Err("bad DOS signature");
    }
    let pe_offset = read_u32(bytes, 0x3c)? as usize;
    let signature_end = pe_offset
        .checked_add(4)
        .ok_or("PE header offset overflow")?;
    if bytes.get(pe_offset..signature_end) != Some(b"PE\0\0") {
        return Err("bad PE signature");
    }

    let coff_offset = signature_end;
    let section_count = read_u16(bytes, coff_offset + 2)? as usize;
    let optional_size = read_u16(bytes, coff_offset + 16)? as usize;
    let optional_offset = coff_offset
        .checked_add(20)
        .ok_or("optional header offset overflow")?;
    let magic = read_u16(bytes, optional_offset)?;
    let (directory_offset, directory_count_offset) = match magic {
        0x10b => (optional_offset + 96, optional_offset + 92),
        0x20b => (optional_offset + 112, optional_offset + 108),
        _ => return Err("unsupported PE optional header"),
    };
    if optional_size < directory_offset - optional_offset + 8 {
        return Err("optional header has no export data directory");
    }
    let directory_count = read_u32(bytes, directory_count_offset)?;
    if directory_count == 0 {
        return Err("PE has no export data directory");
    }
    let export_rva = read_u32(bytes, directory_offset)?;
    let export_size = read_u32(bytes, directory_offset + 4)?;
    if export_rva == 0 || export_size < 40 {
        return Err("PE has no usable export directory");
    }
    let size_of_headers = read_u32(bytes, optional_offset + 60)?;

    let sections_offset = optional_offset
        .checked_add(optional_size)
        .ok_or("section table offset overflow")?;
    checked_table(bytes, sections_offset, section_count, 40)?;
    let mut sections = Vec::with_capacity(section_count);
    for index in 0..section_count {
        let offset = sections_offset + index * 40;
        sections.push(PeSection {
            virtual_size: read_u32(bytes, offset + 8)?,
            virtual_address: read_u32(bytes, offset + 12)?,
            raw_size: read_u32(bytes, offset + 16)?,
            raw_offset: read_u32(bytes, offset + 20)?,
        });
    }

    let export_offset = rva_to_offset(export_rva, size_of_headers, &sections, bytes)
        .ok_or("export directory RVA is not backed by the PE file")?;
    let ordinal_base = read_u32(bytes, export_offset + 16)?;
    let function_count = read_u32(bytes, export_offset + 20)?;
    let name_count = read_u32(bytes, export_offset + 24)?;
    let functions_rva = read_u32(bytes, export_offset + 28)?;
    let names_rva = read_u32(bytes, export_offset + 32)?;
    let ordinals_rva = read_u32(bytes, export_offset + 36)?;

    let functions_offset = rva_to_offset(functions_rva, size_of_headers, &sections, bytes)
        .ok_or("function table RVA is not backed by the PE file")?;
    let names_offset = rva_to_offset(names_rva, size_of_headers, &sections, bytes)
        .ok_or("name table RVA is not backed by the PE file")?;
    let ordinals_offset = rva_to_offset(ordinals_rva, size_of_headers, &sections, bytes)
        .ok_or("ordinal table RVA is not backed by the PE file")?;
    let function_count = usize::try_from(function_count).map_err(|_| "function count overflow")?;
    let name_count = usize::try_from(name_count).map_err(|_| "name count overflow")?;
    checked_table(bytes, functions_offset, function_count, 4)?;
    checked_table(bytes, names_offset, name_count, 4)?;
    checked_table(bytes, ordinals_offset, name_count, 2)?;

    let export_end = export_rva
        .checked_add(export_size)
        .ok_or("export directory range overflow")?;
    let module_name = c_string_at_rva(
        bytes,
        read_u32(bytes, export_offset + 12)?,
        size_of_headers,
        &sections,
    )?;
    let mut entries = Vec::with_capacity(name_count);
    for index in 0..name_count {
        let name_rva = read_u32(bytes, names_offset + index * 4)?;
        let ordinal_index = read_u16(bytes, ordinals_offset + index * 2)? as usize;
        if ordinal_index >= function_count {
            return Err("export name ordinal is out of range");
        }
        let ordinal = ordinal_base
            .checked_add(ordinal_index as u32)
            .and_then(|value| u16::try_from(value).ok())
            .ok_or("export ordinal is out of range")?;
        let function_rva = read_u32(bytes, functions_offset + ordinal_index * 4)?;
        let forwarder = if (export_rva..export_end).contains(&function_rva) {
            Some(c_string_at_rva(
                bytes,
                function_rva,
                size_of_headers,
                &sections,
            )?)
        } else {
            None
        };
        entries.push(PeExport {
            name: c_string_at_rva(bytes, name_rva, size_of_headers, &sections)?,
            ordinal,
            forwarder,
        });
    }

    Ok(ParsedExports {
        module_name,
        function_count: u32::try_from(function_count).map_err(|_| "function count overflow")?,
        entries,
    })
}
