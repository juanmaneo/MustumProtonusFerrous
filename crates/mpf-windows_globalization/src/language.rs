//! `Windows.Globalization.Language`: `language_factory` (`ILanguageFactory`) and `language`
//! (`ILanguage`, `ILanguage2`) from `main.c`.

use crate::locale::{fit_buffer, until_nul, LocaleSource, LOCALE_NAME_MAX_LENGTH};
use crate::{
    query_interface, ActivationFactory, Iid, Inspectable, E_FAIL, E_INVALIDARG, E_NOTIMPL, HRESULT,
};

/// `enum LanguageLayoutDirection` (`include/windows.globalization.idl`). The reference casts
/// the `LOCALE_IREADINGLAYOUT` number straight to the enum, so any value can occur.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct LanguageLayoutDirection(pub u32);

impl LanguageLayoutDirection {
    pub const LTR: Self = Self(0);
    pub const RTL: Self = Self(1);
    pub const TTB_LTR: Self = Self(2);
    pub const TTB_RTL: Self = Self(3);
}

/// The `ILanguageFactory` statics of the `Language` activation factory.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct LanguageFactory;

impl LanguageFactory {
    /// `language_factory_CreateLanguage`: the tag, up to its first NUL, must name a locale;
    /// the language keeps the canonical `LOCALE_SNAME`. Otherwise `E_INVALIDARG`.
    pub fn create_language(
        &self,
        locale: &dyn LocaleSource,
        tag: &str,
    ) -> Result<Language, HRESULT> {
        let name = until_nul(tag);
        let name =
            fit_buffer(locale.locale_name(name), LOCALE_NAME_MAX_LENGTH).ok_or(E_INVALIDARG)?;
        Ok(Language { name })
    }
}

/// `ILanguageFactory` delegates `QueryInterface` to the activation factory.
impl Inspectable for LanguageFactory {
    fn query_interface(&self, iid: Iid) -> HRESULT {
        ActivationFactory::Language.query_interface(iid)
    }
}

/// `struct language`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Language {
    name: String,
}

impl Language {
    /// `language_get_LanguageTag`: the canonical name.
    pub fn language_tag(&self) -> String {
        self.name.clone()
    }

    /// `language_get_DisplayName`: a stub.
    pub fn display_name(&self) -> Result<String, HRESULT> {
        Err(E_NOTIMPL)
    }

    /// `language_get_NativeName`: a stub.
    pub fn native_name(&self) -> Result<String, HRESULT> {
        Err(E_NOTIMPL)
    }

    /// `language_get_Script`: a stub.
    pub fn script(&self) -> Result<String, HRESULT> {
        Err(E_NOTIMPL)
    }

    /// `language2_get_LayoutDirection`: `LOCALE_IREADINGLAYOUT` of the language, or `E_FAIL`
    /// when the locale query fails.
    pub fn layout_direction(
        &self,
        locale: &dyn LocaleSource,
    ) -> Result<LanguageLayoutDirection, HRESULT> {
        locale
            .reading_layout(&self.name)
            .map(LanguageLayoutDirection)
            .ok_or(E_FAIL)
    }
}

/// `ILanguage` and `ILanguage2` share one `QueryInterface`.
impl Inspectable for Language {
    fn query_interface(&self, iid: Iid) -> HRESULT {
        query_interface(iid, &[Iid::Language, Iid::Language2])
    }
}
