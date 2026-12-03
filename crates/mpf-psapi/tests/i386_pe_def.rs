//! `.def` output for the i386 PE target, checked against
//! `winebuild --def -m32 -b i686-w64-mingw32` run on `dlls/psapi/psapi.spec`. `psapi-i386-pe.def`
//! is that output with its two generated header lines removed. Under a PE target `winebuild`
//! decorates the link target with `@N` too, because `get_abi_name` applies to both sides.

use mpf_psapi::*;

const WINEBUILD_I386_PE_DEF: &str = include_str!("psapi-i386-pe.def");

#[test]
fn i386_pe_def_body_matches_winebuild_output() {
    assert_eq!(def_body_i386_pe(), WINEBUILD_I386_PE_DEF);
}

#[test]
fn i386_pe_def_line_decorates_the_link_target() {
    let export = export("EmptyWorkingSet").unwrap();
    assert_eq!(
        export.def_line_i386_pe(),
        "  EmptyWorkingSet@4=K32EmptyWorkingSet@4 @1",
        "i386 PE .def lines must decorate the link target with @N"
    );
}
