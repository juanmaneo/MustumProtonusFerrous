//! Portable `IDirectorySearch::SetSearchPreference` state updates from Wine's `adsldp.c`.
//!
//! This module covers preferences whose behavior is local validation and state mutation. The
//! security-mask LDAP control and referral-option COM call are intentionally not modeled.

/// The search scope accepted by Wine's `ADS_SEARCHPREF_SEARCH_SCOPE` case.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SearchScope {
    /// Search only the base object.
    #[default]
    Base,
    /// Search the base object's immediate children.
    OneLevel,
    /// Search the base object and its descendants.
    Subtree,
}

/// Preferences supported by the local state-update portion of Wine's implementation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SearchPreferenceKind {
    Scope,
    PageSize,
    CacheResults,
    AttributeTypesOnly,
    Tombstone,
    SizeLimit,
    /// Represents an unhandled preference, including Wine's stubbed cases.
    Unsupported,
}

/// The value type supplied for a search preference.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SearchPreferenceValue {
    Integer(i32),
    Boolean(bool),
    /// Represents an ADS value type other than integer or boolean.
    Other,
}

/// Per-preference status written by Wine's `SetSearchPreference` implementation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SearchPreferenceStatus {
    Success,
    InvalidValue,
    InvalidPreference,
}

/// One preference request, analogous to an `ADS_SEARCHPREF_INFO` input.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SearchPreference {
    pub kind: SearchPreferenceKind,
    pub value: SearchPreferenceValue,
}

/// Search options stored by Wine's LDAP namespace object.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SearchSettings {
    pub scope: SearchScope,
    pub page_size: i32,
    pub cache_results: bool,
    pub attribute_types_only: bool,
    pub tombstone: bool,
    pub size_limit: i32,
}

impl SearchSettings {
    /// Applies supported preferences in order and returns each request's status.
    ///
    /// As in Wine, invalid values leave the current setting unchanged, and unsupported
    /// preferences receive `InvalidPreference`. The local cases do not change the method's
    /// overall HRESULT, which remains `S_OK` even when an individual status is invalid.
    pub fn set_preferences(
        &mut self,
        preferences: &[SearchPreference],
    ) -> Vec<SearchPreferenceStatus> {
        preferences
            .iter()
            .map(|preference| self.set_preference(*preference))
            .collect()
    }

    fn set_preference(&mut self, preference: SearchPreference) -> SearchPreferenceStatus {
        use SearchPreferenceKind as Kind;
        use SearchPreferenceStatus as Status;
        use SearchPreferenceValue as Value;

        match (preference.kind, preference.value) {
            (Kind::Scope, Value::Integer(0)) => {
                self.scope = SearchScope::Base;
                Status::Success
            }
            (Kind::Scope, Value::Integer(1)) => {
                self.scope = SearchScope::OneLevel;
                Status::Success
            }
            (Kind::Scope, Value::Integer(2)) => {
                self.scope = SearchScope::Subtree;
                Status::Success
            }
            (Kind::Scope, Value::Integer(_)) => Status::InvalidValue,
            (Kind::PageSize, Value::Integer(value)) => {
                self.page_size = value;
                Status::Success
            }
            (Kind::SizeLimit, Value::Integer(value)) => {
                self.size_limit = value;
                Status::Success
            }
            (Kind::CacheResults, Value::Boolean(value)) => {
                self.cache_results = value;
                Status::Success
            }
            (Kind::AttributeTypesOnly, Value::Boolean(value)) => {
                self.attribute_types_only = value;
                Status::Success
            }
            (Kind::Tombstone, Value::Boolean(value)) => {
                self.tombstone = value;
                Status::Success
            }
            (Kind::Unsupported, _) => Status::InvalidPreference,
            _ => Status::InvalidValue,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use SearchPreferenceKind as Kind;
    use SearchPreferenceStatus as Status;
    use SearchPreferenceValue as Value;

    fn preference(kind: Kind, value: Value) -> SearchPreference {
        SearchPreference { kind, value }
    }

    #[test]
    fn applies_supported_preferences_in_order() {
        let mut settings = SearchSettings::default();
        let statuses = settings.set_preferences(&[
            preference(Kind::Scope, Value::Integer(2)),
            preference(Kind::PageSize, Value::Integer(50)),
            preference(Kind::CacheResults, Value::Boolean(true)),
            preference(Kind::AttributeTypesOnly, Value::Boolean(true)),
            preference(Kind::Tombstone, Value::Boolean(true)),
            preference(Kind::SizeLimit, Value::Integer(200)),
            preference(Kind::Scope, Value::Integer(1)),
        ]);

        assert_eq!(statuses, vec![Status::Success; 7]);
        assert_eq!(
            settings,
            SearchSettings {
                scope: SearchScope::OneLevel,
                page_size: 50,
                cache_results: true,
                attribute_types_only: true,
                tombstone: true,
                size_limit: 200,
            }
        );
    }

    #[test]
    fn invalid_values_preserve_previous_settings() {
        let mut settings = SearchSettings {
            scope: SearchScope::Subtree,
            page_size: 25,
            cache_results: true,
            ..SearchSettings::default()
        };
        let before = settings.clone();

        let statuses = settings.set_preferences(&[
            preference(Kind::Scope, Value::Integer(3)),
            preference(Kind::PageSize, Value::Boolean(false)),
            preference(Kind::CacheResults, Value::Integer(1)),
        ]);

        assert_eq!(statuses, vec![Status::InvalidValue; 3]);
        assert_eq!(settings, before);
    }

    #[test]
    fn unsupported_preference_gets_invalid_preference_status() {
        let mut settings = SearchSettings::default();

        assert_eq!(
            settings.set_preferences(&[preference(Kind::Unsupported, Value::Integer(10))]),
            vec![Status::InvalidPreference]
        );
        assert_eq!(settings, SearchSettings::default());
    }

    #[test]
    fn page_size_and_size_limit_are_stored_without_range_checks() {
        let mut settings = SearchSettings::default();

        assert_eq!(
            settings.set_preferences(&[
                preference(Kind::PageSize, Value::Integer(-1)),
                preference(Kind::SizeLimit, Value::Integer(-2)),
            ]),
            vec![Status::Success; 2]
        );
        assert_eq!(settings.page_size, -1);
        assert_eq!(settings.size_limit, -2);
    }
}
