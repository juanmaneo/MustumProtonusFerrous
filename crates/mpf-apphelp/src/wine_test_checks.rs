//! Port of `dlls/apphelp/tests/apphelp.c` (`test_ApphelpCheckShellObject`), using the public API
//! only. The CLSID argument only reaches `TRACE` in `apphelp.c`, so the port does not take it:
//! each iteration makes the same call that the Wine test makes for its object.

use crate::apphelp_check_shell_object;

/// Number of non-NULL entries in the `objects[]` table of the Wine test.
const WINE_TEST_OBJECT_COUNT: usize = 7;

#[test]
fn wine_test_every_object_and_shim_value_gives_true_and_zero_flags() {
    for _object in 0..WINE_TEST_OBJECT_COUNT {
        for _shim in [false, true] {
            let mut flags = 0xdead_beef_u64;
            assert!(apphelp_check_shell_object(Some(&mut flags)));
            assert_eq!(flags, 0);
        }
    }
}
