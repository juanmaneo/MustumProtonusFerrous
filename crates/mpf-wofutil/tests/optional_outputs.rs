use mpf_wofutil::{wof_is_external_file, wof_should_compress_binaries, FALSE, S_OK};

#[test]
fn external_file_handles_every_output_combination() {
    for mask in 0..8 {
        let mut result = -1;
        let mut provider = 0xdead;
        let mut length = 0xbeef;
        let status = wof_is_external_file(
            None,
            (mask & 1 != 0).then_some(&mut result),
            (mask & 2 != 0).then_some(&mut provider),
            0,
            (mask & 4 != 0).then_some(&mut length),
        );
        assert_eq!(status, S_OK, "mask {mask}: call should succeed");
        assert_eq!(
            result,
            if mask & 1 != 0 { FALSE } else { -1 },
            "mask {mask}: result should only change when supplied"
        );
        assert_eq!(
            provider,
            if mask & 2 != 0 { 0 } else { 0xdead },
            "mask {mask}: provider should only change when supplied"
        );
        assert_eq!(
            length,
            if mask & 4 != 0 { 0 } else { 0xbeef },
            "mask {mask}: length should only change when supplied"
        );
    }
}

#[test]
fn compression_leaves_algorithm_untouched_for_nonempty_volume() {
    let volume = [u16::from(b'C'), u16::from(b':'), u16::from(b'\\'), 0];
    let mut algorithm = u32::MAX;
    assert_eq!(
        wof_should_compress_binaries(Some(&volume), Some(&mut algorithm)),
        FALSE,
        "compression should not be recommended"
    );
    assert_eq!(algorithm, u32::MAX, "algorithm should remain unchanged");
}
