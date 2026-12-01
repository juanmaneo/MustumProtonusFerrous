//! Safe, in-memory ports of deterministic Wine `dlls/msxml3` logic.
//!
//! Ported:
//! - [`mxwriter`]: SAX content, lexical, declaration and notation output from
//!   `mxwriter.c`, escaping/CRLF conversion, indentation, writer properties,
//!   encoding-name lookup and document/output state transitions.
//! - [`mxattributes`]: the implemented MX attribute storage, mutation and SAX
//!   name/value lookup operations in `mxwriter.c`.
//! - [`namespace`]: `mxnamespace.c` context stack, override rules, declaration
//!   enumeration, URI/prefix lookup and UTF-16 buffer-length checks.
//! - [`node_type`]: the twelve `domdoc.c` type-name conversions and fixed node names.
//! - Original module/build-contract constants remain available.
//!
//! Skipped:
//! - COM vtables, reference counts, factories, IDispatch and VB wrappers.
//! - libxml2/libxslt DOM, XPath evaluation/selection namespace parsing, schemas,
//!   parsing, network/filesystem/stream I/O, threads and general VARIANT coercion.
//! - Stream byte encoding/BOM emission and the reference's unimplemented callbacks
//!   (entity boundaries, skipped/unparsed entities and attribute bulk/type lookup).
//!
//! Reference quirks that are kept:
//! - Reading writer output flushes a pending start tag, preventing self-closing output.
//!   No XML well-formedness or matching-element validation is added.
//! - Attribute escaping ignores DisableOutputEscaping on MSXML4/6; their escaped
//!   attribute newlines use `&#xA;`. String-output declarations always say UTF-16.
//! - Comments close, but do not clear, a pending element; PI/CDATA do not close it.
//! - DTD/notation validation can fail after emitting a partial declaration.
//! - Namespace enumeration starts with `xml`, then reverse declaration order;
//!   URI lookup searches only the current context, prefix lookup searches all contexts.
//!   Redeclarations return S_FALSE, and a NULL prefix/URI pair is accepted.
//!
//! Divergences from C:
//! - Owned Rust strings/borrows replace BSTR/UTF-16 pointers. Strings must be valid
//!   Unicode; explicit C lengths, negative lengths and NUL-terminated truncation
//!   are not modelled. Namespace lengths count UTF-16 units, excluding the terminator;
//!   buffer helpers return data rather than copying a potentially overflowing NUL.
//! - `Option<&str>` models selected NULL inputs; other pointers are eliminated.
//!   NULL attribute strings and stored NULL namespace URIs read as empty strings.
//! - Negative attribute indices safely return E_INVALIDARG. Missing attribute
//!   output pointers return E_POINTER where C would otherwise dereference NULL.
//!   Namespace searches skip stored NULL URIs rather than dereferencing them.
//! - Booleans replace VARIANT_BOOL, HRESULTs retain their u32 bit patterns,
//!   infallible operations return unit, and Rust allocation failures are not HRESULTs.
//! - Type-name matching is ASCII-case-insensitive. Numeric VARIANT conversions,
//!   allocation-failure paths, and stream encoding are outside this API.

#![forbid(unsafe_code)]

pub mod mxattributes;
pub mod mxwriter;
pub mod namespace;
pub mod node_type;

/// HRESULT as its unsigned 32-bit pattern.
pub type HResult = u32;
pub const S_OK: HResult = 0;
pub const S_FALSE: HResult = 1;
pub const E_NOTIMPL: HResult = 0x8000_4001;
pub const E_POINTER: HResult = 0x8000_4003;
pub const E_FAIL: HResult = 0x8000_4005;
pub const E_INVALIDARG: HResult = 0x8007_0057;

#[cfg(test)]
mod edge_checks;

pub const MODULE: &str = "msxml3.dll";
pub const IMPORTS: &str =
    "$(XSLT_PE_LIBS) $(XML2_PE_LIBS) uuid urlmon shlwapi oleaut32 ole32 user32 advapi32";
pub const SPEC_EXPORT_DECLARATIONS: usize = 11;
pub const SPEC_STUB_DECLARATIONS: usize = 7;
pub const SOURCE_FILES: usize = 40;
pub const PRODUCT_VERSION: (u16, u16, u16, u16) = (8, 110, 7601, 24402);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pinned_build_and_spec_contract() {
        assert_eq!(MODULE, "msxml3.dll");
        assert_eq!(
            IMPORTS,
            "$(XSLT_PE_LIBS) $(XML2_PE_LIBS) uuid urlmon shlwapi oleaut32 ole32 user32 advapi32"
        );
        assert_eq!(SPEC_EXPORT_DECLARATIONS, 11);
        assert_eq!(SPEC_STUB_DECLARATIONS, 7);
        assert_eq!(SOURCE_FILES, 40);
        assert_eq!(PRODUCT_VERSION, (8, 110, 7601, 24402));
    }
}
