//! Minimal JSON parser.
//!
//! Parses the exact subset of JSON we need for config.json. Purely safe Rust,
//! no external crate. Supports: `null`, booleans, integers, floats, strings
//! (with escapes), arrays, objects. Surrogate pair decoding in `\u` escapes.
//!
//! Error messages carry byte offsets to aid config debugging.

use std::collections::BTreeMap;
use std::fmt;

#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    Null,
    Bool(bool),
    Int(i64),
    Float(f64),
    String(String),
    Array(Vec<Value>),
    Object(BTreeMap<String, Value>),
}

impl Value {
    pub fn as_str(&self) -> Option<&str> {
        match self { Value::String(s) => Some(s), _ => None }
    }
    pub fn as_i64(&self) -> Option<i64> {
        match self {
            Value::Int(i) => Some(*i),
            Value::Float(f) if f.fract() == 0.0 => Some(*f as i64),
            _ => None,
        }
    }
    pub fn as_bool(&self) -> Option<bool> {
        match self { Value::Bool(b) => Some(*b), _ => None }
    }
    pub fn as_array(&self) -> Option<&[Value]> {
        match self { Value::Array(v) => Some(v), _ => None }
    }
    pub fn as_object(&self) -> Option<&BTreeMap<String, Value>> {
        match self { Value::Object(m) => Some(m), _ => None }
    }
    pub fn get(&self, key: &str) -> Option<&Value> {
        self.as_object().and_then(|m| m.get(key))
    }
    pub fn is_null(&self) -> bool { matches!(self, Value::Null) }
}

#[derive(Debug)]
pub struct JsonError {
    pub message: String,
    pub offset: usize,
}

impl fmt::Display for JsonError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "JSON error at offset {}: {}", self.offset, self.message)
    }
}

impl std::error::Error for JsonError {}

pub fn parse(input: &str) -> Result<Value, JsonError> {
    let mut p = Parser { bytes: input.as_bytes(), pos: 0 };
    p.skip_ws();
    let v = p.parse_value()?;
    p.skip_ws();
    if p.pos < p.bytes.len() {
        return Err(p.err("trailing content after JSON value"));
    }
    Ok(v)
}

/// `s` as a JSON string literal, quotes included.
pub fn quote(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for c in s.chars() {
        match c {
            '"'  => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c    => out.push(c),
        }
    }
    out.push('"');
    out
}

struct Parser<'a> {
    bytes: &'a [u8],
    pos: usize,
}

impl<'a> Parser<'a> {
    fn err<S: Into<String>>(&self, msg: S) -> JsonError {
        JsonError { message: msg.into(), offset: self.pos }
    }

    fn peek(&self) -> Option<u8> { self.bytes.get(self.pos).copied() }

    fn advance(&mut self) -> Option<u8> {
        let b = self.peek()?;
        self.pos += 1;
        Some(b)
    }

    fn skip_ws(&mut self) {
        while let Some(b) = self.peek() {
            match b {
                b' ' | b'\t' | b'\n' | b'\r' => { self.pos += 1; }
                _ => break,
            }
        }
    }

    fn expect(&mut self, expected: u8) -> Result<(), JsonError> {
        match self.peek() {
            Some(b) if b == expected => { self.pos += 1; Ok(()) }
            Some(b) => Err(self.err(format!("expected '{}', found '{}'", expected as char, b as char))),
            None => Err(self.err(format!("expected '{}', end of input", expected as char))),
        }
    }

    fn parse_value(&mut self) -> Result<Value, JsonError> {
        self.skip_ws();
        match self.peek() {
            Some(b'"') => self.parse_string().map(Value::String),
            Some(b'{') => self.parse_object(),
            Some(b'[') => self.parse_array(),
            Some(b't') | Some(b'f') => self.parse_bool(),
            Some(b'n') => self.parse_null(),
            Some(b) if b == b'-' || b.is_ascii_digit() => self.parse_number(),
            Some(b) => Err(self.err(format!("unexpected character '{}'", b as char))),
            None => Err(self.err("unexpected end of input")),
        }
    }

    fn parse_null(&mut self) -> Result<Value, JsonError> {
        self.match_keyword(b"null")?;
        Ok(Value::Null)
    }

    fn parse_bool(&mut self) -> Result<Value, JsonError> {
        if self.peek() == Some(b't') {
            self.match_keyword(b"true")?;
            Ok(Value::Bool(true))
        } else {
            self.match_keyword(b"false")?;
            Ok(Value::Bool(false))
        }
    }

    fn match_keyword(&mut self, kw: &[u8]) -> Result<(), JsonError> {
        if self.bytes.get(self.pos..self.pos + kw.len()) == Some(kw) {
            self.pos += kw.len();
            Ok(())
        } else {
            Err(self.err(format!("expected '{}'", std::str::from_utf8(kw).unwrap_or(""))))
        }
    }

    fn parse_string(&mut self) -> Result<String, JsonError> {
        self.expect(b'"')?;
        let mut out = String::new();
        loop {
            let b = self.advance().ok_or_else(|| self.err("unterminated string"))?;
            match b {
                b'"' => return Ok(out),
                b'\\' => {
                    let esc = self.advance().ok_or_else(|| self.err("bad escape"))?;
                    match esc {
                        b'"'  => out.push('"'),
                        b'\\' => out.push('\\'),
                        b'/'  => out.push('/'),
                        b'b'  => out.push('\u{0008}'),
                        b'f'  => out.push('\u{000C}'),
                        b'n'  => out.push('\n'),
                        b'r'  => out.push('\r'),
                        b't'  => out.push('\t'),
                        b'u'  => {
                            let code = self.parse_hex4()?;
                            // Handle UTF-16 surrogate pairs.
                            if (0xD800..=0xDBFF).contains(&code) {
                                // High surrogate; expect \uXXXX next as low surrogate.
                                if self.peek() == Some(b'\\') {
                                    self.pos += 1;
                                    self.expect(b'u')?;
                                    let low = self.parse_hex4()?;
                                    if !(0xDC00..=0xDFFF).contains(&low) {
                                        return Err(self.err("expected low surrogate"));
                                    }
                                    let scalar = 0x10000
                                        + (((code - 0xD800) as u32) << 10)
                                        + (low - 0xDC00) as u32;
                                    match char::from_u32(scalar) {
                                        Some(c) => out.push(c),
                                        None => return Err(self.err("invalid code point from surrogate pair")),
                                    }
                                } else {
                                    return Err(self.err("lone high surrogate"));
                                }
                            } else if let Some(c) = char::from_u32(code as u32) {
                                out.push(c);
                            } else {
                                return Err(self.err("invalid unicode escape"));
                            }
                        }
                        other => return Err(self.err(format!("unknown escape '\\{}'", other as char))),
                    }
                }
                // Raw byte: append as-is, but validate UTF-8 decode by building char.
                b if b < 0x80 => out.push(b as char),
                b => {
                    // Multi-byte UTF-8: consume the continuation bytes.
                    let len = if b & 0xE0 == 0xC0 { 2 }
                              else if b & 0xF0 == 0xE0 { 3 }
                              else if b & 0xF8 == 0xF0 { 4 }
                              else { return Err(self.err("invalid UTF-8 lead byte")); };
                    let start = self.pos - 1;
                    let end = start + len;
                    if end > self.bytes.len() {
                        return Err(self.err("truncated UTF-8 sequence"));
                    }
                    let slice = &self.bytes[start..end];
                    let s = std::str::from_utf8(slice)
                        .map_err(|_| self.err("invalid UTF-8 in string"))?;
                    out.push_str(s);
                    self.pos = end;
                }
            }
        }
    }

    fn parse_hex4(&mut self) -> Result<u16, JsonError> {
        if self.pos + 4 > self.bytes.len() {
            return Err(self.err("short \\u escape"));
        }
        let hex = &self.bytes[self.pos..self.pos + 4];
        let s = std::str::from_utf8(hex).map_err(|_| self.err("non-ASCII in \\u escape"))?;
        let v = u16::from_str_radix(s, 16).map_err(|_| self.err("bad hex in \\u escape"))?;
        self.pos += 4;
        Ok(v)
    }

    fn parse_number(&mut self) -> Result<Value, JsonError> {
        let start = self.pos;
        if self.peek() == Some(b'-') { self.pos += 1; }
        while matches!(self.peek(), Some(b) if b.is_ascii_digit()) { self.pos += 1; }
        let mut is_float = false;
        if self.peek() == Some(b'.') {
            is_float = true;
            self.pos += 1;
            while matches!(self.peek(), Some(b) if b.is_ascii_digit()) { self.pos += 1; }
        }
        if matches!(self.peek(), Some(b'e') | Some(b'E')) {
            is_float = true;
            self.pos += 1;
            if matches!(self.peek(), Some(b'+') | Some(b'-')) { self.pos += 1; }
            while matches!(self.peek(), Some(b) if b.is_ascii_digit()) { self.pos += 1; }
        }
        let s = std::str::from_utf8(&self.bytes[start..self.pos]).unwrap();
        if is_float {
            let f: f64 = s.parse().map_err(|_| self.err("bad float literal"))?;
            Ok(Value::Float(f))
        } else {
            let i: i64 = s.parse().map_err(|_| self.err("bad integer literal"))?;
            Ok(Value::Int(i))
        }
    }

    fn parse_array(&mut self) -> Result<Value, JsonError> {
        self.expect(b'[')?;
        self.skip_ws();
        let mut out = Vec::new();
        if self.peek() == Some(b']') { self.pos += 1; return Ok(Value::Array(out)); }
        loop {
            out.push(self.parse_value()?);
            self.skip_ws();
            match self.peek() {
                Some(b',') => { self.pos += 1; self.skip_ws(); }
                Some(b']') => { self.pos += 1; return Ok(Value::Array(out)); }
                Some(b) => return Err(self.err(format!("expected ',' or ']', found '{}'", b as char))),
                None => return Err(self.err("unterminated array")),
            }
        }
    }

    fn parse_object(&mut self) -> Result<Value, JsonError> {
        self.expect(b'{')?;
        self.skip_ws();
        let mut map = BTreeMap::new();
        if self.peek() == Some(b'}') { self.pos += 1; return Ok(Value::Object(map)); }
        loop {
            self.skip_ws();
            let key = self.parse_string()?;
            self.skip_ws();
            self.expect(b':')?;
            let value = self.parse_value()?;
            map.insert(key, value);
            self.skip_ws();
            match self.peek() {
                Some(b',') => { self.pos += 1; self.skip_ws(); }
                Some(b'}') => { self.pos += 1; return Ok(Value::Object(map)); }
                Some(b) => return Err(self.err(format!("expected ',' or '}}', found '{}'", b as char))),
                None => return Err(self.err("unterminated object")),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quoted_text_parses_back() {
        for s in ["", r#"a"b\c"#, "line\nتجربة\t\u{1}"] {
            assert_eq!(parse(&quote(s)).unwrap().as_str(), Some(s));
        }
    }

    #[test]
    fn parse_null() {
        assert_eq!(parse("null").unwrap(), Value::Null);
    }

    #[test]
    fn parse_bools() {
        assert_eq!(parse("true").unwrap(), Value::Bool(true));
        assert_eq!(parse("false").unwrap(), Value::Bool(false));
    }

    #[test]
    fn parse_numbers() {
        assert_eq!(parse("42").unwrap(), Value::Int(42));
        assert_eq!(parse("-17").unwrap(), Value::Int(-17));
        assert_eq!(parse("1.5").unwrap(), Value::Float(1.5));
    }

    #[test]
    fn parse_strings_with_escapes() {
        assert_eq!(parse(r#""hello""#).unwrap().as_str(), Some("hello"));
        assert_eq!(parse(r#""a\nb""#).unwrap().as_str(), Some("a\nb"));
        assert_eq!(parse(r#""quote: \"x\"""#).unwrap().as_str(), Some("quote: \"x\""));
        assert_eq!(parse(r#""unicode: \u00E9""#).unwrap().as_str(), Some("unicode: \u{00E9}"));
    }

    #[test]
    fn parse_arrays() {
        let v = parse("[1, 2, 3]").unwrap();
        let arr = v.as_array().unwrap();
        assert_eq!(arr.len(), 3);
        assert_eq!(arr[0].as_i64(), Some(1));
    }

    #[test]
    fn parse_objects() {
        let v = parse(r#"{"key": "value", "n": 42}"#).unwrap();
        assert_eq!(v.get("key").and_then(Value::as_str), Some("value"));
        assert_eq!(v.get("n").and_then(Value::as_i64), Some(42));
    }

    #[test]
    fn parse_nested() {
        let src = r#"{
            "name": "ClaudeProjectsMenu",
            "tags": ["a", "b"],
            "nested": { "x": true, "y": null }
        }"#;
        let v = parse(src).unwrap();
        assert_eq!(v.get("name").and_then(Value::as_str), Some("ClaudeProjectsMenu"));
        assert_eq!(v.get("tags").and_then(Value::as_array).map(|a| a.len()), Some(2));
        assert_eq!(v.get("nested").and_then(|n| n.get("x")).and_then(Value::as_bool), Some(true));
    }

    #[test]
    fn parse_trailing_content_is_error() {
        assert!(parse(r#"{"a":1} extra"#).is_err());
    }

    #[test]
    fn parse_empty_object_and_array() {
        assert!(matches!(parse("{}").unwrap(), Value::Object(m) if m.is_empty()));
        assert!(matches!(parse("[]").unwrap(), Value::Array(a) if a.is_empty()));
    }
}
