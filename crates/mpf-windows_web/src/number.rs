//! Default-locale Wine CRT number scanning used by json_value.c's wcstold call.
use crate::{HResult, WEB_E_INVALID_JSON_NUMBER};
const EOF: u16 = 0xffff;

pub(super) fn hex_digit(c: u16) -> Option<u8> {
    match c {
        48..=57 => Some((c - 48) as u8),
        65..=70 => Some((c - 55) as u8),
        97..=102 => Some((c - 87) as u8),
        _ => None,
    }
}
struct Cursor<'a> {
    text: &'a [u16],
    pos: usize,
}
impl Cursor<'_> {
    fn get(&mut self) -> u16 {
        match self.text.get(self.pos) {
            Some(&c) if c != 0 => {
                self.pos += 1;
                c
            }
            _ => EOF,
        }
    }
    fn unget(&mut self) {
        self.pos = self.pos.saturating_sub(1);
    }
    fn put_back(&mut self, c: u16) {
        if c != EOF {
            self.unget();
        }
    }
    fn exponent(&mut self) -> i32 {
        let mut c = self.get();
        let signed = matches!(c, 43 | 45);
        let sign = if c == 45 { -1 } else { 1 };
        if signed {
            c = self.get();
        }
        if !matches!(c, 48..=57) {
            self.put_back(c);
            if signed {
                self.unget();
            }
            self.unget();
            return 0;
        }
        let mut exp = 0i32;
        while matches!(c, 48..=57) {
            exp = exp.saturating_mul(10).saturating_add(i32::from(c - 48));
            c = self.get();
        }
        self.put_back(c);
        exp * sign
    }
}

pub(super) fn scan(text: &[u16]) -> Result<(f64, usize), HResult> {
    let mut cursor = Cursor { text, pos: 0 };
    while text.get(cursor.pos).is_some_and(|c| matches!(c, 9..=13 | 32 | 0x85 | 0xa0 | 0x1680 | 0x2000..=0x200a | 0x2028 | 0x2029 | 0x202f | 0x205f | 0x3000)) { cursor.pos += 1; }
    let begin = cursor.pos;
    let value = parse(&mut cursor)?;
    Ok((value, if cursor.pos == begin { 0 } else { cursor.pos }))
}

fn parse(cursor: &mut Cursor<'_>) -> Result<f64, HResult> {
    let mut c = cursor.get();
    let signed = matches!(c, 43 | 45);
    let negative = c == 45;
    if signed {
        c = cursor.get();
    }
    let word: &[u8] = match c {
        73 | 105 => b"infinity",
        78 | 110 => b"nan",
        _ => b"",
    };
    if !word.is_empty() {
        let mut matched = 0;
        while word
            .get(matched)
            .is_some_and(|b| c == u16::from(*b) || c == u16::from(b.to_ascii_uppercase()))
        {
            matched += 1;
            c = cursor.get();
        }
        let keep = if matched >= 8 {
            8
        } else if matched >= 3 {
            3
        } else {
            0
        };
        cursor.put_back(c);
        for _ in keep..matched {
            cursor.unget();
        }
        if keep == 0 {
            if signed {
                cursor.unget();
            }
            return Ok(0.0);
        }
        return Ok(if word == b"infinity" {
            if negative {
                f64::NEG_INFINITY
            } else {
                f64::INFINITY
            }
        } else {
            f64::from_bits(if negative { u64::MAX } else { i64::MAX as u64 })
        });
    }
    let mut found = false;
    if c == 48 {
        found = true;
        c = cursor.get();
        if matches!(c, 88 | 120) {
            return hex(cursor, negative);
        }
    }
    let mut digits = String::new();
    let mut dp = 0i32;
    while c == 48 {
        found = true;
        c = cursor.get();
    }
    while matches!(c, 48..=57) {
        found = true;
        digits.push(c as u8 as char);
        dp = dp.saturating_add(1);
        c = cursor.get();
    }
    let point = c == 46;
    if point {
        c = cursor.get();
    }
    if digits.is_empty() {
        while c == 48 {
            found = true;
            dp = dp.saturating_sub(1);
            c = cursor.get();
        }
    }
    while matches!(c, 48..=57) {
        found = true;
        digits.push(c as u8 as char);
        c = cursor.get();
    }
    if !found {
        cursor.put_back(c);
        if point {
            cursor.unget();
        }
        if signed {
            cursor.unget();
        }
        return Ok(0.0);
    }
    if matches!(c, 69 | 101 | 68 | 100) {
        dp = dp.saturating_add(cursor.exponent());
    } else {
        cursor.put_back(c);
    }
    if digits.is_empty() {
        return Ok(if negative { -0.0 } else { 0.0 });
    }
    let normalized = format!("{}0.{}e{}", if negative { "-" } else { "" }, digits, dp);
    // The normalized text is always valid float syntax; NaN would be rejected below anyway.
    let value = normalized.parse::<f64>().unwrap_or(f64::NAN);
    if !value.is_finite() || value == 0.0 {
        return Err(WEB_E_INVALID_JSON_NUMBER);
    }
    Ok(value)
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Round {
    Zero,
    Down,
    Even,
    Up,
}
fn round_hex(round: Round, digit: u8) -> Round {
    if digit == 0 && round == Round::Zero {
        Round::Zero
    } else if digit < 8 {
        Round::Down
    } else if digit == 8 && round == Round::Zero {
        Round::Even
    } else {
        Round::Up
    }
}
fn round_bit(round: Round, bit: u64) -> Round {
    if bit == 0 && round == Round::Zero {
        Round::Zero
    } else if bit == 0 {
        Round::Down
    } else if round == Round::Zero {
        Round::Even
    } else {
        Round::Up
    }
}
fn hex(cursor: &mut Cursor<'_>, negative: bool) -> Result<f64, HResult> {
    let mut c = cursor.get();
    let mut found = false;
    let mut mantissa = 0u64;
    let mut exp = 0i32;
    let mut round = Round::Zero;
    // fpnum_parse16 passes WCHAR to hex2int(char), truncating to its low byte.
    while mantissa < u64::MAX / 16 {
        let Some(digit) = hex_digit(c & 255) else {
            break;
        };
        found = true;
        mantissa = mantissa * 16 + u64::from(digit);
        c = cursor.get();
    }
    while let Some(digit) = hex_digit(c & 255) {
        exp = exp.saturating_add(4);
        round = round_hex(round, digit);
        c = cursor.get();
    }
    let point = c == 46;
    if point {
        c = cursor.get();
    } else if !found {
        cursor.put_back(c);
        cursor.unget();
        return Ok(0.0);
    }
    while mantissa <= u64::MAX / 16 {
        let Some(digit) = hex_digit(c & 255) else {
            break;
        };
        found = true;
        mantissa = mantissa * 16 + u64::from(digit);
        exp = exp.saturating_sub(4);
        c = cursor.get();
    }
    while let Some(digit) = hex_digit(c & 255) {
        round = round_hex(round, digit);
        c = cursor.get();
    }
    if !found {
        // Reaching here with no digits implies the decimal point was consumed (found_dp in C).
        cursor.put_back(c);
        cursor.unget();
        cursor.unget();
        return Ok(0.0);
    }
    if matches!(c, 80 | 112) {
        exp = exp.saturating_add(cursor.exponent());
    }
    // Unlike decimal scanning, Wine's hex branch does not unget a non-exponent delimiter.
    binary(negative, mantissa, exp, round)
}

fn binary(
    negative: bool,
    mut mantissa: u64,
    mut exp: i32,
    mut round: Round,
) -> Result<f64, HResult> {
    let sign = u64::from(negative) << 63;
    if mantissa == 0 {
        return Ok(f64::from_bits(sign));
    }
    if !(-2048..=2048).contains(&exp) {
        return Err(WEB_E_INVALID_JSON_NUMBER);
    }
    exp += 52;
    while mantissa < 1 << 52 {
        mantissa <<= 1;
        exp -= 1;
    }
    while mantissa >= 1 << 53 {
        round = round_bit(round, mantissa & 1);
        mantissa >>= 1;
        exp += 1;
    }
    exp += 1023;
    if exp <= 0 {
        round = round_bit(round, mantissa & 1);
        mantissa >>= 1;
    }
    while mantissa != 0 && exp < 0 {
        round = round_bit(round, mantissa & 1);
        mantissa >>= 1;
        exp += 1;
    }
    if round == Round::Up || (round == Round::Even && mantissa & 1 != 0) {
        mantissa += 1;
        if mantissa == 1 << 52 {
            exp += 1;
        } else if mantissa >= 1 << 53 {
            exp += 1;
            mantissa >>= 1;
        }
    }
    if exp >= 2047 || mantissa == 0 || exp < 0 {
        return Err(WEB_E_INVALID_JSON_NUMBER);
    }
    Ok(f64::from_bits(
        sign | (exp as u64) << 52 | mantissa & ((1 << 52) - 1),
    ))
}
