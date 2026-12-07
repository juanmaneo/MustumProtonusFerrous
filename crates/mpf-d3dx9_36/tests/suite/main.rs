//! Conformance checks of the `d3dx9_36` math subset against Wine's `dlls/d3dx9_36/tests/math.c`
//! and against the verbatim `math.c` oracle rows. One test binary so the shared helpers in
//! `common` are used by it as a whole.

// The expected values are Wine's literals, copied digit for digit from `math.c`; truncating them
// would hide a transcription error.
#![allow(clippy::excessive_precision)]
// tests: a failed expect is the assertion that a value exists; its message names the failing case.
#![allow(clippy::expect_used)]

mod affine_checks;
mod array_checks;
mod bound_checks;
mod color_checks;
mod common;
mod edge_checks;
mod float16_checks;
mod matrix_checks;
mod matrix_decompose_checks;
mod matrix_stack_checks;
mod matrix_transform_checks;
mod matrix_view_checks;
mod oracle_checks;
mod reflect_shadow_checks;
mod sh_checks;
mod vec3_checks;
