use crate::*;

#[test]
fn null_factory_outputs_are_represented_by_unsupported_routing() {
    let unsupported_iid = Guid {
        data1: 0xfeed,
        data2: 0xbeef,
        data3: 0,
        data4: [0; 8],
    };
    assert_eq!(
        dll_get_class_object(&CLASSID_DIRECT_MUSIC_CHORD_MAP, &unsupported_iid),
        Err(CLASS_E_CLASSNOTAVAILABLE)
    );
    assert_eq!(
        dll_get_class_object(&unsupported_iid, &IID_CLASS_FACTORY),
        Err(CLASS_E_CLASSNOTAVAILABLE)
    );
    assert_eq!(
        class_factory_query_interface(&unsupported_iid),
        E_NOINTERFACE
    );
}

#[test]
fn aggregation_is_rejected_before_template_creator_stub() {
    assert_eq!(
        create_instance(Factory::ChordMap, true, ComInterface::Unknown),
        Err(CLASS_E_NOAGGREGATION)
    );
    assert_eq!(
        create_instance(Factory::Template, true, ComInterface::Unknown),
        Err(CLASS_E_NOAGGREGATION)
    );
    assert_eq!(
        create_instance(Factory::Template, false, ComInterface::Unknown),
        Err(CLASS_E_CLASSNOTAVAILABLE)
    );
}

#[test]
fn each_object_rejects_interfaces_not_exposed_by_its_creator() {
    assert_eq!(
        create_instance(Factory::ChordMap, false, ComInterface::Composer),
        Err(E_NOINTERFACE)
    );
    assert_eq!(
        create_instance(Factory::Composer, false, ComInterface::ChordMap),
        Err(E_NOINTERFACE)
    );
    assert_eq!(
        create_instance(Factory::Composer, false, ComInterface::DirectMusicTrack),
        Err(E_NOINTERFACE)
    );
    assert_eq!(
        create_instance(
            Factory::ChordMapTrack,
            false,
            ComInterface::DirectMusicObject
        ),
        Err(E_NOINTERFACE)
    );
    assert_eq!(
        create_instance(Factory::SignPostTrack, false, ComInterface::Composer),
        Err(E_NOINTERFACE)
    );
}

#[test]
fn pointer_and_supported_parameter_edges_match_wine_results() {
    assert_eq!(
        chordmap_track(ChordMapTrackMethod::GetParam { param_type: None }),
        E_POINTER
    );
    assert_eq!(
        chordmap_track(ChordMapTrackMethod::SetParam { param_type: None }),
        E_POINTER
    );
    assert_eq!(
        chordmap_track(ChordMapTrackMethod::IsParamSupported { param_type: None }),
        E_POINTER
    );

    let iid_not_parameter_type = Guid {
        data1: 0xd2ac_28be,
        data2: 0xb39b,
        data3: 0x11d1,
        data4: [0x87, 0x04, 0, 0x60, 0x08, 0x93, 0xb1, 0xbd],
    };
    assert_eq!(
        chordmap_track(ChordMapTrackMethod::IsParamSupported {
            param_type: Some(iid_not_parameter_type),
        }),
        DMUS_E_TYPE_UNSUPPORTED
    );
}

#[test]
fn composer_reports_required_pointer_and_track_errors_in_order() {
    assert_eq!(
        compose_segment_from_template(false, false, true, false, true, false),
        Err(E_POINTER)
    );
    assert_eq!(
        compose_segment_from_template(true, false, false, false, false, false),
        Err(E_INVALIDARG)
    );
    assert_eq!(
        compose_segment_from_template(true, true, true, false, false, false),
        Err(E_INVALIDARG)
    );
    assert_eq!(
        compose_segment_from_template(true, true, false, false, true, false),
        Err(E_INVALIDARG)
    );
}

#[test]
fn descriptor_rejects_missing_pointers_and_non_chordmap_forms() {
    assert_eq!(
        parse_chordmap_descriptor(false, true, true, &[]),
        Err(E_POINTER)
    );
    assert_eq!(
        parse_chordmap_descriptor(true, false, true, &[]),
        Err(E_POINTER)
    );
    assert_eq!(
        parse_chordmap_descriptor(true, true, false, &[]),
        Err(DMUS_E_CHUNKNOTFOUND)
    );
}

#[test]
fn descriptor_last_guid_chunk_wins_and_non_guid_chunks_do_not_override_it() {
    let first = Guid {
        data1: 1,
        data2: 2,
        data3: 3,
        data4: [4; 8],
    };
    let last = Guid {
        data1: 5,
        data2: 6,
        data3: 7,
        data4: [8; 8],
    };
    let descriptor = parse_chordmap_descriptor(
        true,
        true,
        true,
        &[
            DescriptorChunk::Guid(first),
            DescriptorChunk::Other,
            DescriptorChunk::Dlid(last),
            DescriptorChunk::Guid(last),
        ],
    )
    .unwrap();
    assert_eq!(descriptor.object, Some(last));
    assert_eq!(descriptor.valid_data, DMUS_OBJ_CLASS | DMUS_OBJ_OBJECT);
}

#[test]
fn wine_module_and_stub_statuses_are_stable() {
    assert_eq!(dll_can_unload_now(), S_FALSE);
    assert_eq!(dll_register_server(), S_OK);
    assert_eq!(dll_unregister_server(), S_OK);
    assert_eq!(chordmap_get_scale(), S_OK);
    assert_eq!(
        signpost_track(SignPostTrackMethod::PersistSave {
            stream_present: false,
        }),
        E_POINTER
    );
    assert_eq!(
        signpost_track(SignPostTrackMethod::PersistGetClassId {
            output_present: false,
        }),
        E_POINTER
    );
    assert_eq!(
        chordmap_track(ChordMapTrackMethod::PersistGetClassId {
            output_present: false,
        }),
        E_POINTER
    );
}
