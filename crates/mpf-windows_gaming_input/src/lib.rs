//! Portable behavior of Wine `dlls/windows.gaming.input`.
//!
//! # Ported
//! Provider path/type classification, HID reading conversion, gamepad readings and vibration,
//! force-feedback effect parameters and axis remapping, activation names, vectors, and the
//! synchronous rules of async operations. HRESULTs and reference quirks are retained.
//!
//! # Skipped
//! COM vtables/refcounts, DirectInput/HID and OS I/O, device enumeration, notification windows,
//! threadpool callbacks, locks, event invocation, and memory-allocation failures.
//!
//! # Divergences
//! Invalid pointers and out-of-range C array indices are represented by safe arguments/errors;
//! Rust float-to-integer casts saturate where C conversions are undefined. Callers supply
//! device state/status instead of performing I/O. Async completion is explicitly driven.

pub const MODULE: &str = "windows.gaming.input.dll";
pub const IMPORTS: &str = "combase uuid user32 dinput8 setupapi hid";
pub const EXPORT_DECLARATIONS: usize = 3;
pub const STUB_DECLARATIONS: usize = 0;
pub const BUILD_INPUTS: usize = 17;

pub type HResult = u32;
pub const S_OK: HResult = 0;
pub const S_FALSE: HResult = 1;
pub const E_FAIL: HResult = 0x8000_4005;
pub const E_NOTIMPL: HResult = 0x8000_4001;
pub const E_INVALIDARG: HResult = 0x8007_0057;
pub const E_BOUNDS: HResult = 0x8000_000b;
pub const E_UNEXPECTED: HResult = 0x8000_ffff;
pub const E_ILLEGAL_METHOD_CALL: HResult = 0x8000_000e;
pub const E_ILLEGAL_STATE_CHANGE: HResult = 0x8000_000d;
pub const E_ILLEGAL_DELEGATE_ASSIGNMENT: HResult = 0x8000_0018;
pub const CLASS_E_CLASSNOTAVAILABLE: HResult = 0x8004_0111;

pub mod async_op;
pub mod force_feedback;
pub mod gamepad;
pub mod provider;
pub mod vector;

/// `main.c` DllGetActivationFactory; all other names return CLASS_E_CLASSNOTAVAILABLE.
pub fn activation_factory(name: &str) -> HResult {
    match name {
        "Windows.Gaming.Input.RawGameController"
        | "Windows.Gaming.Input.Gamepad"
        | "Windows.Gaming.Input.RacingWheel"
        | "Windows.Gaming.Input.Custom.GameControllerFactoryManager"
        | "Windows.Gaming.Input.ForceFeedback.ConstantForceEffect"
        | "Windows.Gaming.Input.ForceFeedback.RampForceEffect"
        | "Windows.Gaming.Input.ForceFeedback.PeriodicForceEffect"
        | "Windows.Gaming.Input.ForceFeedback.ConditionForceEffect" => S_OK,
        _ => CLASS_E_CLASSNOTAVAILABLE,
    }
}

/// `main.c` DllGetClassObject does not supply class factories.
pub const fn class_object() -> HResult {
    CLASS_E_CLASSNOTAVAILABLE
}

#[cfg(test)]
mod edge_checks;
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reference_contract() {
        assert_eq!(MODULE, "windows.gaming.input.dll");
        assert_eq!(IMPORTS, "combase uuid user32 dinput8 setupapi hid");
        assert_eq!(
            (EXPORT_DECLARATIONS, STUB_DECLARATIONS, BUILD_INPUTS),
            (3, 0, 17)
        );
    }
}
