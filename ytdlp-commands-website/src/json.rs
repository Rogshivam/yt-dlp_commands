use std::collections::HashMap;

/// Minimal JSON string escaper for building responses without external crates.
pub fn escape_str(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => {
                out.push_str(&format!("\\u{:04x}", c as u32));
            }
            c => out.push(c),
        }
    }
    out
}

pub fn quote(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    out.push_str(&escape_str(s));
    out.push('"');
    out
}

#[derive(Debug, Clone)]
pub enum JsonValue {
    Null,
    Bool(bool),
    Str(String),
    #[allow(dead_code)]
    Number(String),
}

impl JsonValue {
    pub fn as_str(&self) -> Option<&str> {
        match self {
            JsonValue::Str(s) => Some(s.as_str()),
            _ => None,
        }
    }

    pub fn as_bool(&self) -> Option<bool> {
        match self {
            JsonValue::Bool(b) => Some(*b),
            _ => None,
        }
    }
}

/// Parses a flat JSON object (`{"key": "val", "flag": true, ...}`) into a map.
/// Enough for our API payloads without pulling in serde/serde_json.
pub fn parse_flat_object(input: &str) -> Result<HashMap<String, JsonValue>, String> {
    let mut parser = Parser::new(input);
    parser.skip_ws();
    parser.expect('{')?;
    let mut map = HashMap::new();
    parser.skip_ws();

    if parser.peek() == Some('}') {
        return Ok(map);
    }

    loop {
        parser.skip_ws();
        let key = parser.parse_string()?;
        parser.skip_ws();
        parser.expect(':')?;
        parser.skip_ws();
        let value = parser.parse_scalar()?;
        map.insert(key, value);
        parser.skip_ws();

        match parser.peek() {
            Some(',') => {
                parser.pos += 1;
            }
            Some('}') => {
                break;
            }
            other => {
                return Err(format!("Expected ',' or '}}' in JSON, found {:?}", other));
            }
        }
    }

    Ok(map)
}

struct Parser<'a> {
    src: &'a str,
    pos: usize,
}

impl<'a> Parser<'a> {
    fn new(src: &'a str) -> Self {
        Self { src, pos: 0 }
    }

    fn peek(&self) -> Option<char> {
        self.src[self.pos..].chars().next()
    }

    fn next_char(&mut self) -> Option<char> {
        let ch = self.peek()?;
        self.pos += ch.len_utf8();
        Some(ch)
    }

    fn skip_ws(&mut self) {
        while let Some(ch) = self.peek() {
            if ch.is_ascii_whitespace() {
                self.pos += ch.len_utf8();
            } else {
                break;
            }
        }
    }

    fn expect(&mut self, expected: char) -> Result<(), String> {
        match self.next_char() {
            Some(ch) if ch == expected => Ok(()),
            other => Err(format!("Expected '{}', found {:?}", expected, other)),
        }
    }

    fn parse_hex4(&mut self) -> Result<u16, String> {
        let mut val: u16 = 0;
        for _ in 0..4 {
            let ch = self
                .next_char()
                .ok_or_else(|| "Unexpected EOF in \\u escape".to_string())?;
            let digit = ch
                .to_digit(16)
                .ok_or_else(|| format!("Invalid hex digit '{}' in \\u escape", ch))?;
            val = (val << 4) | (digit as u16);
        }
        Ok(val)
    }

    fn parse_string(&mut self) -> Result<String, String> {
        self.expect('"')?;
        let mut out = String::new();
        while let Some(ch) = self.next_char() {
            match ch {
                '"' => return Ok(out),
                '\\' => {
                    let esc = self
                        .next_char()
                        .ok_or_else(|| "Unexpected EOF in string escape".to_string())?;
                    match esc {
                        '"' => out.push('"'),
                        '\\' => out.push('\\'),
                        '/' => out.push('/'),
                        'b' => out.push('\u{0008}'),
                        'f' => out.push('\u{000C}'),
                        'n' => out.push('\n'),
                        'r' => out.push('\r'),
                        't' => out.push('\t'),
                        'u' => {
                            let code = self.parse_hex4()?;
                            if (0xD800..=0xDBFF).contains(&code) {
                                // UTF-16 surrogate pair
                                if self.next_char() == Some('\\') && self.next_char() == Some('u') {
                                    let low = self.parse_hex4()?;
                                    if (0xDC00..=0xDFFF).contains(&low) {
                                        let combined = 0x10000
                                            + (((code - 0xD800) as u32) << 10)
                                            + ((low - 0xDC00) as u32);
                                        if let Some(c) = char::from_u32(combined) {
                                            out.push(c);
                                        }
                                    } else {
                                        return Err("Invalid low surrogate in \\u escape".into());
                                    }
                                } else {
                                    return Err("Missing low surrogate in \\u escape".into());
                                }
                            } else if let Some(c) = char::from_u32(code as u32) {
                                out.push(c);
                            } else {
                                return Err("Invalid Unicode scalar in \\u escape".into());
                            }
                        }
                        other => return Err(format!("Unsupported escape '\\{}'", other)),
                    }
                }
                c => out.push(c),
            }
        }
        Err("Unterminated JSON string".into())
    }

    fn parse_scalar(&mut self) -> Result<JsonValue, String> {
        match self.peek() {
            Some('"') => Ok(JsonValue::Str(self.parse_string()?)),
            Some('t') => {
                if self.src[self.pos..].starts_with("true") {
                    self.pos += 4;
                    Ok(JsonValue::Bool(true))
                } else {
                    Err("Invalid token starting with 't'".into())
                }
            }
            Some('f') => {
                if self.src[self.pos..].starts_with("false") {
                    self.pos += 5;
                    Ok(JsonValue::Bool(false))
                } else {
                    Err("Invalid token starting with 'f'".into())
                }
            }
            Some('n') => {
                if self.src[self.pos..].starts_with("null") {
                    self.pos += 4;
                    Ok(JsonValue::Null)
                } else {
                    Err("Invalid token starting with 'n'".into())
                }
            }
            Some(c) if c == '-' || c.is_ascii_digit() => {
                let start = self.pos;
                while let Some(ch) = self.peek() {
                    if ch.is_ascii_digit() || matches!(ch, '-' | '+' | '.' | 'e' | 'E') {
                        self.pos += 1;
                    } else {
                        break;
                    }
                }
                Ok(JsonValue::Number(self.src[start..self.pos].to_string()))
            }
            other => Err(format!("Unsupported JSON value starting with {:?}", other)),
        }
    }
}
