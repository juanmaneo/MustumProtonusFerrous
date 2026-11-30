//! Source-grounded subset of Wine's `dlls/krnl386.exe16` (16-bit kernel exports).
//!
//! Sources: `kernel.c` (`GetVersion16`, `GetWinFlags16`), `task.c` (`GetCurrentPDB16`),
//! `local.c` (`LocalNotify16`), `task.c`/`local.c` cached-state helpers, and the `GetWinFlags`
//! constants in `include/wine/winbase16.h`. The `VER_PLATFORM_*` values come from `include/winnt.h`.
//!
//! Ported:
//! - `GetVersion16` version mapping ([`version_16`]): Win16 version from the NT-style
//!   major/minor pair (clamped to 3.95 above major 3), and DOS version selected by platform id
//!   (Win32s, Win9x, NT). Unknown platform ids yield a zero DOS version, as in the C code's
//!   never-assigned static. Literal `MAKELONG(minor, major)` comparison is kept as written in
//!   `kernel.c`, so the Win32s arms match only when `major == 0`.
//! - `GetWinFlags16` flag computation ([`win_flags`]): CPU class from `wProcessorLevel` (clamped
//!   to 4), fixed `WF_ENHANCED | WF_PMODE | WF_80x87 | WF_PAGING`, `WF_HASCPUID` for level >= 4,
//!   and `WF_WIN32WOW` on NT.
//! - `GetCurrentPDB16` result shape ([`current_pdb`]): the PDB handle in the high word, or 0 when
//!   there is no current task.
//! - `GetInstanceData16` length clamp ([`instance_data_len`]): zero for a missing instance or a
//!   non-positive length, and clamping at the 64 KiB segment end. Negative lengths return 0 here;
//!   the C code forwards them to `memcpy`, which is undefined behavior.
//! - `LocalNotify16` slot exchange ([`exchange_notify`]): return the previous notify callback and
//!   install the new one, or return 0 when the local heap is absent.
//!
//! Skipped:
//! - `GetVersion16`'s `RtlGetVersion` call and its per-process static cache: host queries and
//!   caching are not deterministic logic; callers supply the platform values directly.
//! - `GetWinFlags16`'s `GetSystemInfo`/`GetVersionExA` queries: callers supply the values.
//! - `SetErrorMode16`: depends on task control blocks and the Win32 `SetErrorMode` host call.
//! - `GetInstanceData16`'s memory copy and `GlobalLock16` handle resolution.
//! - `LocalNotify16`'s `LOCAL_GetHeap` lookup, tracing, and the unimplemented notify dispatch.
//! - All other exports, including stubs and the `.spec` entries they map to.

/// `VER_PLATFORM_WIN32s` from `include/winnt.h`.
pub const VER_PLATFORM_WIN32S: u32 = 0;
/// `VER_PLATFORM_WIN32_WINDOWS` from `include/winnt.h`.
pub const VER_PLATFORM_WIN32_WINDOWS: u32 = 1;
/// `VER_PLATFORM_WIN32_NT` from `include/winnt.h`.
pub const VER_PLATFORM_WIN32_NT: u32 = 2;

/// `WF_CPU286` from `include/wine/winbase16.h`.
pub const WF_CPU286: u32 = 0x0002;
/// `WF_CPU386` from `include/wine/winbase16.h`.
pub const WF_CPU386: u32 = 0x0004;
/// `WF_CPU486` from `include/wine/winbase16.h`.
pub const WF_CPU486: u32 = 0x0008;
/// `WF_ENHANCED` from `include/wine/winbase16.h`.
pub const WF_ENHANCED: u32 = 0x0020;
/// `WF_CPU086` from `include/wine/winbase16.h`.
pub const WF_CPU086: u32 = 0x0040;
/// `WF_CPU186` from `include/wine/winbase16.h`.
pub const WF_CPU186: u32 = 0x0080;
/// `WF_PMODE` from `include/wine/winbase16.h`.
pub const WF_PMODE: u32 = 0x0001;
/// `WF_80x87` from `include/wine/winbase16.h`.
pub const WF_80X87: u32 = 0x0400;
/// `WF_PAGING` from `include/wine/winbase16.h`.
pub const WF_PAGING: u32 = 0x0800;
/// `WF_HASCPUID` from `include/wine/winbase16.h`.
pub const WF_HASCPUID: u32 = 0x2000;
/// `WF_WIN32WOW` from `include/wine/winbase16.h` (undocumented).
pub const WF_WIN32WOW: u32 = 0x4000;

/// Segment-end limit used by `GetInstanceData16`'s clamp.
const SEGMENT_LIMIT: i32 = 0x10000;

/// Model `GetVersion16`: `MAKELONG(winver, dosver)` for a given platform and version pair.
pub fn version_16(platform_id: u32, major: u32, minor: u32) -> u32 {
    let winver = if major <= 3 {
        make_word(major, minor)
    } else {
        make_word(3, 95)
    };
    let dosver = match platform_id {
        VER_PLATFORM_WIN32S => match minor | (major << 16) {
            0x0200 => 0x0303,
            0x0300 => 0x0500,
            _ => 0x0616,
        },
        VER_PLATFORM_WIN32_WINDOWS => {
            if minor >= 90 {
                0x0800
            } else {
                0x0700
            }
        }
        VER_PLATFORM_WIN32_NT => 0x0500,
        _ => 0,
    };
    (dosver << 16) | winver
}

/// Model `GetWinFlags16` for the processor level and platform id reported by the host.
pub fn win_flags(processor_level: u16, platform_id: u32) -> u32 {
    const CPU_FLAGS: [u32; 5] = [WF_CPU086, WF_CPU186, WF_CPU286, WF_CPU386, WF_CPU486];

    let mut result = CPU_FLAGS[usize::from(processor_level.min(4))]
        | WF_ENHANCED
        | WF_PMODE
        | WF_80X87
        | WF_PAGING;
    if processor_level >= 4 {
        result |= WF_HASCPUID;
    }
    if platform_id == VER_PLATFORM_WIN32_NT {
        result |= WF_WIN32WOW;
    }
    result
}

/// Model `GetCurrentPDB16`: the PDB handle in the high word, or 0 without a current task.
pub fn current_pdb(task_pdb: Option<u16>) -> u32 {
    match task_pdb {
        Some(pdb) => u32::from(pdb) << 16,
        None => 0,
    }
}

/// Model the length returned by `GetInstanceData16` for an instance and copy request.
///
/// `instance_present` is whether `GlobalLock16(instance)` returned a pointer.
pub fn instance_data_len(instance_present: bool, buffer: u16, len: i16) -> i16 {
    if !instance_present || len <= 0 {
        return 0;
    }
    let requested = i32::from(len);
    let end = i32::from(buffer) + requested;
    if end >= SEGMENT_LIMIT {
        (SEGMENT_LIMIT - i32::from(buffer)) as i16
    } else {
        len
    }
}

/// Model `LocalNotify16`: install `func` and return the previous callback.
///
/// `heap_notify` is `None` when the local heap lookup fails, in which case the C code returns 0
/// without changing any state.
pub fn exchange_notify(heap_notify: Option<&mut u32>, func: u32) -> u32 {
    match heap_notify {
        Some(slot) => std::mem::replace(slot, func),
        None => 0,
    }
}

fn make_word(low: u32, high: u32) -> u32 {
    (low & 0xff) | ((high & 0xff) << 8)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn version_uses_major_minor_below_four_and_clamps_above() {
        assert_eq!(version_16(VER_PLATFORM_WIN32_NT, 3, 10) & 0xffff, 0x0a03);
        assert_eq!(version_16(VER_PLATFORM_WIN32_NT, 4, 0) & 0xffff, 0x5f03);
    }

    #[test]
    fn version_win32s_maps_each_arm() {
        assert_eq!(version_16(VER_PLATFORM_WIN32S, 0, 0x200) >> 16, 0x0303);
        assert_eq!(version_16(VER_PLATFORM_WIN32S, 0, 0x300) >> 16, 0x0500);
        assert_eq!(version_16(VER_PLATFORM_WIN32S, 1, 0) >> 16, 0x0616);
    }

    #[test]
    fn version_windows_splits_at_minor_90() {
        assert_eq!(version_16(VER_PLATFORM_WIN32_WINDOWS, 4, 89) >> 16, 0x0700);
        assert_eq!(version_16(VER_PLATFORM_WIN32_WINDOWS, 4, 90) >> 16, 0x0800);
    }

    #[test]
    fn version_nt_is_dos_five() {
        assert_eq!(version_16(VER_PLATFORM_WIN32_NT, 5, 1) >> 16, 0x0500);
    }

    #[test]
    fn version_unknown_platform_has_zero_dos_version() {
        assert_eq!(version_16(9, 3, 1), 0x0103);
    }

    #[test]
    fn win_flags_follow_processor_level_table() {
        let base = WF_ENHANCED | WF_PMODE | WF_80X87 | WF_PAGING;

        assert_eq!(win_flags(0, VER_PLATFORM_WIN32_WINDOWS), WF_CPU086 | base);
        assert_eq!(win_flags(1, VER_PLATFORM_WIN32_WINDOWS), WF_CPU186 | base);
        assert_eq!(win_flags(2, VER_PLATFORM_WIN32_WINDOWS), WF_CPU286 | base);
        assert_eq!(win_flags(3, VER_PLATFORM_WIN32_WINDOWS), WF_CPU386 | base);
    }

    #[test]
    fn win_flags_clamp_levels_above_four_and_add_cpuid() {
        let base = WF_CPU486 | WF_ENHANCED | WF_PMODE | WF_80X87 | WF_PAGING | WF_HASCPUID;

        assert_eq!(win_flags(4, VER_PLATFORM_WIN32_WINDOWS), base);
        assert_eq!(win_flags(6, VER_PLATFORM_WIN32_WINDOWS), base);
    }

    #[test]
    fn win_flags_add_wow_only_on_nt() {
        assert_eq!(
            win_flags(3, VER_PLATFORM_WIN32_NT),
            win_flags(3, VER_PLATFORM_WIN32_WINDOWS) | WF_WIN32WOW
        );
    }

    #[test]
    fn current_pdb_places_handle_in_high_word() {
        assert_eq!(current_pdb(Some(0x1234)), 0x1234_0000);
        assert_eq!(current_pdb(None), 0);
    }

    #[test]
    fn instance_data_len_returns_zero_without_instance_or_positive_len() {
        assert_eq!(instance_data_len(false, 0x10, 4), 0);
        assert_eq!(instance_data_len(true, 0x10, 0), 0);
        assert_eq!(instance_data_len(true, 0x10, -1), 0);
    }

    #[test]
    fn instance_data_len_passes_in_range_requests_through() {
        assert_eq!(instance_data_len(true, 0x10, 0x20), 0x20);
        assert_eq!(instance_data_len(true, 0xfff0, 0xf), 0xf);
    }

    #[test]
    fn instance_data_len_clamps_at_segment_end() {
        assert_eq!(instance_data_len(true, 0xfff0, 0x20), 0x10);
        assert_eq!(instance_data_len(true, 0xfff0, 0x10), 0x10);
        assert_eq!(instance_data_len(true, 0xffff, 0x7fff), 1);
    }

    #[test]
    fn exchange_notify_returns_previous_and_installs_new() {
        let mut slot = 0x1111_2222;

        assert_eq!(exchange_notify(Some(&mut slot), 0x3333_4444), 0x1111_2222);
        assert_eq!(slot, 0x3333_4444);
    }

    #[test]
    fn exchange_notify_without_heap_returns_zero() {
        assert_eq!(exchange_notify(None, 0x3333_4444), 0);
    }
}
