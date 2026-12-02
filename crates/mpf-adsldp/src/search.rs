//! Portable `IDirectorySearch::SetSearchPreference` state updates from Wine's `adsldp.c`.
//!
//! This module covers preferences whose behavior is local validation and state mutation. The
//! security-mask LDAP control and referral-option COM call are intentionally not modeled.

/// The search scope accepted by Wine's `ADS_SEARCHPREF_SEARCH_SCOPE` case.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SearchScope {
    /// Search only the base object.
    Base,
    /// Search the base object's immediate children.
    OneLevel,
    /// Search the base object and its descendants.
    #[default]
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

/// Overall HRESULT returned by Wine's local `SetSearchPreference` cases.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SetSearchPreferenceResult {
    /// Wine's locally validated and updated preferences return `S_OK`.
    Success,
}

/// One preference request, analogous to an `ADS_SEARCHPREF_INFO` input.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SearchPreference {
    pub kind: SearchPreferenceKind,
    pub value: SearchPreferenceValue,
}

/// Search options stored by Wine's LDAP namespace object.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SearchSettings {
    pub scope: SearchScope,
    pub page_size: i32,
    pub cache_results: bool,
    pub attribute_types_only: bool,
    pub tombstone: bool,
    pub size_limit: i32,
}

impl Default for SearchSettings {
    fn default() -> Self {
        Self {
            scope: SearchScope::Subtree,
            page_size: 0,
            cache_results: true,
            attribute_types_only: false,
            tombstone: false,
            size_limit: 0,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SearchError {
    BadParameter,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SearchControl {
    pub oid: &'static str,
    pub critical: bool,
    pub value: Vec<u8>,
}

/// Parameters for LDAP execution; this does not perform a search or paging.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SearchPlan {
    pub base: Option<Vec<u16>>,
    pub filter: Vec<u16>,
    pub attributes: Option<Vec<Vec<u16>>>,
    pub scope: SearchScope,
    pub page_size: u32,
    pub size_limit: u32,
    pub attribute_types_only: bool,
    pub controls: Vec<SearchControl>,
}

/// Non-paged result traversal. Empty rows yield ADsPath once, rather than Wine's possible repetition.
pub struct SearchCursor {
    rows: Vec<Vec<Vec<u16>>>,
    current: Option<usize>,
    column: usize,
}
impl SearchCursor {
    pub fn new(rows: Vec<Vec<Vec<u16>>>) -> Self {
        Self {
            rows,
            current: None,
            column: 0,
        }
    }
    pub fn first_row(&mut self) -> Option<usize> {
        self.current = None;
        self.next_row()
    }
    pub fn next_row(&mut self) -> Option<usize> {
        let next = self.current.map_or(0, |index| index + 1);
        if next >= self.rows.len() {
            return None;
        }
        self.current = Some(next);
        self.column = 0;
        Some(next)
    }
    pub fn current_row(&self) -> Option<usize> {
        self.current
    }
    pub fn next_column_name(&mut self) -> Result<Option<Vec<u16>>, SearchError> {
        let row = self
            .current
            .and_then(|i| self.rows.get(i))
            .ok_or(SearchError::BadParameter)?;
        let result = if let Some(name) = row.get(self.column) {
            Some(crate::cstr(name).to_vec())
        } else if self.column == row.len() {
            Some("ADsPath".encode_utf16().collect())
        } else {
            None
        };
        if result.is_some() {
            self.column += 1;
        }
        Ok(result)
    }
}

impl SearchSettings {
    /// Builds Wine's search parameters without issuing an LDAP request.
    pub fn plan(
        &self,
        object: Option<&[u16]>,
        filter: &[u16],
        names: Option<&[Vec<u16>]>,
        count: u32,
    ) -> Result<SearchPlan, SearchError> {
        let attributes = if count == u32::MAX {
            None
        } else if count == 0 {
            Some(Vec::new())
        } else {
            let names = names.ok_or(SearchError::BadParameter)?;
            let selected = names
                .get(..count as usize)
                .ok_or(SearchError::BadParameter)?;
            Some(
                selected
                    .iter()
                    .map(|name| crate::cstr(name).to_vec())
                    .collect(),
            )
        };
        let root: Vec<u16> = "rootDSE".encode_utf16().collect();
        let base = object
            .filter(|value| !crate::icase_cmp(value, &root).is_eq())
            .map(|value| crate::cstr(value).to_vec());
        let controls = if self.tombstone {
            vec![SearchControl {
                oid: "1.2.840.113556.1.4.417",
                critical: true,
                value: Vec::new(),
            }]
        } else {
            Vec::new()
        };
        Ok(SearchPlan {
            base,
            filter: crate::cstr(filter).to_vec(),
            attributes,
            scope: self.scope,
            page_size: self.page_size as u32,
            size_limit: self.size_limit as u32,
            attribute_types_only: self.attribute_types_only,
            controls,
        })
    }

    /// Applies supported preferences in order and returns Wine's overall HRESULT and each status.
    ///
    /// Invalid values leave the current setting unchanged, and unsupported preferences receive
    /// `InvalidPreference`. The local cases return `S_OK` even when an individual status is invalid.
    pub fn set_preferences(
        &mut self,
        preferences: &[SearchPreference],
    ) -> (SetSearchPreferenceResult, Vec<SearchPreferenceStatus>) {
        let statuses = preferences
            .iter()
            .map(|preference| self.set_preference(*preference))
            .collect();
        (SetSearchPreferenceResult::Success, statuses)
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
    use SetSearchPreferenceResult as ResultCode;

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

        assert_eq!(statuses, (ResultCode::Success, vec![Status::Success; 7]));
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

        assert_eq!(
            statuses,
            (ResultCode::Success, vec![Status::InvalidValue; 3])
        );
        assert_eq!(settings, before);
    }

    #[test]
    fn unsupported_preference_gets_invalid_preference_status() {
        let mut settings = SearchSettings::default();

        assert_eq!(
            settings.set_preferences(&[preference(Kind::Unsupported, Value::Integer(10))]),
            (ResultCode::Success, vec![Status::InvalidPreference])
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
            (ResultCode::Success, vec![Status::Success; 2])
        );
        assert_eq!(settings.page_size, -1);
        assert_eq!(settings.size_limit, -2);
    }

    #[test]
    fn returns_overall_success_when_supported_preferences_have_invalid_values() {
        let mut settings = SearchSettings::default();

        let statuses = settings.set_preferences(&[
            preference(Kind::Scope, Value::Integer(3)),
            preference(Kind::CacheResults, Value::Integer(1)),
        ]);

        assert_eq!(
            statuses,
            (
                ResultCode::Success,
                vec![Status::InvalidValue, Status::InvalidValue],
            ),
            "invalid supported values should be reported per preference while the method returns S_OK"
        );
        assert_eq!(settings, SearchSettings::default());
    }

    #[test]
    fn invalid_preferences_do_not_stop_following_preferences() {
        let mut settings = SearchSettings::default();

        let statuses = settings.set_preferences(&[
            preference(Kind::Unsupported, Value::Boolean(true)),
            preference(Kind::PageSize, Value::Integer(42)),
        ]);

        assert_eq!(
            statuses,
            (
                ResultCode::Success,
                vec![Status::InvalidPreference, Status::Success],
            ),
            "a rejected preference should not prevent later updates or change the overall S_OK"
        );
        assert_eq!(settings.page_size, 42);
    }
}
