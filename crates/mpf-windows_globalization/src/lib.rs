//! Port of the deterministic logic in Wine's `dlls/windows.globalization` (`main.c` and
//! `geographic_region.c`), checked against `dlls/windows.globalization/tests/globalization.c`.
//!
//! Ported:
//! - `DllGetActivationFactory`, `DllGetClassObject` and `DllCanUnloadNow` (the winecrt0 default):
//!   [`dll_get_activation_factory`], [`dll_get_class_object`], [`dll_can_unload_now`].
//! - The four activation factories, their `QueryInterface` sets and `ActivateInstance`:
//!   [`ActivationFactory`].
//! - `IGlobalizationPreferencesStatics`: [`GlobalizationPreferencesStatics`].
//! - `IApplicationLanguagesStatics`: [`ApplicationLanguagesStatics`].
//! - `ILanguageFactory`, `ILanguage` and `ILanguage2`: [`LanguageFactory`], [`Language`].
//! - `IGeographicRegionFactory` and `IGeographicRegion`: [`GeographicRegionFactory`],
//!   [`GeographicRegion`].
//! - `hstring_vector` (`IVectorView<HSTRING>`, `IIterable<HSTRING>`) and `iterator_hstring`
//!   (`IIterator<HSTRING>`): [`HStringVector`], [`HStringIterator`].
//! - The `E_NOTIMPL` stubs, including the `IInspectable` methods: [`Inspectable`].
//! - The fixed `WCHAR` buffers (`LOCALE_NAME_MAX_LENGTH`, `country[16]`) around the kernel32
//!   locale calls, which make the calls fail when the result does not fit.
//!
//! Skipped:
//! - COM plumbing: vtables, interface pointers and identity, `AddRef`/`Release` reference
//!   counts, and `DEFINE_IINSPECTABLE` forwarding (it is modeled as the forwarded behavior).
//! - The OS locale state. `GetUserDefaultLocaleName`, `GetUserDefaultGeoName` and
//!   `GetLocaleInfoEx` are read through the injected [`LocaleSource`]; [`LocaleTable`] is a
//!   small in-memory stand-in for `locale.nls` and the registry, which uses kernelbase's
//!   `compare_locale_names` matching.
//! - Tracing.
//!
//! Reference quirks that are kept:
//! - The class id and the language tag are compared and looked up only up to their first NUL,
//!   as `wcscmp` and `GetLocaleInfoEx` read the `WindowsGetStringRawBuffer` pointer.
//! - `GetMany` clears every output slot first, even the ones it does not fill, and the
//!   iterator's `GetMany` does not advance it. `MoveNext` past the end stays at the end.
//! - `IndexOf` gives index 0 when the element is not found.
//! - `LayoutDirection` is the raw `LOCALE_IREADINGLAYOUT` number, not a checked enum.
//! - `get_Calendars`, `get_Clocks` and `get_Currencies` succeed with an empty list (the Wine
//!   tests mark the non-empty expectation `todo_wine`).
//! - `CreateGeographicRegion` is `E_NOTIMPL` (`todo_wine` in the tests), and a
//!   `GeographicRegion` always reports the user locale's country.
//!
//! Divergences from C:
//! - Strings are `&str`/`String` rather than UTF-16 `HSTRING`s; buffer sizes are still
//!   measured in UTF-16 units. A NULL `HSTRING` is the empty string.
//! - Out-of-memory paths and NULL out-pointer behavior are not reproduced.
//! - Interfaces are named by [`Iid`] rather than by GUID.

pub mod geographic_region;
pub mod language;
pub mod locale;
pub mod statics;
pub mod vector;

pub use geographic_region::{GeographicRegion, GeographicRegionFactory};
pub use language::{Language, LanguageFactory, LanguageLayoutDirection};
pub use locale::{LocaleEntry, LocaleSource, LocaleTable};
pub use statics::{ApplicationLanguagesStatics, DayOfWeek, GlobalizationPreferencesStatics};
pub use vector::{HStringIterator, HStringVector};

pub const MODULE: &str = "windows.globalization.dll";
pub const IMPORTS: &str = "combase uuid";
pub const EXPORT_DECLARATIONS: usize = 3;
pub const STUB_DECLARATIONS: usize = 0;
pub const BUILD_INPUTS: usize = 3;

/// `HRESULT`.
pub type HRESULT = i32;

pub const S_OK: HRESULT = 0;
pub const S_FALSE: HRESULT = 1;
pub const E_BOUNDS: HRESULT = 0x8000_000Bu32 as i32;
pub const E_NOTIMPL: HRESULT = 0x8000_4001u32 as i32;
pub const E_NOINTERFACE: HRESULT = 0x8000_4002u32 as i32;
pub const E_FAIL: HRESULT = 0x8000_4005u32 as i32;
pub const CLASS_E_CLASSNOTAVAILABLE: HRESULT = 0x8004_0111u32 as i32;
pub const E_INVALIDARG: HRESULT = 0x8007_0057u32 as i32;

/// `RuntimeClass_Windows_System_UserProfile_GlobalizationPreferences`.
pub const RUNTIME_CLASS_GLOBALIZATION_PREFERENCES: &str =
    "Windows.System.UserProfile.GlobalizationPreferences";
/// `RuntimeClass_Windows_Globalization_Language`.
pub const RUNTIME_CLASS_LANGUAGE: &str = "Windows.Globalization.Language";
/// `RuntimeClass_Windows_Globalization_GeographicRegion`.
pub const RUNTIME_CLASS_GEOGRAPHIC_REGION: &str = "Windows.Globalization.GeographicRegion";
/// `RuntimeClass_Windows_Globalization_ApplicationLanguages`.
pub const RUNTIME_CLASS_APPLICATION_LANGUAGES: &str = "Windows.Globalization.ApplicationLanguages";

/// The interfaces that the module's objects are queried for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Iid {
    Unknown,
    Inspectable,
    AgileObject,
    ActivationFactory,
    GlobalizationPreferencesStatics,
    ApplicationLanguagesStatics,
    LanguageFactory,
    Language,
    Language2,
    GeographicRegionFactory,
    GeographicRegion,
    VectorViewHString,
    IterableHString,
    IteratorHString,
}

/// The `IInspectable` surface shared by every object of the module.
pub trait Inspectable {
    /// `QueryInterface`: `S_OK` for a supported interface, otherwise `E_NOINTERFACE`.
    fn query_interface(&self, iid: Iid) -> HRESULT;

    /// `GetIids`: a stub on every object.
    fn get_iids(&self) -> HRESULT {
        E_NOTIMPL
    }

    /// `GetRuntimeClassName`: a stub on every object.
    fn get_runtime_class_name(&self) -> HRESULT {
        E_NOTIMPL
    }

    /// `GetTrustLevel`: a stub on every object.
    fn get_trust_level(&self) -> HRESULT {
        E_NOTIMPL
    }
}

/// Every `QueryInterface` of the module accepts `IUnknown`, `IInspectable` and `IAgileObject`
/// plus the object's own interfaces.
pub(crate) fn query_interface(iid: Iid, own: &[Iid]) -> HRESULT {
    if matches!(iid, Iid::Unknown | Iid::Inspectable | Iid::AgileObject) || own.contains(&iid) {
        S_OK
    } else {
        E_NOINTERFACE
    }
}

/// The activation factories that `DllGetActivationFactory` hands out.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ActivationFactory {
    /// `userprofile_preferences`; statics: [`GlobalizationPreferencesStatics`].
    GlobalizationPreferences,
    /// `language_factory`; statics: [`LanguageFactory`].
    Language,
    /// `geographic_region_factory`; statics: [`GeographicRegionFactory`].
    GeographicRegion,
    /// `application_languages`; statics: [`ApplicationLanguagesStatics`].
    ApplicationLanguages,
}

impl ActivationFactory {
    /// The runtime class name that selects this factory.
    pub fn runtime_class_name(self) -> &'static str {
        match self {
            Self::GlobalizationPreferences => RUNTIME_CLASS_GLOBALIZATION_PREFERENCES,
            Self::Language => RUNTIME_CLASS_LANGUAGE,
            Self::GeographicRegion => RUNTIME_CLASS_GEOGRAPHIC_REGION,
            Self::ApplicationLanguages => RUNTIME_CLASS_APPLICATION_LANGUAGES,
        }
    }

    /// The statics interface that the factory also exposes.
    pub fn statics_iid(self) -> Iid {
        match self {
            Self::GlobalizationPreferences => Iid::GlobalizationPreferencesStatics,
            Self::Language => Iid::LanguageFactory,
            Self::GeographicRegion => Iid::GeographicRegionFactory,
            Self::ApplicationLanguages => Iid::ApplicationLanguagesStatics,
        }
    }

    /// `ActivateInstance`: only `GeographicRegion` creates an object; the other factories are
    /// `E_NOTIMPL` stubs.
    pub fn activate_instance(self) -> Result<GeographicRegion, HRESULT> {
        match self {
            Self::GeographicRegion => Ok(GeographicRegion),
            _ => Err(E_NOTIMPL),
        }
    }
}

impl Inspectable for ActivationFactory {
    fn query_interface(&self, iid: Iid) -> HRESULT {
        query_interface(iid, &[Iid::ActivationFactory, self.statics_iid()])
    }
}

/// `DllGetActivationFactory`: selects the factory by the class id up to its first NUL, or
/// `CLASS_E_CLASSNOTAVAILABLE`.
pub fn dll_get_activation_factory(class_id: &str) -> Result<ActivationFactory, HRESULT> {
    let name = locale::until_nul(class_id);
    [
        ActivationFactory::GlobalizationPreferences,
        ActivationFactory::Language,
        ActivationFactory::GeographicRegion,
        ActivationFactory::ApplicationLanguages,
    ]
    .into_iter()
    .find(|factory| factory.runtime_class_name() == name)
    .ok_or(CLASS_E_CLASSNOTAVAILABLE)
}

/// `DllGetClassObject`: a stub for every class.
pub fn dll_get_class_object() -> HRESULT {
    CLASS_E_CLASSNOTAVAILABLE
}

/// `DllCanUnloadNow`: the winecrt0 default (`libs/winecrt0/dll_canunload.c`).
pub fn dll_can_unload_now() -> HRESULT {
    S_FALSE
}

#[cfg(test)]
mod edge_checks;

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reference_contract() {
        assert_eq!(MODULE, "windows.globalization.dll");
        assert_eq!(IMPORTS, "combase uuid");
        assert_eq!(
            (EXPORT_DECLARATIONS, STUB_DECLARATIONS, BUILD_INPUTS),
            (3, 0, 3)
        );
    }
}
