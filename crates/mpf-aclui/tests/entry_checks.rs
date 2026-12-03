//! Tests for Wine's `init_access_list` behavior.

use mpf_aclui::*;

fn entry(mask: u32, flags: u32, name: AccessName<'static>) -> NamedAccessEntry<'static> {
    NamedAccessEntry {
        access: AccessEntry { mask, flags },
        name,
    }
}

#[test]
fn access_list_rows_keep_only_general_entries_in_input_order() {
    let accesses = [
        entry(1, 0, AccessName::Literal("hidden")),
        entry(2, SI_ACCESS_GENERAL, AccessName::Literal("Read")),
        entry(4, SI_ACCESS_GENERAL | 1, AccessName::Literal("Write")),
    ];

    assert_eq!(
        access_list_rows_lenient(&accesses, |_| None),
        vec!["Read".to_owned(), "Write".to_owned()],
        "the access list should preserve the order of general entries and skip other entries"
    );
}

#[test]
fn access_list_resolves_each_included_resource_name() {
    let accesses = [
        entry(1, SI_ACCESS_GENERAL, AccessName::ResourceId(17)),
        entry(2, 0, AccessName::ResourceId(23)),
        entry(4, SI_ACCESS_GENERAL, AccessName::ResourceId(42)),
    ];
    let mut loaded_ids = Vec::new();

    let rows = access_list_rows_lenient(&accesses, |id| {
        loaded_ids.push(id);
        Some(format!("resource-{id}"))
    });

    assert_eq!(
        rows,
        vec!["resource-17".to_owned(), "resource-42".to_owned()],
        "the access list should resolve names for its displayed resource-backed entries"
    );
    assert_eq!(
        loaded_ids,
        vec![17, 42],
        "resource lookup should run only for included entries"
    );
}

#[test]
fn access_list_keeps_a_row_when_resource_name_fails() {
    let accesses = [
        entry(1, SI_ACCESS_GENERAL, AccessName::Literal("Read")),
        entry(2, SI_ACCESS_GENERAL, AccessName::ResourceId(99)),
        entry(4, SI_ACCESS_GENERAL, AccessName::Literal("Write")),
    ];

    assert_eq!(
        access_list_rows_lenient(&accesses, |_| None),
        vec!["Read".to_owned(), String::new(), "Write".to_owned()],
        "a failed resource lookup leaves the row with an empty name"
    );
}
