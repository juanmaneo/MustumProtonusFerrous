//! Source-derived tests for cached Get/GetEx and get_Schema, without COM conversion.
use crate::column::{AdsValue, Column};
use crate::fixtures::wide;
use crate::property::{
    get_cached_property, prepare_get_info_ex, schema_path, InfoError, InfoInput, InfoItem,
    PropertyError, PropertyValue,
};
use crate::schema::AdsType;
use crate::search::{SearchScope, SearchSettings};

#[test]
fn get_info_ex_clears_cache_before_validation_and_plans_base_search() {
    let column = Column {
        name: wide("x"),
        ads_type: AdsType::Integer,
        values: vec![AdsValue::Integer(1)],
    };
    let mut cache = vec![column.clone()];
    let mut settings = SearchSettings {
        page_size: 3,
        tombstone: true,
        attribute_types_only: true,
        ..SearchSettings::default()
    };
    let before = settings.clone();
    assert_eq!(
        prepare_get_info_ex(&mut cache, &mut settings, false, None, InfoInput::Invalid),
        Err(InfoError::NotConnected)
    );
    assert!(cache.is_empty());
    cache.push(column.clone());
    assert_eq!(
        prepare_get_info_ex(
            &mut cache,
            &mut settings,
            true,
            None,
            InfoInput::Array {
                dimensions: 2,
                items: &[]
            }
        ),
        Err(InfoError::BadParameter)
    );
    assert!(cache.is_empty());
    assert_eq!(settings, before);
    assert_eq!(
        prepare_get_info_ex(
            &mut cache,
            &mut settings,
            true,
            None,
            InfoInput::Array {
                dimensions: 1,
                items: &[InfoItem::Other]
            }
        ),
        Err(InfoError::BadParameter)
    );
    let names = [InfoItem::String(wide("cn")), InfoItem::String(wide("sn"))];
    let plan = prepare_get_info_ex(
        &mut cache,
        &mut settings,
        true,
        Some(&wide("DC=x")),
        InfoInput::Array {
            dimensions: 1,
            items: &names,
        },
    )
    .unwrap();
    assert_eq!(plan.attributes, Some(vec![wide("cn"), wide("sn")]));
    assert_eq!(plan.filter, wide("(objectClass=*)"));
    assert_eq!(plan.scope, SearchScope::Base);
    assert!(!plan.attribute_types_only);
    assert_eq!(plan.size_limit, 20);
    assert_eq!(plan.page_size, 3);
    assert_eq!(plan.controls.len(), 1);
    let plan = prepare_get_info_ex(
        &mut cache,
        &mut settings,
        true,
        None,
        InfoInput::Array {
            dimensions: 1,
            items: &[],
        },
    )
    .unwrap();
    assert_eq!(plan.attributes, None);
}

#[test]
fn cache_lookup_uses_first_case_insensitive_match_and_shapes_values() {
    let columns = vec![
        Column {
            name: wide("empty"),
            ads_type: AdsType::CaseIgnoreString,
            values: vec![],
        },
        Column {
            name: wide("one"),
            ads_type: AdsType::Integer,
            values: vec![AdsValue::Integer(42)],
        },
        Column {
            name: wide("many"),
            ads_type: AdsType::Boolean,
            values: vec![AdsValue::Boolean(true), AdsValue::Boolean(false)],
        },
        Column {
            name: wide("ONE"),
            ads_type: AdsType::Integer,
            values: vec![AdsValue::Integer(99)],
        },
    ];
    for array in [false, true] {
        assert_eq!(
            get_cached_property(&columns, &wide("EMPTY"), array),
            Ok(PropertyValue::NullString)
        );
        assert_eq!(
            get_cached_property(&columns, &wide("many"), array),
            Ok(PropertyValue::Array(columns[2].values.clone()))
        );
        assert_eq!(
            get_cached_property(&columns, &wide("missing"), array),
            Err(PropertyError::NotFound)
        );
    }
    assert_eq!(
        get_cached_property(&columns, &wide("oNe\0ignored"), false),
        Ok(PropertyValue::Scalar(AdsValue::Integer(42)))
    );
    assert_eq!(
        get_cached_property(&columns, &wide("one"), true),
        Ok(PropertyValue::Array(vec![AdsValue::Integer(42)]))
    );
    assert_eq!(
        get_cached_property(&[], &wide("one"), true),
        Err(PropertyError::CacheNeedsLoading)
    );
}

#[test]
fn schema_uses_first_class_unless_top_then_last_and_cached_name_wins() {
    for (classes, expected) in [
        (vec!["top", "person", "user"], "user"),
        (vec!["groupOfUniqueNames", "top"], "groupOfUniqueNames"),
        (vec!["TOP", "user\0ignored"], "user"),
        (vec!["top"], "top"),
        (vec![""], ""),
    ] {
        let prop = PropertyValue::Array(
            classes
                .into_iter()
                .map(|s| AdsValue::String(wide(s)))
                .collect(),
        );
        assert_eq!(
            schema_path(None, Some(&prop)),
            Ok(wide(&format!("LDAP://schema/{expected}")))
        );
    }
    assert_eq!(
        schema_path(Some(&wide("cached\0ignored")), None),
        Ok(wide("LDAP://schema/cached"))
    );
    for prop in [
        None,
        Some(PropertyValue::NullString),
        Some(PropertyValue::Scalar(AdsValue::String(wide("user")))),
        Some(PropertyValue::Array(vec![])),
        Some(PropertyValue::Array(vec![AdsValue::Integer(1)])),
        Some(PropertyValue::Array(vec![
            AdsValue::String(wide("top")),
            AdsValue::Boolean(false),
        ])),
    ] {
        assert_eq!(
            schema_path(None, prop.as_ref()),
            Err(PropertyError::NotSupported)
        );
    }
}
