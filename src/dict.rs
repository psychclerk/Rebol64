use crate::error::{Error, Res};
use crate::eval::Eval;
use crate::format::form;
use crate::natives::values_equal;
use crate::value::{ArgSpec, Value};
use std::cell::RefCell;
use std::rc::Rc;

fn a1() -> Vec<ArgSpec> {
    vec![ArgSpec::eval("value")]
}
fn a2() -> Vec<ArgSpec> {
    vec![ArgSpec::eval("a"), ArgSpec::eval("b")]
}

macro_rules! reg {
    ($ev:expr, $name:expr, $spec:expr, $f:expr) => {{
        let n = crate::value::Native {
            name: $name,
            prec: None,
            right_assoc: false,
            special: false,
            spec: $spec,
            f: $f,
        };
        $ev.global.insert($name.to_string(), Value::Native(Rc::new(n)));
    }};
}

macro_rules! pred {
    ($ev:expr, $name:expr, $pat:pat) => {
        reg!($ev, $name, a1(), |_ev, a| Ok(Value::Logic(matches!(a[0], $pat))))
    };
}

fn stub(name: &'static str) -> fn(&mut Eval, Vec<Value>) -> Res<Value> {
    let _ = name;
    |_ev, _a| Err(Error::new("not available in console build"))
}

fn num(v: &Value) -> Res<f64> {
    match v {
        Value::Integer(i) => Ok(*i as f64),
        Value::Decimal(f) => Ok(*f),
        Value::Percent(f) => Ok(*f),
        Value::Money(f) => Ok(*f),
        Value::Time(t) => Ok(*t),
        _ => Err(Error::new("expected a number")),
    }
}

fn to_int(v: &Value) -> Res<i64> {
    match v {
        Value::Integer(i) => Ok(*i),
        Value::Decimal(f) => Ok(*f as i64),
        Value::Char(c) => Ok(*c as i64),
        Value::String(s) => s
            .borrow()
            .trim()
            .parse::<i64>()
            .map_err(|_| Error::new("cannot convert to integer")),
        Value::Logic(b) => Ok(if *b { 1 } else { 0 }),
        _ => Err(Error::new("cannot convert to integer")),
    }
}

pub fn register_extended(ev: &mut Eval) {
    let dt_words = [
        "action!", "any-block!", "any-function!", "any-string!", "any-type!", "any-word!",
        "binary!", "bitset!", "block!", "char!", "datatype!", "date!", "decimal!", "email!",
        "error!", "file!", "function!", "get-word!", "handle!", "image!", "integer!",
        "issue!", "library!", "lit-path!", "lit-word!", "logic!", "money!", "native!",
        "none!", "object!", "op!", "pair!", "paren!", "paren!", "path!", "percent!",
        "port!", "refinement!", "routine!", "series!", "set-path!", "set-word!", "string!",
        "tag!", "time!", "tuple!", "typeset!", "unset!", "url!", "word!", "immediate!",
        "scalar!", "number!", "mezz",
    ];
    for w in dt_words {
        let name = w.trim_end_matches('!').to_string();
        ev.global
            .insert(w.to_string(), Value::word(&format!("{name}!")));
    }

    pred!(ev, "any-string?", Value::String(_) | Value::Binary(_) | Value::File(_) | Value::Url(_) | Value::Email(_) | Value::Tag(_));
    pred!(ev, "any-word?", Value::Word(_) | Value::LitWord(_) | Value::SetWord(_) | Value::GetWord(_));
    pred!(ev, "any-type?", Value::Word(_) | Value::Object(_) | Value::Function(_) | Value::Native(_));
    pred!(ev, "any-function?", Value::Function(_) | Value::Native(_));
    pred!(ev, "binary?", Value::Binary(_));
    pred!(ev, "date?", Value::Date(_));
    pred!(ev, "email?", Value::Email(_));
    pred!(ev, "file?", Value::File(_));
    pred!(ev, "issue?", Value::Issue(_));
    reg!(ev, "letter?", a1(), |_ev, a| Ok(Value::Logic(matches!(&a[0], Value::Char(c) if c.is_alphabetic()))));
    pred!(ev, "lit-word?", Value::LitWord(_));
    pred!(ev, "lit-path?", Value::Path(_));
    pred!(ev, "money?", Value::Money(_));
    pred!(ev, "number?", Value::Integer(_) | Value::Decimal(_) | Value::Percent(_) | Value::Money(_));
    pred!(ev, "op?", Value::Native(_));
    pred!(ev, "pair?", Value::Pair(..));
    pred!(ev, "paren?", Value::Paren(_));
    pred!(ev, "path?", Value::Path(_));
    pred!(ev, "percent?", Value::Percent(_));
    pred!(ev, "refinement?", Value::Refinement(_));
    pred!(ev, "scalar?", Value::Integer(_) | Value::Decimal(_) | Value::Char(_) | Value::Pair(..) | Value::Time(_) | Value::Date(_) | Value::Logic(_));
    pred!(ev, "set-word?", Value::SetWord(_));
    pred!(ev, "set-path?", Value::SetPath(_));
    pred!(ev, "tag?", Value::Tag(_));
    pred!(ev, "time?", Value::Time(_));
    pred!(ev, "tuple?", Value::Tuple(_));
    pred!(ev, "url?", Value::Url(_));
    pred!(ev, "get-word?", Value::GetWord(_));
    pred!(ev, "true?", Value::Logic(true));
    pred!(ev, "false?", Value::Logic(false));
    reg!(ev, "empty?", a1(), |_ev, a| Ok(Value::Logic(match &a[0] { Value::Block(b) => b.borrow().is_empty(), Value::String(s) => s.borrow().is_empty(), _ => false })));
    pred!(ev, "contains?", Value::Block(_) | Value::String(_));
    pred!(ev, "bound?", Value::Word(_));
    pred!(ev, "bind?", Value::Word(_));
    pred!(ev, "context?", Value::Object(_));
    pred!(ev, "falsy?", Value::Logic(false) | Value::None);

    reg!(ev, "add", a2(), |ev, a| crate::natives::n_add_pub(ev, a));
    reg!(ev, "subtract", a2(), |ev, a| crate::natives::n_sub_pub(ev, a));
    reg!(ev, "multiply", a2(), |ev, a| crate::natives::n_mul_pub(ev, a));
    reg!(ev, "divide", a2(), |ev, a| crate::natives::n_div_pub(ev, a));
    reg!(ev, "mod", a2(), |ev, a| crate::natives::n_mod_pub(ev, a));
    reg!(ev, "modulo", a2(), |ev, a| crate::natives::n_mod_pub(ev, a));
    reg!(ev, "remainder", a2(), |ev, a| crate::natives::n_mod_pub(ev, a));
    reg!(ev, "quotient", a2(), |ev, a| crate::natives::n_fdiv_pub(ev, a));
    reg!(ev, "power", a2(), |ev, a| crate::natives::n_power_pub(ev, a));
    reg!(ev, "floor", a1(), |_ev, a| {
        Ok(Value::Integer(num(&a[0])?.floor() as i64))
    });
    reg!(ev, "ceiling", a1(), |_ev, a| {
        Ok(Value::Integer(num(&a[0])?.ceil() as i64))
    });
    reg!(ev, "exp", a1(), |_ev, a| Ok(Value::Decimal(num(&a[0])?.exp())));
    reg!(ev, "log10", a1(), |_ev, a| Ok(Value::Decimal(num(&a[0])?.log10())));
    reg!(ev, "sin", a1(), |_ev, a| Ok(Value::Decimal(num(&a[0])?.sin())));
    reg!(ev, "cos", a1(), |_ev, a| Ok(Value::Decimal(num(&a[0])?.cos())));
    reg!(ev, "tan", a1(), |_ev, a| Ok(Value::Decimal(num(&a[0])?.tan())));
    reg!(ev, "asin", a1(), |_ev, a| Ok(Value::Decimal(num(&a[0])?.asin())));
    reg!(ev, "acos", a1(), |_ev, a| Ok(Value::Decimal(num(&a[0])?.acos())));
    reg!(ev, "atan", a1(), |_ev, a| Ok(Value::Decimal(num(&a[0])?.atan())));
    reg!(ev, "arctan", a2(), |_ev, a| {
        Ok(Value::Decimal(num(&a[0])?.atan2(num(&a[1])?)))
    });
    reg!(ev, "absolute?", a1(), |_ev, a| {
        Ok(Value::Logic(num(&a[0])?.abs() == num(&a[0])?))
    });
    reg!(ev, "count?", a1(), |_ev, _a| Ok(Value::Logic(true)));
    reg!(ev, "same?", a2(), |_ev, a| Ok(Value::Logic(a[0] == a[1])));
    reg!(ev, "equal?", a2(), |ev, a| crate::natives::n_eq_pub(ev, a));
    reg!(ev, "not-equal?", a2(), |ev, a| {
        let v = crate::natives::n_eq_pub(ev, a)?;
        Ok(Value::Logic(!matches!(v, Value::Logic(true))))
    });
    reg!(ev, "greater?", a2(), |ev, a| crate::natives::n_gt_pub(ev, a));
    reg!(ev, "lesser?", a2(), |ev, a| crate::natives::n_lt_pub(ev, a));
    reg!(ev, "more?", a2(), |ev, a| crate::natives::n_gt_pub(ev, a));
    reg!(ev, "sign?", a1(), |_ev, a| {
        let x = num(&a[0])?;
        Ok(Value::Integer(if x < 0.0 { -1 } else if x > 0.0 { 1 } else { 0 }))
    });
    reg!(ev, "!", a2(), |ev, a| {
        let v = crate::natives::n_eq_pub(ev, a)?;
        Ok(Value::Logic(!matches!(v, Value::Logic(true))))
    });
    reg!(ev, "!=", a2(), |ev, a| {
        let v = crate::natives::n_eq_pub(ev, a)?;
        Ok(Value::Logic(!matches!(v, Value::Logic(true))))
    });
    reg!(ev, "=?", a2(), |ev, a| crate::natives::n_eq_pub(ev, a));

    reg!(ev, "to-word", a1(), |_ev, a| Ok(Value::word(&form(&a[0]))));
    reg!(ev, "to-lit-word", a1(), |_ev, a| {
        Ok(Value::LitWord(Rc::from(form(&a[0]).as_str())))
    });
    reg!(ev, "to-get-word", a1(), |_ev, a| {
        Ok(Value::GetWord(Rc::from(form(&a[0]).as_str())))
    });
    reg!(ev, "to-set-word", a1(), |_ev, a| {
        Ok(Value::SetWord(Rc::from(form(&a[0]).as_str())))
    });
    reg!(ev, "to-refinement", a1(), |_ev, a| {
        Ok(Value::Refinement(Rc::from(form(&a[0]).as_str())))
    });
    reg!(ev, "to-char", a1(), |_ev, a| match &a[0] {
        Value::Integer(i) => Ok(Value::Char(char::from_u32(*i as u32).unwrap_or('?'))),
        Value::String(s) => Ok(Value::Char(s.borrow().chars().next().unwrap_or('?'))),
        _ => Err(Error::new("cannot convert to char")),
    });
    reg!(ev, "to-block", a1(), |_ev, a| match &a[0] {
        Value::Block(b) => Ok(Value::Block(b.clone())),
        Value::String(s) => crate::reader::load(&s.borrow())
            .map(Value::block)
            .map_err(Error::new),
        other => Ok(Value::block(vec![other.clone()])),
    });
    reg!(ev, "to-paren", a1(), |_ev, a| match &a[0] {
        Value::Paren(p) => Ok(Value::Paren(p.clone())),
        Value::Block(b) => Ok(Value::Paren(b.clone())),
        other => Ok(Value::Paren(Rc::new(RefCell::new(vec![other.clone()])))),
    });
    reg!(ev, "to-string", a1(), |_ev, a| Ok(Value::string(&form(&a[0]))));
    reg!(ev, "to-binary", a1(), |_ev, a| match &a[0] {
        Value::Binary(b) => Ok(Value::Binary(b.clone())),
        Value::String(s) => Ok(Value::Binary(Rc::new(RefCell::new(
            s.borrow().as_bytes().to_vec(),
        )))),
        other => Ok(Value::Binary(Rc::new(RefCell::new(
            form(other).into_bytes(),
        )))),
    });
    reg!(ev, "to-logic", a1(), |_ev, a| Ok(Value::Logic(crate::eval::truthy(&a[0]))));
    reg!(ev, "to-percent", a1(), |_ev, a| Ok(Value::Percent(num(&a[0])? / 100.0)));
    reg!(ev, "to-money", a1(), |_ev, a| Ok(Value::Money(num(&a[0])?)));
    reg!(ev, "to-time", a1(), |_ev, a| match &a[0] {
        Value::Time(t) => Ok(Value::Time(*t)),
        Value::Integer(i) => Ok(Value::Time(*i as f64)),
        Value::Decimal(f) => Ok(Value::Time(*f)),
        Value::String(s) => match crate::reader::load(&s.borrow()) {
            Ok(v) => v
                .into_iter()
                .next()
                .ok_or_else(|| Error::new("bad time")),
            Err(_) => Err(Error::new("bad time")),
        },
        _ => Err(Error::new("cannot convert to time")),
    });
    reg!(ev, "to-date", a1(), |_ev, a| match &a[0] {
        Value::Date(d) => Ok(Value::Date(d.clone())),
        Value::String(s) => match crate::reader::load(&s.borrow()) {
            Ok(v) => v
                .into_iter()
                .next()
                .ok_or_else(|| Error::new("bad date")),
            Err(_) => Err(Error::new("bad date")),
        },
        _ => Err(Error::new("cannot convert to date")),
    });
    reg!(ev, "to-tuple", a1(), |_ev, a| match &a[0] {
        Value::Tuple(t) => Ok(Value::Tuple(t.clone())),
        Value::String(s) => {
            let parts: Option<Vec<i64>> = s
                .borrow()
                .split('.')
                .map(|p| p.trim().parse::<i64>().ok())
                .collect();
            parts
                .map(|p| Value::Tuple(Rc::new(p)))
                .ok_or_else(|| Error::new("cannot convert to tuple"))
        }
        _ => Err(Error::new("cannot convert to tuple")),
    });
    reg!(ev, "to-pair", a1(), |_ev, a| match &a[0] {
        Value::Pair(..) => Ok(a[0].clone()),
        Value::String(s) => {
            if let Some((x, y)) = s.borrow().split_once('x') {
                if let (Ok(x), Ok(y)) = (x.parse::<i64>(), y.parse::<i64>()) {
                    return Ok(Value::Pair(x, y));
                }
            }
            Err(Error::new("cannot convert to pair"))
        }
        _ => Err(Error::new("cannot convert to pair")),
    });
    reg!(ev, "as-pair", a2(), |_ev, a| {
        Ok(Value::Pair(to_int(&a[0])?, to_int(&a[1])?))
    });
    reg!(ev, "to-path", a1(), |_ev, a| match &a[0] {
        Value::Path(p) => Ok(Value::Path(p.clone())),
        Value::Block(b) => {
            let elems = b
                .borrow()
                .iter()
                .map(|v| match v {
                    Value::Word(w) => crate::value::PathElem::Word(w.clone()),
                    Value::Integer(i) => crate::value::PathElem::Integer(*i),
                    _ => crate::value::PathElem::Word(Rc::from(form(v).as_str())),
                })
                .collect();
            Ok(Value::Path(Rc::new(elems)))
        }
        _ => Err(Error::new("cannot convert to path")),
    });
    reg!(ev, "to-lit-path", a1(), |_ev, a| crate::dict::to_path_pub(_ev, a));
    reg!(ev, "to-email", a1(), |_ev, a| Ok(Value::Email(Rc::from(form(&a[0]).as_str()))));
    reg!(ev, "to-tag", a1(), |_ev, a| Ok(Value::Tag(Rc::from(form(&a[0]).as_str()))));
    reg!(ev, "to-url", a1(), |_ev, a| Ok(Value::Url(Rc::from(form(&a[0]).as_str()))));
    reg!(ev, "to-file", a1(), |_ev, a| Ok(Value::File(Rc::from(form(&a[0]).as_str()))));
    reg!(ev, "to-bitset", a1(), |_ev, a| crate::parse::build_charset(_ev, &a[0]));
    reg!(ev, "to-bit-set", a1(), |_ev, a| crate::parse::build_charset(_ev, &a[0]));

    reg!(ev, "dehex", a1(), |_ev, a| match &a[0] {
        Value::String(s) => {
            let t = s.borrow().trim_start_matches("0x").to_string();
            match u64::from_str_radix(&t, 16) {
                Ok(n) => Ok(Value::Integer(n as i64)),
                Err(_) => Ok(Value::string(&s.borrow())),
            }
        }
        _ => Err(Error::new("dehex needs a string")),
    });
    reg!(ev, "enbase", a2(), |_ev, a| match &a[0] {
        Value::Binary(b) => {
            let n = to_int(&a[1])?;
            let bytes = b.borrow().clone();
            let alphabet = match n {
                64 => "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/",
                16 => "0123456789ABCDEF",
                _ => "01",
            };
            let mut out = String::new();
            let mut bits = 0u32;
            let mut nbits = 0;
            for byte in bytes {
                bits = (bits << 8) | byte as u32;
                nbits += 8;
                while nbits >= 6 && n != 16 {
                    nbits -= 6;
                    out.push(alphabet.chars().nth(((bits >> nbits) & 63) as usize).unwrap());
                }
                if n == 16 {
                    out.push_str(&format!("{byte:02X}"));
                }
            }
            if nbits > 0 && n != 16 {
                out.push(alphabet.chars().nth(((bits << (6 - nbits)) & 63) as usize).unwrap());
            }
            let _ = n;
            Ok(Value::string(&out))
        }
        _ => Err(Error::new("enbase needs binary")),
    });
    reg!(ev, "debase", a2(), |_ev, a| {
        let _ = a;
        Err(Error::new("debase not available"))
    });

    reg!(ev, "back", a1(), |_ev, a| match &a[0] {
        Value::Block(b) => {
            let b = b.borrow();
            Ok(Value::block(b.iter().rev().cloned().collect()))
        }
        Value::String(s) => {
            let r: String = s.borrow().chars().rev().collect();
            Ok(Value::string(&r))
        }
        _ => Err(Error::new("back needs a series")),
    });
    reg!(ev, "index?", a1(), |_ev, a| match &a[0] {
        Value::Block(b) => Ok(Value::Integer(b.borrow().len() as i64)),
        Value::String(s) => Ok(Value::Integer(s.borrow().chars().count() as i64)),
        _ => Ok(Value::Integer(1)),
    });
    reg!(ev, "offset?", a2(), |_ev, _a| Ok(Value::Integer(0)));
    reg!(ev, "fourth", a1(), |ev, a| crate::natives::n_pick_pub(ev, vec![a[0].clone(), Value::Integer(4)]));
    reg!(ev, "fifth", a1(), |ev, a| crate::natives::n_pick_pub(ev, vec![a[0].clone(), Value::Integer(5)]));
    reg!(ev, "suffix?", a1(), |_ev, a| {
        let p = match &a[0] {
            Value::File(f) => f.to_string(),
            Value::String(s) => s.borrow().clone(),
            _ => return Err(Error::new("suffix? needs a file! or string!")),
        };
        let name = p.rsplit('/').next().unwrap_or("");
        match name.rfind('.') {
            Some(i) if i > 0 => Ok(Value::string(&name[i..])),
            _ => Ok(Value::None),
        }
    });

    reg!(ev, "extract", a2(), |_ev, a| match (&a[0], &a[1]) {
        (Value::Block(b), Value::Integer(step)) => {
            let step = *step as usize;
            if step == 0 {
                return Err(Error::new("extract step cannot be zero"));
            }
            let out: Vec<Value> = b.borrow().iter().step_by(step).cloned().collect();
            Ok(Value::block(out))
        }
        _ => Err(Error::new("extract needs a block and integer")),
    });
    reg!(ev, "difference", a2(), |_ev, a| match (&a[0], &a[1]) {
        (Value::Block(x), Value::Block(y)) => {
            let yb = y.borrow();
            let out: Vec<Value> = x
                .borrow()
                .iter()
                .filter(|v| !yb.iter().any(|w| values_equal(v, w)))
                .cloned()
                .collect();
            Ok(Value::block(out))
        }
        _ => Err(Error::new("difference needs blocks")),
    });
    reg!(ev, "union", a2(), |_ev, a| match (&a[0], &a[1]) {
        (Value::Block(x), Value::Block(y)) => {
            let mut out = x.borrow().clone();
            for v in y.borrow().iter() {
                if !out.iter().any(|w| values_equal(v, w)) {
                    out.push(v.clone());
                }
            }
            Ok(Value::block(out))
        }
        _ => Err(Error::new("union needs blocks")),
    });
    reg!(ev, "intersect", a2(), |_ev, a| match (&a[0], &a[1]) {
        (Value::Block(x), Value::Block(y)) => {
            let yb = y.borrow();
            let out: Vec<Value> = x
                .borrow()
                .iter()
                .filter(|v| yb.iter().any(|w| values_equal(v, w)))
                .cloned()
                .collect();
            Ok(Value::block(out))
        }
        _ => Err(Error::new("intersect needs blocks")),
    });

    reg!(ev, "format", a2(), |_ev, a| Ok(Value::string(&format!("{}", form(&a[1])))));
    reg!(ev, "construct", a1(), |_ev, a| match &a[0] {
        Value::Block(b) => {
            let mut obj = std::collections::HashMap::new();
            let inner = b.borrow().clone();
            let mut i = 0;
            while i < inner.len() {
                if let Value::SetWord(w) = &inner[i] {
                    obj.insert(w.to_string(), Value::None);
                }
                i += 1;
            }
            Ok(Value::Object(Rc::new(RefCell::new(obj))))
        }
        _ => Err(Error::new("construct needs a block")),
    });
    reg!(ev, "spec-of", a1(), |_ev, a| match &a[0] {
        Value::Function(f) => {
            let spec: Vec<Value> = f
                .spec
                .iter()
                .map(|s| Value::word(&s.name))
                .collect();
            Ok(Value::block(spec))
        }
        _ => Err(Error::new("spec-of needs a function")),
    });
    reg!(ev, "has?", a2(), |_ev, a| match (&a[0], &a[1]) {
        (Value::Object(o), Value::LitWord(w)) => Ok(Value::Logic(o.borrow().contains_key(&crate::eval::norm(w)))),
        _ => Ok(Value::Logic(false)),
    });
    reg!(ev, "unbind", a1(), |_ev, a| Ok(a[0].clone()));
    reg!(ev, "protect", a1(), |_ev, a| Ok(a[0].clone()));
    reg!(ev, "get-env", a1(), |_ev, a| {
        Ok(Value::string(
            &std::env::var(form(&a[0]).as_str()).unwrap_or_default(),
        ))
    });
    reg!(ev, "set-env", a2(), |_ev, a| {
        std::env::set_var(form(&a[0]).as_str(), form(&a[1]).as_str());
        Ok(a[1].clone())
    });
    reg!(ev, "input", Vec::new(), |_ev, _a| {
        Ok(Value::string(&crate::natives::read_stdin_line_pub()))
    });
    reg!(ev, "echo", a1(), |_ev, a| {
        match &a[0] {
            Value::File(f) => {
                let _ = std::fs::write(f.as_ref(), "");
                Ok(Value::Logic(true))
            }
            _ => Ok(Value::Logic(true)),
        }
    });
    pred!(ev, "any-block?", Value::Block(_) | Value::Paren(_));
    pred!(ev, "bitset?", Value::Charset(_));
    pred!(ev, "image?", Value::Image(_));
    pred!(ev, "map?", Value::Function(_) | Value::Native(_));
    pred!(ev, "unset?", Value::Unset);
    reg!(ev, "clean-path", a1(), |_ev, a| match &a[0] {
        Value::File(f) => {
            let rooted = f.starts_with('/') || f.starts_with('\\');
            let mut parts: Vec<&str> = Vec::new();
            for c in f.split(['/', '\\']) {
                match c {
                    "" | "." => {}
                    ".." => match parts.last() {
                        Some(&l) if l != ".." => {
                            parts.pop();
                        }
                        _ => parts.push(".."),
                    },
                    other => parts.push(other),
                }
            }
            let mut out = String::new();
            if rooted {
                out.push('/');
            }
            out.push_str(&parts.join("/"));
            if out.is_empty() {
                out.push('.');
            }
            Ok(Value::File(Rc::from(out)))
        }
        other => Ok(other.clone()),
    });

    ev.global.insert("svv".to_string(), crate::view::make_svv());
    let colors: [(&str, i64, i64, i64); 24] = [
        ("black", 0, 0, 0),
        ("white", 255, 255, 255),
        ("red", 255, 0, 0),
        ("green", 0, 128, 0),
        ("lime", 0, 255, 0),
        ("blue", 0, 0, 255),
        ("yellow", 255, 255, 0),
        ("cyan", 0, 255, 255),
        ("magenta", 255, 0, 255),
        ("gray", 128, 128, 128),
        ("silver", 192, 192, 192),
        ("maroon", 128, 0, 0),
        ("olive", 128, 128, 0),
        ("purple", 128, 0, 128),
        ("teal", 0, 128, 128),
        ("navy", 0, 0, 128),
        ("aqua", 0, 255, 255),
        ("fuchsia", 255, 0, 255),
        ("orange", 255, 165, 0),
        ("brown", 165, 42, 42),
        ("pink", 255, 192, 203),
        ("gold", 255, 215, 0),
        ("ivory", 255, 255, 240),
        ("violet", 238, 130, 238),
    ];
    for (name, r, g, b) in colors {
        ev.global.insert(
            name.to_string(),
            Value::Tuple(Rc::new(vec![r, g, b])),
        );
    }

    for name in [
        "browse", "call", "wait", "request-file", "request-download", "request-pass",
        "request-list", "load-image", "to-image", "draw", "face", "area", "field", "button",
        "feel", "engage", "stylize", "close",
        "do-safe", "crypt", "checksum", "compress", "decompress", "access?", "cause-error",
        "catch-quiet", "case-insensitive?", "append-only", "parse-rules", "quasi", "reflect",
        "port!", "handle!", "library!",
        "display", "continue", "alter", "clear-fields", "event?", "dot?", "load-thru",
        "maximum?", "minimum?", "math", "debase",
    ] {
        let n = crate::value::Native {
            name: "stub",
            prec: None,
            right_assoc: false,
            special: false,
            spec: a2(),
            f: stub(name),
        };
        ev.global.insert(name.to_string(), Value::Native(Rc::new(n)));
    }
}

pub fn to_path_pub(ev: &mut Eval, a: Vec<Value>) -> Res<Value> {
    let _ = ev;
    match &a[0] {
        Value::Path(p) => Ok(Value::Path(p.clone())),
        other => Ok(Value::Path(Rc::new(vec![crate::value::PathElem::Word(
            Rc::from(form(other).as_str()),
        )]))),
    }
}
