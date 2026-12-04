use super::*;

#[test]
fn version_and_exports_match_spec() {
    assert_eq!(XAPOFX1_VER, 2);
    assert_eq!(XAUDIO2_VER, 3);
    assert_eq!(MODULE_NAME, "xapofx1_2.dll");
    assert_eq!(EXPORTS.len(), 1);
    let entry = find_by_name("CreateFX").unwrap();
    assert!(
        entry
            == &ExportEntry {
                name: "CreateFX",
                ordinal: 1,
                calling_convention: "cdecl",
                arguments: &["ptr", "ptr"],
                forwarder: None,
            }
    );
    assert!(find_by_name("Missing").is_none());
}

#[test]
fn exports_match_oracle_pe_when_available() {
    let crate_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let candidates = [
        crate_dir
            .join("../../target/oracle/wine-build/dlls/xapofx1_2/x86_64-windows/xapofx1_2.dll"),
        crate_dir.join("../../target/oracle/prefix/drive_c/windows/system32/xapofx1_2.dll"),
        crate_dir.join("../../target/oracle/c11/prefix/drive_c/windows/system32/xapofx1_2.dll"),
    ];
    let Some(path) = candidates.iter().find(|path| path.is_file()) else {
        eprintln!("xapofx1_2 oracle PE not found; skipping PE conformance check");
        return;
    };

    let bytes = std::fs::read(path).expect("read xapofx1_2 oracle PE");
    let pe_exports = read_pe_exports(&bytes).expect("parse xapofx1_2 oracle PE exports");
    assert_eq!(
        pe_exports.len(),
        EXPORTS.len(),
        "export count in {}",
        path.display()
    );

    for expected in &EXPORTS {
        let actual = pe_exports
            .iter()
            .find(|actual| actual.names.iter().any(|name| name == expected.name))
            .unwrap_or_else(|| panic!("{} missing from {}", expected.name, path.display()));
        assert_eq!(actual.names, [expected.name]);
        assert_eq!(actual.ordinal, expected.ordinal);
        assert_eq!(actual.forwarder.as_deref(), expected.forwarder);
    }
}

#[derive(Debug)]
struct PeExport {
    names: Vec<String>,
    ordinal: u32,
    forwarder: Option<String>,
}

fn read_pe_exports(bytes: &[u8]) -> Result<Vec<PeExport>, String> {
    if bytes.get(..2) != Some(b"MZ") {
        return Err("missing DOS signature".into());
    }
    let pe_header = read_u32(bytes, 0x3c)? as usize;
    if bytes.get(pe_header..pe_header + 4) != Some(b"PE\0\0") {
        return Err("missing PE signature".into());
    }

    let section_count = read_u16(bytes, pe_header + 6)? as usize;
    let optional_size = read_u16(bytes, pe_header + 20)? as usize;
    let optional = pe_header + 24;
    let magic = read_u16(bytes, optional)?;
    let (directory_offset, number_of_directories_offset) = match magic {
        0x10b => (96, 92),
        0x20b => (112, 108),
        _ => return Err(format!("unsupported optional-header magic {magic:#x}")),
    };
    if read_u32(bytes, optional + number_of_directories_offset)? == 0 {
        return Ok(Vec::new());
    }
    let export_rva = read_u32(bytes, optional + directory_offset)?;
    let export_size = read_u32(bytes, optional + directory_offset + 4)?;
    if export_rva == 0 || export_size == 0 {
        return Ok(Vec::new());
    }
    let headers_size = read_u32(bytes, optional + 60)?;

    let section_table = optional + optional_size;
    let mut sections = Vec::with_capacity(section_count);
    for index in 0..section_count {
        let section = section_table + index * 40;
        sections.push((
            read_u32(bytes, section + 8)?,
            read_u32(bytes, section + 12)?,
            read_u32(bytes, section + 16)?,
            read_u32(bytes, section + 20)?,
        ));
    }

    let export_offset = rva_to_offset(export_rva, headers_size, &sections)?;
    let ordinal_base = read_u32(bytes, export_offset + 16)?;
    let function_count = read_u32(bytes, export_offset + 20)? as usize;
    let name_count = read_u32(bytes, export_offset + 24)? as usize;
    let functions_offset = rva_to_offset(
        read_u32(bytes, export_offset + 28)?,
        headers_size,
        &sections,
    )?;
    let names_offset = rva_to_offset(
        read_u32(bytes, export_offset + 32)?,
        headers_size,
        &sections,
    )?;
    let ordinals_offset = rva_to_offset(
        read_u32(bytes, export_offset + 36)?,
        headers_size,
        &sections,
    )?;

    let mut names_by_function = vec![Vec::new(); function_count];
    for index in 0..name_count {
        let name_rva = read_u32(bytes, names_offset + index * 4)?;
        let function_index = read_u16(bytes, ordinals_offset + index * 2)? as usize;
        let name_offset = rva_to_offset(name_rva, headers_size, &sections)?;
        let name = read_c_string(bytes, name_offset)?;
        let names = names_by_function
            .get_mut(function_index)
            .ok_or_else(|| format!("name ordinal index {function_index} is out of range"))?;
        names.push(name);
    }

    let mut exports = Vec::new();
    for (index, names) in names_by_function.into_iter().enumerate() {
        let function_rva = read_u32(bytes, functions_offset + index * 4)?;
        if function_rva == 0 {
            continue;
        }
        let forwarder = if function_rva >= export_rva
            && function_rva < export_rva.saturating_add(export_size)
        {
            Some(read_c_string(
                bytes,
                rva_to_offset(function_rva, headers_size, &sections)?,
            )?)
        } else {
            None
        };
        exports.push(PeExport {
            names,
            ordinal: ordinal_base + index as u32,
            forwarder,
        });
    }
    Ok(exports)
}

fn rva_to_offset(
    rva: u32,
    headers_size: u32,
    sections: &[(u32, u32, u32, u32)],
) -> Result<usize, String> {
    if rva < headers_size {
        return Ok(rva as usize);
    }
    for &(virtual_size, virtual_address, raw_size, raw_offset) in sections {
        let span = virtual_size.max(raw_size);
        if rva >= virtual_address && rva - virtual_address < span {
            let delta = rva - virtual_address;
            if delta >= raw_size {
                return Err(format!("RVA {rva:#x} has no file-backed data"));
            }
            return Ok((raw_offset + delta) as usize);
        }
    }
    Err(format!("RVA {rva:#x} is outside PE sections"))
}

fn read_c_string(bytes: &[u8], offset: usize) -> Result<String, String> {
    let tail = bytes
        .get(offset..)
        .ok_or_else(|| format!("string offset {offset:#x} is outside PE file"))?;
    let end = tail
        .iter()
        .position(|byte| *byte == 0)
        .ok_or_else(|| format!("unterminated string at file offset {offset:#x}"))?;
    std::str::from_utf8(&tail[..end])
        .map(str::to_owned)
        .map_err(|error| format!("invalid UTF-8 in PE export string: {error}"))
}

fn read_u16(bytes: &[u8], offset: usize) -> Result<u16, String> {
    let value = bytes
        .get(offset..offset + 2)
        .ok_or_else(|| format!("u16 read out of bounds at {offset:#x}"))?;
    Ok(u16::from_le_bytes([value[0], value[1]]))
}

fn read_u32(bytes: &[u8], offset: usize) -> Result<u32, String> {
    let value = bytes
        .get(offset..offset + 4)
        .ok_or_else(|| format!("u32 read out of bounds at {offset:#x}"))?;
    Ok(u32::from_le_bytes([value[0], value[1], value[2], value[3]]))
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
