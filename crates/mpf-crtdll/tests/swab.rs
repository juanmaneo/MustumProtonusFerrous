use mpf_crtdll::{swab, SwabError};

#[test]
fn swab_swaps_complete_pairs_and_preserves_an_odd_tail() {
    let mut destination = *b"?????";
    assert_eq!(swab(b"ABCDE", &mut destination, 5), Ok(4));
    assert_eq!(&destination, b"BADC?");
}

#[test]
fn swab_ignores_lengths_of_one_or_less() {
    for len in [i32::MIN, -2, 0, 1] {
        let mut destination = *b"????";
        assert_eq!(swab(b"ABCD", &mut destination, len), Ok(0));
        assert_eq!(&destination, b"????");
    }
}

#[test]
fn swab_reports_a_short_source_without_mutating_destination() {
    let mut destination = *b"????";
    assert_eq!(
        swab(b"AB", &mut destination, 4),
        Err(SwabError::SourceTooShort {
            required: 4,
            actual: 2,
        }),
        "a short source should report the missing bytes"
    );
    assert_eq!(&destination, b"????");
}

#[test]
fn swab_reports_a_short_destination_without_partial_writes() {
    let mut destination = *b"???";
    assert_eq!(
        swab(b"ABCD", &mut destination, 4),
        Err(SwabError::DestinationTooShort {
            required: 4,
            actual: 3,
        }),
        "a short destination should report the missing bytes"
    );
    assert_eq!(&destination, b"???");
}

#[cfg(target_pointer_width = "16")]
#[test]
fn swab_reports_lengths_that_cannot_fit_a_slice_length() {
    let mut destination = [];
    assert_eq!(
        swab(b"", &mut destination, i32::MAX),
        Err(SwabError::LengthNotRepresentable { length: i32::MAX }),
        "a length wider than usize should be rejected"
    );
}
