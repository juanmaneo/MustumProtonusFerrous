//! The static classes of `main.c`: `GlobalizationPreferences` (`IGlobalizationPreferencesStatics`)
//! and `ApplicationLanguages` (`IApplicationLanguagesStatics`).

use crate::locale::{fit_buffer, LocaleSource, GEO_NAME_BUFFER_LEN, LOCALE_NAME_MAX_LENGTH};
use crate::vector::HStringVector;
use crate::{ActivationFactory, Iid, Inspectable, E_FAIL, E_NOTIMPL, HRESULT};

/// `enum DayOfWeek` (`include/windows.globalization.idl`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DayOfWeek {
    Sunday = 0,
    Monday = 1,
    Tuesday = 2,
    Wednesday = 3,
    Thursday = 4,
    Friday = 5,
    Saturday = 6,
}

/// The one-element list of the user locale name that both `get_Languages` methods build, or
/// `E_FAIL` when `GetUserDefaultLocaleName` fails.
fn user_languages(locale: &dyn LocaleSource) -> Result<HStringVector, HRESULT> {
    let name =
        fit_buffer(locale.user_default_locale_name(), LOCALE_NAME_MAX_LENGTH).ok_or(E_FAIL)?;
    Ok(HStringVector::new(vec![name]))
}

/// `Windows.System.UserProfile.GlobalizationPreferences` statics.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct GlobalizationPreferencesStatics;

impl GlobalizationPreferencesStatics {
    /// `globalization_preferences_get_Calendars`: a stub that gives an empty list.
    pub fn calendars(&self) -> Result<HStringVector, HRESULT> {
        Ok(HStringVector::default())
    }

    /// `globalization_preferences_get_Clocks`: a stub that gives an empty list.
    pub fn clocks(&self) -> Result<HStringVector, HRESULT> {
        Ok(HStringVector::default())
    }

    /// `globalization_preferences_get_Currencies`: a stub that gives an empty list.
    pub fn currencies(&self) -> Result<HStringVector, HRESULT> {
        Ok(HStringVector::default())
    }

    /// `globalization_preferences_get_Languages`: the user locale name.
    pub fn languages(&self, locale: &dyn LocaleSource) -> Result<HStringVector, HRESULT> {
        user_languages(locale)
    }

    /// `globalization_preferences_get_HomeGeographicRegion`: `GetUserDefaultGeoName` into a
    /// 16-unit buffer, or `E_FAIL`.
    pub fn home_geographic_region(&self, locale: &dyn LocaleSource) -> Result<String, HRESULT> {
        fit_buffer(locale.user_default_geo_name(), GEO_NAME_BUFFER_LEN).ok_or(E_FAIL)
    }

    /// `globalization_preferences_get_WeekStartsOn`: a stub.
    pub fn week_starts_on(&self) -> Result<DayOfWeek, HRESULT> {
        Err(E_NOTIMPL)
    }
}

/// `IGlobalizationPreferencesStatics` delegates `QueryInterface` to the activation factory.
impl Inspectable for GlobalizationPreferencesStatics {
    fn query_interface(&self, iid: Iid) -> HRESULT {
        ActivationFactory::GlobalizationPreferences.query_interface(iid)
    }
}

/// `Windows.Globalization.ApplicationLanguages` statics.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ApplicationLanguagesStatics;

impl ApplicationLanguagesStatics {
    /// `application_languages_statics_get_PrimaryLanguageOverride`: a stub.
    pub fn primary_language_override(&self) -> Result<String, HRESULT> {
        Err(E_NOTIMPL)
    }

    /// `application_languages_statics_put_PrimaryLanguageOverride`: a stub.
    pub fn put_primary_language_override(&self, _value: &str) -> HRESULT {
        E_NOTIMPL
    }

    /// `application_languages_statics_get_Languages`: the user locale name.
    pub fn languages(&self, locale: &dyn LocaleSource) -> Result<HStringVector, HRESULT> {
        user_languages(locale)
    }

    /// `application_languages_statics_get_ManifestLanguages`: a stub.
    pub fn manifest_languages(&self) -> Result<HStringVector, HRESULT> {
        Err(E_NOTIMPL)
    }
}

/// `IApplicationLanguagesStatics` delegates `QueryInterface` to the activation factory.
impl Inspectable for ApplicationLanguagesStatics {
    fn query_interface(&self, iid: Iid) -> HRESULT {
        ActivationFactory::ApplicationLanguages.query_interface(iid)
    }
}
