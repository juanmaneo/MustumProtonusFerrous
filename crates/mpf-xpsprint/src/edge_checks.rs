//! Lookup boundaries not measured by the live oracle.

use mpf_xpsprint::resolve_export;

#[test]
fn ordinal_labels_are_not_export_names() {
    for label in ["#3", "#5"] {
        assert_eq!(
            resolve_export(label),
            None,
            "{label} should not resolve by name"
        );
    }
}
