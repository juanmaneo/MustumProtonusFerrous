//! Source: api.c AVISaveOptionsFree and tests/api.c test_AVISaveOptions.
use mpf_avifil32::{save_options_free, AviError, CompressOptions, AVICOMPRESSF_VALID};

#[test]
fn frees_owned_blocks_and_only_clears_the_valid_bit() {
    let original = CompressOptions {
        stream_type: 1,
        handler: 2,
        key_frame_every: 3,
        quality: 4,
        bytes_per_second: 5,
        flags: u32::MAX,
        format: Some(vec![1, 2]),
        format_size: 99,
        parms: Some(vec![]),
        parms_size: 88,
        interleave_every: 6,
    };
    let mut options = [Some(original.clone()), None, Some(original.clone())];
    assert_eq!(save_options_free(2, Some(&mut options)), Ok(()));
    let expected = CompressOptions {
        flags: !AVICOMPRESSF_VALID,
        format: None,
        format_size: 0,
        parms: None,
        parms_size: 0,
        ..original.clone()
    };
    assert_eq!(options, [Some(expected), None, Some(original)]);
    let saved = options.clone();
    assert_eq!(save_options_free(2, Some(&mut options)), Ok(()));
    assert_eq!(options, saved);
}

#[test]
fn null_blocks_keep_their_sizes_even_when_valid_is_cleared() {
    let mut options = [Some(CompressOptions {
        flags: AVICOMPRESSF_VALID | 2,
        format_size: 17,
        parms_size: 23,
        ..Default::default()
    })];
    assert_eq!(save_options_free(1, Some(&mut options)), Ok(()));
    assert_eq!(options[0].as_ref().unwrap().flags, 2);
    assert_eq!(options[0].as_ref().unwrap().format_size, 17);
    assert_eq!(options[0].as_ref().unwrap().parms_size, 23);
}

#[test]
fn validates_count_and_null_array_before_mutation() {
    let mut options = [Some(CompressOptions {
        flags: 8,
        ..Default::default()
    })];
    let saved = options.clone();
    assert_eq!(
        save_options_free(-1, Some(&mut options)),
        Err(AviError::BadParam)
    );
    // Out-of-bounds counts are rejected rather than dereferencing beyond the C array.
    assert_eq!(
        save_options_free(2, Some(&mut options)),
        Err(AviError::BadParam)
    );
    assert_eq!(save_options_free(0, None), Err(AviError::BadParam));
    assert_eq!(save_options_free(1, None), Err(AviError::BadParam));
    assert_eq!(save_options_free(0, Some(&mut options)), Ok(()));
    assert_eq!(save_options_free(0, Some(&mut [])), Ok(()));
    assert_eq!(options, saved);
    assert_eq!(u32::from(AviError::BadParam), 0x8004_406a);
}
