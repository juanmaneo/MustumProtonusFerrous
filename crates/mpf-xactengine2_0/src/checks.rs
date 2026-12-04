use super::*;

fn copy_guid(guid: &Guid) -> Guid {
    Guid {
        data1: guid.data1,
        data2: guid.data2,
        data3: guid.data3,
        data4: guid.data4,
    }
}

#[test]
fn version_and_guid_constants_are_pinned() {
    assert!(std::hint::black_box(XACT3_VER) == 0x0200);
    assert!(std::hint::black_box(XACTNOTIFICATIONTYPE_MAX) == 19);
    assert!(std::hint::black_box(LAST_XACT_NOTIFICATION_TYPE) == 15);
    assert!(std::hint::black_box(LAST_FACT_NOTIFICATION_TYPE) == 18);
    assert!(!std::hint::black_box(SUPPORTS_WAVE_APIS));

    assert!(
        CLSID_XACTENGINE
            == Guid {
                data1: 0x0aa0_00aa,
                data2: 0xf404,
                data3: 0x11d9,
                data4: [0xbd, 0x7a, 0x00, 0x10, 0xdc, 0x4f, 0x8f, 0x81],
            }
    );
    assert!(
        IID_IXACTENGINE
            == Guid {
                data1: 0x0aa0_00a0,
                data2: 0xf404,
                data3: 0x11d9,
                data4: [0xbd, 0x7a, 0x00, 0x10, 0xdc, 0x4f, 0x8f, 0x81],
            }
    );
    assert!(
        IID_IUNKNOWN
            == Guid {
                data1: 0,
                data2: 0,
                data3: 0,
                data4: [0xc0, 0, 0, 0, 0, 0, 0, 0x46],
            }
    );
    assert!(
        IID_ICLASSFACTORY
            == Guid {
                data1: 1,
                data2: 0,
                data3: 0,
                data4: [0xc0, 0, 0, 0, 0, 0, 0, 0x46],
            }
    );
    assert!(CLSID_XACTENGINE != IID_IXACTENGINE);
}

#[test]
fn export_table_matches_spec() {
    assert!(MODULE_NAME == "xactengine2_0.dll");
    const { assert!(ORDINAL_BASE == 1) };
    assert!(EXPORTS.len() == 4);
    let expected = [
        ("DllCanUnloadNow", 1, 0),
        ("DllGetClassObject", 2, 3),
        ("DllRegisterServer", 3, 0),
        ("DllUnregisterServer", 4, 0),
    ];
    for (entry, (name, ordinal, arg_count)) in EXPORTS.iter().zip(expected) {
        assert!(entry.name == name);
        assert!(entry.ordinal == ordinal);
        assert!(entry.calling_convention == "stdcall");
        assert!(entry.arg_count == arg_count);
        assert!(entry.private);
        assert!(entry.forwarder.is_none());
        assert!(find_by_name(name).unwrap() == entry);
    }
    assert!(EXPORTS[0] != EXPORTS[1]);
    assert!(find_by_name("DllMissing").is_none());
}

#[test]
fn guid_equality_compares_every_field() {
    assert!(is_equal_guid(&CLSID_XACTENGINE, &CLSID_XACTENGINE));

    let mut guid = copy_guid(&CLSID_XACTENGINE);
    guid.data1 ^= 1;
    assert!(!is_equal_guid(&guid, &CLSID_XACTENGINE));
    let mut guid = copy_guid(&CLSID_XACTENGINE);
    guid.data2 ^= 1;
    assert!(!is_equal_guid(&guid, &CLSID_XACTENGINE));
    let mut guid = copy_guid(&CLSID_XACTENGINE);
    guid.data3 ^= 1;
    assert!(!is_equal_guid(&guid, &CLSID_XACTENGINE));
    let mut guid = copy_guid(&CLSID_XACTENGINE);
    guid.data4[0] ^= 1;
    assert!(!is_equal_guid(&guid, &CLSID_XACTENGINE));
    let mut guid = copy_guid(&CLSID_XACTENGINE);
    guid.data4[7] ^= 1;
    assert!(!is_equal_guid(&guid, &CLSID_XACTENGINE));
}

#[test]
fn notification_maps_cover_pre_0205_shift_and_unmapped_values() {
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
        let mapped_fact = fact_notification_type_from_xact(ty);
        if (1..=15).contains(&ty) {
            assert!(xact_notification_type_from_fact(mapped_fact) == ty);
        } else {
            assert!(mapped_fact == 0);
        }

        let mapped_xact = xact_notification_type_from_fact(ty);
        if matches!(ty, 1..=11 | 13 | 14 | 17 | 18) {
            assert!(fact_notification_type_from_xact(mapped_xact) == ty);
        } else {
            assert!(mapped_xact == 0);
        }
    }
}

#[test]
fn notify_flags_and_copied_fields_cover_all_fact_types() {
    for ty in 0..=u8::MAX {
        let expected = match ty {
            1 | 2 | 3 | 4 | 5 | 8 => NOTIFY_SOUND_BANK | NOTIFY_CUE_INDEX | NOTIFY_CUE,
            6 => NOTIFY_SOUND_BANK,
            7 | 17 | 18 => NOTIFY_WAVE_BANK,
            13..=15 => {
                NOTIFY_SOUND_BANK | NOTIFY_CUE_INDEX | NOTIFY_CUE | NOTIFY_WAVE_BANK | NOTIFY_WAVE
            }
            12 | 16 => NOTIFY_WAVE_BANK | NOTIFY_WAVE_INDEX | NOTIFY_WAVE,
            _ => 0,
        };
        assert!(notify_flags(ty) == expected);
        assert!(copied_notify_flags(ty) == (expected & !(NOTIFY_WAVE_INDEX | NOTIFY_WAVE)));
    }
}

#[test]
fn notification_registration_gates_match_xact_ranges() {
    assert!(register_notification_gate(0) == Err(E_INVALIDARG));
    assert!(unregister_notification_gate(0).is_none());

    for ty in 1..=LAST_XACT_NOTIFICATION_TYPE {
        let expected = fact_notification_type_from_xact(ty);
        assert!(register_notification_gate(ty) == Ok(expected));
        assert!(unregister_notification_gate(ty) == Some(expected));
    }

    for ty in (LAST_XACT_NOTIFICATION_TYPE + 1)..=u8::MAX {
        assert!(register_notification_gate(ty) == Err(E_INVALIDARG));
        assert!(unregister_notification_gate(ty).is_none());
    }
}

#[test]
fn class_factory_and_engine_dispatch_match_wine() {
    assert!(dll_get_class_object(&CLSID_XACTENGINE, &IID_IUNKNOWN) == Ok(()));
    assert!(dll_get_class_object(&CLSID_XACTENGINE, &IID_ICLASSFACTORY) == Ok(()));
    assert!(dll_get_class_object(&CLSID_XACTENGINE, &IID_IXACTENGINE) == Err(E_NOINTERFACE));
    assert!(
        dll_get_class_object(&IID_IXACTENGINE, &IID_ICLASSFACTORY)
            == Err(CLASS_E_CLASSNOTAVAILABLE)
    );

    assert!(class_factory_add_ref() == 2);
    assert!(class_factory_release() == 1);
    assert!(class_factory_lock_server(false) == S_OK);
    assert!(class_factory_lock_server(true) == S_OK);

    assert!(
        class_factory_create_instance_gate(true, &IID_IXACTENGINE) == Err(CLASS_E_NOAGGREGATION)
    );
    assert!(class_factory_create_instance_gate(false, &IID_IUNKNOWN) == Ok(()));
    assert!(class_factory_create_instance_gate(false, &IID_IXACTENGINE) == Ok(()));
    assert!(class_factory_create_instance_gate(false, &IID_ICLASSFACTORY) == Err(E_NOINTERFACE));
}

#[test]
fn hresult_initialize_and_cue_stubs_match_wine() {
    assert!(!failed(S_OK));
    assert!(!failed(0x7fff_ffff));
    assert!(failed(E_NOTIMPL));
    assert!(failed(E_NOINTERFACE));
    assert!(failed(E_FAIL));
    assert!(failed(E_INVALIDARG));
    assert!(failed(CLASS_E_NOAGGREGATION));
    assert!(failed(CLASS_E_CLASSNOTAVAILABLE));

    assert!(initialize_status(0) == S_OK);
    assert!(initialize_status(1) == E_FAIL);
    assert!(initialize_status(u32::MAX) == E_FAIL);

    assert!(cue_get_channel_map_stub() == E_NOTIMPL);
    assert!(cue_set_channel_map_stub() == E_NOTIMPL);
    assert!(cue_get_channel_volume_stub() == E_NOTIMPL);
    assert!(cue_set_channel_volume_stub() == E_NOTIMPL);
}

#[derive(Debug, PartialEq, Eq)]
struct PeExport {
    name: String,
    ordinal: u32,
    forwarder: Option<String>,
}

#[derive(Debug)]
struct PeExportTable {
    module_name: String,
    ordinal_base: u32,
    function_count: u32,
    name_count: u32,
    exports: Vec<PeExport>,
}

fn read_u16(bytes: &[u8], offset: usize) -> Result<u16, String> {
    let end = offset.checked_add(2).ok_or("offset overflow")?;
    let value = bytes.get(offset..end).ok_or("truncated PE field")?;
    Ok(u16::from_le_bytes([value[0], value[1]]))
}

fn read_u32(bytes: &[u8], offset: usize) -> Result<u32, String> {
    let end = offset.checked_add(4).ok_or("offset overflow")?;
    let value = bytes.get(offset..end).ok_or("truncated PE field")?;
    Ok(u32::from_le_bytes([value[0], value[1], value[2], value[3]]))
}

fn read_c_string(bytes: &[u8], offset: usize) -> Result<String, String> {
    let tail = bytes.get(offset..).ok_or("string offset outside PE")?;
    let end = tail
        .iter()
        .position(|byte| *byte == 0)
        .ok_or("unterminated PE string")?;
    String::from_utf8(tail[..end].to_vec()).map_err(|_| "non-UTF-8 PE string".to_string())
}

fn rva_to_offset(rva: u32, sections: &[(u32, u32, u32)]) -> Result<usize, String> {
    for &(virtual_address, raw_size, raw_offset) in sections {
        if let Some(delta) = rva.checked_sub(virtual_address) {
            if delta < raw_size {
                return usize::try_from(raw_offset + delta)
                    .map_err(|_| "PE offset overflow".to_string());
            }
        }
    }
    Err(format!("RVA {rva:#x} is not backed by a PE section"))
}

fn parse_pe_exports(bytes: &[u8]) -> Result<PeExportTable, String> {
    let pe_offset =
        usize::try_from(read_u32(bytes, 0x3c)?).map_err(|_| "PE header offset overflow")?;
    if bytes.get(
        pe_offset
            ..pe_offset
                .checked_add(4)
                .ok_or("PE header offset overflow")?,
    ) != Some(b"PE\0\0")
    {
        return Err("missing PE signature".to_string());
    }

    let coff_offset = pe_offset + 4;
    let section_count = usize::from(read_u16(bytes, coff_offset + 2)?);
    let optional_size = usize::from(read_u16(bytes, coff_offset + 16)?);
    let optional_offset = coff_offset + 20;
    let magic = read_u16(bytes, optional_offset)?;
    let data_directories_offset = match magic {
        0x10b => optional_offset + 96,
        0x20b => optional_offset + 112,
        _ => return Err(format!("unsupported PE optional-header magic {magic:#x}")),
    };
    if data_directories_offset + 8 > optional_offset + optional_size {
        return Err("PE optional header has no export directory entry".to_string());
    }
    let export_rva = read_u32(bytes, data_directories_offset)?;
    let export_size = read_u32(bytes, data_directories_offset + 4)?;
    if export_rva == 0 || export_size < 40 {
        return Err("PE has no complete export directory".to_string());
    }

    let section_table_offset = optional_offset + optional_size;
    let mut sections = Vec::with_capacity(section_count);
    for index in 0..section_count {
        let section_offset = section_table_offset + index * 40;
        sections.push((
            read_u32(bytes, section_offset + 12)?,
            read_u32(bytes, section_offset + 16)?,
            read_u32(bytes, section_offset + 20)?,
        ));
    }

    let export_offset = rva_to_offset(export_rva, &sections)?;
    let module_name_rva = read_u32(bytes, export_offset + 12)?;
    let ordinal_base = read_u32(bytes, export_offset + 16)?;
    let function_count = read_u32(bytes, export_offset + 20)?;
    let name_count = read_u32(bytes, export_offset + 24)?;
    let functions_rva = read_u32(bytes, export_offset + 28)?;
    let names_rva = read_u32(bytes, export_offset + 32)?;
    let name_ordinals_rva = read_u32(bytes, export_offset + 36)?;
    let export_end = export_rva
        .checked_add(export_size)
        .ok_or("export range overflow")?;

    if function_count > bytes.len() as u32 / 4 || name_count > function_count {
        return Err("implausible PE export table counts".to_string());
    }

    let mut exports = Vec::with_capacity(name_count as usize);
    for index in 0..name_count {
        let name_entry_rva = names_rva
            .checked_add(index.checked_mul(4).ok_or("name table RVA overflow")?)
            .ok_or("name table RVA overflow")?;
        let name_rva = read_u32(bytes, rva_to_offset(name_entry_rva, &sections)?)?;
        let ordinal_entry_rva = name_ordinals_rva
            .checked_add(index.checked_mul(2).ok_or("ordinal table RVA overflow")?)
            .ok_or("ordinal table RVA overflow")?;
        let function_index = u32::from(read_u16(
            bytes,
            rva_to_offset(ordinal_entry_rva, &sections)?,
        )?);
        if function_index >= function_count {
            return Err("name refers outside the PE address table".to_string());
        }

        let function_entry_rva = functions_rva
            .checked_add(
                function_index
                    .checked_mul(4)
                    .ok_or("address table RVA overflow")?,
            )
            .ok_or("address table RVA overflow")?;
        let function_rva = read_u32(bytes, rva_to_offset(function_entry_rva, &sections)?)?;
        if function_rva == 0 {
            return Err("named PE export has a null address".to_string());
        }
        let ordinal = ordinal_base
            .checked_add(function_index)
            .ok_or("export ordinal overflow")?;
        let forwarder = if (export_rva..export_end).contains(&function_rva) {
            Some(read_c_string(
                bytes,
                rva_to_offset(function_rva, &sections)?,
            )?)
        } else {
            None
        };
        exports.push(PeExport {
            name: read_c_string(bytes, rva_to_offset(name_rva, &sections)?)?,
            ordinal,
            forwarder,
        });
    }

    Ok(PeExportTable {
        module_name: read_c_string(bytes, rva_to_offset(module_name_rva, &sections)?)?,
        ordinal_base,
        function_count,
        name_count,
        exports,
    })
}

#[test]
fn export_metadata_matches_available_oracle_pes() {
    use std::{fs, path::Path};

    let project_root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let oracle_paths = [
        "target/oracle/wine-build/dlls/xactengine2_0/x86_64-windows/xactengine2_0.dll",
        "target/oracle/prefix/drive_c/windows/system32/xactengine2_0.dll",
        "target/oracle/prefix/drive_c/windows/syswow64/xactengine2_0.dll",
    ];
    let available: Vec<_> = oracle_paths
        .iter()
        .map(|path| project_root.join(path))
        .filter(|path| path.is_file())
        .collect();
    if available.is_empty() {
        eprintln!("skipping PE export conformance: no xactengine2_0.dll found under target/oracle");
        return;
    }

    let mut expected: Vec<_> = EXPORTS
        .iter()
        .map(|entry| PeExport {
            name: entry.name.to_string(),
            ordinal: u32::from(entry.ordinal),
            forwarder: entry.forwarder.map(str::to_string),
        })
        .collect();
    expected.sort_by_key(|entry| entry.ordinal);

    for path in available {
        let bytes = fs::read(&path).unwrap_or_else(|error| panic!("{}: {error}", path.display()));
        let table =
            parse_pe_exports(&bytes).unwrap_or_else(|error| panic!("{}: {error}", path.display()));
        assert_eq!(table.module_name, MODULE_NAME, "{}", path.display());
        assert_eq!(
            table.ordinal_base,
            u32::from(ORDINAL_BASE),
            "{}",
            path.display()
        );
        assert_eq!(
            table.function_count as usize,
            EXPORTS.len(),
            "{}",
            path.display()
        );
        assert_eq!(
            table.name_count as usize,
            EXPORTS.len(),
            "{}",
            path.display()
        );
        let mut actual = table.exports;
        actual.sort_by_key(|entry| entry.ordinal);
        assert_eq!(actual, expected, "{}", path.display());
    }
}
