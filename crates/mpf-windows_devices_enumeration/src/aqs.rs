//! Advanced Query Syntax compiler. Operators are the numeric DEVPROP_OPERATOR values.
use crate::{aqs_tables::*, HResult, E_INVALIDARG, TYPE_E_ELEMENTNOTFOUND};

#[path = "properties.rs"]
mod properties;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PropertyKey {
    /// GUID in textual (not native-memory byte) order.
    pub guid: u128,
    pub pid: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PropertyType {
    String,
    Boolean,
    Guid,
    U8,
    U16,
    U32,
    Unsupported,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PropertyDescription {
    pub name: &'static str,
    pub key: PropertyKey,
    pub kind: PropertyType,
}

/// Like Wine's propsys lookup, canonical names are case-sensitive.
pub fn property_description(name: &str) -> Result<PropertyDescription, HResult> {
    properties::PROPERTIES
        .iter()
        .find(|p| p.name == name)
        .copied()
        .ok_or(TYPE_E_ELEMENTNOTFOUND)
}

/// Strict braced GUID syntax, as used by PropVariantToGUID.
pub fn parse_guid(text: &str) -> Result<u128, HResult> {
    let b = text.as_bytes();
    if b.len() != 38 || b[0] != b'{' || b[37] != b'}' {
        return Err(E_INVALIDARG);
    }
    let mut value = 0u128;
    for (i, byte) in b.iter().copied().enumerate().take(37).skip(1) {
        if matches!(i, 9 | 14 | 19 | 24) {
            if byte != b'-' {
                return Err(E_INVALIDARG);
            }
        } else {
            let digit = char::from(byte).to_digit(16).ok_or(E_INVALIDARG)?;
            value = (value << 4) | u128::from(digit);
        }
    }
    Ok(value)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Value {
    Empty,
    String(String),
    Boolean(bool),
    Guid(u128),
    U8(u8),
    U16(u16),
    U32(u32),
}

impl Value {
    /// DEVPROP_TYPE, not VARTYPE.
    pub fn property_type(&self) -> u32 {
        match self {
            Self::Empty => 0,
            Self::String(_) => 0x12,
            Self::Boolean(_) => 0x11,
            Self::Guid(_) => 0x0d,
            Self::U8(_) => 3,
            Self::U16(_) => 5,
            Self::U32(_) => 7,
        }
    }
    pub fn buffer_size(&self) -> usize {
        match self {
            Self::Empty => 0,
            Self::String(s) => (s.encode_utf16().count() + 1) * 2,
            Self::Boolean(_) | Self::U8(_) => 1,
            Self::Guid(_) => 16,
            Self::U16(_) => 2,
            Self::U32(_) => 4,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Filter {
    pub operator: u32,
    /// None for a logical open/close marker. All comparison keys use DEVPROP_STORE_SYSTEM.
    pub key: Option<PropertyKey>,
    pub value: Value,
}

fn marker(operator: u32) -> Filter {
    Filter {
        operator,
        key: None,
        value: Value::Empty,
    }
}
fn join(mut first: Vec<Filter>, second: Vec<Filter>) -> Vec<Filter> {
    first.extend(second);
    first
}
fn group(op: u32, inner: Vec<Filter>) -> Vec<Filter> {
    let mut out = vec![marker(op)];
    out.extend(inner);
    out.push(marker(op + 0x100000));
    out
}

fn convert(value: Value, kind: PropertyType) -> Result<Value, HResult> {
    if value == Value::Empty {
        return Ok(value);
    }
    match (kind, value) {
        (PropertyType::Boolean, v @ Value::Boolean(_)) => Ok(v),
        (PropertyType::Guid, Value::String(s)) => parse_guid(&s).map(Value::Guid),
        (PropertyType::String, v @ Value::String(_)) => Ok(v),
        (PropertyType::String, Value::U32(n)) => Ok(Value::String(n.to_string())),
        (PropertyType::U8 | PropertyType::U16 | PropertyType::U32, v) => {
            // PROPVAR_ConvertNumber uses wcstol(base 0), including a trailing unparsed suffix.
            let n = match v {
                Value::U32(n) => i64::from(n),
                Value::String(s) => parse_number(&s)?,
                _ => return Err(E_INVALIDARG),
            };
            let overflow = 0x8007_0216;
            match kind {
                PropertyType::U8 => u8::try_from(n).map(Value::U8).map_err(|_| overflow),
                PropertyType::U16 => u16::try_from(n).map(Value::U16).map_err(|_| overflow),
                _ => u32::try_from(n).map(Value::U32).map_err(|_| overflow),
            }
        }
        // Unsupported VARTYPE conversion fails before aqs.c's string fallback can run.
        _ => Err(E_INVALIDARG),
    }
}

fn parse_number(text: &str) -> Result<i64, HResult> {
    let text = text.trim_start();
    let negative = text.starts_with('-');
    let text = text.strip_prefix(['+', '-']).unwrap_or(text);
    let (radix, text) = if text.starts_with("0x") || text.starts_with("0X") {
        (16, &text[2..])
    } else if text.starts_with('0') {
        (8, text)
    } else {
        (10, text)
    };
    let digits: String = text.chars().take_while(|c| c.is_digit(radix)).collect();
    if digits.is_empty() {
        return Err(0x8002_0005);
    }
    let magnitude = i64::from_str_radix(&digits, radix).unwrap_or(i64::MAX);
    // Wine's WCHAR wcstol is a Windows 32-bit long.
    Ok(if negative {
        -magnitude.min(2_147_483_648)
    } else {
        magnitude.min(2_147_483_647)
    })
}

#[derive(Default)]
struct Semantic {
    value: Option<Value>,
    filters: Vec<Filter>,
}

fn compare(name: Value, value: Value, mut op: u32) -> Result<Vec<Filter>, HResult> {
    let Value::String(name) = name else {
        return Err(E_INVALIDARG);
    };
    // Propsys canonical-name lookup is case-sensitive, but Wine's AQS parser folds
    // property names before resolving them.
    let desc = properties::PROPERTIES
        .iter()
        .find(|property| property.name.eq_ignore_ascii_case(&name))
        .copied()
        .ok_or(E_INVALIDARG)?;
    if value == Value::Empty {
        if op == 2 {
            op = 0x10001;
        } else if op == 0x10002 {
            op = 1;
        }
    }
    Ok(vec![Filter {
        operator: op,
        key: Some(desc.key),
        value: convert(value, desc.kind)?,
    }])
}

fn idchar(c: char) -> bool {
    c.is_alphabetic()
        || c.is_ascii_digit()
        || ('\u{7d}'..='\u{ff}').contains(&c)
        || matches!(c, '\u{5}' | '#' | '-' | '.' | '_' | '{' | '}')
}

/// Internal token numbers match Bison's translated symbols, not external token IDs.
fn lex(chars: &[char], pos: &mut usize) -> (i16, Semantic) {
    let start = *pos;
    let c = chars.get(start).copied().unwrap_or('\0');
    let next = chars.get(start + 1).copied().unwrap_or('\0');
    let mut len = 1;
    let token = match c {
        '\0' => {
            len = 0;
            0
        }
        ' ' | '\t' | '\r' | '\n' => {
            while chars.get(start + len).is_some_and(|c| c.is_whitespace()) {
                len += 1;
            }
            7
        }
        '(' => 3,
        ')' => 4,
        '[' if next == ']' => {
            len = 2;
            5
        }
        ':' => 17,
        '=' => 18,
        '≠' => 19,
        '-' if next.is_ascii_digit() => 9,
        '-' => {
            if next == '-' {
                len = 2;
            }
            19
        }
        '<' if next == '=' => {
            len = 2;
            21
        }
        '<' if next == '>' => {
            len = 2;
            19
        }
        '<' => 20,
        '≤' => 21,
        '>' if next == '=' => {
            len = 2;
            23
        }
        '>' => 22,
        '≥' => 23,
        '~' => 24,
        '!' => 25,
        '$' => 26,
        '"' => {
            while start + len < chars.len() && chars[start + len] != '\0' {
                if chars[start + len] == '"' {
                    len += 1;
                    if chars.get(start + len) != Some(&'"') {
                        break;
                    }
                }
                len += 1;
            }
            if len == 1 || chars[start + len - 1] != '"' {
                2
            } else {
                12
            }
        }
        '0'..='9' => {
            while chars.get(start + len).is_some_and(char::is_ascii_digit) {
                len += 1;
            }
            6
        }
        c if idchar(c) => {
            while chars.get(start + len).is_some_and(|c| idchar(*c)) {
                len += 1;
            }
            let text: String = chars[start..start + len].iter().collect();
            if "AND".starts_with(&text) {
                14
            } else if "NOT".starts_with(&text) {
                16
            } else if "OR".starts_with(&text) {
                15
            } else if "system.structuredquerytype.boolean#false"
                .starts_with(&text.to_ascii_lowercase())
            {
                11
            } else if "system.structuredquerytype.boolean#true"
                .starts_with(&text.to_ascii_lowercase())
            {
                10
            } else {
                13
            }
        }
        _ => 2,
    };
    *pos += len;
    let value = match token {
        5 => Some(Value::Empty),
        6 => Some(Value::U32(
            chars[start..start + len]
                .iter()
                .fold(0u32, |n, c| n.wrapping_mul(10).wrapping_add(*c as u32 - 48)),
        )),
        10 | 11 => Some(Value::Boolean(token == 10)),
        12 => Some(Value::String(
            chars[start + 1..start + len - 1].iter().collect(),
        )),
        13 => Some(Value::String(chars[start..start + len].iter().collect())),
        _ => None,
    };
    (
        token,
        Semantic {
            value,
            filters: Vec::new(),
        },
    )
}

/// Whitespace accepted by CreateWatcher but rejected by FindAll/Start. Empty is not whitespace-only.
pub fn is_whitespace_query(query: &str) -> bool {
    let chars: Vec<_> = query.chars().take_while(|c| *c != '\0').collect();
    let mut pos = 0;
    let (token, _) = lex(&chars, &mut pos);
    token == 7 && lex(&chars, &mut pos).0 == 0
}

/// Compile into the flattened DEVPROP filter sequence. Implicit AND concatenates filters;
/// explicit AND/OR and NOT insert open/close markers. Empty input means no filter.
pub fn parse_query(query: &str) -> Result<Vec<Filter>, HResult> {
    let chars: Vec<_> = query.chars().take_while(|c| *c != '\0').collect();
    if chars.is_empty() {
        return Ok(Vec::new());
    }
    let mut states = vec![0usize];
    let mut values: Vec<Semantic> = Vec::new();
    let mut pos = 0;
    let mut lookahead = None;
    loop {
        let state = states[states.len() - 1];
        if state == 9 {
            return Ok(values.remove(0).filters);
        }
        let mut action = -YYDEFACT[state];
        if YYPACT[state] != -1 {
            let (token, _) = lookahead.get_or_insert_with(|| loop {
                let t = lex(&chars, &mut pos);
                if t.0 != 7 {
                    break t;
                }
            });
            let index = YYPACT[state] + *token;
            if index >= 0 && (index as usize) < YYCHECK.len() && YYCHECK[index as usize] == *token {
                action = YYTABLE[index as usize];
            }
        }
        if action > 0 {
            let (_, value) = lookahead.take().ok_or(E_INVALIDARG)?;
            values.push(value);
            states.push(action as usize);
            continue;
        }
        if action == 0 {
            return Err(E_INVALIDARG);
        }
        let rule = (-action) as usize;
        let len = YYR2[rule] as usize;
        let mut rhs = values.split_off(values.len() - len);
        states.truncate(states.len() - len);
        let mut take = |i: usize| std::mem::take(&mut rhs[i]);
        let value = match rule {
            3 => take(1),
            4 => Semantic {
                filters: join(group(0x500000, take(1).filters), take(2).filters),
                value: None,
            },
            5 => Semantic {
                filters: group(
                    0x300000,
                    join(join(take(0).filters, take(1).filters), take(3).filters),
                ),
                value: None,
            },
            6 => Semantic {
                filters: join(
                    group(0x300000, join(take(0).filters, take(2).filters)),
                    take(3).filters,
                ),
                value: None,
            },
            7 | 8 => Semantic {
                filters: group(
                    if rule == 7 { 0x100000 } else { 0x300000 },
                    join(take(0).filters, take(2).filters),
                ),
                value: None,
            },
            9 => Semantic {
                filters: group(0x500000, take(1).filters),
                value: None,
            },
            10 => Semantic {
                filters: join(take(0).filters, take(1).filters),
                value: None,
            },
            11..=27 => {
                let op = match rule {
                    11 | 12 | 25 | 26 => 2,
                    13 | 14 => 0x10002,
                    15 => 4,
                    16 => 6,
                    17 => 3,
                    18 => 5,
                    19 | 27 => 0x20009,
                    20 => 0x2000a,
                    21 | 22 => 0x2000b,
                    23 => 0x3000b,
                    _ => 0xb,
                };
                Semantic {
                    filters: compare(
                        take(0).value.ok_or(E_INVALIDARG)?,
                        take(len - 1).value.ok_or(E_INVALIDARG)?,
                        op,
                    )?,
                    value: None,
                }
            }
            _ => take(0),
        };
        let state = states[states.len() - 1];
        let lhs = (YYR1[rule] - 27) as usize;
        let index = YYPGOTO[lhs] + state as i16;
        let next = if index >= 0
            && (index as usize) < YYCHECK.len()
            && YYCHECK[index as usize] == state as i16
        {
            YYTABLE[index as usize]
        } else {
            YYDEFGOTO[lhs]
        };
        states.push(next as usize);
        values.push(value);
    }
}
