//! Cached property shaping and schema paths, without COM VARIANT conversion.
use crate::{
    column::{AdsValue, Column},
    cstr, icase_cmp,
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PropertyValue {
    NullString,
    Scalar(AdsValue),
    Array(Vec<AdsValue>),
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PropertyError {
    NotFound,
    CacheNeedsLoading,
    NotSupported,
}

/// Portable representation of the input VARIANT array for GetInfoEx.
pub enum InfoInput<'a> {
    Invalid,
    Array {
        dimensions: u32,
        items: &'a [InfoItem],
    },
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum InfoItem {
    String(Vec<u16>),
    Other,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InfoError {
    NotConnected,
    BadParameter,
}

/// Clears the cache and prepares Wine's GetInfoEx search; the caller performs LDAP execution
/// and appends successfully decoded columns in row order. Other preferences are preserved.
pub fn prepare_get_info_ex(
    cache: &mut Vec<Column>,
    settings: &mut crate::search::SearchSettings,
    connected: bool,
    object: Option<&[u16]>,
    input: InfoInput<'_>,
) -> Result<crate::search::SearchPlan, InfoError> {
    cache.clear();
    if !connected {
        return Err(InfoError::NotConnected);
    }
    let InfoInput::Array {
        dimensions: 1,
        items,
    } = input
    else {
        return Err(InfoError::BadParameter);
    };
    let mut names = Vec::with_capacity(items.len());
    for item in items {
        match item {
            InfoItem::String(name) => names.push(name.clone()),
            InfoItem::Other => return Err(InfoError::BadParameter),
        }
    }
    let count = if names.is_empty() {
        u32::MAX
    } else {
        u32::try_from(names.len()).map_err(|_| InfoError::BadParameter)?
    };
    settings.scope = crate::search::SearchScope::Base;
    settings.attribute_types_only = false;
    settings.size_limit = 20;
    settings
        .plan(
            object,
            &"(objectClass=*)".encode_utf16().collect::<Vec<_>>(),
            Some(&names),
            count,
        )
        .map_err(|_| InfoError::BadParameter)
}

/// Shapes cached ADS values like Get or GetEx; UTC and DN values are not converted to COM.
pub fn get_cached_property(
    columns: &[Column],
    name: &[u16],
    array: bool,
) -> Result<PropertyValue, PropertyError> {
    if columns.is_empty() {
        return Err(PropertyError::CacheNeedsLoading);
    }
    let column = columns
        .iter()
        .find(|col| icase_cmp(&col.name, name).is_eq())
        .ok_or(PropertyError::NotFound)?;
    match column.values.as_slice() {
        [] => Ok(PropertyValue::NullString),
        [value] if !array => Ok(PropertyValue::Scalar(value.clone())),
        values => Ok(PropertyValue::Array(values.to_vec())),
    }
}

/// Produces the schema ADsPath from a cached class or the objectClass property.
pub fn schema_path(
    cached: Option<&[u16]>,
    object_class: Option<&PropertyValue>,
) -> Result<Vec<u16>, PropertyError> {
    let class = if let Some(class) = cached {
        class
    } else {
        let Some(PropertyValue::Array(values)) = object_class else {
            return Err(PropertyError::NotSupported);
        };
        let Some(AdsValue::String(first)) = values.first() else {
            return Err(PropertyError::NotSupported);
        };
        if icase_cmp(first, &[b't' as u16, b'o' as u16, b'p' as u16]).is_eq() {
            let Some(AdsValue::String(last)) = values.last() else {
                return Err(PropertyError::NotSupported);
            };
            last
        } else {
            first
        }
    };
    let mut result: Vec<u16> = "LDAP://schema/".encode_utf16().collect();
    result.extend_from_slice(cstr(class));
    Ok(result)
}
