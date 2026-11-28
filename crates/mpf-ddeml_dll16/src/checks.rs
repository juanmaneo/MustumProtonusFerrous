use super::*;

#[test]
fn context_mapping_sets_sizes_and_preserves_fields() {
    let context16 = ConvContext16 {
        cb: 0,
        flags: 0x1234,
        country_id: 0x5678,
        code_page: -1252,
        lang_id: 0x1234_5678,
        security: 0x8765_4321,
    };
    let context32 = map_16_to_32(&context16);
    assert_eq!(context32.cb, core::mem::size_of::<ConvContext32>() as u32);
    assert_eq!(context32.flags, 0x1234);
    assert_eq!(context32.country_id, 0x5678);
    assert_eq!(context32.code_page, -1252);
    assert_eq!(context32.lang_id, 0x1234_5678);
    assert_eq!(context32.security, 0x8765_4321);

    let round_trip = map_32_to_16(&context32);
    assert_eq!(round_trip.cb, core::mem::size_of::<ConvContext16>() as u16);
    assert_eq!(round_trip.flags, context16.flags);
    assert_eq!(round_trip.country_id, context16.country_id);
    assert_eq!(round_trip.code_page, context16.code_page);
    assert_eq!(round_trip.lang_id, context16.lang_id);
    assert_eq!(round_trip.security, context16.security);
}

#[test]
fn context_mapping_truncates_narrow_fields_like_c() {
    let context32 = ConvContext32 {
        cb: 0,
        flags: 0x1234_5678,
        country_id: 0x9abc_def0,
        code_page: 0x1234_ffff,
        lang_id: 0x1122_3344,
        security: 0xaabb_ccdd,
    };
    let context16 = map_32_to_16(&context32);
    assert_eq!(context16.flags, 0x5678);
    assert_eq!(context16.country_id, 0xdef0);
    assert_eq!(context16.code_page, -1);
    assert_eq!(context16.lang_id, context32.lang_id);
    assert_eq!(context16.security, context32.security);
}

#[test]
fn conv_info_conversion_keeps_caller_size_and_maps_nested_context() {
    assert_eq!(core::mem::size_of::<ConvContext16>(), 16);
    assert_eq!(core::mem::size_of::<ConvContext32>(), 24);
    assert_eq!(core::mem::size_of::<ConvInfo16>(), 60);

    let source = ConvInfo32 {
        user: 1,
        conv_partner: 2,
        service_partner: 3,
        service_request: 4,
        topic: 5,
        item: 6,
        format: 7,
        ty: 8,
        status: 9,
        conv_state: 10,
        last_error: 11,
        conv_list: 12,
        conv_context: ConvContext32 {
            cb: 0,
            flags: 13,
            country_id: 14,
            code_page: -15,
            lang_id: 16,
            security: 17,
        },
    };
    let result = ConvInfo16::from_32(&source, 58);
    assert_eq!(result.cb, 58);
    assert_eq!(result.user, 1);
    assert_eq!(result.conv_partner, 2);
    assert_eq!(result.service_partner, 3);
    assert_eq!(result.service_request, 4);
    assert_eq!(result.topic, 5);
    assert_eq!(result.item, 6);
    assert_eq!(result.format, 7);
    assert_eq!(result.ty, 8);
    assert_eq!(result.status, 9);
    assert_eq!(result.conv_state, 10);
    assert_eq!(result.last_error, 11);
    assert_eq!(result.conv_list, 12);
    assert_eq!(result.conv_context.flags, 13);
    assert_eq!(result.conv_context.code_page, -15);
}

#[test]
fn callback_words_match_pascal_stack_order() {
    let words = callback_words(CallbackArgs {
        ty: 0x1122_3344,
        format: 0x5566_7788,
        conv: 0x99aa_bbcc,
        hsz1: 0xddee_ff00,
        hsz2: 0x1234_5678,
        data: 0x9abc_def0,
        data1: 0x1357_2468,
        data2: 0xabcd_ef01,
    });
    assert_eq!(
        *words,
        [
            0xef01, 0xabcd, 0x2468, 0x1357, 0xdef0, 0x9abc, 0x5678, 0x1234, 0xff00, 0xddee, 0xbbcc,
            0x99aa, 0x7788, 0x5566, 0x3344, 0x1122,
        ]
    );
    assert_eq!(split_words(0xfedc_ba98), [0xba98, 0xfedc]);
}

#[test]
fn pointer_and_code_page_translations_follow_the_wrappers() {
    assert_eq!(
        client_transaction_data(0x1234_5678, 0),
        ClientTransactionData::MapSegmentedPointer(0x1234_5678)
    );
    assert_eq!(
        client_transaction_data(0x1234_5678, u32::MAX),
        ClientTransactionData::PassThrough(0x1234_5678)
    );
    assert_eq!(create_string_handle_codepage(0), CP_WINANSI);
    assert_eq!(create_string_handle_codepage(-1), -1);
    assert_eq!(
        access_data_result(0x1234_5678),
        AccessDataResult {
            linear_pointer: 0x1234_5678,
            map_to_segmented: true,
        }
    );
}

#[test]
fn thunk_pool_reuses_slots_by_instance_and_fills_capacity() {
    let mut pool = ThunkPool::default();
    assert_eq!(pool.add(0, 0x1111), Some(0));
    assert!(pool.mark_initialized(0, 10));
    assert_eq!(pool.add(10, 0x2222), Some(0));
    assert_eq!(pool.slot(0).unwrap().callback16, 0x2222);

    for id in 11..(11 + MAX_THUNKS as u32 - 1) {
        let index = pool.add(0, id + 100).unwrap();
        assert!(pool.mark_initialized(index, id));
    }
    assert_eq!(pool.add(0, 0), None);
    assert!(pool.remove(10));
    assert_eq!(pool.slot(0).unwrap().instance_id, 0);
    assert_eq!(pool.slot(0).unwrap().callback16, 0x2222);
    assert_eq!(pool.add(0, 0x9999), Some(0));
}

#[test]
fn thunk_pool_rejects_invalid_indices_and_missing_instances() {
    let mut pool = ThunkPool::default();
    assert!(!pool.mark_initialized(MAX_THUNKS, 1));
    assert_eq!(pool.slot(MAX_THUNKS), None);
    assert!(!pool.remove(123));
}

#[test]
fn exports_match_spec_ordinals_and_names() {
    let ordinals: Vec<_> = EXPORTS.iter().map(|entry| entry.ordinal).collect();
    assert_eq!(
        ordinals,
        [
            2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23, 24, 26,
            27, 36, 37,
        ]
    );
    assert_eq!(
        export("DdeInitialize").unwrap().signature,
        "ptr segptr long long"
    );
    assert!(export("DdeInitialize").unwrap().ret16);
    assert_eq!(export("DdeReconnect").unwrap().ordinal, 37);
    assert!(export("ddereconnect").is_none());
    assert!(export("DdeUninitialize").unwrap().ret16);
    assert_eq!(
        export("DdeCreateStringHandle").unwrap().signature,
        "long str s_word"
    );
    assert!(export("DdeCmpStringHandles").unwrap().ret16);
    assert_eq!(export("not an export"), None);
}
