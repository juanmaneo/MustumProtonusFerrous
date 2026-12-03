use mpf_loadperf::{
    install_perf_dll_a, load_perf_counter_text_strings_a, strdup_aw,
    unload_perf_counter_text_strings_a, ERROR_SUCCESS,
};

#[test]
fn strdup_aw_converts_only_before_first_nul() {
    let converted = strdup_aw(Some(b"name\0ignored"), |input| {
        assert_eq!(input, b"name", "conversion must stop at the first NUL");
        Some(input.iter().copied().map(u16::from).collect())
    });
    assert_eq!(
        converted,
        Ok(Some(vec![110, 97, 109, 101, 0])),
        "the wide copy must end at the first NUL and retain its terminator"
    );
}

#[test]
fn ansi_wrappers_convert_only_c_string_prefixes() {
    let convert = |input: &[u8]| {
        assert_eq!(
            input, b"x",
            "each wrapper must convert only the C string prefix"
        );
        Some(vec![u16::from(b'x')])
    };
    assert_eq!(
        install_perf_dll_a(Some(b"x\0a"), Some(b"x\0b"), 0, convert),
        ERROR_SUCCESS,
        "installation should succeed"
    );
    assert_eq!(
        load_perf_counter_text_strings_a(Some(b"x\0a"), false, convert),
        ERROR_SUCCESS,
        "loading should succeed"
    );
    assert_eq!(
        unload_perf_counter_text_strings_a(Some(b"x\0b"), false, convert),
        ERROR_SUCCESS,
        "unloading should succeed"
    );
}
