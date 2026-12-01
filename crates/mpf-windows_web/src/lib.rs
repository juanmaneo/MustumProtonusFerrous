//! Portable port of Wine `dlls/windows.web` (`json_value.c`, `json_array.c`, `json_object.c`, `main.c`).
//!
//! Ported:
//! - The UTF-16 JSON parser, escapes, nested values, number scanning and HRESULT error classification.
//! - JsonValue getters, JsonArray indexed getters, JsonObject named getters and replacement semantics.
//! - The three activation class names and their instance/stub behavior.
//!
//! Skipped:
//! - COM vtables, QueryInterface, reference counts, threads, OS activation and allocation failures.
//! - IInspectable metadata stubs and other unimplemented collection interfaces.
//!
//! Reference quirks that are kept:
//! - Unknown string escapes retain the backslash; `\u` preserves individual UTF-16 code units.
//! - Numbers use the CRT scanner, not JSON number grammar (including `inf`, `nan`, hex and `d` exponents).
//! - A failed whitespace-skipping token match still consumes whitespace.
//!
//! Divergences from C:
//! - Decimal conversion uses Rust's correctly rounded `f64` parser rather than Wine's bounded big-number
//!   conversion; extreme rounding can differ. Hex scanning and binary rounding follow the CRT.
//! - No locale-dependent decimal separator: the default `.` is used. Out-of-memory is not simulated.
//! - `out: bool` models the presence of an output pointer, preserving error precedence. Results
//!   replace output writes (including C's partial output on parse failure). `None` models NULL HSTRING.
//! - Values are owned Rust enums; array/object clones share identity. Scalar COM identity and NULL
//!   IJsonValue entries are not modeled. Collection length/key snapshots are Rust conveniences.
//! - `Rc`-backed values can form cycles through object mutation, as can COM objects.
//! - Parsing, destruction and Debug use the process stack, like C; callers should bound nesting of
//!   untrusted input. Empty non-NULL UTF-16 slices model the C parser buffer, not HSTRING allocation.

use std::{cell::RefCell, collections::BTreeMap, rc::Rc};

mod number;
mod parser;

pub const MODULE: &str = "windows.web.dll";
pub const IMPORTS: &str = "combase";
pub const EXPORT_DECLARATIONS: usize = 6;
pub const STUB_DECLARATIONS: usize = 0;
pub const BUILD_INPUTS: usize = 5;

pub type HResult = u32;
pub const S_OK: HResult = 0;
pub const E_BOUNDS: HResult = 0x8000_000b;
pub const E_ILLEGAL_METHOD_CALL: HResult = 0x8000_000e;
pub const E_NOTIMPL: HResult = 0x8000_4001;
pub const E_NOINTERFACE: HResult = 0x8000_4002;
pub const E_POINTER: HResult = 0x8000_4003;
pub const CLASS_E_CLASSNOTAVAILABLE: HResult = 0x8004_0111;
pub const E_OUTOFMEMORY: HResult = 0x8007_000e;
pub const E_INVALIDARG: HResult = 0x8007_0057;
pub const WEB_E_INVALID_JSON_STRING: HResult = 0x8375_0007;
pub const WEB_E_INVALID_JSON_NUMBER: HResult = 0x8375_0008;
pub const WEB_E_JSON_VALUE_NOT_FOUND: HResult = 0x8375_0009;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(i32)]
pub enum JsonValueType {
    Null,
    Boolean,
    Number,
    String,
    Array,
    Object,
}

#[derive(Debug, Clone)]
pub enum JsonValue {
    Null,
    Boolean(bool),
    Number(f64),
    String(Vec<u16>),
    Array(JsonArray),
    Object(JsonObject),
}

#[derive(Debug, Clone, Default)]
pub struct JsonArray(Rc<RefCell<Vec<JsonValue>>>);
#[derive(Debug, Clone, Default)]
pub struct JsonObject(Rc<RefCell<BTreeMap<Vec<u16>, JsonValue>>>);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActivationFactory {
    JsonArray,
    JsonObject,
    JsonValue,
}

/// Class-name dispatch from `main.c`; wcscmp stops at the first NUL.
pub fn dll_get_activation_factory(name: &[u16]) -> Result<ActivationFactory, HResult> {
    let end = name.iter().position(|c| *c == 0).unwrap_or(name.len());
    let name = String::from_utf16(&name[..end]).map_err(|_| CLASS_E_CLASSNOTAVAILABLE)?;
    match name.as_str() {
        "Windows.Data.Json.JsonArray" => Ok(ActivationFactory::JsonArray),
        "Windows.Data.Json.JsonObject" => Ok(ActivationFactory::JsonObject),
        "Windows.Data.Json.JsonValue" => Ok(ActivationFactory::JsonValue),
        _ => Err(CLASS_E_CLASSNOTAVAILABLE),
    }
}
pub fn dll_get_class_object() -> HResult {
    CLASS_E_CLASSNOTAVAILABLE
}
pub fn activate_instance(kind: ActivationFactory) -> Result<JsonValue, HResult> {
    match kind {
        ActivationFactory::JsonArray => Ok(JsonValue::Array(JsonArray::default())),
        ActivationFactory::JsonObject => Ok(JsonValue::Object(JsonObject::default())),
        ActivationFactory::JsonValue => Err(E_NOTIMPL),
    }
}
pub fn try_parse() -> HResult {
    E_NOTIMPL
}

impl JsonValue {
    pub fn create_boolean(input: bool, out: bool) -> Result<Self, HResult> {
        out.then_some(Self::Boolean(input)).ok_or(E_POINTER)
    }
    pub fn create_number(input: f64, out: bool) -> Result<Self, HResult> {
        out.then_some(Self::Number(input)).ok_or(E_POINTER)
    }
    pub fn create_string(input: Option<&[u16]>, out: bool) -> Result<Self, HResult> {
        out.then(|| Self::String(input.unwrap_or_default().to_vec()))
            .ok_or(E_POINTER)
    }
    pub fn parse(input: Option<&[u16]>, out: bool) -> Result<Self, HResult> {
        if !out {
            return Err(E_POINTER);
        }
        parser::parse(input.ok_or(WEB_E_INVALID_JSON_STRING)?)
    }
    pub fn parse_str(input: &str) -> Result<Self, HResult> {
        Self::parse(Some(&input.encode_utf16().collect::<Vec<_>>()), true)
    }
    pub fn value_type(&self, out: bool) -> Result<JsonValueType, HResult> {
        if !out {
            return Err(E_POINTER);
        }
        Ok(match self {
            Self::Null => JsonValueType::Null,
            Self::Boolean(_) => JsonValueType::Boolean,
            Self::Number(_) => JsonValueType::Number,
            Self::String(_) => JsonValueType::String,
            Self::Array(_) => JsonValueType::Array,
            Self::Object(_) => JsonValueType::Object,
        })
    }
    pub fn stringify(&self) -> HResult {
        E_NOTIMPL
    }
    pub fn get_string(&self, out: bool) -> Result<Vec<u16>, HResult> {
        match self {
            Self::String(s) => out.then(|| s.clone()).ok_or(E_POINTER),
            _ => Err(E_ILLEGAL_METHOD_CALL),
        }
    }
    pub fn get_number(&self, out: bool) -> Result<f64, HResult> {
        match self {
            Self::Number(n) => out.then_some(*n).ok_or(E_POINTER),
            _ => Err(E_ILLEGAL_METHOD_CALL),
        }
    }
    pub fn get_boolean(&self, out: bool) -> Result<bool, HResult> {
        match self {
            Self::Boolean(b) => out.then_some(*b).ok_or(E_POINTER),
            _ => Err(E_ILLEGAL_METHOD_CALL),
        }
    }
    pub fn get_array(&self, out: bool) -> Result<JsonArray, HResult> {
        if !out {
            return Err(E_POINTER);
        }
        match self {
            Self::Array(a) => Ok(a.clone()),
            _ => Err(E_ILLEGAL_METHOD_CALL),
        }
    }
    pub fn get_object(&self, out: bool) -> Result<JsonObject, HResult> {
        if !out {
            return Err(E_POINTER);
        }
        match self {
            Self::Object(o) => Ok(o.clone()),
            _ => Err(E_ILLEGAL_METHOD_CALL),
        }
    }
}

impl JsonArray {
    pub fn len(&self) -> usize {
        self.0.borrow().len()
    }
    pub fn is_empty(&self) -> bool {
        self.0.borrow().is_empty()
    }
    pub fn ptr_eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
    fn push(&self, value: JsonValue) {
        self.0.borrow_mut().push(value);
    }
    pub fn get_at(&self, index: usize, out: bool) -> Result<JsonValue, HResult> {
        if !out {
            return Err(E_INVALIDARG);
        }
        self.0.borrow().get(index).cloned().ok_or(E_BOUNDS)
    }
    pub fn get_object_at(&self, index: usize, out: bool) -> Result<JsonObject, HResult> {
        self.get_at(index, out)?.get_object(true)
    }
    pub fn get_array_at(&self, index: usize, out: bool) -> Result<JsonArray, HResult> {
        self.get_at(index, out)?.get_array(true)
    }
    pub fn get_string_at(&self, index: usize, out: bool) -> Result<Vec<u16>, HResult> {
        self.get_at(index, out)?.get_string(true)
    }
    pub fn get_number_at(&self, index: usize, out: bool) -> Result<f64, HResult> {
        self.get_at(index, out)?.get_number(true)
    }
    pub fn get_boolean_at(&self, index: usize, out: bool) -> Result<bool, HResult> {
        self.get_at(index, out)?.get_boolean(true)
    }
}

impl JsonObject {
    pub fn len(&self) -> usize {
        self.0.borrow().len()
    }
    pub fn is_empty(&self) -> bool {
        self.0.borrow().is_empty()
    }
    pub fn ptr_eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
    pub fn keys(&self) -> Vec<Vec<u16>> {
        self.0.borrow().keys().cloned().collect()
    }
    pub fn set_named_value(&self, name: Option<&[u16]>, value: JsonValue) -> HResult {
        self.0
            .borrow_mut()
            .insert(name.unwrap_or_default().to_vec(), value);
        S_OK
    }
    pub fn get_named_value(&self, name: Option<&[u16]>, out: bool) -> Result<JsonValue, HResult> {
        if !out {
            return Err(E_POINTER);
        }
        self.0
            .borrow()
            .get(name.unwrap_or_default())
            .cloned()
            .ok_or(WEB_E_JSON_VALUE_NOT_FOUND)
    }
    pub fn get_named_object(&self, name: Option<&[u16]>, out: bool) -> Result<JsonObject, HResult> {
        if !out {
            return Err(E_POINTER);
        }
        self.get_named_value(name, true)?.get_object(true)
    }
    pub fn get_named_array(&self, name: Option<&[u16]>, out: bool) -> Result<JsonArray, HResult> {
        if !out {
            return Err(E_POINTER);
        }
        self.get_named_value(name, true)?.get_array(true)
    }
    pub fn get_named_string(&self, name: Option<&[u16]>, out: bool) -> Result<Vec<u16>, HResult> {
        if !out {
            return Err(E_POINTER);
        }
        self.get_named_value(name, true)?.get_string(true)
    }
    pub fn get_named_number(&self, name: Option<&[u16]>, out: bool) -> Result<f64, HResult> {
        if !out {
            return Err(E_POINTER);
        }
        self.get_named_value(name, true)?.get_number(true)
    }
    pub fn get_named_boolean(&self, name: Option<&[u16]>, out: bool) -> Result<bool, HResult> {
        if !out {
            return Err(E_POINTER);
        }
        self.get_named_value(name, true)?.get_boolean(true)
    }
}

#[cfg(test)]
mod edge_checks;
