//! The kernel32/kernelbase locale queries that `windows.globalization` makes, as an injected
//! source, plus the fixed-size buffer rules the reference applies to their results.

/// `LOCALE_NAME_MAX_LENGTH` (`include/winnt.h`): the `WCHAR` buffer size the reference passes
/// to `GetUserDefaultLocaleName` and `GetLocaleInfoEx`.
pub const LOCALE_NAME_MAX_LENGTH: usize = 85;

/// The `WCHAR country[16]` buffer that `get_HomeGeographicRegion` passes to
/// `GetUserDefaultGeoName`.
pub const GEO_NAME_BUFFER_LEN: usize = 16;

/// The OS locale state that the reference reads through kernel32.
///
/// Each method returns the full string the API would write, or `None` when the API fails.
/// The buffer-size checks of the reference are applied by the callers, not by the source.
pub trait LocaleSource {
    /// `GetUserDefaultLocaleName`: the `LOCALE_SNAME` of the user locale.
    fn user_default_locale_name(&self) -> Option<String>;
    /// `GetUserDefaultGeoName`.
    fn user_default_geo_name(&self) -> Option<String>;
    /// `GetLocaleInfoEx(LOCALE_NAME_USER_DEFAULT, LOCALE_SISO3166CTRYNAME)`.
    fn user_default_country(&self) -> Option<String>;
    /// `GetLocaleInfoEx(name, LOCALE_SNAME)`: the canonical name of a locale.
    fn locale_name(&self, name: &str) -> Option<String>;
    /// `GetLocaleInfoEx(name, LOCALE_IREADINGLAYOUT | LOCALE_RETURN_NUMBER)`.
    fn reading_layout(&self, name: &str) -> Option<u32>;
}

/// One locale of a [`LocaleTable`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LocaleEntry {
    /// The canonical `LOCALE_SNAME`, for example `en-US`.
    pub name: String,
    /// `LOCALE_IREADINGLAYOUT`.
    pub reading_layout: u32,
    /// `LOCALE_SISO3166CTRYNAME`.
    pub country: String,
}

/// A fixed, in-memory [`LocaleSource`] that stands in for Wine's `locale.nls` and the
/// user's registry settings.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LocaleTable {
    /// The name of the user locale. It is looked up in `locales` like any other name.
    pub user_locale: String,
    /// The value `GetUserDefaultGeoName` gives.
    pub geo_name: String,
    /// The known locales.
    pub locales: Vec<LocaleEntry>,
}

impl LocaleTable {
    /// A table with no locales.
    pub fn new(user_locale: &str, geo_name: &str) -> Self {
        Self {
            user_locale: user_locale.to_owned(),
            geo_name: geo_name.to_owned(),
            locales: Vec::new(),
        }
    }

    /// Adds a locale to the table.
    pub fn with_locale(mut self, name: &str, reading_layout: u32, country: &str) -> Self {
        self.locales.push(LocaleEntry {
            name: name.to_owned(),
            reading_layout,
            country: country.to_owned(),
        });
        self
    }

    /// `get_locale_by_name` / `find_lcname_entry`: a lookup that uses
    /// [`compare_locale_names`].
    pub fn find(&self, name: &str) -> Option<&LocaleEntry> {
        self.locales
            .iter()
            .find(|entry| compare_locale_names(name, &entry.name))
    }
}

impl LocaleSource for LocaleTable {
    fn user_default_locale_name(&self) -> Option<String> {
        self.locale_name(&self.user_locale)
    }

    fn user_default_geo_name(&self) -> Option<String> {
        Some(self.geo_name.clone())
    }

    fn user_default_country(&self) -> Option<String> {
        Some(self.find(&self.user_locale)?.country.clone())
    }

    fn locale_name(&self, name: &str) -> Option<String> {
        Some(self.find(name)?.name.clone())
    }

    fn reading_layout(&self, name: &str) -> Option<u32> {
        Some(self.find(name)?.reading_layout)
    }
}

/// `compare_locale_names` in `dlls/kernelbase/locale.c`: ASCII lowercase letters fold to
/// uppercase and `_` matches `-`. Returns whether the names are equal.
pub fn compare_locale_names(n1: &str, n2: &str) -> bool {
    fn fold(ch: u16) -> u16 {
        match ch {
            0x61..=0x7a => ch - 0x20,
            0x5f => 0x2d,
            _ => ch,
        }
    }
    n1.encode_utf16().map(fold).eq(n2.encode_utf16().map(fold))
}

/// The text before the first NUL, as `wcslen`/`wcscmp` see a `WCHAR` string.
pub fn until_nul(text: &str) -> &str {
    text.split('\0').next().unwrap_or(text)
}

/// Applies the fixed `WCHAR` buffer of `capacity` units to an API result: the API fails when
/// the string and its terminator do not fit, and `wcslen` stops the copy at the first NUL.
pub(crate) fn fit_buffer(value: Option<String>, capacity: usize) -> Option<String> {
    let value = value?;
    if value.encode_utf16().count() >= capacity {
        return None;
    }
    Some(until_nul(&value).to_owned())
}
