use crate::*;

#[test]
fn wine_factory_table_routes_all_five_classes() {
    let cases = [
        (CLASSID_DIRECT_MUSIC_CHORD_MAP, Factory::ChordMap),
        (CLASSID_DIRECT_MUSIC_COMPOSER, Factory::Composer),
        (CLASSID_DIRECT_MUSIC_CHORD_MAP_TRACK, Factory::ChordMapTrack),
        (CLASSID_DIRECT_MUSIC_TEMPLATE, Factory::Template),
        (CLASSID_DIRECT_MUSIC_SIGNPOST_TRACK, Factory::SignPostTrack),
    ];

    for (clsid, expected) in cases {
        assert_eq!(
            dll_get_class_object(&clsid, &IID_CLASS_FACTORY),
            Ok(expected)
        );
    }
}

#[test]
fn wine_factory_interface_and_creation_behavior() {
    assert_eq!(
        class_factory_query_interface(&IID_UNKNOWN),
        S_OK,
        "IClassFactory supports IUnknown"
    );
    assert_eq!(class_factory_query_interface(&IID_CLASS_FACTORY), S_OK);

    let classes = [
        (Factory::ChordMap, ComInterface::ChordMap),
        (Factory::Composer, ComInterface::Composer),
        (Factory::ChordMapTrack, ComInterface::DirectMusicTrack),
        (Factory::ChordMapTrack, ComInterface::DirectMusicTrack8),
        (Factory::SignPostTrack, ComInterface::DirectMusicTrack),
        (Factory::SignPostTrack, ComInterface::DirectMusicTrack8),
    ];
    for (factory, interface) in classes {
        assert_eq!(create_instance(factory, false, interface), Ok(interface));
        assert_eq!(
            create_instance(factory, false, ComInterface::Unknown),
            Ok(ComInterface::Unknown)
        );
    }

    assert_eq!(
        create_instance(Factory::ChordMap, false, ComInterface::DirectMusicObject),
        Ok(ComInterface::DirectMusicObject)
    );
    assert_eq!(
        create_instance(Factory::ChordMap, false, ComInterface::PersistStream),
        Ok(ComInterface::PersistStream)
    );
    for factory in [Factory::ChordMapTrack, Factory::SignPostTrack] {
        assert_eq!(
            create_instance(factory, false, ComInterface::PersistStream),
            Ok(ComInterface::PersistStream)
        );
    }
}

#[test]
fn wine_chordmap_descriptor_fields_come_from_guid_chunks_only() {
    let object_id = Guid {
        data1: 0x1234_5678,
        data2: 0x9abc,
        data3: 0xdef0,
        data4: [1, 2, 3, 4, 5, 6, 7, 8],
    };
    let parsed = parse_chordmap_descriptor(
        true,
        true,
        true,
        &[
            DescriptorChunk::Dlid(object_id),
            DescriptorChunk::Other,
            DescriptorChunk::Guid(object_id),
        ],
    )
    .unwrap();
    assert_eq!(parsed.valid_data, DMUS_OBJ_CLASS | DMUS_OBJ_OBJECT);
    assert_eq!(parsed.class, CLASSID_DIRECT_MUSIC_CHORD_MAP);
    assert_eq!(parsed.object, Some(object_id));

    let empty = parse_chordmap_descriptor(true, true, true, &[]).unwrap();
    assert_eq!(empty.valid_data, DMUS_OBJ_CLASS);
    assert_eq!(empty.class, CLASSID_DIRECT_MUSIC_CHORD_MAP);
    assert_eq!(empty.object, None);
}

#[test]
fn wine_chordmap_track_parameter_dispatch_uses_the_parameter_guid() {
    for method in [
        ChordMapTrackMethod::GetParam {
            param_type: Some(GUID_IDIRECT_MUSIC_CHORD_MAP),
        },
        ChordMapTrackMethod::SetParam {
            param_type: Some(GUID_IDIRECT_MUSIC_CHORD_MAP),
        },
        ChordMapTrackMethod::IsParamSupported {
            param_type: Some(GUID_IDIRECT_MUSIC_CHORD_MAP),
        },
    ] {
        assert_eq!(chordmap_track(method), S_OK);
    }

    let unknown = Guid {
        data1: 7,
        data2: 8,
        data3: 9,
        data4: [0; 8],
    };
    assert_eq!(
        chordmap_track(ChordMapTrackMethod::GetParam {
            param_type: Some(unknown),
        }),
        DMUS_E_GET_UNSUPPORTED
    );
    assert_eq!(
        chordmap_track(ChordMapTrackMethod::SetParam {
            param_type: Some(unknown),
        }),
        DMUS_E_SET_UNSUPPORTED
    );
    assert_eq!(
        chordmap_track(ChordMapTrackMethod::IsParamSupported {
            param_type: Some(unknown),
        }),
        DMUS_E_TYPE_UNSUPPORTED
    );
}

#[test]
fn wine_composer_template_validation_and_clone_plan() {
    let plan = compose_segment_from_template(true, true, false, false, false, false).unwrap();
    assert_eq!(plan.clone_start_time, -1);
    assert_eq!(plan.clone_track_group, 0);

    assert_eq!(
        compose_segment_from_template(true, true, true, true, true, true),
        Ok(ComposePlan {
            clone_start_time: -1,
            clone_track_group: 0,
        })
    );
    for operation in [
        ComposerOperation::ComposeSegmentFromShape,
        ComposerOperation::ComposeTransition,
        ComposerOperation::AutoTransition,
        ComposerOperation::ComposeTemplateFromShape,
        ComposerOperation::ChangeChordMap,
    ] {
        assert_eq!(composer_stub_result(operation), S_OK);
    }
}

#[test]
fn wine_track_persistence_and_stub_results() {
    assert_eq!(chordmap_track(ChordMapTrackMethod::PersistIsDirty), S_FALSE);
    assert_eq!(
        chordmap_track(ChordMapTrackMethod::PersistGetClassId {
            output_present: true,
        }),
        S_OK
    );
    assert_eq!(
        chordmap_track(ChordMapTrackMethod::AddNotificationType),
        E_NOTIMPL
    );
    assert_eq!(chordmap_track(ChordMapTrackMethod::Compose), E_NOTIMPL);
    assert_eq!(signpost_track(SignPostTrackMethod::PersistIsDirty), S_FALSE);
    assert_eq!(
        signpost_track(SignPostTrackMethod::PersistGetSizeMax),
        E_NOTIMPL
    );
    assert_eq!(
        signpost_track(SignPostTrackMethod::PersistGetClassId {
            output_present: true,
        }),
        S_OK
    );
}
