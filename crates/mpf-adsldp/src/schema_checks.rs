//! Source-derived load_schema table preparation, without LDAP queries.
use crate::fixtures::wide;
use crate::schema::{AdsType, SchemaTable};

#[test]
fn definitions_are_filtered_partitioned_and_sorted_for_lookup() {
    let input: Vec<_> = [
        "( 1 NAME 'z' SYNTAX 1.3.6.1.4.1.1466.115.121.1.7 )",
        "( 2 NAME ( 'x' 'y' 'zz' ) SYNTAX 1.2.840.113556.1.4.906 )",
        "( 3 NAME 'A' SYNTAX 1.3.6.1.4.1.1466.115.121.1.27 )",
        "garbage",
        "( 4 SYNTAX 1.2.3 )",
        "( 5 NAME () )",
        "( 6 NAME ( 'b' 'alias' ) SYNTAX 1.3.6.1.4.1.1466.115.121.1.40 )",
    ]
    .into_iter()
    .map(wide)
    .collect();
    let table = SchemaTable::from_definitions(&input);
    assert_eq!(table.singles().len(), 2);
    assert_eq!(table.multiples().len(), 2);
    assert_eq!(table.singles()[0].names, vec![wide("A")]);
    assert_eq!(table.multiples()[0].names.len(), 2);
    for (name, ty) in [
        ("a", AdsType::Integer),
        ("Z", AdsType::Boolean),
        ("ALIAS", AdsType::OctetString),
        ("zz", AdsType::LargeInteger),
        ("unknown", AdsType::CaseIgnoreString),
    ] {
        assert_eq!(table.get_type(&wide(name)), ty);
    }
    assert_eq!(
        SchemaTable::from_definitions(&[]).get_type(&wide("a")),
        AdsType::CaseIgnoreString
    );
}
