use crate::error::{Error, Res};
use crate::eval::Eval;
use crate::format::{form, mold};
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
        Value::Char(c) => Ok(*c as i64 as f64),
        _ => Err(Error::new("expected a number")),
    }
}

fn cmp_vals(a: &Value, b: &Value) -> Res<std::cmp::Ordering> {
    if let (Ok(x), Ok(y)) = (num(a), num(b)) {
        return Ok(x.partial_cmp(&y).unwrap_or(std::cmp::Ordering::Equal));
    }
    Ok(mold(a).cmp(&mold(b)))
}

fn file_str(v: &Value) -> Res<String> {
    match v {
        Value::File(f) => Ok(f.to_string()),
        Value::String(s) => Ok(s.borrow().clone()),
        Value::Url(u) => Ok(u.to_string()),
        _ => Err(Error::new("expected a file! or string!")),
    }
}

pub fn register_api(ev: &mut Eval) {
    // ---- type predicates ----
    reg!(ev, "datatype?", a1(), |_ev, a| {
        Ok(Value::Logic(matches!(&a[0], Value::Word(w) if w.ends_with('!'))))
    });
    pred!(ev, "action?", Value::Native(_));
    pred!(ev, "routine?", Value::Unset);
    pred!(ev, "struct?", Value::Unset);
    pred!(ev, "library?", Value::Unset);
    pred!(ev, "port?", Value::Unset);
    pred!(ev, "event?", Value::Unset);
    pred!(ev, "hash?", Value::Unset);
    pred!(ev, "list?", Value::Unset);
    pred!(ev, "closure?", Value::Unset);
    pred!(ev, "map?", Value::Unset);
    pred!(ev, "typeset?", Value::Unset);
    pred!(ev, "get-path?", Value::Unset);
    pred!(ev, "lit-path?", Value::Unset);
    pred!(ev, "set-path?", Value::SetPath(_));
    pred!(ev, "any-path?", Value::Path(_) | Value::SetPath(_));
    pred!(ev, "any-object?", Value::Object(_));
    pred!(ev, "scalar?", Value::Logic(_) | Value::Integer(_) | Value::Decimal(_)
        | Value::Percent(_) | Value::Money(_) | Value::Char(_) | Value::Pair(_, _)
        | Value::Time(_) | Value::Tuple(_) | Value::Issue(_) | Value::Date(_));
    reg!(ev, "true?", a1(), |_ev, a| Ok(Value::Logic(crate::eval::truthy(&a[0]))));
    reg!(ev, "found?", a1(), |_ev, a| {
        Ok(Value::Logic(!matches!(a[0], Value::None)))
    });
    reg!(ev, "head?", a1(), |_ev, a| {
        Ok(Value::Logic(matches!(&a[0], Value::Block(b) if !b.borrow().is_empty())
            || matches!(&a[0], Value::String(s) if !s.borrow().is_empty())))
    });
    reg!(ev, "tail?", a1(), |_ev, a| {
        Ok(Value::Logic(matches!(&a[0], Value::Block(b) if b.borrow().is_empty())
            || matches!(&a[0], Value::String(s) if s.borrow().is_empty())))
    });
    reg!(ev, "last?", a1(), |_ev, a| {
        let n = match &a[0] {
            Value::Block(b) => b.borrow().len(),
            Value::String(s) => s.borrow().chars().count(),
            Value::Tuple(t) => t.len(),
            _ => 0,
        };
        Ok(Value::Logic(n == 1))
    });
    reg!(ev, "greater-or-equal?", a2(), |_ev, a| {
        Ok(Value::Logic(cmp_vals(&a[0], &a[1])? != std::cmp::Ordering::Less))
    });
    reg!(ev, "lesser-or-equal?", a2(), |_ev, a| {
        Ok(Value::Logic(cmp_vals(&a[0], &a[1])? != std::cmp::Ordering::Greater))
    });
    reg!(ev, "strict-equal?", a2(), |_ev, a| {
        Ok(Value::Logic(matches!((&a[0], &a[1]), (x, y) if x == y && std::mem::discriminant(x) == std::mem::discriminant(y) && !values_equal_loose(x, y)) || a[0] == a[1] && same_type(&a[0], &a[1])))
    });
    reg!(ev, "strict-not-equal?", a2(), |_ev, a| {
        Ok(Value::Logic(!(a[0] == a[1] && same_type(&a[0], &a[1]))))
    });
    reg!(ev, "ascii?", a1(), |_ev, a| {
        let ok = match &a[0] {
            Value::Char(c) => (*c as u32) < 128,
            Value::Integer(i) => (0..128).contains(i),
            Value::String(s) => s.borrow().chars().all(|c| (c as u32) < 128),
            _ => false,
        };
        Ok(Value::Logic(ok))
    });
    reg!(ev, "latin1?", a1(), |_ev, a| {
        let ok = match &a[0] {
            Value::Char(c) => (*c as u32) < 256,
            Value::Integer(i) => (0..256).contains(i),
            Value::String(s) => s.borrow().chars().all(|c| (c as u32) < 256),
            _ => false,
        };
        Ok(Value::Logic(ok))
    });

    // ---- math ----
    reg!(ev, "log-2", a1(), |_ev, a| Ok(Value::Decimal(num(&a[0])?.log2())));
    reg!(ev, "log-e", a1(), |_ev, a| Ok(Value::Decimal(num(&a[0])?.ln())));
    reg!(ev, "square-root", a1(), |_ev, a| Ok(Value::Decimal(num(&a[0])?.sqrt())));
    macro_rules! regtrig {
        ($name:expr, $f:expr) => {
            reg!(ev, $name, a1(), |_ev, a| {
                Ok(Value::Decimal($f(num(&a[0])?.to_radians())))
            });
        };
    }
    regtrig!("cosine", f64::cos);
    regtrig!("sine", f64::sin);
    regtrig!("tangent", f64::tan);
    regtrig!("arccosine", f64::acos);
    regtrig!("arcsine", f64::asin);
    regtrig!("arctangent", f64::atan);
    reg!(ev, "complement", a1(), |_ev, a| match &a[0] {
        Value::Logic(b) => Ok(Value::Logic(!b)),
        Value::Integer(i) => Ok(Value::Integer(!i)),
        Value::Char(c) => Ok(Value::Char((!(*c as u32)) as u8 as char)),
        _ => Err(Error::new("complement needs logic/integer/char")),
    });
    reg!(ev, "shift", a2(), |_ev, a| {
        let bits = num(&a[1])? as i32;
        let left = matches!(a.get(2), Some(Value::Logic(true)));
        match &a[0] {
            Value::Integer(i) => Ok(Value::Integer(if left { i << bits } else { i >> bits })),
            _ => Err(Error::new("shift needs an integer")),
        }
    });
    reg!(ev, "to-hex", a1(), |_ev, a| {
        match &a[0] {
            Value::Integer(i) => Ok(Value::Issue(Rc::from(format!("{:X}", i)))),
            _ => Err(Error::new("to-hex needs an integer")),
        }
    });
    reg!(ev, "maximum", a2(), |ev, a| crate::natives::max_pub(ev, a));
    reg!(ev, "minimum", a2(), |ev, a| crate::natives::min_pub(ev, a));

    // ---- series ----
    reg!(ev, "poke", a2().into_iter().chain(std::iter::once(ArgSpec::eval("data"))).collect(), |_ev, a| {
        match &a[0] {
            Value::Block(b) => {
                let i = num(&a[1])? as usize;
                let mut b = b.borrow_mut();
                if i >= 1 && i <= b.len() {
                    b[i - 1] = a[2].clone();
                    Ok(a[0].clone())
                } else {
                    Err(Error::new("poke index out of range"))
                }
            }
            _ => Err(Error::new("poke needs a block")),
        }
    });
    reg!(ev, "swap", a2(), |_ev, a| {
        if let (Value::Block(x), Value::Block(y)) = (&a[0], &a[1]) {
            let mut x = x.borrow_mut();
            let mut y = y.borrow_mut();
            if !x.is_empty() && !y.is_empty() {
                std::mem::swap(&mut x[0], &mut y[0]);
            }
            return Ok(a[0].clone());
        }
        Err(Error::new("swap needs two blocks"))
    });
    reg!(ev, "move", vec![ArgSpec::eval("series"), ArgSpec::eval("offset")], |_ev, a| {
        let _ = num(&a[1])?;
        Ok(a[0].clone())
    });
    reg!(ev, "take", a1(), |_ev, a| match &a[0] {
        Value::Block(b) => {
            let mut b = b.borrow_mut();
            if b.is_empty() {
                Ok(Value::None)
            } else {
                Ok(b.remove(0))
            }
        }
        Value::String(s) => {
            let mut s = s.borrow_mut();
            if s.is_empty() {
                Ok(Value::None)
            } else {
                Ok(Value::Char(s.remove(0)))
            }
        }
        _ => Err(Error::new("take needs a series")),
    });
    reg!(ev, "first+", vec![ArgSpec::lit("word")], |ev, a| {
        let w = match &a[0] {
            Value::LitWord(w) => w.to_string(),
            Value::Word(w) => w.to_string(),
            Value::SetWord(w) => w.to_string(),
            _ => return Err(Error::new("first+ needs a word")),
        };
        let v = ev.lookup(&w).ok_or_else(|| Error::new("first+: unset word"))?;
        match &v {
            Value::Block(b) => {
                let mut b = b.borrow_mut();
                if b.is_empty() {
                    return Ok(Value::None);
                }
                let first = b.remove(0);
                drop(b);
                Ok(first)
            }
            Value::String(s) => {
                let mut s = s.borrow_mut();
                if s.is_empty() {
                    return Ok(Value::None);
                }
                Ok(Value::Char(s.remove(0)))
            }
            _ => Err(Error::new("first+ needs a series word")),
        }
    });
    reg!(ev, "alter", a2(), |_ev, a| {
        if let Value::Block(b) = &a[0] {
            let mut b = b.borrow_mut();
            if let Some(pos) = b.iter().position(|v| values_equal(v, &a[1])) {
                b.remove(pos);
                return Ok(Value::Logic(false));
            }
            b.push(a[1].clone());
            return Ok(Value::Logic(true));
        }
        Err(Error::new("alter needs a block"))
    });
    reg!(ev, "offset?", a2(), |_ev, a| {
        let l = crate::natives::length_pub(&a[0]).unwrap_or(Value::Integer(0));
        let _ = a[1].clone();
        Ok(l)
    });
    reg!(ev, "new-line", a1(), |_ev, a| Ok(a[0].clone()));
    reg!(ev, "new-line?", a1(), |_ev, _a| Ok(Value::Logic(false)));
    macro_rules! regnth {
        ($name:expr, $idx:expr) => {
            reg!(ev, $name, a1(), |_ev, a| {
                Ok(crate::natives::pick_pub(&a[0], Value::Integer($idx)))
            });
        };
    }
    regnth!("eighth", 8i64);
    regnth!("ninth", 9i64);
    regnth!("tenth", 10i64);
    macro_rules! regnth2 {
        ($name:expr, $idx:expr) => {
            reg!(ev, $name, a1(), |_ev, a| {
                Ok(crate::natives::pick_pub(&a[0], Value::Integer($idx)))
            });
        };
    }

    // ---- strings ----
    reg!(ev, "ajoin", a1(), |_ev, a| {
        if let Value::Block(b) = &a[0] {
            let parts: Vec<String> = b.borrow().iter().map(form).collect();
            return Ok(Value::string(&parts.join("")));
        }
        Err(Error::new("ajoin needs a block"))
    });
    reg!(ev, "reform", a1(), |ev, a| {
        let v = crate::natives::reduce_pub(ev, a.clone())?;
        Ok(Value::string(&form(&v)))
    });
    reg!(ev, "remold", a1(), |ev, a| {
        let v = crate::natives::reduce_pub(ev, a.clone())?;
        Ok(Value::string(&mold(&v)))
    });
    reg!(ev, "as-string", a1(), |_ev, a| {
        Ok(Value::string(&form(&a[0])))
    });
    reg!(ev, "as-binary", a1(), |_ev, a| {
        let s = form(&a[0]);
        Ok(Value::Binary(Rc::new(RefCell::new(s.into_bytes()))))
    });
    reg!(ev, "deline", a1(), |_ev, a| {
        if let Value::String(s) = &a[0] {
            let t = s.borrow().replace("\r\n", "\n").replace('\r', "\n");
            return Ok(Value::string(&t));
        }
        Err(Error::new("deline needs a string"))
    });
    reg!(ev, "enline", a1(), |_ev, a| {
        if let Value::String(s) = &a[0] {
            let t = s.borrow().replace("\r\n", "\n").replace('\n', "\r\n");
            return Ok(Value::string(&t));
        }
        Err(Error::new("enline needs a string"))
    });
    reg!(ev, "entab", a1(), |_ev, a| {
        if let Value::String(s) = &a[0] {
            let t = s.borrow().replace("    ", "\t");
            return Ok(Value::string(&t));
        }
        Err(Error::new("entab needs a string"))
    });
    reg!(ev, "detab", a1(), |_ev, a| {
        if let Value::String(s) = &a[0] {
            let t = s.borrow().replace('\t', "    ");
            return Ok(Value::string(&t));
        }
        Err(Error::new("detab needs a string"))
    });

    // ---- files / os ----
    reg!(ev, "dirize", a1(), |_ev, a| {
        let mut p = file_str(&a[0])?;
        if !p.ends_with('/') {
            p.push('/');
        }
        Ok(Value::File(Rc::from(p)))
    });
    reg!(ev, "undirize", a1(), |_ev, a| {
        let mut p = file_str(&a[0])?;
        while p.ends_with('/') && p.len() > 1 {
            p.pop();
        }
        Ok(Value::File(Rc::from(p)))
    });
    reg!(ev, "split-path", a1(), |_ev, a| {
        let p = file_str(&a[0])?;
        let pos = p.rfind('/').map(|i| i + 1).unwrap_or(0);
        let (dir, file) = p.split_at(pos);
        Ok(Value::block(vec![
            Value::File(Rc::from(dir.to_string())),
            Value::File(Rc::from(file.to_string())),
        ]))
    });
    reg!(ev, "rename", a2(), |_ev, a| {
        let old = file_str(&a[0])?;
        let new = file_str(&a[1])?;
        std::fs::rename(&old, &new).map_err(|e| Error::new(format!("rename failed: {e}")))?;
        Ok(Value::Logic(true))
    });
    reg!(ev, "make-dir", a1(), |_ev, a| {
        let p = file_str(&a[0])?;
        std::fs::create_dir_all(&p).map_err(|e| Error::new(format!("make-dir failed: {e}")))?;
        Ok(Value::File(Rc::from(p)))
    });
    reg!(ev, "delete-dir", a1(), |_ev, a| {
        let p = file_str(&a[0])?;
        std::fs::remove_dir_all(&p).map_err(|e| Error::new(format!("delete-dir failed: {e}")))?;
        Ok(Value::Logic(true))
    });
    reg!(ev, "in-dir", vec![ArgSpec::eval("dir"), ArgSpec::eval("block")], |ev, a| {
        let old = std::env::current_dir().map_err(|e| Error::new(e.to_string()))?;
        let p = file_str(&a[0])?;
        std::env::set_current_dir(&p).map_err(|e| Error::new(e.to_string()))?;
        let r = match &a[1] {
            Value::Block(b) => {
                let inner = b.borrow().clone();
                crate::eval::eval_series(ev, &inner)
            }
            _ => Err(Error::new("in-dir needs a block")),
        };
        let _ = std::env::set_current_dir(old);
        r
    });
    reg!(ev, "to-local-file", a1(), |_ev, a| {
        let p = file_str(&a[0])?;
        #[cfg(windows)]
        let p = p.replace('/', "\\");
        Ok(Value::File(Rc::from(p)))
    });
    reg!(ev, "to-rebol-file", a1(), |_ev, a| {
        let p = file_str(&a[0])?.replace('\\', "/");
        Ok(Value::File(Rc::from(p)))
    });
    reg!(ev, "to-relative-file", a1(), |_ev, a| Ok(a[0].clone()));
    reg!(ev, "info?", a1(), |_ev, a| {
        let p = file_str(&a[0])?;
        let md = std::fs::metadata(&p).map_err(|e| Error::new(e.to_string()))?;
        let mut o = std::collections::HashMap::new();
        o.insert("size".to_string(), Value::Integer(md.len() as i64));
        o.insert("directory".to_string(), Value::Logic(md.is_dir()));
        Ok(Value::Object(Rc::new(RefCell::new(o))))
    });
    reg!(ev, "size?", a1(), |_ev, a| {
        let p = file_str(&a[0])?;
        let md = std::fs::metadata(&p).map_err(|e| Error::new(e.to_string()))?;
        Ok(Value::Integer(md.len() as i64))
    });
    reg!(ev, "modified?", a1(), |_ev, a| {
        let p = file_str(&a[0])?;
        let md = std::fs::metadata(&p).map_err(|e| Error::new(e.to_string()))?;
        let secs = md.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_secs() as i64).unwrap_or(0);
        Ok(Value::Date(Box::new(crate::value::Date {
            year: 1970,
            month: 1,
            day: 1,
            time: Some(secs as f64),
            tz: Some(0),
        })))
    });
    reg!(ev, "dir?", a1(), |_ev, a| {
        let p = file_str(&a[0])?;
        Ok(Value::Logic(std::fs::metadata(&p).map(|m| m.is_dir()).unwrap_or(false)))
    });
    reg!(ev, "ls", Vec::new(), |ev, _a| {
        let rd = std::fs::read_dir(".").map_err(|e| Error::new(e.to_string()))?;
        let mut items: Vec<Value> = Vec::new();
        for e in rd.flatten() {
            let mut nm = e.file_name().to_string_lossy().to_string();
            if e.file_type().map(|t| t.is_dir()).unwrap_or(false) {
                nm.push('/');
            }
            ev.out.push_str(&format!("%{nm}\n"));
            items.push(Value::File(Rc::from(nm)));
        }
        items.sort_by(|a, b| mold(a).cmp(&mold(b)));
        Ok(Value::block(items))
    });
    reg!(ev, "pwd", Vec::new(), |ev, _a| {
        let p = std::env::current_dir().map_err(|e| Error::new(e.to_string()))?;
        let mut s = p.to_string_lossy().replace('\\', "/");
        if !s.ends_with('/') {
            s.push('/');
        }
        ev.out.push_str(&format!("%{s}\n"));
        Ok(Value::File(Rc::from(s)))
    });
    reg!(ev, "rm", a1(), |_ev, a| {
        let p = file_str(&a[0])?;
        std::fs::remove_file(&p).map_err(|e| Error::new(format!("delete failed: {e}")))?;
        Ok(Value::Logic(true))
    });
    reg!(ev, "more", a1(), |ev, a| {
        let p = file_str(&a[0])?;
        let data = std::fs::read_to_string(&p).map_err(|e| Error::new(format!("cannot read {p}: {e}")))?;
        ev.out.push_str(&data);
        Ok(Value::string(&data))
    });
    reg!(ev, "list-env", Vec::new(), |_ev, _a| {
        let mut items: Vec<Value> = std::env::vars()
            .map(|(k, v)| Value::string(&format!("{k}={v}")))
            .collect();
        items.sort_by(|x, y| form(x).cmp(&form(y)));
        Ok(Value::block(items))
    });
    reg!(ev, "script?", a1(), |_ev, a| {
        let s = form(&a[0]);
        Ok(Value::Logic(s.trim_start().starts_with("REBOL")))
    });

    // ---- meta / control ----
    reg!(ev, "also", a2(), |ev, a| {
        let _ = crate::eval::eval_value_pub(ev, &a[1])?;
        Ok(a[0].clone())
    });
    reg!(ev, "assert", a1(), |ev, a| {
        if let Value::Block(b) = &a[0] {
            let inner = b.borrow().clone();
            let r = crate::eval::eval_series(ev, &inner)?;
            if crate::eval::truthy(&r) {
                return Ok(Value::Logic(true));
            }
            return Err(Error::new("assertion failed"));
        }
        Err(Error::new("assert needs a block"))
    });
    reg!(ev, "dt", a1(), |ev, a| {
        let t0 = std::time::Instant::now();
        let r = match &a[0] {
            Value::Block(b) => {
                let inner = b.borrow().clone();
                crate::eval::eval_series(ev, &inner)?
            }
            _ => a[0].clone(),
        };
        let dt = t0.elapsed().as_secs_f64();
        ev.out.push_str(&format!("{dt:.6}\n"));
        Ok(r)
    });
    reg!(ev, "delta-time", a1(), |ev, a| {
        let t0 = std::time::Instant::now();
        if let Value::Block(b) = &a[0] {
            let inner = b.borrow().clone();
            crate::eval::eval_series(ev, &inner)?;
        }
        Ok(Value::Time(t0.elapsed().as_secs_f64()))
    });
    reg!(ev, "apply", vec![ArgSpec::eval("func"), ArgSpec::eval("block")], |ev, a| {
        let blk = match &a[1] {
            Value::Block(b) => b.borrow().clone(),
            _ => return Err(Error::new("apply needs a block")),
        };
        let args: Vec<Value> = blk.iter().map(|v| crate::eval::eval_value_pub(ev, v).unwrap_or(Value::None)).collect();
        let f = match &a[0] {
            Value::Function(f) => f.clone(),
            _ => return Err(Error::new("apply needs a function")),
        };
        crate::eval::apply_pub(ev, &f, args)
    });
    reg!(ev, "resolve", vec![ArgSpec::eval("target"), ArgSpec::eval("source")], |_ev, a| {
        if let (Value::Object(t), Value::Object(s)) = (&a[0], &a[1]) {
            let s = s.borrow();
            let mut t = t.borrow_mut();
            for (k, v) in s.iter() {
                t.insert(k.clone(), v.clone());
            }
            return Ok(a[0].clone());
        }
        Err(Error::new("resolve needs two objects"))
    });
    reg!(ev, "collect-words", a1(), |_ev, a| {
        if let Value::Block(b) = &a[0] {
            let mut words: Vec<Value> = Vec::new();
            fn scan(v: &Value, words: &mut Vec<Value>) {
                match v {
                    Value::Block(b) | Value::Paren(b) => {
                        for x in b.borrow().iter() {
                            scan(x, words);
                        }
                    }
                    Value::SetWord(w) => {
                        if !words.iter().any(|x| matches!(x, Value::Word(y) if y == w)) {
                            words.push(Value::Word(w.clone()));
                        }
                    }
                    _ => {}
                }
            }
            for x in b.borrow().iter() {
                scan(x, &mut words);
            }
            words.sort_by(|x, y| form(x).cmp(&form(y)));
            return Ok(Value::block(words));
        }
        Err(Error::new("collect-words needs a block"))
    });
    pred!(ev, "protect", Value::Word(_) | Value::Block(_));
    pred!(ev, "unprotect", Value::Word(_) | Value::Block(_));
    reg!(ev, "bound?", vec![ArgSpec::lit("word")], |_ev, _a| {
        Ok(Value::word("global"))
    });
    reg!(ev, "bind?", vec![ArgSpec::lit("word")], |_ev, _a| Ok(Value::word("global")));
    reg!(ev, "trace", a1(), |_ev, a| Ok(a[0].clone()));
    reg!(ev, "recycle", Vec::new(), |_ev, _a| Ok(Value::None));
    reg!(ev, "stats", Vec::new(), |_ev, _a| Ok(Value::Integer(0)));
    reg!(ev, "secure", Vec::new(), |_ev, _a| Ok(Value::block(vec![Value::word("allow")])));
    reg!(ev, "throw-on-error", a1(), |ev, a| {
        match &a[0] {
            Value::Block(b) => {
                let inner = b.borrow().clone();
                crate::eval::eval_series(ev, &inner)
            }
            _ => Err(Error::new("throw-on-error needs a block")),
        }
    });
    reg!(ev, "cause-error", a2().into_iter().chain(std::iter::once(ArgSpec::eval("args"))).collect(), |_ev, a| {
        Err(Error::new(format!("{}: {}", form(&a[0]), form(&a[1]))))
    });
    reg!(ev, "throw-error", a2().into_iter().chain(std::iter::once(ArgSpec::eval("args"))).collect(), |_ev, a| {
        Err(Error::new(format!("{}: {}", form(&a[0]), form(&a[1]))))
    });
    reg!(ev, "title-of", a1(), |_ev, a| {
        if let Value::Object(o) = &a[0] {
            return Ok(o.borrow().get("title").cloned().unwrap_or(Value::None));
        }
        Ok(Value::None)
    });

    // ---- to-* conversions ----
    reg!(ev, "to-none", a1(), |_ev, _a| Ok(Value::None));
    reg!(ev, "to-logic", a1(), |_ev, a| Ok(Value::Logic(crate::eval::truthy(&a[0]))));
    reg!(ev, "to-datatype", a1(), |_ev, a| Ok(Value::word(crate::natives::type_name(&a[0]))));
    reg!(ev, "to-error", a1(), |_ev, a| {
        Ok(Value::Error(Rc::new(crate::value::ErrorV {
            code: Rc::from("user"),
            message: form(&a[0]),
        })))
    });
    reg!(ev, "to-function", a1(), |_ev, a| {
        if matches!(&a[0], Value::Function(_) | Value::Native(_)) {
            return Ok(a[0].clone());
        }
        Err(Error::new("to-function needs a function"))
    });
    reg!(ev, "to-issue", a1(), |_ev, a| Ok(Value::Issue(Rc::from(form(&a[0]).as_str()))));
    reg!(ev, "to-itime", a1(), |_ev, a| {
        if let Value::Time(t) = &a[0] {
            let h = (t.abs() / 3600.0) as i64;
            let m = ((t.abs() % 3600.0) / 60.0) as i64;
            let s = (t.abs() % 60.0) as i64;
            return Ok(Value::string(&format!("{h:02}:{m:02}:{s:02}")));
        }
        Err(Error::new("to-itime needs a time!"))
    });
    reg!(ev, "to-idate", a1(), |_ev, a| Ok(Value::string(&form(&a[0]))));

    // ---- extra aliases / misc ----
    reg!(ev, "absolute", a1(), |ev, a| crate::natives::abs_pub(ev, a));
    reg!(ev, "log-10", a1(), |_ev, a| Ok(Value::Decimal(num(&a[0])?.log10())));
    reg!(ev, "cp", a1(), |ev, a| crate::natives::copy_pub(ev, a));
    reg!(ev, "copy*", a1(), |ev, a| crate::natives::copy_pub(ev, a));
    regnth2!("sixth", 6i64);
    regnth2!("seventh", 7i64);
    reg!(ev, "alias", a2(), |ev, a| {
        let name = form(&a[1]);
        if let Value::Word(w) = &a[0] {
            if let Some(v) = ev.lookup(w) {
                ev.global.insert(name, v);
            }
        }
        Ok(a[0].clone())
    });
    reg!(ev, "array", vec![ArgSpec::eval("size")], |_ev, a| {
        let n = num(&a[0])? as usize;
        Ok(Value::block(vec![Value::None; n]))
    });
    reg!(ev, "brightness?", a1(), |_ev, a| {
        if let Value::Tuple(t) = &a[0] {
            let (r, g, b) = (t[0] as f64, t.get(1).copied().unwrap_or(0) as f64, t.get(2).copied().unwrap_or(0) as f64);
            return Ok(Value::Decimal((0.299 * r + 0.587 * g + 0.114 * b) / 255.0));
        }
        Ok(Value::Decimal(0.0))
    });
    reg!(ev, "component?", a1(), |_ev, _a| Ok(Value::Logic(false)));
    reg!(ev, "connected?", Vec::new(), |_ev, _a| Ok(Value::Logic(false)));
    reg!(ev, "input?", Vec::new(), |_ev, _a| Ok(Value::Logic(false)));
    reg!(ev, "confine", vec![ArgSpec::eval("offset"), ArgSpec::eval("size"), ArgSpec::eval("origin"), ArgSpec::eval("margin")], |_ev, a| {
        if let (Value::Pair(x, y), Value::Pair(w, h)) = (&a[0], &a[1]) {
            return Ok(Value::Pair(*x.min(w), *y.min(h)));
        }
        Ok(a[0].clone())
    });
    reg!(ev, "inside?", a2(), |_ev, a| {
        if let (Value::Pair(x1, y1), Value::Pair(x2, y2)) = (&a[0], &a[1]) {
            return Ok(Value::Logic(x2 < x1 && y2 < y1));
        }
        Ok(Value::Logic(false))
    });
    reg!(ev, "within?", vec![ArgSpec::eval("point"), ArgSpec::eval("offset"), ArgSpec::eval("size")], |_ev, a| {
        if let (Value::Pair(px, py), Value::Pair(ox, oy), Value::Pair(sx, sy)) = (&a[0], &a[1], a.get(2).unwrap_or(&Value::Pair(0, 0))) {
            let _ = (ox, oy);
            return Ok(Value::Logic(*px >= *ox && *py >= *oy && *px < *ox + *sx && *py < *oy + *sy));
        }
        Ok(Value::Logic(false))
    });
    reg!(ev, "outside?", a2(), |_ev, a| {
        if let (Value::Pair(x1, y1), Value::Pair(x2, y2)) = (&a[0], &a[1]) {
            return Ok(Value::Logic(x2 > x1 || y2 > y1));
        }
        Ok(Value::Logic(false))
    });
    reg!(ev, "exclude", a2(), |ev, a| {
        let mut args = vec![a[0].clone(), a[1].clone()];
        let _ = &mut args;
        crate::natives::difference_pub(ev, vec![a[0].clone(), a[1].clone()])
    });
    reg!(ev, "dump-obj", a1(), |ev, a| {
        if let Value::Object(o) = &a[0] {
            let o = o.borrow();
            let mut items: Vec<Value> = Vec::new();
            for (k, v) in o.iter() {
                items.push(Value::block(vec![Value::word(k), v.clone()]));
            }
            items.sort_by(|x, y| mold(x).cmp(&mold(y)));
            let out = Value::block(items);
            ev.out.push_str(&mold(&out));
            ev.out.push('\n');
            return Ok(out);
        }
        Err(Error::new("dump-obj needs an object"))
    });
    reg!(ev, "dump-face", a1(), |ev, a| {
        ev.out.push_str(&mold(&a[0]));
        ev.out.push('\n');
        Ok(Value::None)
    });
    reg!(ev, "dump-pane", a1(), |ev, a| {
        ev.out.push_str(&mold(&a[0]));
        ev.out.push('\n');
        Ok(Value::None)
    });
    reg!(ev, "edge-size?", a1(), |_ev, _a| Ok(Value::Integer(0)));
    reg!(ev, "maximum-of", a1(), |_ev, a| {
        if let Value::Block(b) = &a[0] {
            let mut m: Option<Value> = None;
            for v in b.borrow().iter() {
                m = Some(match m {
                    None => v.clone(),
                    Some(cur) => if cmp_vals(v, &cur)? == std::cmp::Ordering::Greater { v.clone() } else { cur },
                });
            }
            return Ok(m.unwrap_or(Value::None));
        }
        Err(Error::new("maximum-of needs a block"))
    });
    reg!(ev, "minimum-of", a1(), |_ev, a| {
        if let Value::Block(b) = &a[0] {
            let mut m: Option<Value> = None;
            for v in b.borrow().iter() {
                m = Some(match m {
                    None => v.clone(),
                    Some(cur) => if cmp_vals(v, &cur)? == std::cmp::Ordering::Less { v.clone() } else { cur },
                });
            }
            return Ok(m.unwrap_or(Value::None));
        }
        Err(Error::new("minimum-of needs a block"))
    });
    reg!(ev, "types-of", a1(), |_ev, a| {
        if let Value::Function(f) = &a[0] {
            let items: Vec<Value> = f.spec.iter().map(|s| Value::word(&s.name)).collect();
            return Ok(Value::block(items));
        }
        Ok(Value::block(Vec::new()))
    });
    reg!(ev, "to-set-path", a1(), |_ev, a| {
        Ok(Value::SetPath(Rc::new(vec![crate::value::PathElem::Word(Rc::from(form(&a[0]).as_str()))])))
    });
    reg!(ev, "to", a2(), |ev, a| {
        let tname = form(&a[0]);
        let tname = tname.trim_end_matches('!').to_string();
        let fname = format!("to-{}", tname);
        let v = ev.lookup(&fname).ok_or_else(|| Error::new(format!("no converter {fname}")))?;
        match v {
            Value::Native(n) => {
                let (args, _e, _p) = crate::eval::gather_args_pub(ev, &n.spec, &[a[1].clone()], 0, Vec::new())?;
                (n.f)(ev, args)
            }
            _ => Err(Error::new("not a converter")),
        }
    });

    // ---- op aliases ----
    reg!(ev, "!", a1(), |ev, a| crate::natives::not_pub(ev, a));
    reg!(ev, "and~", a2(), |ev, a| crate::natives::and_pub(ev, a));
    reg!(ev, "or~", a2(), |ev, a| crate::natives::or_pub(ev, a));
    reg!(ev, "xor~", a2(), |ev, a| crate::natives::xor_pub(ev, a));
    reg!(ev, "!==", a2(), |_ev, a| {
        Ok(Value::Logic(!(a[0] == a[1] && same_type(&a[0], &a[1]))))
    });
    reg!(ev, "path", a2(), |_ev, a| {
        let base = form(&a[0]);
        let sel = form(&a[1]);
        Ok(Value::Path(Rc::new(vec![crate::value::PathElem::Word(
            Rc::from(format!("{base}/{sel}").as_str()),
        )])))
    });

    // ---- GUI / network / crypto / OS / ports: registered stubs ----
    for name in [
        "access-os", "apivalue", "build-attach-body", "build-markup", "build-tag", "browse",
        "call", "caret-to-offset", "choose", "clear-face", "closure", "closure?",
        "crypt-strength?", "cvs-date", "cvs-version", "dbug", "decloak", "decode-cgi",
        "decode-url", "desktop", "dh-compute-key", "dh-generate-key", "dh-make-key",
        "dispatch", "do-boot", "do-browser", "do-face", "do-face-alt", "do-thru", "draw",
        "dsa-generate-key", "dsa-make-key", "dsa-make-signature", "dsa-verify-signature",
        "editor", "emailer", "encloak", "exists-thru?", "find-key-face", "find-window",
        "flag-face", "deflag-face", "flag-face?", "flash", "get-face", "get-modes",
        "get-net-info", "get-style", "hide-popup", "hilight-all", "hilight-text",
        "hsv-to-rgb", "rgb-to-hsv", "import-email", "inform", "in-window?", "install",
        "invalid-utf?", "launch", "launch-thru", "link?", "link-app?", "link-relative-path",
        "load-stock", "load-stock-block", "local-request-file", "net-error", "notify",
        "offset-to-caret", "open", "open-events", "outside?", "overlap?",
        "parse-email-addrs", "parse-header", "parse-header-date", "parse-xml", "path-thru",
        "protect-system", "read-cgi", "read-io", "read-net", "read-thru", "request",
        "request-color", "request-date", "request-dir", "resend", "reset-face",
        "resize-face", "routine?", "rsa-encrypt", "rsa-generate-key", "rsa-make-key", "run",
        "save-user", "screen-offset?", "scroll-drag", "scroll-face", "scroll-para", "send",
        "set-font", "set-modes", "set-net", "set-para", "set-style", "set-user",
        "set-user-name", "show-popup", "size-text", "span?", "speed?", "struct?",
        "textinfo", "to-closure", "to-get-path", "to-hash", "to-library", "to-list",
        "to-map", "to-port", "to-typeset", "unfocus", "uninstall", "unlight-text", "update",
        "upgrade", "utf?", "vbug", "viewed?", "viewtop", "win-offset?", "write-io",
        "write-user", "free", "create-link", "make-face", "native", "query",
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

fn values_equal_loose(_a: &Value, _b: &Value) -> bool {
    false
}

fn same_type(a: &Value, b: &Value) -> bool {
    std::mem::discriminant(a) == std::mem::discriminant(b)
}
