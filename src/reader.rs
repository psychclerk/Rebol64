use crate::value::{Date, PathElem, Value};
use std::cell::RefCell;
use std::rc::Rc;

const DELIMS: &[char] = &['[', ']', '(', ')', '"', ';', ' ', '\t', '\r', '\n'];

pub struct Reader {
    chars: Vec<char>,
    pos: usize,
}

pub fn load(src: &str) -> Result<Vec<Value>, String> {
    let mut r = Reader {
        chars: src.chars().collect(),
        pos: 0,
    };
    r.read_block(None)
}

impl Reader {
    fn peek(&self) -> Option<char> {
        self.chars.get(self.pos).copied()
    }

    fn peek_at(&self, n: usize) -> Option<char> {
        self.chars.get(self.pos + n).copied()
    }

    fn bump(&mut self) -> Option<char> {
        let c = self.peek();
        if c.is_some() {
            self.pos += 1;
        }
        c
    }

    fn skip_ws(&mut self) {
        loop {
            match self.peek() {
                Some(c) if c.is_whitespace() => {
                    self.pos += 1;
                }
                Some(';') => {
                    while let Some(c) = self.peek() {
                        self.pos += 1;
                        if c == '\n' {
                            break;
                        }
                    }
                }
                _ => break,
            }
        }
    }

    fn read_block(&mut self, closer: Option<char>) -> Result<Vec<Value>, String> {
        let mut out = Vec::new();
        loop {
            self.skip_ws();
            match self.peek() {
                None => {
                    if closer.is_some() {
                        return Err("Unclosed block: missing ] or )".to_string());
                    }
                    return Ok(out);
                }
                Some(c) if Some(c) == closer => {
                    self.pos += 1;
                    return Ok(out);
                }
                Some(c @ (']' | ')')) => {
                    return Err(format!("Unexpected '{c}'"));
                }
                Some('[') => {
                    self.pos += 1;
                    let inner = self.read_block(Some(']'))?;
                    out.push(Value::Block(Rc::new(RefCell::new(inner))));
                }
                Some('(') => {
                    self.pos += 1;
                    let inner = self.read_block(Some(')'))?;
                    out.push(Value::Paren(Rc::new(RefCell::new(inner))));
                }
                Some(_) => {
                    let v = self.read_value()?;
                    out.push(v);
                }
            }
        }
    }

    fn read_value(&mut self) -> Result<Value, String> {
        match self.peek() {
            Some('[') => {
                self.pos += 1;
                let inner = self.read_block(Some(']'))?;
                Ok(Value::Block(Rc::new(RefCell::new(inner))))
            }
            Some('(') => {
                self.pos += 1;
                let inner = self.read_block(Some(')'))?;
                Ok(Value::Paren(Rc::new(RefCell::new(inner))))
            }
            Some('"') => self.read_string(),
            Some('{') => self.read_braced_string(),
            Some('\'') => {
                self.pos += 1;
                self.skip_ws();
                match self.peek() {
                    Some(c) if is_word_start(c) && c != '/' => {
                        let w = self.read_raw_word();
                        Ok(Value::LitWord(Rc::from(w.trim_end_matches(':'))))
                    }
                    _ => self.read_value(),
                }
            }
            Some('#') => self.read_hash(),
            Some('%') => {
                let next = self.peek_at(1);
                if next.map(|c| c.is_whitespace() || DELIMS.contains(&c)).unwrap_or(true) {
                    let w = self.read_raw_word();
                    return self.classify_word(&w);
                }
                self.pos += 1;
                if self.peek() == Some('"') {
                    match self.read_string()? {
                        Value::String(s) => Ok(Value::File(Rc::from(s.borrow().as_str()))),
                        _ => unreachable!(),
                    }
                } else {
                    let w = self.read_raw_word();
                    Ok(Value::File(Rc::from(w)))
                }
            }
            Some('<') => {
                if self.peek_at(1).map(|c| c.is_alphabetic()).unwrap_or(false) {
                    self.pos += 1;
                    let mut s = String::new();
                    while let Some(c) = self.peek() {
                        self.pos += 1;
                        if c == '>' {
                            break;
                        }
                        s.push(c);
                    }
                    Ok(Value::Tag(Rc::from(s)))
                } else {
                    let w = self.read_raw_word();
                    self.classify_word(&w)
                }
            }
            Some(c) if is_word_start(c) || c == ':' || c == '/' => {
                let w = self.read_raw_word();
                self.classify_word(&w)
            }
            Some(c) => Err(format!("Unexpected character '{c}'")),
            None => Err("Unexpected end of input".to_string()),
        }
    }

    fn read_raw_word(&mut self) -> String {
        let mut s = String::new();
        while let Some(c) = self.peek() {
            if DELIMS.contains(&c) {
                break;
            }
            s.push(c);
            self.pos += 1;
        }
        s
    }

    fn classify_word(&mut self, w: &str) -> Result<Value, String> {
        if !w.is_empty() && w.chars().all(|c| c == '/') {
            return Ok(Value::Word(Rc::from(w)));
        }
        if let Some(rest) = w.strip_prefix('/') {
            let mut elems = Vec::new();
            let first = self.finish_path_elem(rest)?;
            elems.push(first);
            while self.peek() == Some('/') {
                self.pos += 1;
                let w2 = self.read_raw_word();
                elems.push(self.finish_path_elem(&w2)?);
            }
            if elems.len() == 1 {
                if let PathElem::Word(name) = &elems[0] {
                    return Ok(Value::Refinement(name.clone()));
                }
            }
            return Ok(Value::Path(Rc::new(elems)));
        }
        if let Some(rest) = w.strip_prefix(':') {
            return Ok(Value::GetWord(Rc::from(rest)));
        }
        if let Some(rest) = w.strip_suffix(':') {
            if rest.contains('/') && !rest.contains("://") {
                let elems: Vec<PathElem> = rest
                    .split('/')
                    .map(|p| match p.parse::<i64>() {
                        Ok(i) => PathElem::Integer(i),
                        Err(_) => PathElem::Word(Rc::from(p)),
                    })
                    .collect();
                return Ok(Value::SetPath(Rc::new(elems)));
            }
            return Ok(Value::SetWord(Rc::from(rest)));
        }
        if w.contains("://") {
            return Ok(Value::Url(Rc::from(w)));
        }
        if w.contains('/') {
            let mut elems = Vec::new();
            for part in w.split('/') {
                elems.push(self.finish_path_elem(part)?);
            }
            return Ok(Value::Path(Rc::new(elems)));
        }
        if let Some(v) = classify_atom(w) {
            return Ok(v);
        }
        Ok(Value::Word(Rc::from(w)))
    }

    fn finish_path_elem(&self, s: &str) -> Result<PathElem, String> {
        if let Ok(i) = s.parse::<i64>() {
            return Ok(PathElem::Integer(i));
        }
        if s.is_empty() {
            return Err("Empty path element".to_string());
        }
        Ok(PathElem::Word(Rc::from(s)))
    }

    fn read_string(&mut self) -> Result<Value, String> {
        self.pos += 1;
        let mut s = String::new();
        loop {
            match self.bump() {
                None => return Err("Unterminated string".to_string()),
                Some('"') => return Ok(Value::String(Rc::new(RefCell::new(s)))),
                Some('^') => match self.bump() {
                    None => return Err("Unterminated string escape".to_string()),
                    Some(e) => s.push(unescape(e, &mut *self)?),
                },
                Some(c) => s.push(c),
            }
        }
    }

    fn read_braced_string(&mut self) -> Result<Value, String> {
        self.pos += 1;
        let mut s = String::new();
        let mut depth = 1;
        while let Some(c) = self.bump() {
            match c {
                '{' => {
                    depth += 1;
                    s.push(c);
                }
                '}' => {
                    depth -= 1;
                    if depth == 0 {
                        return Ok(Value::String(Rc::new(RefCell::new(s))));
                    }
                    s.push(c);
                }
                '^' if depth == 1 => match self.bump() {
                    None => return Err("Unterminated string escape".to_string()),
                    Some(e) => s.push(unescape(e, &mut *self)?),
                },
                c => s.push(c),
            }
        }
        Err("Unterminated braced string".to_string())
    }

    fn read_hash(&mut self) -> Result<Value, String> {
        self.pos += 1;
        match self.peek() {
            Some('"') => {
                match self.read_string()? {
                    Value::String(s) => {
                        let sb = s.borrow();
                        let mut it = sb.chars();
                        match (it.next(), it.next()) {
                            (Some(c), None) => Ok(Value::Char(c)),
                            _ => Err("Invalid char! literal".to_string()),
                        }
                    }
                    _ => unreachable!(),
                }
            }
            Some('{') => {
                self.pos += 1;
                let mut hex = String::new();
                while let Some(c) = self.peek() {
                    self.pos += 1;
                    if c == '}' {
                        break;
                    }
                    if c.is_ascii_hexdigit() || c.is_whitespace() {
                        hex.push(c);
                    } else {
                        return Err(format!("Invalid hex digit in binary! '{c}'"));
                    }
                }
                let cleaned: String = hex.chars().filter(|c| !c.is_whitespace()).collect();
                if cleaned.len() % 2 != 0 {
                    return Err("Odd number of hex digits in binary!".to_string());
                }
                let bytes = (0..cleaned.len() / 2)
                    .map(|i| u8::from_str_radix(&cleaned[i * 2..i * 2 + 2], 16).unwrap())
                    .collect();
                Ok(Value::Binary(Rc::new(RefCell::new(bytes))))
            }
            Some(c) if is_word_start(c) => {
                let w = self.read_raw_word();
                Ok(Value::Issue(Rc::from(w)))
            }
            _ => Err("Invalid # literal".to_string()),
        }
    }
}

fn is_word_start(c: char) -> bool {
    !(c.is_whitespace() || DELIMS.contains(&c))
}

fn unescape(e: char, r: &mut Reader) -> Result<char, String> {
    Ok(match e {
        '/' => '\n',
        '-' => '\t',
        '"' => '"',
        '^' => '^',
        '(' | '{' => {
            let close = if e == '(' { ')' } else { '}' };
            let mut hex = String::new();
            loop {
                match r.bump() {
                    None => return Err("Unterminated ^( escape".to_string()),
                    Some(c) if c == close => break,
                    Some(c) => hex.push(c),
                }
            }
            let n = u32::from_str_radix(hex.trim(), 16).map_err(|_| "Bad ^( escape")?;
            char::from_u32(n).ok_or_else(|| "Bad ^( codepoint".to_string())?
        }
        c if c.is_ascii_uppercase() => {
            let n = (c as u8 - b'A') + 1;
            char::from_u32(n as u32).unwrap()
        }
        '@' => '\0',
        '[' => '\x1b',
        '\\' => '\\',
        ']' => ']',
        '_' => '\x1f',
        other => other,
    })
}

const MONTHS: &[&str] = &[
    "jan", "feb", "mar", "apr", "may", "jun", "jul", "aug", "sep", "oct", "nov", "dec",
];

fn month_from_name(name: &str) -> Option<u32> {
    let low = name.to_ascii_lowercase();
    MONTHS
        .iter()
        .position(|m| low.starts_with(m))
        .map(|i| (i + 1) as u32)
}

pub fn classify_atom(w: &str) -> Option<Value> {
    if w == "true" {
        return Some(Value::Logic(true));
    }
    if w == "false" {
        return Some(Value::Logic(false));
    }
    if w == "none" {
        return Some(Value::None);
    }
    if let Some(pct) = w.strip_suffix('%') {
        if let Ok(f) = pct.replace(',', "").parse::<f64>() {
            return Some(Value::Percent(f / 100.0));
        }
    }
    if let Some(m) = w.strip_prefix('$') {
        if let Ok(f) = m.parse::<f64>() {
            return Some(Value::Money(f));
        }
    }
    if let Some((a, b)) = w.split_once('x') {
        if let (Ok(x), Ok(y)) = (a.parse::<i64>(), b.parse::<i64>()) {
            return Some(Value::Pair(x, y));
        }
    }
    if w.contains(':') {
        if let Some(t) = parse_time(w) {
            return Some(Value::Time(t));
        }
    }
    if let Some(d) = parse_date(w) {
        return Some(Value::Date(Box::new(d)));
    }
    if w.contains('@') && !w.contains(' ') && w.chars().filter(|c| *c == '@').count() == 1 {
        return Some(Value::Email(Rc::from(w)));
    }
    if w.contains("://") {
        return Some(Value::Url(Rc::from(w)));
    }
    let dots = w.chars().filter(|c| *c == '.').count();
    if dots >= 2 && w.chars().all(|c| c.is_ascii_digit() || c == '.' || c == '-') {
        let parts: Option<Vec<i64>> = w.split('.').map(|p| p.parse::<i64>().ok()).collect();
        if let Some(parts) = parts {
            return Some(Value::Tuple(Rc::new(parts)));
        }
    }
    if let Ok(i) = w.parse::<i64>() {
        return Some(Value::Integer(i));
    }
    if let Ok(f) = w.parse::<f64>() {
        if w.contains('.') || w.contains('e') || w.contains('E') {
            return Some(Value::Decimal(f));
        }
    }
    None
}

fn parse_time(s: &str) -> Option<f64> {
    let s = s.strip_suffix('s').unwrap_or(s);
    let parts: Vec<&str> = s.split(':').collect();
    if parts.len() < 2 || parts.len() > 3 {
        return None;
    }
    let h: f64 = parts[0].parse().ok()?;
    let m: f64 = parts[1].parse().ok()?;
    let sec: f64 = if parts.len() == 3 {
        parts[2].parse().ok()?
    } else {
        0.0
    };
    if !(0.0..24.0).contains(&h) || !(0.0..60.0).contains(&m) || !(0.0..60.0).contains(&sec) {
        return None;
    }
    Some(h * 3600.0 + m * 60.0 + sec)
}

fn parse_date(s: &str) -> Option<Date> {
    let (main, time_part) = match s.split_once('/') {
        Some((m, t)) => (m, parse_time(t)),
        None => (s, None),
    };
    let parts: Vec<&str> = main.split('-').collect();
    if parts.len() != 3 {
        return None;
    }
    let (d, mon, y) = if let (Ok(day), Some(m), Ok(year)) = (
        parts[0].parse::<u32>(),
        month_from_name(parts[1]),
        parts[2].parse::<i32>(),
    ) {
        (day, m, year)
    } else if let (Ok(year), Ok(m), Ok(day)) = (
        parts[0].parse::<i32>(),
        parts[1].parse::<u32>(),
        parts[2].parse::<u32>(),
    ) {
        (day, m, year)
    } else {
        return None;
    };
    if !(1..=31).contains(&d) || !(1..=12).contains(&mon) {
        return None;
    }
    Some(Date {
        year: y,
        month: mon,
        day: d,
        time: time_part,
        tz: None,
    })
}
