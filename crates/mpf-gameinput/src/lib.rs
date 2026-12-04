//! Port of the implemented exports in Wine 11.22's `dlls/gameinput` component.
//!
//! Ported:
//! - `GameInputCreate` as [`game_input_create`]: returns `E_NOTIMPL` and never
//!   writes the out-slot.
//! - `DllGetClassObject` as [`dll_get_class_object`]: returns
//!   `CLASS_E_CLASSNOTAVAILABLE` and never writes the out-slot. The C body only
//!   uses `clsid` and `riid` for its `FIXME` log, so the port omits those arguments.
//! - The spec-generated private `DllCanUnloadNow` export as
//!   [`dll_can_unload_now`], which returns `S_FALSE` in the Wine 11.22 build.
//! - The corresponding HRESULT values: [`E_NOTIMPL`],
//!   [`CLASS_E_CLASSNOTAVAILABLE`], and [`S_FALSE`].
//!
//! Skipped:
//! - Wine's `FIXME`/debug-channel output and `debugstr_guid` formatting.
//! - The `IGameInput` COM object and input/device behavior declared by the IDL;
//!   `GameInputCreate` always fails, and `gameinput.c` implements no such object.

/// `E_NOTIMPL`, from `winerror.h`.
pub const E_NOTIMPL: i32 = 0x8000_4001u32 as i32;
/// `CLASS_E_CLASSNOTAVAILABLE`, from `winerror.h`.
pub const CLASS_E_CLASSNOTAVAILABLE: i32 = 0x8004_0111u32 as i32;
/// `S_FALSE`, the spec-generated `DllCanUnloadNow` result in Wine 11.22.
pub const S_FALSE: i32 = 1;

/// `GameInputCreate`: returns `E_NOTIMPL` and leaves `out` unchanged, whether or not it is null.
pub fn game_input_create<T>(_out: Option<&mut T>) -> i32 {
    E_NOTIMPL
}

/// `DllGetClassObject`: returns `CLASS_E_CLASSNOTAVAILABLE` and leaves `out` unchanged.
pub fn dll_get_class_object<T>(_out: Option<&mut T>) -> i32 {
    CLASS_E_CLASSNOTAVAILABLE
}

/// Spec-generated private `DllCanUnloadNow`: returns `S_FALSE`.
pub fn dll_can_unload_now() -> i32 {
    S_FALSE
}

#[cfg(test)]
mod oracle_checks;

#[cfg(test)]
mod edge_checks;
