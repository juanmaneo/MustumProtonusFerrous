//! Decoding of LDAP search columns into portable ADS values.
//!
//! Numeric parsing uses C-locale ASCII whitespace. Undefined reads in Wine's malformed
//! DN-with-binary inputs are rejected rather than reproduced.
use crate::{
    cstr, icase_cmp,
    schema::{get_schema_type, AdsType, AttributeType},
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Column {
    pub name: Vec<u16>,
    pub ads_type: AdsType,
    pub values: Vec<AdsValue>,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AdsValue {
    String(Vec<u16>),
    Boolean(bool),
    Integer(i32),
    LargeInteger(i64),
    Bytes(Vec<u8>),
    UtcTime(SystemTime),
    DnWithBinary { binary: Vec<u8>, dn: Vec<u16> },
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SystemTime {
    pub year: u16,
    pub month: u16,
    pub day_of_week: u16,
    pub day: u16,
    pub hour: u16,
    pub minute: u16,
    pub second: u16,
    pub milliseconds: u16,
}
#[derive(Clone, Copy, Debug)]
pub enum RawValues<'a> {
    Wide(&'a [Vec<u16>]),
    Bytes(&'a [Vec<u8>]),
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ColumnError {
    NotSet,
    WrongRepresentation,
    MalformedDnWithBinary,
}

/// Decodes the representation selected by Wine for the given schema type.
pub fn decode_column(
    name: &[u16],
    ty: AdsType,
    values: Option<RawValues<'_>>,
) -> Result<Column, ColumnError> {
    let values = match (ty, values.ok_or(ColumnError::NotSet)?) {
        (AdsType::DnString | AdsType::CaseIgnoreString, RawValues::Wide(values)) => values
            .iter()
            .map(|value| AdsValue::String(cstr(value).to_vec()))
            .collect(),
        (AdsType::Boolean, RawValues::Wide(values)) => {
            let truth: Vec<u16> = "TRUE".encode_utf16().collect();
            values
                .iter()
                .map(|value| AdsValue::Boolean(icase_cmp(value, &truth).is_eq()))
                .collect()
        }
        (AdsType::DnWithBinary, RawValues::Wide(values)) => values
            .iter()
            .map(|value| decode_dn(value))
            .collect::<Result<Vec<_>, _>>()?,
        (AdsType::Integer, RawValues::Bytes(values)) => values
            .iter()
            .map(|value| {
                AdsValue::Integer(
                    decimal(value).clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32,
                )
            })
            .collect(),
        (AdsType::LargeInteger, RawValues::Bytes(values)) => values
            .iter()
            .map(|value| AdsValue::LargeInteger(decimal(value)))
            .collect(),
        (AdsType::OctetString | AdsType::NtSecurityDescriptor, RawValues::Bytes(values)) => values
            .iter()
            .map(|value| AdsValue::Bytes(value.clone()))
            .collect(),
        (AdsType::UtcTime, RawValues::Bytes(values)) => values
            .iter()
            .map(|value| AdsValue::UtcTime(utc_time(value)))
            .collect(),
        _ => return Err(ColumnError::WrongRepresentation),
    };
    Ok(Column {
        name: cstr(name).to_vec(),
        ads_type: ty,
        values,
    })
}

/// Retrieves a column using schema types, or synthesizes Wine's ADsPath column.
pub fn get_column(
    name: &[u16],
    singles: &[AttributeType],
    multiples: &[AttributeType],
    values: Option<RawValues<'_>>,
    host: Option<&[u16]>,
    dn: Option<&[u16]>,
) -> Result<Column, ColumnError> {
    let adspath: Vec<u16> = "ADsPath".encode_utf16().collect();
    if icase_cmp(name, &adspath).is_eq() {
        let mut path: Vec<u16> = "LDAP://".encode_utf16().collect();
        if let Some(host) = host {
            path.extend_from_slice(cstr(host));
            path.push(b'/' as u16);
        }
        if let Some(dn) = dn {
            path.extend_from_slice(cstr(dn));
        }
        return Ok(Column {
            name: cstr(name).to_vec(),
            ads_type: AdsType::CaseIgnoreString,
            values: vec![AdsValue::String(path)],
        });
    }
    decode_column(name, get_schema_type(name, singles, multiples), values)
}

fn is_space(value: u8) -> bool {
    matches!(value, b' ' | b'\t'..=b'\r')
}

fn decimal(value: &[u8]) -> i64 {
    let mut i = value.iter().take_while(|&&c| is_space(c)).count();
    let negative = value.get(i) == Some(&b'-');
    if negative || value.get(i) == Some(&b'+') {
        i += 1;
    }
    let mut magnitude = 0u64;
    while let Some(&digit @ b'0'..=b'9') = value.get(i) {
        magnitude = magnitude
            .saturating_mul(10)
            .saturating_add(u64::from(digit - b'0'))
            .min(1u64 << 63);
        i += 1;
    }
    if negative {
        if magnitude >= 1u64 << 63 {
            i64::MIN
        } else {
            -(magnitude as i64)
        }
    } else {
        magnitude.min(i64::MAX as u64) as i64
    }
}

fn utc_time(value: &[u8]) -> SystemTime {
    if value.len() < 14 {
        return SystemTime::default();
    }
    let mut i = 0;
    let mut fields = [0u16; 6];
    for (field, width) in fields.iter_mut().zip([4usize, 2, 2, 2, 2, 2]) {
        while value.get(i).is_some_and(|&c| is_space(c)) {
            i += 1;
        }
        let mut used = 0;
        let negative = value.get(i) == Some(&b'-');
        if negative || value.get(i) == Some(&b'+') {
            i += 1;
            used += 1;
        }
        let mut digits = 0;
        let mut n = 0u16;
        while used < width {
            match value.get(i) {
                Some(&digit @ b'0'..=b'9') => {
                    n = n * 10 + u16::from(digit - b'0');
                    i += 1;
                    used += 1;
                    digits += 1;
                }
                _ => break,
            }
        }
        if digits == 0 {
            return SystemTime::default();
        }
        *field = if negative { n.wrapping_neg() } else { n };
    }
    SystemTime {
        year: fields[0],
        month: fields[1],
        day: fields[2],
        hour: fields[3],
        minute: fields[4],
        second: fields[5],
        ..SystemTime::default()
    }
}

fn decode_dn(value: &[u16]) -> Result<AdsValue, ColumnError> {
    let value = cstr(value);
    let rest = value.get(2..).ok_or(ColumnError::MalformedDnWithBinary)?;
    let mut i = rest
        .iter()
        .take_while(|&&c| matches!(c, 0x09..=0x0d | 0x20))
        .count();
    let negative = rest.get(i) == Some(&(b'-' as u16));
    if negative || rest.get(i) == Some(&(b'+' as u16)) {
        i += 1;
    }
    let start = i;
    let mut n = 0i64;
    while let Some(&digit @ 0x30..=0x39) = rest.get(i) {
        n = (n * 10 + i64::from(digit - 0x30)).min(1i64 << 31);
        i += 1;
    }
    if i == start {
        i = 0;
        n = 0;
    }
    let length = if negative {
        -n
    } else {
        n.min(i64::from(i32::MAX))
    } / 2;
    let length = usize::try_from(length).map_err(|_| ColumnError::MalformedDnWithBinary)?;
    let start = 2usize
        .checked_add(i)
        .and_then(|v| v.checked_add(1))
        .ok_or(ColumnError::MalformedDnWithBinary)?;
    let end = length
        .checked_mul(2)
        .and_then(|v| start.checked_add(v))
        .ok_or(ColumnError::MalformedDnWithBinary)?;
    let hex = value
        .get(start..end)
        .ok_or(ColumnError::MalformedDnWithBinary)?;
    let dn = value
        .get(end + 1..)
        .ok_or(ColumnError::MalformedDnWithBinary)?;
    let mut binary: Vec<u8> = hex
        .iter()
        .flat_map(|unit| unit.to_le_bytes())
        .take(length)
        .collect();
    for (index, pair) in hex.as_chunks::<2>().0.iter().enumerate() {
        let digit = |v: u16| char::from_u32(u32::from(v)).and_then(|c| c.to_digit(16));
        if let (Some(a), Some(b)) = (digit(pair[0]), digit(pair[1])) {
            binary[index] = ((a << 4) | b) as u8;
        }
    }
    Ok(AdsValue::DnWithBinary {
        binary,
        dn: dn.to_vec(),
    })
}
