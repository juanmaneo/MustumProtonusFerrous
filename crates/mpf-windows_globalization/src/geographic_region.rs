//! `Windows.Globalization.GeographicRegion`: `geographic_region.c`.

use crate::locale::{fit_buffer, LocaleSource, LOCALE_NAME_MAX_LENGTH};
use crate::{
    query_interface, ActivationFactory, Iid, Inspectable, E_INVALIDARG, E_NOTIMPL, HRESULT,
};

/// The `IGeographicRegionFactory` statics of the `GeographicRegion` activation factory.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct GeographicRegionFactory;

impl GeographicRegionFactory {
    /// `geographic_region_factory_CreateGeographicRegion`: a stub.
    pub fn create_geographic_region(&self, _code: &str) -> Result<GeographicRegion, HRESULT> {
        Err(E_NOTIMPL)
    }
}

/// `IGeographicRegionFactory` delegates `QueryInterface` to the activation factory.
impl Inspectable for GeographicRegionFactory {
    fn query_interface(&self, iid: Iid) -> HRESULT {
        ActivationFactory::GeographicRegion.query_interface(iid)
    }
}

/// `struct geographic_region`: it has no state; it always describes the user's region.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct GeographicRegion;

impl GeographicRegion {
    /// `geographic_region_get_Code`: a stub.
    pub fn code(&self) -> Result<String, HRESULT> {
        Err(E_NOTIMPL)
    }

    /// `geographic_region_get_CodeTwoLetter`: the `LOCALE_SISO3166CTRYNAME` of the user
    /// locale, or `E_INVALIDARG` when the query fails.
    pub fn code_two_letter(&self, locale: &dyn LocaleSource) -> Result<String, HRESULT> {
        fit_buffer(locale.user_default_country(), LOCALE_NAME_MAX_LENGTH).ok_or(E_INVALIDARG)
    }

    /// `geographic_region_get_CodeThreeLetter`: a stub.
    pub fn code_three_letter(&self) -> Result<String, HRESULT> {
        Err(E_NOTIMPL)
    }

    /// `geographic_region_get_CodeThreeDigit`: a stub.
    pub fn code_three_digit(&self) -> Result<String, HRESULT> {
        Err(E_NOTIMPL)
    }

    /// `geographic_region_get_DisplayName`: a stub.
    pub fn display_name(&self) -> Result<String, HRESULT> {
        Err(E_NOTIMPL)
    }

    /// `geographic_region_get_NativeName`: a stub.
    pub fn native_name(&self) -> Result<String, HRESULT> {
        Err(E_NOTIMPL)
    }

    /// `geographic_region_get_CurrenciesInUse`: a stub.
    pub fn currencies_in_use(&self) -> Result<Vec<String>, HRESULT> {
        Err(E_NOTIMPL)
    }
}

impl Inspectable for GeographicRegion {
    fn query_interface(&self, iid: Iid) -> HRESULT {
        query_interface(iid, &[Iid::GeographicRegion])
    }
}
