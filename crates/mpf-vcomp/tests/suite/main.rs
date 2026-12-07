//! Conformance checks of the `mpf-vcomp` port against the rows of Wine's
//! `dlls/vcomp/tests/vcomp.c` that cover the ported functions. The `todo_wine` rows of the lock
//! tests are not seeded: Wine marks them as known failures.

mod atomic_checks;
mod lock_checks;
mod reduction_checks;
mod runtime_checks;
mod workshare_checks;
