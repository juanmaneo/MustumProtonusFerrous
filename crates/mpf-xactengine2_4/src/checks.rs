use super::*;

#[test]
fn export_metadata_matches_the_wine_spec() {
    assert_eq!(MODULE_NAME, "xactengine2_4.dll");
    assert_eq!(EXPORTS.len(), 4);

    let expected = [
        (1, "DllCanUnloadNow", &[][..]),
        (
            2,
            "DllGetClassObject",
            &[SpecArg::Ptr, SpecArg::Ptr, SpecArg::Ptr][..],
        ),
        (3, "DllRegisterServer", &[][..]),
        (4, "DllUnregisterServer", &[][..]),
    ];

    for (entry, (ordinal, name, arguments)) in EXPORTS.iter().zip(expected) {
        assert_eq!(entry.ordinal, ordinal);
        assert_eq!(entry.name, name);
        assert_eq!(entry.calling_convention, CallingConvention::Stdcall);
        assert_eq!(entry.arguments, arguments);
        assert!(entry.private);
        assert_eq!(entry.forwarder, None);
        assert_eq!(find_by_name(name), Some(entry));
        assert_eq!(find_by_ordinal(ordinal), Some(entry));
    }

    assert_eq!(find_by_name("DllMissing"), None);
    assert_eq!(find_by_ordinal(0), None);
    assert_eq!(find_by_ordinal(5), None);
}

#[test]
fn available_oracle_pes_match_the_export_names_ordinals_and_forwarders() {
    let paths = oracle_pe_paths();
    if paths.is_empty() {
        eprintln!("no xactengine2_4 PE found under target/oracle; skipping PE conformance");
        return;
    }

    let expected: Vec<_> = EXPORTS
        .iter()
        .map(|entry| {
            (
                entry.ordinal,
                Some(entry.name.to_owned()),
                entry.forwarder.map(str::to_owned),
            )
        })
        .collect();

    for path in paths {
        let bytes = std::fs::read(&path)
            .unwrap_or_else(|error| panic!("failed to read oracle PE {}: {error}", path.display()));
        let actual = read_pe_exports(&bytes)
            .unwrap_or_else(|error| panic!("invalid oracle PE {}: {error}", path.display()));
        assert_eq!(actual, expected, "PE exports in {}", path.display());
    }
}

fn oracle_pe_paths() -> Vec<std::path::PathBuf> {
    if let Some(path) = std::env::var_os("MPF_XACTENGINE2_4_PE") {
        return vec![path.into()];
    }

    let crate_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    [
        "../../target/oracle/wine-build/dlls/xactengine2_4/x86_64-windows/xactengine2_4.dll",
        "../../target/oracle/prefix/drive_c/windows/system32/xactengine2_4.dll",
        "../../target/oracle/prefix/drive_c/windows/syswow64/xactengine2_4.dll",
    ]
    .into_iter()
    .map(|relative| crate_dir.join(relative))
    .filter(|path| path.is_file())
    .collect()
}

#[derive(Debug, PartialEq, Eq)]
struct PeExport {
    ordinal: u16,
    name: Option<String>,
    forwarder: Option<String>,
}

#[derive(Clone, Copy)]
struct Section {
    virtual_size: u32,
    virtual_address: u32,
    raw_size: u32,
    raw_pointer: u32,
}

type ParsedExport = (u16, Option<String>, Option<String>);

fn read_pe_exports(bytes: &[u8]) -> Result<Vec<ParsedExport>, String> {
    if read_u16(bytes, 0)? != 0x5a4d {
        return Err("missing DOS MZ signature".into());
    }
    let pe_offset = read_u32(bytes, 0x3c)? as usize;
    if bytes.get(pe_offset..pe_offset.checked_add(4).ok_or("PE offset overflow")?)
        != Some(b"PE\0\0")
    {
        return Err("missing PE signature".into());
    }

    let coff = pe_offset.checked_add(4).ok_or("COFF offset overflow")?;
    let section_count = read_u16(bytes, coff + 2)? as usize;
    let optional_size = read_u16(bytes, coff + 16)? as usize;
    let optional = coff
        .checked_add(20)
        .ok_or("optional-header offset overflow")?;
    let optional_end = optional
        .checked_add(optional_size)
        .ok_or("optional-header size overflow")?;
    if bytes.get(optional..optional_end).is_none() {
        return Err("truncated optional header".into());
    }

    let (directory_offset, number_of_directories_offset) = match read_u16(bytes, optional)? {
        0x10b => (optional + 96, optional + 92),
        0x20b => (optional + 112, optional + 108),
        magic => return Err(format!("unsupported PE optional-header magic {magic:#x}")),
    };
    if read_u32(bytes, number_of_directories_offset)? == 0 {
        return Err("PE has no data directories".into());
    }
    let export_rva = read_u32(bytes, directory_offset)?;
    let export_size = read_u32(bytes, directory_offset + 4)?;
    if export_rva == 0 || export_size == 0 {
        return Err("PE has no export directory".into());
    }

    let section_table = optional_end;
    let mut sections = Vec::with_capacity(section_count);
    for index in 0..section_count {
        let offset = section_table
            .checked_add(index.checked_mul(40).ok_or("section index overflow")?)
            .ok_or("section table offset overflow")?;
        sections.push(Section {
            virtual_size: read_u32(bytes, offset + 8)?,
            virtual_address: read_u32(bytes, offset + 12)?,
            raw_size: read_u32(bytes, offset + 16)?,
            raw_pointer: read_u32(bytes, offset + 20)?,
        });
    }

    let export_offset = rva_to_offset(export_rva, &sections, bytes)?;
    let ordinal_base = read_u32(bytes, export_offset + 16)?;
    let function_count = read_u32(bytes, export_offset + 20)? as usize;
    let name_count = read_u32(bytes, export_offset + 24)? as usize;
    let functions_rva = read_u32(bytes, export_offset + 28)?;
    let names_rva = read_u32(bytes, export_offset + 32)?;
    let name_ordinals_rva = read_u32(bytes, export_offset + 36)?;

    let mut names_by_function = vec![None; function_count];
    for index in 0..name_count {
        let name_rva = read_u32(
            bytes,
            rva_to_offset(
                names_rva
                    .checked_add(u32::try_from(index).map_err(|_| "name index overflow")? * 4)
                    .ok_or("name table RVA overflow")?,
                &sections,
                bytes,
            )?,
        )?;
        let name_index = read_u16(
            bytes,
            rva_to_offset(
                name_ordinals_rva
                    .checked_add(u32::try_from(index).map_err(|_| "name index overflow")? * 2)
                    .ok_or("name ordinal table RVA overflow")?,
                &sections,
                bytes,
            )?,
        )? as usize;
        let slot = names_by_function
            .get_mut(name_index)
            .ok_or("name ordinal is outside the function table")?;
        if slot
            .replace(read_c_string(
                bytes,
                rva_to_offset(name_rva, &sections, bytes)?,
            )?)
            .is_some()
        {
            return Err("multiple export names share one function slot".into());
        }
    }

    let export_end = export_rva
        .checked_add(export_size)
        .ok_or("export directory range overflow")?;
    let mut exports = Vec::new();
    for (index, name) in names_by_function.into_iter().enumerate() {
        let function_rva = read_u32(
            bytes,
            rva_to_offset(
                functions_rva
                    .checked_add(u32::try_from(index).map_err(|_| "function index overflow")? * 4)
                    .ok_or("function table RVA overflow")?,
                &sections,
                bytes,
            )?,
        )?;
        if function_rva == 0 {
            continue;
        }
        let ordinal = ordinal_base
            .checked_add(u32::try_from(index).map_err(|_| "function index overflow")?)
            .and_then(|value| u16::try_from(value).ok())
            .ok_or("export ordinal does not fit in 16 bits")?;
        let forwarder = if (export_rva..export_end).contains(&function_rva) {
            Some(read_c_string(
                bytes,
                rva_to_offset(function_rva, &sections, bytes)?,
            )?)
        } else {
            None
        };
        exports.push(PeExport {
            ordinal,
            name,
            forwarder,
        });
    }
    exports.sort_by_key(|entry| entry.ordinal);
    Ok(exports
        .into_iter()
        .map(|entry| (entry.ordinal, entry.name, entry.forwarder))
        .collect())
}

fn rva_to_offset(rva: u32, sections: &[Section], bytes: &[u8]) -> Result<usize, String> {
    for section in sections {
        let extent = section.virtual_size.max(section.raw_size);
        let end = section
            .virtual_address
            .checked_add(extent)
            .ok_or("section virtual range overflow")?;
        if (section.virtual_address..end).contains(&rva) {
            let delta = rva - section.virtual_address;
            if delta >= section.raw_size {
                return Err("RVA points to uninitialized section data".into());
            }
            let offset = section
                .raw_pointer
                .checked_add(delta)
                .ok_or("section file offset overflow")? as usize;
            if bytes.get(offset).is_none() {
                return Err("RVA maps beyond the PE file".into());
            }
            return Ok(offset);
        }
    }
    Err(format!("RVA {rva:#x} is not in a file-backed section"))
}

fn read_c_string(bytes: &[u8], offset: usize) -> Result<String, String> {
    let tail = bytes
        .get(offset..)
        .ok_or("string offset is beyond the PE file")?;
    let end = tail
        .iter()
        .position(|byte| *byte == 0)
        .ok_or("unterminated PE string")?;
    std::str::from_utf8(&tail[..end])
        .map(str::to_owned)
        .map_err(|error| format!("invalid UTF-8 in PE string: {error}"))
}

fn read_u16(bytes: &[u8], offset: usize) -> Result<u16, String> {
    let end = offset
        .checked_add(2)
        .ok_or("16-bit field offset overflow")?;
    let field = bytes.get(offset..end).ok_or("truncated 16-bit PE field")?;
    Ok(u16::from_le_bytes([field[0], field[1]]))
}

fn read_u32(bytes: &[u8], offset: usize) -> Result<u32, String> {
    let end = offset
        .checked_add(4)
        .ok_or("32-bit field offset overflow")?;
    let field = bytes.get(offset..end).ok_or("truncated 32-bit PE field")?;
    Ok(u32::from_le_bytes([field[0], field[1], field[2], field[3]]))
}

#[test]
fn notification_models_cover_xact_204_translation_and_gates() {
    assert!(std::hint::black_box(XACT3_VER) == 0x0204);
    assert!(std::hint::black_box(XACTNOTIFICATIONTYPE_MAX) == 19);
    assert!(std::hint::black_box(LAST_XACT_NOTIFICATION_TYPE) == 15);
    assert!(std::hint::black_box(LAST_FACT_NOTIFICATION_TYPE) == 18);
    assert!(!std::hint::black_box(SUPPORTS_WAVE_APIS));

    for ty in 1..=11 {
        assert!(xact_notification_type_from_fact(ty) == ty);
        assert!(fact_notification_type_from_xact(ty) == ty);
    }
    assert!(xact_notification_type_from_fact(FACT_NOTIFICATION_WAVE_PREPARED) == 0);
    assert!(xact_notification_type_from_fact(FACT_NOTIFICATION_WAVE_PLAY) == 12);
    assert!(xact_notification_type_from_fact(FACT_NOTIFICATION_WAVE_STOP) == 13);
    assert!(xact_notification_type_from_fact(FACT_NOTIFICATION_WAVE_LOOPED) == 0);
    assert!(xact_notification_type_from_fact(FACT_NOTIFICATION_WAVE_DESTROYED) == 0);
    assert!(xact_notification_type_from_fact(FACT_NOTIFICATION_WAVE_BANK_PREPARED) == 14);
    assert!(
        xact_notification_type_from_fact(FACT_NOTIFICATION_WAVE_BANK_STREAMING_INVALID_CONTENT)
            == 15
    );

    assert!(fact_notification_type_from_xact(12) == FACT_NOTIFICATION_WAVE_PLAY);
    assert!(fact_notification_type_from_xact(13) == FACT_NOTIFICATION_WAVE_STOP);
    assert!(fact_notification_type_from_xact(14) == FACT_NOTIFICATION_WAVE_BANK_PREPARED);
    assert!(
        fact_notification_type_from_xact(15)
            == FACT_NOTIFICATION_WAVE_BANK_STREAMING_INVALID_CONTENT
    );
    for ty in 0..=u8::MAX {
        let fact_type = fact_notification_type_from_xact(ty);
        if (1..=LAST_XACT_NOTIFICATION_TYPE).contains(&ty) {
            assert!(xact_notification_type_from_fact(fact_type) == ty);
        } else {
            assert!(fact_type == 0);
        }
    }
}

#[test]
fn notification_flags_match_fact_fields_and_registration_range() {
    for ty in 0..=u8::MAX {
        let expected = match ty {
            1..=5 | 8 => NOTIFY_SOUND_BANK | NOTIFY_CUE_INDEX | NOTIFY_CUE,
            6 => NOTIFY_SOUND_BANK,
            7 | 17 | 18 => NOTIFY_WAVE_BANK,
            13..=15 => {
                NOTIFY_SOUND_BANK | NOTIFY_CUE_INDEX | NOTIFY_CUE | NOTIFY_WAVE_BANK | NOTIFY_WAVE
            }
            12 | 16 => NOTIFY_WAVE_BANK | NOTIFY_WAVE_INDEX | NOTIFY_WAVE,
            _ => 0,
        };
        assert!(notify_flags(ty) == expected);
        assert!(copied_notify_flags(ty) == expected & !(NOTIFY_WAVE_INDEX | NOTIFY_WAVE));
    }

    assert!(register_notification_gate(0) == Err(E_INVALIDARG));
    assert!(unregister_notification_gate(0).is_none());
    for ty in 1..=LAST_XACT_NOTIFICATION_TYPE {
        let mapped = fact_notification_type_from_xact(ty);
        assert!(register_notification_gate(ty) == Ok(mapped));
        assert!(unregister_notification_gate(ty) == Some(mapped));
    }
    for ty in (LAST_XACT_NOTIFICATION_TYPE + 1)..=u8::MAX {
        assert!(register_notification_gate(ty) == Err(E_INVALIDARG));
        assert!(unregister_notification_gate(ty).is_none());
    }
}

#[test]
fn class_factory_engine_and_hresult_models_match_xact_204_contract() {
    assert!(is_equal_guid(&CLSID_XACTENGINE, &CLSID_XACTENGINE));
    let mut changed_guid = Guid {
        data1: CLSID_XACTENGINE.data1,
        data2: CLSID_XACTENGINE.data2,
        data3: CLSID_XACTENGINE.data3,
        data4: CLSID_XACTENGINE.data4,
    };
    changed_guid.data4[7] ^= 1;
    assert!(!is_equal_guid(&changed_guid, &CLSID_XACTENGINE));

    assert!(dll_get_class_object(&CLSID_XACTENGINE, &IID_IUNKNOWN) == Ok(()));
    assert!(dll_get_class_object(&CLSID_XACTENGINE, &IID_ICLASSFACTORY) == Ok(()));
    assert!(dll_get_class_object(&CLSID_XACTENGINE, &IID_IXACTENGINE) == Err(E_NOINTERFACE));
    assert!(
        dll_get_class_object(&IID_IXACTENGINE, &IID_ICLASSFACTORY)
            == Err(CLASS_E_CLASSNOTAVAILABLE)
    );
    assert!(
        class_factory_create_instance_gate(true, &IID_IXACTENGINE) == Err(CLASS_E_NOAGGREGATION)
    );
    assert!(class_factory_create_instance_gate(false, &IID_IXACTENGINE) == Ok(()));
    assert!(class_factory_create_instance_gate(false, &IID_ICLASSFACTORY) == Err(E_NOINTERFACE));
    assert!(class_factory_add_ref() == 2);
    assert!(class_factory_release() == 1);
    assert!(class_factory_lock_server(false) == S_OK);
    assert!(class_factory_lock_server(true) == S_OK);

    assert!(!failed(S_OK));
    assert!(failed(E_NOTIMPL));
    assert!(failed(E_NOINTERFACE));
    assert!(failed(E_FAIL));
    assert!(failed(E_INVALIDARG));
    assert!(initialize_status(0) == S_OK);
    assert!(initialize_status(1) == E_FAIL);
    assert!(initialize_status(u32::MAX) == E_FAIL);
    assert!(cue_get_channel_map_stub() == E_NOTIMPL);
    assert!(cue_set_channel_map_stub() == E_NOTIMPL);
    assert!(cue_get_channel_volume_stub() == E_NOTIMPL);
    assert!(cue_set_channel_volume_stub() == E_NOTIMPL);
}
