//! Number and text formats that match the original tool byte for byte.
//!
//! The original prints floats with Python rules: `repr` in JSON, `%g` for
//! labels, and its own "4 significant places" rule for times. Rust's float
//! formatting is correctly rounded, so each rule is built from `{:e}` and `{:.N}`.

use std::collections::BTreeMap;

/// Split a finite, nonzero value into its shortest round-trip digits and the
/// decimal exponent of the first digit (value = d.ddd x 10^exp).
fn shortest_digits(v: f64) -> (String, i32) {
    let s = format!("{:e}", v.abs());
    let (mant, exp) = match s.split_once('e') {
        Some(parts) => parts,
        None => (s.as_str(), "0"),
    };
    let digits: String = mant.chars().filter(|c| *c != '.').collect();
    let exp: i32 = exp.parse().unwrap_or(0);
    (digits, exp)
}

/// Python `repr(float)`: shortest round-trip digits, exponent form below 1e-4
/// or from 1e16 on, and a ".0" on whole numbers.
pub fn py_repr(v: f64) -> String {
    if v.is_nan() {
        return "nan".to_string();
    }
    if v.is_infinite() {
        return if v > 0.0 { "inf".to_string() } else { "-inf".to_string() };
    }
    if v == 0.0 {
        return if v.is_sign_negative() { "-0.0".to_string() } else { "0.0".to_string() };
    }
    let sign = if v < 0.0 { "-" } else { "" };
    let (digits, exp) = shortest_digits(v);
    if exp < -4 || exp >= 16 {
        let mut mant = digits[..1].to_string();
        if digits.len() > 1 {
            mant.push('.');
            mant.push_str(&digits[1..]);
        }
        let esign = if exp < 0 { '-' } else { '+' };
        format!("{}{}e{}{:02}", sign, mant, esign, exp.abs())
    } else if exp < 0 {
        let zeros = "0".repeat((-exp - 1) as usize);
        format!("{}0.{}{}", sign, zeros, digits)
    } else {
        let int_len = (exp + 1) as usize;
        if digits.len() <= int_len {
            let pad = "0".repeat(int_len - digits.len());
            format!("{}{}{}.0", sign, digits, pad)
        } else {
            format!("{}{}.{}", sign, &digits[..int_len], &digits[int_len..])
        }
    }
}

fn strip_trailing_zeros(s: &str) -> String {
    if s.contains('.') {
        s.trim_end_matches('0').trim_end_matches('.').to_string()
    } else {
        s.to_string()
    }
}

/// Python `f"{v:g}"`: 6 significant places, trailing zeros removed.
/// The tool uses it for time and percent labels ("2000", "2.5", "1e-05").
pub fn g_label(v: f64) -> String {
    if v.is_nan() {
        return "nan".to_string();
    }
    if v.is_infinite() {
        return if v > 0.0 { "inf".to_string() } else { "-inf".to_string() };
    }
    if v == 0.0 {
        return if v.is_sign_negative() { "-0".to_string() } else { "0".to_string() };
    }
    let s = format!("{:.5e}", v);
    let (mant, exp) = match s.split_once('e') {
        Some(parts) => parts,
        None => (s.as_str(), "0"),
    };
    let exp: i32 = exp.parse().unwrap_or(0);
    if exp < -4 || exp >= 6 {
        let esign = if exp < 0 { '-' } else { '+' };
        format!("{}e{}{:02}", strip_trailing_zeros(mant), esign, exp.abs())
    } else {
        let prec = (5 - exp) as usize;
        strip_trailing_zeros(&format!("{:.*}", prec, v))
    }
}

/// Four significant places without exponent form (text report times).
pub fn sig4(v: f64) -> String {
    if v == 0.0 || !v.is_finite() {
        return g_label(v);
    }
    let d = 3 - v.abs().log10().floor() as i32;
    if d >= 0 {
        format!("{:.*}", d as usize, v)
    } else {
        // Round to a multiple of 10^-d; that is 4 significant places here.
        let rounded: f64 = format!("{:.3e}", v).parse().unwrap_or(v);
        format!("{:.0}", rounded)
    }
}

/// Round to 6 significant places (the JSON report rule).
pub fn round6(v: f64) -> f64 {
    if !v.is_finite() {
        return v;
    }
    format!("{:.5e}", v).parse().unwrap_or(v)
}

/// Python `repr(str)` for the text of a CSV cell in a message.
pub fn py_str_repr(s: &str) -> String {
    let quote = if s.contains('\'') && !s.contains('"') { '"' } else { '\'' };
    let mut out = String::new();
    out.push(quote);
    for c in s.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            _ => {
                if c == quote {
                    out.push('\\');
                    out.push(c);
                } else if (c as u32) < 0x20 || c as u32 == 0x7f {
                    out.push_str(&format!("\\x{:02x}", c as u32));
                } else {
                    out.push(c);
                }
            }
        }
    }
    out.push(quote);
    out
}

/// A JSON value. Objects keep their keys sorted, as `json.dumps(sort_keys=True)` does.
#[derive(Debug, Clone, PartialEq)]
pub enum Json {
    Null,
    Int(i64),
    Num(f64),
    Str(String),
    Arr(Vec<Json>),
    Obj(BTreeMap<String, Json>),
}

fn json_string(s: &str) -> String {
    let mut out = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\u{8}' => out.push_str("\\b"),
            '\u{c}' => out.push_str("\\f"),
            _ => {
                if c < ' ' || c > '~' {
                    // ASCII output only, as with ensure_ascii.
                    let mut buf = [0u16; 2];
                    for unit in c.encode_utf16(&mut buf).iter() {
                        out.push_str(&format!("\\u{:04x}", unit));
                    }
                } else {
                    out.push(c);
                }
            }
        }
    }
    out.push('"');
    out
}

fn json_number(v: f64) -> String {
    if v.is_nan() {
        "NaN".to_string()
    } else if v.is_infinite() {
        if v > 0.0 {
            "Infinity".to_string()
        } else {
            "-Infinity".to_string()
        }
    } else {
        py_repr(v)
    }
}

fn write_json(value: &Json, indent: usize, out: &mut String) {
    match value {
        Json::Null => out.push_str("null"),
        Json::Int(i) => out.push_str(&i.to_string()),
        Json::Num(v) => out.push_str(&json_number(*v)),
        Json::Str(s) => out.push_str(&json_string(s)),
        Json::Arr(items) => {
            if items.is_empty() {
                out.push_str("[]");
                return;
            }
            out.push_str("[\n");
            for (i, item) in items.iter().enumerate() {
                if i > 0 {
                    out.push_str(",\n");
                }
                out.push_str(&" ".repeat(indent + 2));
                write_json(item, indent + 2, out);
            }
            out.push('\n');
            out.push_str(&" ".repeat(indent));
            out.push(']');
        }
        Json::Obj(map) => {
            if map.is_empty() {
                out.push_str("{}");
                return;
            }
            out.push_str("{\n");
            for (i, (key, item)) in map.iter().enumerate() {
                if i > 0 {
                    out.push_str(",\n");
                }
                out.push_str(&" ".repeat(indent + 2));
                out.push_str(&json_string(key));
                out.push_str(": ");
                write_json(item, indent + 2, out);
            }
            out.push('\n');
            out.push_str(&" ".repeat(indent));
            out.push('}');
        }
    }
}

/// Write the value with 2-space indent and sorted keys.
pub fn to_json(value: &Json) -> String {
    let mut out = String::new();
    write_json(value, 0, &mut out);
    out
}
