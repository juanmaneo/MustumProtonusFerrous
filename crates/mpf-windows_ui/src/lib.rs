//! Port of the portable logic in Wine's `dlls/windows.ui`: the WinRT runtime classes
//! `Windows.UI.ViewManagement.{AccessibilitySettings, UISettings, UIViewSettings, InputPane}` and
//! `Windows.UI.Core.CoreWindow`.
//!
//! Ported:
//! - `main.c`: `DllGetActivationFactory` class-name dispatch ([`dll_get_activation_factory`]) and
//!   the `DllGetClassObject` stub ([`dll_get_class_object`]).
//! - Every factory's `QueryInterface` IID dispatch and `ActivateInstance`, plus the statics and
//!   interop entry points (`GetForWindow`, `GetForCurrentView`, `GetForUIContext`,
//!   `GetForCurrentThread`): [`RuntimeClass`], [`uiviewsettings::UiViewSettingsStatics`],
//!   [`inputpane::InputPaneStatics`], [`corewindow::CoreWindowStatic`].
//! - `uisettings.c`: every `IUISettings`..`IUISettings5` method, including `UIElementColor`
//!   (UI element to system color index, `colorref_to_winui_color`), `GetColorValue` (app theme
//!   from `AppsUseLightTheme`, accent palette lookup and default palette initialization,
//!   `dword_to_color`), `AnimationsEnabled`, the fixed-value stubs (`TextScaleFactor` = 1.0,
//!   `AdvancedEffectsEnabled` = TRUE, `AutoHideScrollBars` = FALSE), the `0xdeadbeef` event cookie
//!   and the `E_NOTIMPL` stubs: [`uisettings::UiSettings`].
//! - `accessibilitysettings.c`: `HighContrast` and the stubs: [`accessibility::AccessibilitySettings`].
//! - `uiviewsettings.c`, `inputpane.c`, `corewindow.c`: the instance `QueryInterface` tables and the
//!   stub return values.
//! - `weakref.c`: the strong/weak count state machine, `IWeakReference::QueryInterface` and
//!   `Resolve`: [`weakref::WeakReference`].
//! - The `GetIids`/`GetRuntimeClassName`/`GetTrustLevel` stubs, shared by every object: [`Inspectable`].
//!
//! Skipped:
//! - COM vtables, the `DEFINE_IINSPECTABLE` forwarders and the reference counts of the statics
//!   and of the non-weak-referenceable instances.
//! - OS I/O. `GetSysColor`, `SystemParametersInfoW` and the two registry keys that `uisettings.c`
//!   reads and writes are replaced by an explicit snapshot, [`uisettings::SystemSettings`]. Its
//!   `Default` is Wine's built-in state (`dlls/win32u/sysparams.c` colors and user preferences, no
//!   `Personalize` key, no `AccentPalette` value).
//! - `DllCanUnloadNow`, `DllRegisterServer`, `DllUnregisterServer` (provided by winecrt0) and the
//!   `CreateControlInput`/`CreateControlInputEx` spec stubs.
//! - `calloc` failures (`E_OUTOFMEMORY` from `ActivateInstance` / `weak_reference_create`).
//!
//! Reference quirks that are kept:
//! - `DllGetActivationFactory` compares with `wcscmp`, so a class name is cut at its first NUL and
//!   the comparison is case-sensitive.
//! - The `UISettings` factory hands out the `IUISettings5` pointer as the new instance
//!   ([`uisettings::INSTANCE_INTERFACE`]).
//! - `UIElementColor` returns `S_OK` with an all-zero color (alpha 0 too) for unmapped elements.
//! - `GetColorValue` treats any nonzero `AppsUseLightTheme` as light, and overwrites a malformed
//!   `AccentPalette` with the default palette.
//! - `remove_TextScaleFactorChanged` returns `E_NOTIMPL` while the other `remove_*` stubs of
//!   `UISettings` return `S_OK`.
//! - `InputPane2::TryHide` returns `S_OK` without writing its out value.
//! - `GetForWindow` ignores its `riid` and always yields the class's default interface.
//!
//! Divergences from C:
//! - NULL out pointers cannot be expressed; the reference crashes on them (see the `if (0)` blocks in
//!   `tests/uisettings.c` and `tests/corewindow.c`).
//! - IIDs are symbolic ([`Iid`]); `dlls/windows.ui` does not contain the GUID bytes.
//! - An `AccentPalette` `REG_BINARY` value shorter than 28 bytes makes the reference read
//!   uninitialized stack memory. The port reads the missing bytes as zero.

pub mod accessibility;
pub mod activation;
pub mod corewindow;
pub mod inputpane;
pub mod uisettings;
pub mod uiviewsettings;
pub mod weakref;

pub use activation::{dll_get_activation_factory, dll_get_class_object, Instance, RuntimeClass};

pub const MODULE: &str = "windows.ui.dll";
pub const IMPORTS: &str = "combase advapi32 user32";
pub const EXPORT_DECLARATIONS: usize = 7;
pub const STUB_DECLARATIONS: usize = 2;
pub const BUILD_INPUTS: usize = 8;

/// `HRESULT`, as its 32-bit pattern.
pub type Hresult = u32;

pub const S_OK: Hresult = 0;
pub const E_NOTIMPL: Hresult = 0x8000_4001;
pub const E_NOINTERFACE: Hresult = 0x8000_4002;
pub const E_FAIL: Hresult = 0x8000_4005;
pub const CLASS_E_CLASSNOTAVAILABLE: Hresult = 0x8004_0111;

/// An interface identifier compared by one of the `QueryInterface` implementations.
/// [`Iid::Other`] stands for any IID the DLL does not know.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Iid {
    IUnknown,
    IInspectable,
    IAgileObject,
    IActivationFactory,
    IWeakReference,
    IWeakReferenceSource,
    IAccessibilitySettings,
    IUISettings,
    IUISettings2,
    IUISettings3,
    IUISettings4,
    IUISettings5,
    IUIViewSettings,
    IUIViewSettingsInterop,
    IUIViewSettingsStatics,
    IInputPane,
    IInputPane2,
    IInputPaneInterop,
    IInputPaneStatics,
    IInputPaneStatics2,
    ICoreWindowStatic,
    Other,
}

/// `EventRegistrationToken`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EventRegistrationToken {
    pub value: i64,
}

/// `dummy_cookie` in `uisettings.c`, returned by every `add_*` stub that succeeds.
pub const DUMMY_COOKIE: EventRegistrationToken = EventRegistrationToken { value: 0xdead_beef };

/// The `IInspectable` methods. Every object in the DLL implements them as `E_NOTIMPL` FIXME
/// stubs.
pub trait Inspectable {
    fn get_iids(&self) -> Hresult {
        E_NOTIMPL
    }

    fn get_runtime_class_name(&self) -> Hresult {
        E_NOTIMPL
    }

    fn get_trust_level(&self) -> Hresult {
        E_NOTIMPL
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reference_contract() {
        assert_eq!(MODULE, "windows.ui.dll");
        assert_eq!(IMPORTS, "combase advapi32 user32");
        assert_eq!(
            (EXPORT_DECLARATIONS, STUB_DECLARATIONS, BUILD_INPUTS),
            (7, 2, 8)
        );
    }
}

#[cfg(test)]
mod edge_checks;
