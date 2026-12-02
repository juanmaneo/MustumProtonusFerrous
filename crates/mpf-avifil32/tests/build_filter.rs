//! Source-derived cases for api.c AVIBuildFilterW; resources from avifil32.rc.
use mpf_avifil32::{build_filter, AviError, FilterError, FilterExtension, FilterRegistry};

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}
fn ext<'a>(name: &'a str, clsid: Option<&'a str>) -> FilterExtension<'a> {
    FilterExtension { name, clsid }
}

#[test]
fn empty_registry_still_emits_both_builtin_filters_and_requires_one_spare_unit() {
    let registry = FilterRegistry {
        extensions: Some(&[]),
        classes: Some(&[]),
    };
    let expected = wide("All multimedia files\0\0All files (*.*)\0*.*\0\0");
    assert_eq!(expected.len(), 43);
    for size in 2..=43 {
        assert_eq!(
            build_filter(&registry, size),
            Err(FilterError::Avi(AviError::BufferTooSmall)),
            "size {size}"
        );
    }
    assert_eq!(build_filter(&registry, 44), Ok(expected));
}

#[test]
fn groups_in_first_seen_order_keeps_extension_case_and_does_not_deduplicate() {
    let registry = FilterRegistry {
        extensions: Some(&[
            ext("avi", Some("A")),
            ext("wav", Some("B")),
            ext("AVI", Some("A")),
            ext("avi", Some("A")),
        ]),
        classes: Some(&[("a", "Video"), ("B", "音声")]),
    };
    let expected = wide("All multimedia files\0*.avi;*.wav;*.AVI;*.avi\0Video\0*.avi;*.AVI;*.avi\0音声\0*.wav\0All files (*.*)\0*.*\0\0");
    assert_eq!(
        build_filter(&registry, expected.len()),
        Err(FilterError::Avi(AviError::BufferTooSmall))
    );
    assert_eq!(build_filter(&registry, expected.len() + 1), Ok(expected));
}

#[test]
fn class_grouping_is_case_sensitive_but_registry_description_lookup_is_not() {
    let registry = FilterRegistry {
        extensions: Some(&[ext("a", Some("ABC")), ext("b", Some("abc"))]),
        classes: Some(&[("AbC", "Same")]),
    };
    assert_eq!(
        build_filter(&registry, 1000),
        Ok(wide(
            "All multimedia files\0*.a;*.b\0Same\0*.a\0Same\0*.b\0All files (*.*)\0*.*\0\0"
        ))
    );
}

#[test]
fn registry_failure_and_bad_size_are_distinct_and_size_is_checked_first() {
    let mut registry = FilterRegistry {
        extensions: None,
        classes: None,
    };
    for size in [0, 1] {
        assert_eq!(
            build_filter(&registry, size),
            Err(FilterError::Avi(AviError::BadSize))
        );
    }
    assert_eq!(
        build_filter(&registry, 1000),
        Err(FilterError::Avi(AviError::Error))
    );
    registry.extensions = Some(&[]);
    assert_eq!(
        build_filter(&registry, 1000),
        Err(FilterError::Avi(AviError::Error))
    );
}

#[test]
fn enumeration_stops_on_long_names_long_values_or_failed_value_reads() {
    let long_clsid = "X".repeat(40);
    for stop in [
        ext("1234567890", Some("B")),
        ext("😀😀😀😀😀", Some("B")),
        ext("wav", Some(&long_clsid)),
        ext("wav", None),
    ] {
        let extensions = [ext("avi", Some("A")), stop, ext("later", Some("A"))];
        let registry = FilterRegistry {
            extensions: Some(&extensions),
            classes: Some(&[("A", "Video")]),
        };
        assert_eq!(
            build_filter(&registry, 1000),
            Ok(wide(
                "All multimedia files\0*.avi\0Video\0*.avi\0All files (*.*)\0*.*\0\0"
            ))
        );
    }
}

#[test]
fn boundary_names_and_values_and_empty_defaults_are_accepted() {
    let clsid = "X".repeat(39);
    let description = "D".repeat(127);
    let extensions = [ext("123456789", Some(&clsid)), ext("", Some(""))];
    let classes = [(clsid.as_str(), description.as_str()), ("", "")];
    let registry = FilterRegistry {
        extensions: Some(&extensions),
        classes: Some(&classes),
    };
    assert_eq!(build_filter(&registry, 1000), Ok(wide(&format!("All multimedia files\0*.123456789;*.\0{description}\0*.123456789\0\0*.\0All files (*.*)\0*.*\0\0"))));
}

#[test]
fn embedded_nuls_are_rejected_in_decoded_registry_strings() {
    let registry = FilterRegistry {
        extensions: Some(&[ext("avi", Some("A\0B"))]),
        classes: Some(&[]),
    };
    assert_eq!(
        build_filter(&registry, 1000),
        Err(FilterError::InvalidInput)
    );
    let registry = FilterRegistry {
        extensions: Some(&[ext("avi", Some("A"))]),
        classes: Some(&[("A", "text\0hidden")]),
    };
    assert_eq!(
        build_filter(&registry, 1000),
        Err(FilterError::InvalidInput)
    );
}

#[test]
fn unsafe_c_array_and_unwritten_description_cases_are_explicit_errors() {
    let extensions: Vec<_> = (0..30).map(|n| (n.to_string(), n.to_string())).collect();
    let entries: Vec<_> = extensions
        .iter()
        .map(|(name, clsid)| ext(name, Some(clsid)))
        .collect();
    let registry = FilterRegistry {
        extensions: Some(&entries),
        classes: Some(&[]),
    };
    assert_eq!(
        build_filter(&registry, 10000),
        Err(FilterError::TableOverflow)
    );
    let entries = vec![ext("123456789", Some("A")); 18];
    let registry = FilterRegistry {
        extensions: Some(&entries),
        classes: Some(&[("A", "a")]),
    };
    assert_eq!(
        build_filter(&registry, 10000),
        Err(FilterError::ExtensionOverflow)
    );
    let registry = FilterRegistry {
        extensions: Some(&[ext("avi", Some("A"))]),
        classes: Some(&[]),
    };
    assert_eq!(
        build_filter(&registry, 10000),
        Err(FilterError::DescriptionUnavailable)
    );
    let long = "D".repeat(128);
    let classes = [("A", long.as_str())];
    let registry = FilterRegistry {
        classes: Some(&classes),
        ..registry
    };
    assert_eq!(
        build_filter(&registry, 10000),
        Err(FilterError::DescriptionUnavailable)
    );
}
