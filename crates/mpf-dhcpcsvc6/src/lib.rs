//! Portable export/exception-record model of Wine 11.22 `dlls/dhcpcsvc6/dhcpcsvc6.spec`,
//! pinned at `9f8c4ae4d35c7ff4153267aba9618c026f5f5583`.
//!
//! The module has no own C source: shared `libs/winecrt0/{dll_main.c,stub.c}` supplies
//! its default entry and raising stubs. This model returns records, not native ABI/SEH proof.
//! See the [native runtime port](../../mpf-dhcpcsvc6-runtime/PORTING.md) for that implementation,
//! source prefer-native policy, build commands and the distinction between baseline and paired proof.
//!
//! Ported:
//! - `dhcpcsvc6.spec` export table: [`EXPORTS`], [`export_stub`]
//! - The 22 `@ stub` exports, one helper each, named by snake_casing the C name, for example
//!   [`dhcpv6_c_api_initialize`] for `Dhcpv6CApiInitialize`
//! - The `libs/winecrt0/stub.c` `__wine_spec_unimplemented_stub` payload: [`wine_spec_unimplemented_stub`],
//!   [`StubException`], with `EXCEPTION_WINE_STUB` and `EXCEPTION_NONCONTINUABLE` from
//!   `include/winternl.h` and `include/winnt.h`
//!
//! Skipped by this portable model, not by the native runtime:
//! - Native ABI/SEH and the imported `RaiseException` retry loop in `libs/winecrt0/stub.c`,
//!   which raises `0x80000100` noncontinuably with two string pointers, without a `FIXME` logger.
//!   The model returns a record instead and does not model `ExceptionAddress` or the default entry.
//! - Ordinal function names. Every export in the spec has a name, so the port takes names only.
//! - `EXTRADLLFLAGS = -Wb,--prefer-native` in `dlls/dhcpcsvc6/Makefile.in`, which is a build flag.

mod exports;
mod stub;

pub use exports::{export_stub, EXPORTS};
pub use stub::{
    dhcpv6_acquire_parameters, dhcpv6_c_api_cleanup, dhcpv6_c_api_initialize,
    dhcpv6_cancel_operation, dhcpv6_enable_dhcp, dhcpv6_enable_tracing, dhcpv6_free_lease_info,
    dhcpv6_free_lease_info_array, dhcpv6_get_trace_array, dhcpv6_get_user_classes,
    dhcpv6_is_enabled, dhcpv6_query_lease_info, dhcpv6_query_lease_info_array,
    dhcpv6_release_parameters, dhcpv6_release_prefix, dhcpv6_release_prefix_ex,
    dhcpv6_renew_prefix, dhcpv6_renew_prefix_ex, dhcpv6_request_params, dhcpv6_request_prefix,
    dhcpv6_request_prefix_ex, dhcpv6_set_user_class, wine_spec_unimplemented_stub, StubException,
    EXCEPTION_NONCONTINUABLE, EXCEPTION_WINE_STUB,
};

#[cfg(test)]
mod oracle_checks;

#[cfg(test)]
mod edge_checks;
