use mpf_msvcr80::{resolve_export, EXPORT_TARGETS};

#[test]
fn resolves_crt_alias_to_shared_implementation() {
    assert_eq!(resolve_export("_malloc_crt"), Some("malloc"));
}

#[test]
fn resolves_decorated_alias_to_shared_implementation() {
    assert_eq!(
        resolve_export("?swprintf@@YAHPAGIPBGZZ"),
        Some("_snwprintf")
    );
}

#[test]
fn resolves_system_forwarder_with_module_qualification() {
    assert_eq!(
        resolve_export("__threadid"),
        Some("kernel32.GetCurrentThreadId")
    );
}

#[test]
fn alias_table_is_complete_and_unknown_names_do_not_resolve() {
    assert_eq!(EXPORT_TARGETS.len(), 172);
    assert_eq!(resolve_export("malloc_crt"), None);
    assert_eq!(resolve_export("Malloc"), None);
}
