use super::*;

#[test]
fn clsid_from_string_matches_wine_guid_field_order() {
    // Derived from CLSIDFromString16's nibble table and Data1/Data2/Data3 assignments.
    let parsed = clsid_from_string(Some(b"{00112233-4455-6677-8899-AABBCCDDEEFF}")).unwrap();
    assert_eq!(
        parsed,
        Guid {
            data1: 0x0011_2233,
            data2: 0x4455,
            data3: 0x6677,
            data4: [0x88, 0x99, 0xaa, 0xbb, 0xcc, 0xdd, 0xee, 0xff],
        }
    );
    assert_eq!(
        clsid_from_string(Some(b"{00112233-4455-6677-8899-aabbccddeeff}")),
        Ok(parsed)
    );
    assert_eq!(clsid_from_string(None), Ok(Guid::NULL));
}

#[test]
fn clsid_from_string_rejects_invalid_length_separators_and_hex() {
    // The C body checks strlen==38, each fixed punctuation position, then all hex nibbles.
    for invalid in [
        b"".as_slice(),
        b"00112233-4455-6677-8899-AABBCCDDEEFF",
        b"{00112233-4455-6677:8899-AABBCCDDEEFF}",
        b"{00112233-4455-6677-8899-AABBCCDDEEFG}",
        b"{00112233-4455-6677-8899-AABBCCDDEEFF}x",
    ] {
        assert_eq!(clsid_from_string(Some(invalid)), Err(CO_E_CLASSSTRING));
    }
}

#[test]
fn string_from_guid2_obeys_the_39_character_capacity_rule() {
    let guid = Guid {
        data1: 0x0011_2233,
        data2: 0x4455,
        data3: 0x6677,
        data4: [0x88, 0x99, 0xaa, 0xbb, 0xcc, 0xdd, 0xee, 0xff],
    };
    assert_eq!(string_from_guid2(Some(&guid), 38), (0, None));
    assert_eq!(string_from_guid2(None, 39), (0, None));
    assert_eq!(
        string_from_guid2(Some(&guid), 39),
        (
            38,
            Some("{00112233-4455-6677-8899-AABBCCDDEEFF}".to_owned())
        )
    );
    assert_eq!(
        string_from_clsid(&guid, true).unwrap(),
        b"{00112233-4455-6677-8899-AABBCCDDEEFF}\0"
    );
    assert_eq!(string_from_clsid(&guid, false), Err(E_OUTOFMEMORY));
}

#[test]
fn guid_comparison_uses_all_fields() {
    let original = Guid {
        data1: 1,
        data2: 2,
        data3: 3,
        data4: [4, 5, 6, 7, 8, 9, 10, 11],
    };
    assert!(is_equal_guid(&original, &original));
    let mut changed = original;
    changed.data4[7] ^= 1;
    assert!(!is_equal_guid(&original, &changed));
}

#[test]
fn legacy_guid_exports_match_spec_initializers() {
    // The variable rows 37-60, 64, 70 and 72 initialize numbered COM GUIDs.
    assert_eq!(legacy_guid("_GUID_NULL"), Some(Guid::NULL));

    for (name, ordinal) in [
        ("_IID_IUnknown", 0),
        ("_IID_IClassFactory", 1),
        ("_IID_IMalloc", 2),
        ("_IID_IMarshal", 3),
        ("_IID_IRpcChannel", 4),
        ("_IID_IRpcStub", 5),
        ("_IID_IStubManager", 6),
        ("_IID_IRpcProxy", 7),
        ("_IID_IProxyManager", 8),
        ("_IID_IPSFactory", 9),
        ("_IID_ILockBytes", 10),
        ("_IID_IStorage", 11),
        ("_IID_IStream", 12),
        ("_IID_IEnumSTATSTG", 13),
        ("_IID_IBindCtx", 14),
        ("_IID_IMoniker", 15),
        ("_IID_IRunningObjectTable", 16),
        ("_IID_IInternalMoniker", 17),
        ("_IID_IRootStorage", 18),
        ("_IID_IDfReserved1", 19),
        ("_IID_IDfReserved2", 20),
        ("_IID_IDfReserved3", 21),
        ("_IID_IMessageFilter", 22),
        ("_CLSID_StdMarshal", 23),
        ("_IID_IStdMarshalInfo", 24),
        ("_IID_IExternalConnection", 25),
    ] {
        assert_eq!(
            legacy_guid(name),
            Some(Guid {
                data1: ordinal,
                data2: 0,
                data3: 0,
                data4: [0xc0, 0, 0, 0, 0, 0, 0, 0x46],
            }),
            "unexpected initializer for {name}"
        );
    }
    assert_eq!(legacy_guid("_IID_Unknown"), None);
}

#[test]
fn task_state_matches_the_static_etask_variables() {
    let mut state = ETaskState::default();
    assert_eq!(set_etask(&mut state, 7), 0);
    let other = lookup_etask(&state, 8);
    assert_eq!(other.task, 8);
    assert_eq!(other.copied_table, None);

    let matching = lookup_etask(&state, 7);
    assert_eq!(matching.task, 7);
    assert_eq!(matching.copied_table, Some([0; ETASK_TABLE_WORDS]));
    assert_eq!(ETASK_TABLE_WORDS, 62);
}

#[test]
fn fixed_hresult_and_entrypoint_bodies_match_compobj_c() {
    let mut state = u32::MAX;
    assert_eq!(co_get_state(&mut state), S_OK);
    assert_eq!(state, 0);

    assert_eq!(co_register_class_object(), 0);
    assert_eq!(co_revoke_class_object(), 0);
    assert_eq!(co_register_message_filter(), 0);
    assert_eq!(co_lock_object_external(), S_OK);
    assert_eq!(call_object_in_wow(usize::MAX, usize::MAX), 0);
    assert_eq!(co_create_instance(), E_NOTIMPL);
    assert_eq!(co_disconnect_object(), E_NOTIMPL);
    assert!(dll_entry_point(
        u32::MAX,
        u16::MAX,
        u16::MAX,
        u16::MAX,
        u32::MAX,
        u16::MAX
    ));
}

#[test]
fn c_backed_export_metadata_preserves_spec_ordinals_and_calling_conventions() {
    assert!(IMPLEMENTED_EXPORTS
        .windows(2)
        .all(|pair| pair[0].ordinal < pair[1].ordinal));
    assert_eq!(export("CoGetClassObject").unwrap().ordinal, 7);
    assert_eq!(
        export("StringFromIID").unwrap().c_name,
        Some("StringFromCLSID16")
    );
    assert!(export("CoFreeUnusedLibraries").unwrap().ret16);
    assert_eq!(export("CoMemAlloc").unwrap().c_name, None);
    assert_eq!(export_kind("CoBuildVersion"), Some(ExportKind::Pascal));
    assert_eq!(export_kind("IMalloc16_Alloc"), Some(ExportKind::Cdecl));
    assert_eq!(export_kind("not an export"), None);
    assert_eq!(export("not an export"), None);
    assert_eq!(export("cobuildversion"), None);
    assert_eq!(MODULE_NAME, "compobj.dll16");
}
