//! Safe models of pure security helpers from Wine `dlls/ntdll/sec.c`.

/// Returns whether `granted` contains every bit requested by `desired`, as
/// `RtlAreAllAccessesGranted` does.
#[must_use]
pub const fn rtl_are_all_accesses_granted(granted: u32, desired: u32) -> bool {
    (granted & desired) == desired
}

/// Returns whether `granted` contains any bit requested by `desired`, as
/// `RtlAreAnyAccessesGranted` does.
#[must_use]
pub const fn rtl_are_any_accesses_granted(granted: u32, desired: u32) -> bool {
    (granted & desired) != 0
}
