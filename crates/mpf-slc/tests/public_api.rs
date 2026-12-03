use std::cell::Cell;

use mpf_slc::{get_windows_information_dword, S_OK};

#[test]
fn dword_query_uses_clamped_unicode_string_length() {
    for (code_units, expected_length) in [
        (32_765, 32_765),
        (32_766, 32_766),
        (32_767, 32_766),
        (32_768, 32_766),
    ] {
        let mut name = vec![u16::from(b'A'); code_units];
        name.push(0);
        let seen_length = Cell::new(None);
        let mut value = 0xdead_beef;

        let result = get_windows_information_dword(Some(&name), Some(&mut value), |queried, _| {
            seen_length.set(Some(queried.len()));
            (0, 4)
        });

        assert_eq!(result, S_OK);
        assert_eq!(seen_length.get(), Some(expected_length));
        assert_eq!(value, 0xdead_beef);
    }
}
