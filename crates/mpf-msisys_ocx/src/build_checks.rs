use super::{MODULE_NAME, SOURCES};

#[test]
fn makefile_metadata_is_pinned() {
    assert_eq!(MODULE_NAME, "msisys.ocx");
    assert_eq!(SOURCES, ["msisys.c"]);
}
