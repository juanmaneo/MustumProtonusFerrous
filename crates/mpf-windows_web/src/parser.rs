use crate::{number, HResult, JsonArray, JsonObject, JsonValue, WEB_E_INVALID_JSON_STRING};

pub(super) fn parse(input: &[u16]) -> Result<JsonValue, HResult> {
    let mut parser = Parser { input, pos: 0 };
    let value = parser.value()?;
    parser.take("", true);
    if parser.pos != input.len() {
        return Err(WEB_E_INVALID_JSON_STRING);
    }
    Ok(value)
}

struct Parser<'a> {
    input: &'a [u16],
    pos: usize,
}
impl Parser<'_> {
    fn peek(&self) -> Option<u16> {
        self.input.get(self.pos).copied()
    }
    fn take(&mut self, token: &str, skip: bool) -> bool {
        if skip {
            while let Some(c) = self.peek() {
                // wcschr also matches the terminating NUL; json_buffer_next consumes it,
                // but returns zero, ending this whitespace loop.
                if !matches!(c, 0 | 9 | 10 | 13 | 32) {
                    break;
                }
                self.pos += 1;
                if c == 0 {
                    break;
                }
            }
        }
        if !self.input[self.pos..]
            .iter()
            .copied()
            .zip(token.bytes())
            .all(|(a, b)| a == u16::from(b))
            || self.input.len() - self.pos < token.len()
        {
            return false;
        }
        self.pos += token.len();
        true
    }
    fn require(&mut self, token: &str, skip: bool) -> Result<(), HResult> {
        if self.take(token, skip) {
            Ok(())
        } else {
            Err(WEB_E_INVALID_JSON_STRING)
        }
    }
    fn string(&mut self) -> Result<Vec<u16>, HResult> {
        if self.peek().is_none() {
            return Err(WEB_E_INVALID_JSON_STRING);
        }
        let mut text = Vec::new();
        while let Some(c) = self.peek() {
            if c == 34 {
                break;
            }
            if self.take("\\u", false) {
                let mut unit = 0;
                for _ in 0..4 {
                    let digit = self
                        .peek()
                        .and_then(number::hex_digit)
                        .ok_or(WEB_E_INVALID_JSON_STRING)?;
                    self.pos += 1;
                    unit = (unit << 4) | u16::from(digit);
                }
                text.push(unit);
            } else {
                let mut escaped = false;
                for (token, unit) in [
                    ("\\\"", 34),
                    ("\\\\", 92),
                    ("\\/", 47),
                    ("\\b", 8),
                    ("\\f", 12),
                    ("\\n", 10),
                    ("\\r", 13),
                    ("\\t", 9),
                ] {
                    if self.take(token, false) {
                        text.push(unit);
                        escaped = true;
                        break;
                    }
                }
                if !escaped {
                    if c < 32 {
                        return Err(WEB_E_INVALID_JSON_STRING);
                    }
                    text.push(c);
                    self.pos += 1;
                }
            }
        }
        self.require("\"", false)?;
        Ok(text)
    }
    fn value(&mut self) -> Result<JsonValue, HResult> {
        Ok(if self.take("null", true) {
            JsonValue::Null
        } else if self.take("true", true) {
            JsonValue::Boolean(true)
        } else if self.take("false", true) {
            JsonValue::Boolean(false)
        } else if self.take("\"", true) {
            JsonValue::String(self.string()?)
        } else if self.take("[", true) {
            let array = JsonArray::default();
            while self.peek().is_some_and(|c| c != 93) {
                array.push(self.value()?);
                if !self.take(",", true) {
                    break;
                }
                if self.take("]", true) {
                    return Err(WEB_E_INVALID_JSON_STRING);
                }
            }
            self.require("]", true)?;
            JsonValue::Array(array)
        } else if self.take("{", true) {
            let object = JsonObject::default();
            while self.peek().is_some_and(|c| c != 125) {
                self.require("\"", true)?;
                let key = self.string()?;
                self.require(":", true)?;
                object.set_named_value(Some(&key), self.value()?);
                if !self.take(",", true) {
                    break;
                }
                if self.take("}", true) {
                    return Err(WEB_E_INVALID_JSON_STRING);
                }
            }
            self.require("}", true)?;
            JsonValue::Object(object)
        } else {
            let (value, used) = number::scan(&self.input[self.pos..])?;
            self.pos += used;
            JsonValue::Number(value)
        })
    }
}
