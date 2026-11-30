use mpf_coml2::{is_storage_lock_bytes, STORAGE_MAGIC};

#[test]
fn recognizes_the_exact_compound_storage_signature() {
    assert!(
        is_storage_lock_bytes(&STORAGE_MAGIC),
        "the exact OLE2 signature should be recognized"
    );
}

#[test]
fn returns_false_for_a_short_read() {
    assert!(
        !is_storage_lock_bytes(&STORAGE_MAGIC[..7]),
        "a short read should not be recognized as storage"
    );
}

#[test]
fn returns_false_for_a_mismatched_signature() {
    let mut bytes = STORAGE_MAGIC;
    bytes[7] ^= 1;

    assert!(
        !is_storage_lock_bytes(&bytes),
        "a mismatched OLE2 signature should not be recognized as storage"
    );
}
