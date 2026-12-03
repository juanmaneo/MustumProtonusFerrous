//! Version rows checked by hand against `dlls/d3dx10_40/d3dx10_40_main.c`. The harness that
//! was cited for them, `target/canon/d3dx10_40/harness.c`, is not present in this checkout, so
//! these rows have not been re-run against a compiled C oracle.

use super::d3dx10_check_version;

#[test]
fn version_matches_oracle_rows() {
    // version 29 40 1
    assert!(d3dx10_check_version(29, 40));
    // version 29 39 0
    assert!(!d3dx10_check_version(29, 39));
    // version 28 40 0
    assert!(!d3dx10_check_version(28, 40));
}
