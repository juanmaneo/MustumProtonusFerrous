//! Expectations derived from adsldp.c and tests/ldap.c; no live LDAP server.
use crate::fixtures::wide;
use crate::search::{SearchCursor, SearchError, SearchScope, SearchSettings};

#[test]
fn namespace_defaults_match_wine() {
    let settings = SearchSettings::default();
    assert_eq!(settings.scope, SearchScope::Subtree);
    assert!(settings.cache_results);
    assert_eq!((settings.page_size, settings.size_limit), (0, 0));
    assert!(!settings.attribute_types_only && !settings.tombstone);
}

#[test]
fn search_plan_preserves_all_vs_empty_and_normalizes_rootdse() {
    let settings = SearchSettings {
        tombstone: true,
        page_size: -1,
        size_limit: 20,
        attribute_types_only: true,
        ..SearchSettings::default()
    };
    let root = wide("rOoTdSe\0ignored");
    let filter = wide("(objectClass=*)");
    let plan = settings.plan(Some(&root), &filter, None, u32::MAX).unwrap();
    assert_eq!(plan.base, None);
    assert_eq!(plan.attributes, None);
    assert_eq!(plan.filter, filter);
    assert_eq!(plan.page_size, u32::MAX);
    assert_eq!(plan.size_limit, 20);
    assert!(plan.attribute_types_only);
    assert_eq!(plan.controls.len(), 1);
    assert_eq!(plan.controls[0].oid, "1.2.840.113556.1.4.417");
    assert!(plan.controls[0].critical);
    assert!(plan.controls[0].value.is_empty());
    let plan = settings.plan(None, &filter, None, 0).unwrap();
    assert_eq!(plan.attributes, Some(vec![]));
    assert_eq!(
        settings.plan(None, &filter, None, 1),
        Err(SearchError::BadParameter)
    );
    let names = vec![wide("cn\0ignored"), wide("ou")];
    assert_eq!(
        settings.plan(None, &filter, Some(&names), 3),
        Err(SearchError::BadParameter)
    );
    let plan = settings
        .plan(Some(&wide("DC=x")), &filter, Some(&names), 1)
        .unwrap();
    assert_eq!(plan.base, Some(wide("DC=x")));
    assert_eq!(plan.attributes, Some(vec![wide("cn")]));
    assert!(SearchSettings::default()
        .plan(None, &filter, None, 0)
        .unwrap()
        .controls
        .is_empty());
}

#[test]
fn rows_restart_and_columns_reset_but_exhaustion_preserves_current_row() {
    let mut cursor = SearchCursor::new(vec![vec![wide("cn"), wide("ou")], vec![wide("sn")]]);
    assert_eq!(cursor.next_column_name(), Err(SearchError::BadParameter));
    assert_eq!(cursor.next_row(), Some(0));
    for name in ["cn", "ou", "ADsPath"] {
        assert_eq!(cursor.next_column_name(), Ok(Some(wide(name))));
    }
    assert_eq!(cursor.next_column_name(), Ok(None));
    assert_eq!(cursor.next_row(), Some(1));
    assert_eq!(cursor.next_column_name(), Ok(Some(wide("sn"))));
    assert_eq!(cursor.next_row(), None);
    assert_eq!(cursor.current_row(), Some(1));
    assert_eq!(cursor.next_column_name(), Ok(Some(wide("ADsPath"))));
    assert_eq!(cursor.next_column_name(), Ok(None));
    assert_eq!(cursor.next_row(), None);
    assert_eq!(cursor.first_row(), Some(0));
    assert_eq!(cursor.next_column_name(), Ok(Some(wide("cn"))));
}

#[test]
fn empty_results_and_empty_rows_terminate() {
    let mut empty = SearchCursor::new(vec![]);
    assert_eq!(empty.first_row(), None);
    assert_eq!(empty.next_row(), None);
    assert_eq!(empty.next_column_name(), Err(SearchError::BadParameter));
    let mut cursor = SearchCursor::new(vec![vec![]]);
    assert_eq!(cursor.first_row(), Some(0));
    assert_eq!(cursor.next_column_name(), Ok(Some(wide("ADsPath"))));
    assert_eq!(cursor.next_column_name(), Ok(None));
}
