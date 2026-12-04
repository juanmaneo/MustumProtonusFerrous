use super::*;

#[test]
fn version_and_exports_match_spec() {
    assert_eq!(XAPOFX1_VER, 4);
    assert_eq!(XAUDIO2_VER, 6);
    assert_eq!(MODULE_NAME, "xapofx1_4.dll");
    assert_eq!(EXPORTS.len(), 1);
    let entry = find_by_name("CreateFX").unwrap();
    assert!(
        entry
            == &ExportEntry {
                name: "CreateFX",
                ordinal: 1,
                calling_convention: "cdecl",
                arg_count: 2,
                argument_types: &["ptr", "ptr"],
                forwarder: None,
            }
    );
    assert!(find_by_name("Missing").is_none());
}

#[derive(Debug, PartialEq, Eq)]
struct PeExport {
    ordinal: u32,
    name: Option<String>,
    forwarder: Option<String>,
}

struct PeSection {
    virtual_address: u32,
    raw_size: u32,
    raw_pointer: u32,
}

fn read_bytes(data: &[u8], offset: usize, length: usize) -> Result<&[u8], String> {
    let end = offset
        .checked_add(length)
        .ok_or_else(|| "file offset overflow".to_owned())?;
    data.get(offset..end)
        .ok_or_else(|| format!("file range {offset:#x}..{end:#x} is out of bounds"))
}

fn read_u16(data: &[u8], offset: usize) -> Result<u16, String> {
    let bytes = read_bytes(data, offset, 2)?;
    Ok(u16::from_le_bytes([bytes[0], bytes[1]]))
}

fn read_u32(data: &[u8], offset: usize) -> Result<u32, String> {
    let bytes = read_bytes(data, offset, 4)?;
    Ok(u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
}

fn rva_to_offset(sections: &[PeSection], size_of_headers: u32, rva: u32) -> Result<usize, String> {
    if rva < size_of_headers {
        return usize::try_from(rva).map_err(|_| "header RVA does not fit usize".to_owned());
    }

    for section in sections {
        if let Some(delta) = rva.checked_sub(section.virtual_address) {
            if delta < section.raw_size {
                return usize::try_from(section.raw_pointer + delta)
                    .map_err(|_| "section file offset does not fit usize".to_owned());
            }
        }
    }
    Err(format!("RVA {rva:#x} is not backed by file data"))
}

fn read_c_string_at_rva(
    data: &[u8],
    sections: &[PeSection],
    size_of_headers: u32,
    rva: u32,
) -> Result<String, String> {
    let offset = rva_to_offset(sections, size_of_headers, rva)?;
    let bytes = data
        .get(offset..)
        .ok_or_else(|| format!("RVA {rva:#x} maps outside the file"))?;
    let length = bytes
        .iter()
        .position(|byte| *byte == 0)
        .ok_or_else(|| format!("unterminated PE string at RVA {rva:#x}"))?;
    String::from_utf8(bytes[..length].to_vec())
        .map_err(|_| format!("non-UTF-8 PE string at RVA {rva:#x}"))
}

fn read_pe_exports(data: &[u8]) -> Result<Vec<PeExport>, String> {
    if read_bytes(data, 0, 2)? != b"MZ" {
        return Err("missing DOS signature".to_owned());
    }
    let nt_offset = usize::try_from(read_u32(data, 0x3c)?)
        .map_err(|_| "PE header offset does not fit usize".to_owned())?;
    if read_bytes(data, nt_offset, 4)? != b"PE\0\0" {
        return Err("missing PE signature".to_owned());
    }

    let coff_offset = nt_offset + 4;
    let section_count = usize::from(read_u16(data, coff_offset + 2)?);
    let optional_header_size = usize::from(read_u16(data, coff_offset + 16)?);
    let optional_offset = coff_offset + 20;
    let optional_magic = read_u16(data, optional_offset)?;
    let (directory_offset, directory_count_offset) = match optional_magic {
        0x10b => (96, 92),
        0x20b => (112, 108),
        _ => {
            return Err(format!(
                "unsupported optional-header magic {optional_magic:#x}"
            ))
        }
    };
    if read_u32(data, optional_offset + directory_count_offset)? == 0 {
        return Err("PE has no data directories".to_owned());
    }
    if optional_header_size < directory_offset + 8 {
        return Err("optional header is too short for export directory".to_owned());
    }
    let size_of_headers = read_u32(data, optional_offset + 60)?;
    let export_rva = read_u32(data, optional_offset + directory_offset)?;
    let export_size = read_u32(data, optional_offset + directory_offset + 4)?;
    if export_rva == 0 || export_size == 0 {
        return Err("PE has no export directory".to_owned());
    }
    let export_end = export_rva
        .checked_add(export_size)
        .ok_or_else(|| "export directory range overflow".to_owned())?;

    let section_table = optional_offset + optional_header_size;
    let mut sections = Vec::with_capacity(section_count);
    for index in 0..section_count {
        let section_offset = section_table + index * 40;
        read_bytes(data, section_offset, 40)?;
        sections.push(PeSection {
            virtual_address: read_u32(data, section_offset + 12)?,
            raw_size: read_u32(data, section_offset + 16)?,
            raw_pointer: read_u32(data, section_offset + 20)?,
        });
    }

    let export_offset = rva_to_offset(&sections, size_of_headers, export_rva)?;
    read_bytes(data, export_offset, 40)?;
    let ordinal_base = read_u32(data, export_offset + 16)?;
    let function_count = usize::try_from(read_u32(data, export_offset + 20)?)
        .map_err(|_| "function count does not fit usize".to_owned())?;
    let name_count = usize::try_from(read_u32(data, export_offset + 24)?)
        .map_err(|_| "name count does not fit usize".to_owned())?;
    let functions_rva = read_u32(data, export_offset + 28)?;
    let names_rva = read_u32(data, export_offset + 32)?;
    let name_ordinals_rva = read_u32(data, export_offset + 36)?;

    let functions_offset = rva_to_offset(&sections, size_of_headers, functions_rva)?;
    read_bytes(data, functions_offset, function_count * 4)?;
    let names_offset = rva_to_offset(&sections, size_of_headers, names_rva)?;
    read_bytes(data, names_offset, name_count * 4)?;
    let name_ordinals_offset = rva_to_offset(&sections, size_of_headers, name_ordinals_rva)?;
    read_bytes(data, name_ordinals_offset, name_count * 2)?;

    let mut names_by_function = vec![Vec::new(); function_count];
    for index in 0..name_count {
        let name_rva = read_u32(data, names_offset + index * 4)?;
        let function_index = usize::from(read_u16(data, name_ordinals_offset + index * 2)?);
        if function_index >= function_count {
            return Err(format!(
                "export name refers to function index {function_index}"
            ));
        }
        names_by_function[function_index].push(read_c_string_at_rva(
            data,
            &sections,
            size_of_headers,
            name_rva,
        )?);
    }

    let mut exports = Vec::new();
    for (index, names) in names_by_function.iter().enumerate() {
        let function_rva = read_u32(data, functions_offset + index * 4)?;
        if function_rva == 0 {
            continue;
        }
        let ordinal = ordinal_base
            .checked_add(u32::try_from(index).map_err(|_| "ordinal index does not fit u32")?)
            .ok_or_else(|| "export ordinal overflow".to_owned())?;
        let forwarder = if (export_rva..export_end).contains(&function_rva) {
            Some(read_c_string_at_rva(
                data,
                &sections,
                size_of_headers,
                function_rva,
            )?)
        } else {
            None
        };
        if names.is_empty() {
            exports.push(PeExport {
                ordinal,
                name: None,
                forwarder,
            });
        } else {
            for name in names {
                exports.push(PeExport {
                    ordinal,
                    name: Some(name.clone()),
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
    Ok(exports)
}

#[test]
fn prebuilt_pe_exports_match_spec_when_available() {
    const ORACLE_PES: &[&str] = &[
        "../../target/oracle/wine-build/dlls/xapofx1_4/x86_64-windows/xapofx1_4.dll",
        "../../target/oracle/prefix/drive_c/windows/system32/xapofx1_4.dll",
        "../../target/oracle/prefix/drive_c/windows/syswow64/xapofx1_4.dll",
    ];

    let manifest_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let expected: Vec<_> = EXPORTS
        .iter()
        .map(|entry| PeExport {
            ordinal: entry.ordinal,
            name: Some(entry.name.to_owned()),
            forwarder: entry.forwarder.map(str::to_owned),
        })
        .collect();
    let mut found_oracle = false;

    for relative_path in ORACLE_PES {
        let path = manifest_dir.join(relative_path);
        if !path.is_file() {
            continue;
        }
        found_oracle = true;
        let data = std::fs::read(&path)
            .unwrap_or_else(|error| panic!("failed to read {}: {error}", path.display()));
        let actual = read_pe_exports(&data)
            .unwrap_or_else(|error| panic!("failed to parse {}: {error}", path.display()));
        assert_eq!(actual, expected, "PE exports differ for {}", path.display());
    }

    if !found_oracle {
        eprintln!("no xapofx1_4 PE oracle found; skipping PE conformance check");
    }
}

#[test]
fn resolve_fx_class_maps_all_builtin_and_external_clsids() {
    assert!(resolve_fx_class(&CLSID_FX_REVERB27) == CreateFxTarget::BuiltIn(FxClass::Reverb));
    assert!(resolve_fx_class(&CLSID_FX_REVERB) == CreateFxTarget::BuiltIn(FxClass::Reverb));
    assert!(resolve_fx_class(&CLSID_FX_EQ27) == CreateFxTarget::BuiltIn(FxClass::Eq));
    assert!(resolve_fx_class(&CLSID_FX_EQ) == CreateFxTarget::BuiltIn(FxClass::Eq));
    assert!(resolve_fx_class(&CLSID_FX_ECHO27) == CreateFxTarget::BuiltIn(FxClass::Echo));
    assert!(resolve_fx_class(&CLSID_FX_ECHO) == CreateFxTarget::BuiltIn(FxClass::Echo));
    assert!(
        resolve_fx_class(&CLSID_FX_MASTERING_LIMITER27)
            == CreateFxTarget::BuiltIn(FxClass::MasteringLimiter)
    );
    assert!(
        resolve_fx_class(&CLSID_FX_MASTERING_LIMITER)
            == CreateFxTarget::BuiltIn(FxClass::MasteringLimiter)
    );
    assert!(resolve_fx_class(&IID_IUNKNOWN) == CreateFxTarget::ExternalCoCreate);
}

#[test]
fn xapo_create_instance_checks_outer_and_fx_classes() {
    assert!(xapo_create_instance_class(&CLSID_FX_REVERB, true) == Err(CLASS_E_NOAGGREGATION));
    assert!(xapo_create_instance_class(&CLSID_FX_REVERB, false) == Ok(FxClass::Reverb));
    assert!(xapo_create_instance_class(&CLSID_FX_EQ, false) == Ok(FxClass::Eq));
    assert!(xapo_create_instance_class(&CLSID_FX_ECHO, false) == Ok(FxClass::Echo));
    assert!(
        xapo_create_instance_class(&CLSID_FX_MASTERING_LIMITER, false)
            == Ok(FxClass::MasteringLimiter)
    );
    assert!(xapo_create_instance_class(&CLSID_FX_REVERB27, false) == Err(E_INVALIDARG));
    assert_eq!(xapo_cf_lock_server(true), S_OK);
}

#[test]
fn xapo_query_interface_and_helpers() {
    assert!(xapo_query_interface(&IID_IUNKNOWN) == Ok(XapoInterface::Xapo));
    assert!(xapo_query_interface(&IID_IXAPO) == Ok(XapoInterface::Xapo));
    assert!(xapo_query_interface(&IID_IXAPO27) == Ok(XapoInterface::Xapo));
    assert!(xapo_query_interface(&IID_IXAPO_PARAMETERS) == Ok(XapoInterface::Parameters));
    assert!(xapo_query_interface(&IID_IXAPO27_PARAMETERS) == Ok(XapoInterface::Parameters));
    assert!(xapo_query_interface(&CLSID_FX_REVERB) == Err(E_NOINTERFACE));

    assert_eq!(calc_input_frames(480), 0);
    assert_eq!(calc_output_frames(480), 0);
    assert_eq!(get_registration_properties_status(S_OK), 0);
    assert_eq!(get_registration_properties_status(S_FALSE), 0);
    assert_eq!(get_registration_properties_status(E_NOTIMPL), E_NOTIMPL);
}
