use crate::error::{Error, Res};
use crate::eval::Eval;
use crate::format::{form, mold};
use crate::value::{ArgMode, ArgSpec, Value};
use std::cell::RefCell;
use std::rc::Rc;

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

fn is_num(v: &Value) -> bool {
    matches!(
        v,
        Value::Integer(_) | Value::Decimal(_) | Value::Percent(_) | Value::Money(_) | Value::Time(_)
    )
}

fn make_num(a: f64, b: &Value, force_decimal: bool) -> Value {
    let percent = matches!(b, Value::Percent(_));
    if !force_decimal && !matches!(b, Value::Decimal(_)) && a.fract() == 0.0 {
        Value::Integer(a as i64)
    } else if percent {
        Value::Percent(a)
    } else {
        Value::Decimal(a)
    }
}

fn binary_math(
    ev: &mut Eval,
    args: Vec<Value>,
    f: fn(f64, f64) -> f64,
    force_decimal: bool,
) -> Res<Value> {
    let _ = ev;
    let a = num(&args[0])?;
    let b = num(&args[1])?;
    Ok(make_num(f(a, b), &args[1], force_decimal))
}

fn n_add(ev: &mut Eval, a: Vec<Value>) -> Res<Value> {
    if let (Value::Date(d), Value::Integer(n)) = (&a[0], &a[1]) {
        let days = days_from_civil(d.year, d.month, d.day) + *n;
        let (y, m, dd) = civil_from_days_pub(days);
        return Ok(Value::Date(Box::new(crate::value::Date {
            year: y,
            month: m,
            day: dd,
            time: d.time,
            tz: d.tz,
        })));
    }
    if let (Value::Time(x), Value::Time(y)) = (&a[0], &a[1]) {
        return Ok(Value::Time(x + y));
    }
    binary_math(ev, a, |x, y| x + y, false)
}
fn n_sub(ev: &mut Eval, a: Vec<Value>) -> Res<Value> {
    binary_math(ev, a, |x, y| x - y, false)
}
fn n_mul(ev: &mut Eval, a: Vec<Value>) -> Res<Value> {
    binary_math(ev, a, |x, y| x * y, false)
}
fn n_div(ev: &mut Eval, a: Vec<Value>) -> Res<Value> {
    if num(&a[1])? == 0.0 {
        return Err(Error::new("divide by zero"));
    }
    binary_math(ev, a, |x, y| x / y, true)
}
fn n_fdiv(_ev: &mut Eval, a: Vec<Value>) -> Res<Value> {
    let x = num(&a[0])?;
    let y = num(&a[1])?;
    Ok(Value::Integer((x / y).floor() as i64))
}
fn n_mod(_ev: &mut Eval, a: Vec<Value>) -> Res<Value> {
    let x = num(&a[0])?;
    let y = num(&a[1])?;
    Ok(Value::Integer((x % y) as i64))
}
fn n_power(ev: &mut Eval, a: Vec<Value>) -> Res<Value> {
    binary_math(ev, a, |x, y| x.powf(y), false)
}
fn n_abs(_ev: &mut Eval, a: Vec<Value>) -> Res<Value> {
    let x = num(&a[0])?;
    Ok(make_num(x.abs(), &a[0], matches!(a[0], Value::Decimal(_))))
}
fn n_negate(_ev: &mut Eval, a: Vec<Value>) -> Res<Value> {
    let x = num(&a[0])?;
    Ok(make_num(-x, &a[0], matches!(a[0], Value::Decimal(_))))
}
fn n_min(_ev: &mut Eval, a: Vec<Value>) -> Res<Value> {
    let x = num(&a[0])?;
    let y = num(&a[1])?;
    Ok(if x <= y { a[0].clone() } else { a[1].clone() })
}
fn n_max(_ev: &mut Eval, a: Vec<Value>) -> Res<Value> {
    let x = num(&a[0])?;
    let y = num(&a[1])?;
    Ok(if x >= y { a[0].clone() } else { a[1].clone() })
}

fn compare(a: &Value, b: &Value) -> Res<std::cmp::Ordering> {
    if is_num(a) && is_num(b) {
        let x = num(a)?;
        let y = num(b)?;
        return x.partial_cmp(&y).ok_or_else(|| Error::new("cannot compare"));
    }
    match (a, b) {
        (Value::String(x), Value::String(y)) => Ok(x.borrow().cmp(&y.borrow())),
        (Value::Char(x), Value::Char(y)) => Ok(x.cmp(y)),
        (Value::Word(x), Value::Word(y)) => Ok(x.cmp(y)),
        _ => Err(Error::new("cannot compare these values")),
    }
}

fn cmp_op(a: Vec<Value>, f: fn(std::cmp::Ordering) -> bool) -> Res<Value> {
    Ok(Value::Logic(f(compare(&a[0], &a[1])?)))
}
fn n_eq(e: &mut Eval, a: Vec<Value>) -> Res<Value> {
    let _ = e;
    if is_num(&a[0]) && is_num(&a[1]) {
        return Ok(Value::Logic(num(&a[0])? == num(&a[1])?));
    }
    Ok(Value::Logic(a[0] == a[1]))
}
fn n_strict_eq(e: &mut Eval, a: Vec<Value>) -> Res<Value> {
    let _ = e;
    Ok(Value::Logic(
        std::mem::discriminant(&a[0]) == std::mem::discriminant(&a[1]) && a[0] == a[1],
    ))
}
fn n_lt(e: &mut Eval, a: Vec<Value>) -> Res<Value> {
    let _ = e;
    cmp_op(a, |o| o == std::cmp::Ordering::Less)
}
fn n_le(e: &mut Eval, a: Vec<Value>) -> Res<Value> {
    let _ = e;
    cmp_op(a, |o| o != std::cmp::Ordering::Greater)
}
fn n_gt(e: &mut Eval, a: Vec<Value>) -> Res<Value> {
    let _ = e;
    cmp_op(a, |o| o == std::cmp::Ordering::Greater)
}
fn n_ge(e: &mut Eval, a: Vec<Value>) -> Res<Value> {
    let _ = e;
    cmp_op(a, |o| o != std::cmp::Ordering::Less)
}
fn n_not(_ev: &mut Eval, a: Vec<Value>) -> Res<Value> {
    Ok(Value::Logic(!crate::eval::truthy(&a[0])))
}
fn n_xor(ev: &mut Eval, a: Vec<Value>) -> Res<Value> {
    let _ = ev;
    Ok(Value::Logic(
        crate::eval::truthy(&a[0]) != crate::eval::truthy(&a[1]),
    ))
}

fn n_print(ev: &mut Eval, a: Vec<Value>) -> Res<Value> {
    ev.out.push_str(&form(&a[0]));
    ev.out.push('\n');
    Ok(a[0].clone())
}
fn n_prin(ev: &mut Eval, a: Vec<Value>) -> Res<Value> {
    ev.out.push_str(&form(&a[0]));
    Ok(a[0].clone())
}
fn n_probe(ev: &mut Eval, a: Vec<Value>) -> Res<Value> {
    ev.out.push_str(&mold(&a[0]));
    ev.out.push('\n');
    Ok(a[0].clone())
}
fn n_mold(ev: &mut Eval, a: Vec<Value>) -> Res<Value> {
    let _ = ev;
    Ok(Value::string(&mold(&a[0])))
}
fn n_form(ev: &mut Eval, a: Vec<Value>) -> Res<Value> {
    let _ = ev;
    Ok(Value::string(&form(&a[0])))
}

fn block_at(v: &Value, i: i64) -> Res<Value> {
    match v {
        Value::Block(b) => {
            let b = b.borrow();
            let n = b.len() as i64;
            let idx = if i > 0 {
                i - 1
            } else if i < 0 {
                n + i
            } else {
                return Ok(Value::None);
            };
            Ok(b.get(idx as usize).cloned().unwrap_or(Value::None))
        }
        Value::String(s) => {
            let s = s.borrow();
            let n = s.chars().count() as i64;
            let idx = if i > 0 {
                i - 1
            } else if i < 0 {
                n + i
            } else {
                return Ok(Value::None);
            };
            Ok(Value::Char(
                s.chars().nth(idx as usize).unwrap_or('\0'),
            ))
        }
        _ => Err(Error::new("not a series")),
    }
}

fn n_length(ev: &mut Eval, a: Vec<Value>) -> Res<Value> {
    let _ = ev;
    match &a[0] {
        Value::Block(b) => Ok(Value::Integer(b.borrow().len() as i64)),
        Value::String(s) => Ok(Value::Integer(s.borrow().chars().count() as i64)),
        Value::Binary(b) => Ok(Value::Integer(b.borrow().len() as i64)),
        _ => Err(Error::new("length? needs a series")),
    }
}
fn n_pick(ev: &mut Eval, a: Vec<Value>) -> Res<Value> {
    let _ = ev;
    let i = crate::eval::as_int(&a[1], "pick")?;
    block_at(&a[0], i)
}
fn n_first(ev: &mut Eval, a: Vec<Value>) -> Res<Value> {
    let _ = ev;
    block_at(&a[0], 1)
}
fn n_second(ev: &mut Eval, a: Vec<Value>) -> Res<Value> {
    let _ = ev;
    block_at(&a[0], 2)
}
fn n_third(ev: &mut Eval, a: Vec<Value>) -> Res<Value> {
    let _ = ev;
    block_at(&a[0], 3)
}
fn n_last(ev: &mut Eval, a: Vec<Value>) -> Res<Value> {
    let _ = ev;
    block_at(&a[0], -1)
}
fn n_head(ev: &mut Eval, a: Vec<Value>) -> Res<Value> {
    let _ = ev;
    Ok(a[0].clone())
}
fn n_tail(ev: &mut Eval, a: Vec<Value>) -> Res<Value> {
    let _ = ev;
    match &a[0] {
        Value::Block(_) => Ok(Value::block(Vec::new())),
        Value::String(_) => Ok(Value::string("")),
        _ => Err(Error::new("tail needs a series")),
    }
}
fn n_next(ev: &mut Eval, a: Vec<Value>) -> Res<Value> {
    let _ = ev;
    match &a[0] {
        Value::Block(b) => {
            let b = b.borrow();
            Ok(Value::block(b.iter().skip(1).cloned().collect()))
        }
        _ => Err(Error::new("next needs a block")),
    }
}
fn n_skip(ev: &mut Eval, a: Vec<Value>) -> Res<Value> {
    let _ = ev;
    let n = crate::eval::as_int(&a[1], "skip")?;
    match &a[0] {
        Value::Block(b) => {
            let b = b.borrow();
            let len = b.len() as i64;
            let start = if n >= 0 { (n - 1).max(0) } else { (len + n).max(0) } as usize;
            Ok(Value::block(b.iter().skip(start).cloned().collect()))
        }
        Value::String(s) => {
            let s = s.borrow();
            let len = s.chars().count() as i64;
            let start = if n >= 0 { (n - 1).max(0) } else { (len + n).max(0) } as usize;
            Ok(Value::string(&s.chars().skip(start).collect::<String>()))
        }
        _ => Err(Error::new("skip needs a series")),
    }
}
fn n_append(ev: &mut Eval, a: Vec<Value>) -> Res<Value> {
    let _ = ev;
    match &a[0] {
        Value::Block(b) => {
            let mut b = b.borrow_mut();
            match &a[1] {
                Value::Block(vals) => b.extend(vals.borrow().iter().cloned()),
                other => b.push(other.clone()),
            }
            Ok(a[0].clone())
        }
        Value::String(s) => {
            let mut s = s.borrow_mut();
            match &a[1] {
                Value::String(t) => s.push_str(&t.borrow()),
                Value::Char(c) => s.push(*c),
                Value::Block(vals) => {
                    for v in vals.borrow().iter() {
                        s.push_str(&form(v));
                    }
                }
                other => s.push_str(&form(other)),
            }
            Ok(a[0].clone())
        }
        _ => Err(Error::new("append needs a series")),
    }
}
fn n_insert(ev: &mut Eval, a: Vec<Value>) -> Res<Value> {
    let _ = ev;
    match &a[0] {
        Value::Block(b) => {
            let mut b = b.borrow_mut();
            match &a[1] {
                Value::Block(vals) => {
                    let vals = vals.borrow().clone();
                    let mut tail = b.split_off(0);
                    b.extend(vals);
                    b.append(&mut tail);
                }
                other => b.insert(0, other.clone()),
            }
            Ok(a[0].clone())
        }
        Value::String(s) => {
            let mut s = s.borrow_mut();
            let add = form(&a[1]);
            s.insert_str(0, &add);
            Ok(a[0].clone())
        }
        _ => Err(Error::new("insert needs a series")),
    }
}
fn n_remove(ev: &mut Eval, a: Vec<Value>) -> Res<Value> {
    let _ = ev;
    match &a[0] {
        Value::Block(b) => {
            let mut b = b.borrow_mut();
            if !b.is_empty() {
                b.remove(0);
            }
            Ok(a[0].clone())
        }
        Value::String(s) => {
            let mut s = s.borrow_mut();
            if !s.is_empty() {
                s.remove(0);
            }
            Ok(a[0].clone())
        }
        _ => Err(Error::new("remove needs a series")),
    }
}
fn n_clear(ev: &mut Eval, a: Vec<Value>) -> Res<Value> {
    let _ = ev;
    match &a[0] {
        Value::Block(b) => {
            b.borrow_mut().clear();
            Ok(a[0].clone())
        }
        Value::String(s) => {
            s.borrow_mut().clear();
            Ok(a[0].clone())
        }
        _ => Err(Error::new("clear needs a series")),
    }
}
fn n_copy(ev: &mut Eval, a: Vec<Value>) -> Res<Value> {
    let _ = ev;
    match &a[0] {
        Value::Block(b) => Ok(Value::block(b.borrow().clone())),
        Value::String(s) => Ok(Value::string(&s.borrow())),
        Value::Binary(b) => Ok(Value::Binary(Rc::new(RefCell::new(b.borrow().clone())))),
        other => Ok(other.clone()),
    }
}
fn n_part(ev: &mut Eval, a: Vec<Value>) -> Res<Value> {
    let _ = ev;
    let n = crate::eval::as_int(&a[1], "part")? as usize;
    match &a[0] {
        Value::Block(b) => Ok(Value::block(b.borrow().iter().take(n).cloned().collect())),
        Value::String(s) => Ok(Value::string(&s.borrow().chars().take(n).collect::<String>())),
        _ => Err(Error::new("part needs a series")),
    }
}
fn n_reverse(ev: &mut Eval, a: Vec<Value>) -> Res<Value> {
    let _ = ev;
    match &a[0] {
        Value::Block(b) => {
            b.borrow_mut().reverse();
            Ok(a[0].clone())
        }
        Value::String(s) => {
            let rev: String = s.borrow().chars().rev().collect();
            *s.borrow_mut() = rev;
            Ok(a[0].clone())
        }
        _ => Err(Error::new("reverse needs a series")),
    }
}
fn n_find(ev: &mut Eval, a: Vec<Value>) -> Res<Value> {
    let _ = ev;
    match &a[0] {
        Value::Block(b) => {
            let b = b.borrow();
            for (i, v) in b.iter().enumerate() {
                if values_equal(v, &a[1]) {
                    return Ok(Value::Integer(i as i64 + 1));
                }
            }
            Ok(Value::None)
        }
        Value::String(s) => {
            let s = s.borrow();
            let needle = form(&a[1]);
            if let Some(pos) = s.find(&needle) {
                return Ok(Value::Integer(s[..pos].chars().count() as i64 + 1));
            }
            Ok(Value::None)
        }
        _ => Err(Error::new("find needs a series")),
    }
}
fn n_select(ev: &mut Eval, a: Vec<Value>) -> Res<Value> {
    let _ = ev;
    match &a[0] {
        Value::Block(b) => {
            let b = b.borrow();
            for i in 0..b.len() {
                if values_equal(&b[i], &a[1]) {
                    return Ok(b.get(i + 1).cloned().unwrap_or(Value::None));
                }
            }
            Ok(Value::None)
        }
        _ => Err(Error::new("select needs a block")),
    }
}
fn n_sort(ev: &mut Eval, a: Vec<Value>) -> Res<Value> {
    let _ = ev;
    let rev = matches!(a.get(1), Some(Value::Logic(true)));
    match &a[0] {
        Value::Block(b) => {
            let mut b = b.borrow_mut();
            b.sort_by(|x, y| {
                let ord = if is_num(x) && is_num(y) {
                    num(x).unwrap().partial_cmp(&num(y).unwrap()).unwrap()
                } else {
                    mold(x).cmp(&mold(y))
                };
                if rev {
                    ord.reverse()
                } else {
                    ord
                }
            });
            Ok(a[0].clone())
        }
        _ => Err(Error::new("sort needs a block")),
    }
}

pub fn values_equal(a: &Value, b: &Value) -> bool {
    if is_num(a) && is_num(b) {
        return num(a).unwrap() == num(b).unwrap();
    }
    a == b
}

pub fn type_name(v: &Value) -> &'static str {
    match v {
        Value::None => "none!",
        Value::Unset => "unset!",
        Value::Logic(_) => "logic!",
        Value::Integer(_) => "integer!",
        Value::Decimal(_) => "decimal!",
        Value::Percent(_) => "percent!",
        Value::Money(_) => "money!",
        Value::Char(_) => "char!",
        Value::String(_) => "string!",
        Value::Word(_) => "word!",
        Value::LitWord(_) => "lit-word!",
        Value::SetWord(_) => "set-word!",
        Value::GetWord(_) => "get-word!",
        Value::Refinement(_) => "refinement!",
        Value::Path(_) => "path!",
        Value::SetPath(_) => "set-path!",
        Value::Block(_) => "block!",
        Value::Paren(_) => "paren!",
        Value::Issue(_) => "issue!",
        Value::Pair(..) => "pair!",
        Value::Time(_) => "time!",
        Value::Date(_) => "date!",
        Value::Email(_) => "email!",
        Value::Url(_) => "url!",
        Value::File(_) => "file!",
        Value::Tag(_) => "tag!",
        Value::Binary(_) => "binary!",
        Value::Tuple(_) => "tuple!",
        Value::Function(_) => "function!",
        Value::Native(_) => "native!",
        Value::Object(_) => "object!",
        Value::Error(_) => "error!",
        Value::Charset(_) => "charset!",
    }
}

fn n_type(ev: &mut Eval, a: Vec<Value>) -> Res<Value> {
    let _ = ev;
    Ok(Value::word(type_name(&a[0])))
}
fn n_value_q(ev: &mut Eval, a: Vec<Value>) -> Res<Value> {
    match &a[0] {
        Value::LitWord(w) | Value::Word(w) => Ok(Value::Logic(ev.lookup(w).is_some())),
        _ => Ok(Value::Logic(false)),
    }
}
fn n_set_q(ev: &mut Eval, a: Vec<Value>) -> Res<Value> {
    match &a[0] {
        Value::LitWord(w) | Value::Word(w) => Ok(Value::Logic(
            ev.lookup(w).map(|v| !matches!(v, Value::Unset)).unwrap_or(false),
        )),
        _ => Ok(Value::Logic(false)),
    }
}
fn n_get(ev: &mut Eval, a: Vec<Value>) -> Res<Value> {
    match &a[0] {
        Value::Word(w) | Value::LitWord(w) => ev
            .lookup(w)
            .ok_or_else(|| Error::new(format!("{w} has no value"))),
        other => Ok(other.clone()),
    }
}
fn n_set(ev: &mut Eval, a: Vec<Value>) -> Res<Value> {
    match &a[0] {
        Value::Word(w) | Value::LitWord(w) => {
            let w = w.clone();
            ev.set_word(&w, a[1].clone());
            Ok(a[1].clone())
        }
        _ => Err(Error::new("set needs a word")),
    }
}
fn n_in(ev: &mut Eval, a: Vec<Value>) -> Res<Value> {
    match (&a[0], &a[1]) {
        (Value::Object(o), Value::LitWord(w)) => {
            let _ = ev;
            if o.borrow().contains_key(&crate::eval::norm(w)) {
                Ok(Value::Path(Rc::new(vec![
                    crate::value::PathElem::Word(Rc::from("self")),
                    crate::value::PathElem::Word(w.clone()),
                ])))
            } else {
                Ok(Value::None)
            }
        }
        _ => Err(Error::new("in needs an object and a lit-word")),
    }
}
fn n_random(ev: &mut Eval, a: Vec<Value>) -> Res<Value> {
    let _ = ev;
    use std::time::{SystemTime, UNIX_EPOCH};
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.subsec_nanos())
        .unwrap_or(0) as u64
        ^ (SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0)
            .rotate_left(13));
    match &a[0] {
        Value::Integer(n) if *n > 0 => Ok(Value::Integer(1 + (nanos % *n as u64) as i64)),
        Value::Decimal(f) if *f > 0.0 => Ok(Value::Decimal(1.0 + (nanos as f64 / u64::MAX as f64) * f)),
        Value::Block(b) => {
            let b = b.borrow();
            if b.is_empty() {
                return Ok(Value::None);
            }
            Ok(b[(nanos as usize) % b.len()].clone())
        }
        _ => Err(Error::new("random needs an integer or block")),
    }
}
fn n_now(ev: &mut Eval, a: Vec<Value>) -> Res<Value> {
    let _ = (ev, a);
    use std::time::{SystemTime, UNIX_EPOCH};
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0) as i64;
    let days = secs.div_euclid(86400);
    let tod = secs.rem_euclid(86400) as f64;
    let (y, m, d) = civil_from_days(days);
    Ok(Value::Date(Box::new(crate::value::Date {
        year: y,
        month: m,
        day: d,
        time: Some(tod),
        tz: Some(0),
    })))
}

pub fn days_from_civil(y: i32, m: u32, d: u32) -> i64 {
    let y = if m <= 2 { y - 1 } else { y } as i64;
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = (m as i64 + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d as i64 - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146097 + doe - 719468
}

pub fn civil_from_days_pub(z: i64) -> (i32, u32, u32) {
    civil_from_days(z)
}

fn civil_from_days(z: i64) -> (i32, u32, u32) {
    let z = z + 719468;
    let era = z.div_euclid(146097);
    let doe = z.rem_euclid(146097);
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if m <= 2 { y + 1 } else { y } as i32, m, d)
}

macro_rules! simple {
    ($ev:expr, $name:expr, $prec:expr, $spec:expr, $f:expr) => {{
        let n = crate::value::Native {
            name: $name,
            prec: $prec,
            right_assoc: false,
            special: false,
            spec: $spec,
            f: $f,
        };
        $ev.global.insert($name.to_string(), Value::Native(Rc::new(n)));
    }};
}

macro_rules! simple_ra {
    ($ev:expr, $name:expr, $prec:expr, $spec:expr, $f:expr) => {{
        let n = crate::value::Native {
            name: $name,
            prec: $prec,
            right_assoc: true,
            special: false,
            spec: $spec,
            f: $f,
        };
        $ev.global.insert($name.to_string(), Value::Native(Rc::new(n)));
    }};
}

macro_rules! special {
    ($ev:expr, $name:expr) => {{
        let n = crate::value::Native {
            name: $name,
            prec: None,
            right_assoc: false,
            special: true,
            spec: Vec::new(),
            f: |_, _| Err(Error::new("special form called as value")),
        };
        $ev.global.insert($name.to_string(), Value::Native(Rc::new(n)));
    }};
}

fn op(name: &str, prec: u8) -> Option<u8> {
    let _ = name;
    Some(prec)
}

fn n_repend(ev: &mut Eval, a: Vec<Value>) -> Res<Value> {
    n_append(ev, a.clone())?;
    Ok(a[1].clone())
}
fn n_join(ev: &mut Eval, a: Vec<Value>) -> Res<Value> {
    let _ = ev;
    Ok(Value::string(&format!("{}{}", form(&a[0]), form(&a[1]))))
}
fn n_trim(ev: &mut Eval, a: Vec<Value>) -> Res<Value> {
    let _ = ev;
    match &a[0] {
        Value::String(s) => Ok(Value::string(s.borrow().trim())),
        _ => Err(Error::new("trim needs a string")),
    }
}
fn n_replace(ev: &mut Eval, a: Vec<Value>) -> Res<Value> {
    let _ = ev;
    match &a[0] {
        Value::String(s) => {
            let needle = form(&a[1]);
            let repl = form(&a[2]);
            let mut s = s.borrow_mut();
            if let Some(pos) = s.find(&needle) {
                s.replace_range(pos..pos + needle.len(), &repl);
            }
            Ok(a[0].clone())
        }
        Value::Block(b) => {
            let mut b = b.borrow_mut();
            for i in 0..b.len() {
                if values_equal(&b[i], &a[1]) {
                    b[i] = a[2].clone();
                    break;
                }
            }
            Ok(a[0].clone())
        }
        _ => Err(Error::new("replace needs a series")),
    }
}
fn n_uppercase(ev: &mut Eval, a: Vec<Value>) -> Res<Value> {
    let _ = ev;
    match &a[0] {
        Value::String(s) => Ok(Value::string(&s.borrow().to_uppercase())),
        _ => Err(Error::new("uppercase needs a string")),
    }
}
fn n_lowercase(ev: &mut Eval, a: Vec<Value>) -> Res<Value> {
    let _ = ev;
    match &a[0] {
        Value::String(s) => Ok(Value::string(&s.borrow().to_lowercase())),
        _ => Err(Error::new("lowercase needs a string")),
    }
}
fn n_load(ev: &mut Eval, a: Vec<Value>) -> Res<Value> {
    let _ = ev;
    let src = match &a[0] {
        Value::String(s) => s.borrow().clone(),
        Value::File(f) => std::fs::read_to_string(f.as_ref())
            .map_err(|e| Error::new(format!("cannot read {f}: {e}")))?,
        _ => return Err(Error::new("load needs a string or file")),
    };
    let vals = crate::reader::load(&src).map_err(Error::new)?;
    if vals.len() == 1 {
        Ok(vals.into_iter().next().unwrap())
    } else {
        Ok(Value::block(vals))
    }
}
fn n_attempt(ev: &mut Eval, a: Vec<Value>) -> Res<Value> {
    match &a[0] {
        Value::Block(b) => {
            let inner = b.borrow().clone();
            match crate::eval::eval_series(ev, &inner) {
                Ok(v) => Ok(v),
                Err(_) => Ok(Value::None),
            }
        }
        _ => Err(Error::new("attempt needs a block")),
    }
}
fn n_disarm(ev: &mut Eval, a: Vec<Value>) -> Res<Value> {
    let _ = ev;
    Ok(a[0].clone())
}
fn n_error_q(ev: &mut Eval, a: Vec<Value>) -> Res<Value> {
    let _ = ev;
    Ok(Value::Logic(matches!(a[0], Value::Error(_))))
}
fn n_words_of(ev: &mut Eval, a: Vec<Value>) -> Res<Value> {
    let _ = ev;
    match &a[0] {
        Value::Object(o) => {
            let mut words: Vec<Value> = o
                .borrow()
                .keys()
                .map(|k| Value::word(k))
                .collect();
            words.sort_by(|x, y| mold(x).cmp(&mold(y)));
            Ok(Value::block(words))
        }
        _ => Err(Error::new("words-of needs an object")),
    }
}
fn n_values_of(ev: &mut Eval, a: Vec<Value>) -> Res<Value> {
    let _ = ev;
    match &a[0] {
        Value::Object(o) => Ok(Value::block(o.borrow().values().cloned().collect())),
        _ => Err(Error::new("values-of needs an object")),
    }
}
fn n_body_of(ev: &mut Eval, a: Vec<Value>) -> Res<Value> {
    let _ = ev;
    match &a[0] {
        Value::Function(f) => Ok(Value::Block(f.body.clone())),
        _ => Err(Error::new("body-of needs a function")),
    }
}
fn n_bind(ev: &mut Eval, a: Vec<Value>) -> Res<Value> {
    let _ = ev;
    Ok(a[0].clone())
}

fn file_path(v: &Value) -> Res<String> {
    match v {
        Value::File(f) => Ok(f.to_string()),
        Value::String(s) => Ok(s.borrow().clone()),
        _ => Err(Error::new("expected a file!")),
    }
}

fn n_read(ev: &mut Eval, a: Vec<Value>) -> Res<Value> {
    let _ = ev;
    let path = file_path(&a[0])?;
    let binary = !matches!(a.get(1), None | Some(Value::None));
    if binary {
        match std::fs::read(&path) {
            Ok(bytes) => Ok(Value::Binary(Rc::new(RefCell::new(bytes)))),
            Err(e) => Err(Error::new(format!("cannot read {path}: {e}"))),
        }
    } else {
        match std::fs::read_to_string(&path) {
            Ok(s) => Ok(Value::string(&s)),
            Err(e) => Err(Error::new(format!("cannot read {path}: {e}"))),
        }
    }
}

fn n_write(ev: &mut Eval, a: Vec<Value>) -> Res<Value> {
    let _ = ev;
    let path = file_path(&a[0])?;
    let data = match &a[1] {
        Value::String(s) => s.borrow().clone().into_bytes(),
        Value::Binary(b) => b.borrow().clone(),
        Value::Block(b) => crate::format::mold(&Value::Block(b.clone())).into_bytes(),
        other => crate::format::form(other).into_bytes(),
    };
    match std::fs::write(&path, data) {
        Ok(_) => Ok(a[1].clone()),
        Err(e) => Err(Error::new(format!("cannot write {path}: {e}"))),
    }
}

fn n_exists(ev: &mut Eval, a: Vec<Value>) -> Res<Value> {
    let _ = ev;
    let path = file_path(&a[0])?;
    Ok(Value::Logic(std::path::Path::new(&path).exists()))
}

fn n_delete(ev: &mut Eval, a: Vec<Value>) -> Res<Value> {
    let _ = ev;
    let path = file_path(&a[0])?;
    match std::fs::remove_file(&path) {
        Ok(_) => Ok(Value::Logic(true)),
        Err(e) => Err(Error::new(format!("cannot delete {path}: {e}"))),
    }
}

fn n_sqrt(ev: &mut Eval, a: Vec<Value>) -> Res<Value> {
    let _ = ev;
    let x = num(&a[0])?;
    if x < 0.0 {
        return Err(Error::new("sqrt of negative"));
    }
    Ok(Value::Decimal(x.sqrt()))
}
fn n_round(ev: &mut Eval, a: Vec<Value>) -> Res<Value> {
    let _ = ev;
    let x = num(&a[0])?;
    Ok(Value::Integer(x.round() as i64))
}
fn n_zero_q(ev: &mut Eval, a: Vec<Value>) -> Res<Value> {
    let _ = ev;
    Ok(Value::Logic(num(&a[0])? == 0.0))
}
fn n_positive_q(ev: &mut Eval, a: Vec<Value>) -> Res<Value> {
    let _ = ev;
    Ok(Value::Logic(num(&a[0])? > 0.0))
}
fn n_negative_q(ev: &mut Eval, a: Vec<Value>) -> Res<Value> {
    let _ = ev;
    Ok(Value::Logic(num(&a[0])? < 0.0))
}
fn n_even_q(ev: &mut Eval, a: Vec<Value>) -> Res<Value> {
    let _ = ev;
    Ok(Value::Logic(crate::eval::as_int(&a[0], "even?")? % 2 == 0))
}
fn n_odd_q(ev: &mut Eval, a: Vec<Value>) -> Res<Value> {
    let _ = ev;
    Ok(Value::Logic(crate::eval::as_int(&a[0], "odd?")? % 2 != 0))
}
fn n_split(ev: &mut Eval, a: Vec<Value>) -> Res<Value> {
    let _ = ev;
    match &a[0] {
        Value::String(s) => {
            let delim = form(&a[1]);
            let parts: Vec<Value> = s
                .borrow()
                .split(&delim)
                .map(|p| Value::string(p))
                .collect();
            Ok(Value::block(parts))
        }
        Value::Block(b) => {
            let mut out: Vec<Value> = Vec::new();
            let mut cur: Vec<Value> = Vec::new();
            for v in b.borrow().iter() {
                if values_equal(v, &a[1]) {
                    out.push(Value::block(std::mem::take(&mut cur)));
                } else {
                    cur.push(v.clone());
                }
            }
            out.push(Value::block(cur));
            Ok(Value::block(out))
        }
        _ => Err(Error::new("split needs a series")),
    }
}
fn n_unique(ev: &mut Eval, a: Vec<Value>) -> Res<Value> {
    let _ = ev;
    match &a[0] {
        Value::Block(b) => {
            let mut b = b.borrow_mut();
            let mut seen: Vec<Value> = Vec::new();
            b.retain(|v| {
                if seen.iter().any(|s| values_equal(s, v)) {
                    false
                } else {
                    seen.push(v.clone());
                    true
                }
            });
            Ok(a[0].clone())
        }
        _ => Err(Error::new("unique needs a block")),
    }
}
fn n_change(ev: &mut Eval, a: Vec<Value>) -> Res<Value> {
    let _ = ev;
    match &a[0] {
        Value::Block(b) => {
            let mut b = b.borrow_mut();
            if !b.is_empty() {
                b[0] = a[1].clone();
            }
            Ok(a[0].clone())
        }
        Value::String(s) => {
            let mut s = s.borrow_mut();
            if !s.is_empty() {
                s.remove(0);
                s.insert_str(0, &form(&a[1]));
            }
            Ok(a[0].clone())
        }
        _ => Err(Error::new("change needs a series")),
    }
}
fn n_at(ev: &mut Eval, a: Vec<Value>) -> Res<Value> {
    n_skip(ev, a)
}
fn n_to_integer(ev: &mut Eval, a: Vec<Value>) -> Res<Value> {
    let _ = ev;
    Ok(Value::Integer(num(&a[0])? as i64))
}
fn n_to_decimal(ev: &mut Eval, a: Vec<Value>) -> Res<Value> {
    let _ = ev;
    Ok(Value::Decimal(num(&a[0])?))
}
macro_rules! type_pred {
    ($ev:expr, $name:expr, $pat:pat) => {
        simple!($ev, $name, None, a1(), |ev, a| {
            let _ = ev;
            Ok(Value::Logic(matches!(a[0], $pat)))
        });
    };
}

fn read_stdin_line() -> String {
    use std::io::BufRead;
    let mut line = String::new();
    let _ = std::io::stdin().lock().read_line(&mut line);
    line.trim_end_matches(['\r', '\n']).to_string()
}

fn n_ask(ev: &mut Eval, a: Vec<Value>) -> Res<Value> {
    ev.out.push_str(&form(&a[0]));
    Ok(Value::string(&read_stdin_line()))
}
fn n_request_text(ev: &mut Eval, a: Vec<Value>) -> Res<Value> {
    let _ = &a;
    ev.out.push_str(">> ");
    Ok(Value::string(&read_stdin_line()))
}
fn n_alert(ev: &mut Eval, a: Vec<Value>) -> Res<Value> {
    ev.out.push_str(&form(&a[0]));
    ev.out.push('\n');
    Ok(Value::None)
}
fn n_confirm(ev: &mut Eval, a: Vec<Value>) -> Res<Value> {
    ev.out.push_str(&form(&a[0]));
    let r = read_stdin_line().to_lowercase();
    Ok(Value::Logic(r == "y" || r == "yes"))
}

fn make_system_object(ev: &Eval) -> Value {
    let mut obj: std::collections::HashMap<String, Value> = std::collections::HashMap::new();
    obj.insert(
        "version".to_string(),
        Value::string("2.7.8-rebol64-rust"),
    );
    obj.insert(
        "build".to_string(),
        Value::string(&format!("rebol64 rust {}", env!("CARGO_PKG_VERSION"))),
    );
    obj.insert("platform".to_string(), Value::word("linux"));
    obj.insert("script".to_string(), Value::None);
    let mut words: Vec<Value> = ev
        .global
        .keys()
        .map(|k| Value::word(k))
        .collect();
    words.sort_by(|x, y| mold(x).cmp(&mold(y)));
    obj.insert("words".to_string(), Value::block(words));
    let mut options: std::collections::HashMap<String, Value> = std::collections::HashMap::new();
    options.insert("quiet".to_string(), Value::Logic(false));
    options.insert("args".to_string(), Value::block(Vec::new()));
    obj.insert(
        "options".to_string(),
        Value::Object(Rc::new(RefCell::new(options))),
    );
    Value::Object(Rc::new(RefCell::new(obj)))
}

fn a2() -> Vec<ArgSpec> {
    vec![ArgSpec::eval("a"), ArgSpec::eval("b")]
}
fn a1() -> Vec<ArgSpec> {
    vec![ArgSpec::eval("value")]
}

pub fn n_add_pub(ev: &mut Eval, a: Vec<Value>) -> Res<Value> { n_add(ev, a) }
pub fn n_sub_pub(ev: &mut Eval, a: Vec<Value>) -> Res<Value> { n_sub(ev, a) }
pub fn n_mul_pub(ev: &mut Eval, a: Vec<Value>) -> Res<Value> { n_mul(ev, a) }
pub fn n_div_pub(ev: &mut Eval, a: Vec<Value>) -> Res<Value> { n_div(ev, a) }
pub fn n_mod_pub(ev: &mut Eval, a: Vec<Value>) -> Res<Value> { n_mod(ev, a) }
pub fn n_fdiv_pub(ev: &mut Eval, a: Vec<Value>) -> Res<Value> { n_fdiv(ev, a) }
pub fn n_power_pub(ev: &mut Eval, a: Vec<Value>) -> Res<Value> { n_power(ev, a) }
pub fn n_eq_pub(ev: &mut Eval, a: Vec<Value>) -> Res<Value> { n_eq(ev, a) }
pub fn n_gt_pub(ev: &mut Eval, a: Vec<Value>) -> Res<Value> { n_gt(ev, a) }
pub fn n_lt_pub(ev: &mut Eval, a: Vec<Value>) -> Res<Value> { n_lt(ev, a) }
pub fn n_pick_pub(ev: &mut Eval, a: Vec<Value>) -> Res<Value> { n_pick(ev, a) }
pub fn read_stdin_line_pub() -> String { read_stdin_line() }

pub fn register(ev: &mut Eval) {

    simple!(ev, "+", op("+", 5), a2(), n_add);
    simple!(ev, "-", op("-", 5), a2(), n_sub);
    simple!(ev, "*", op("*", 6), a2(), n_mul);
    simple!(ev, "/", op("/", 6), a2(), n_div);
    simple!(ev, "//", op("//", 6), a2(), n_fdiv);
    simple!(ev, "%", op("%", 6), a2(), n_mod);
    simple_ra!(ev, "**", Some(7), a2(), n_power);
    simple!(ev, "=", op("=", 4), a2(), n_eq);
    simple!(ev, "==", op("==", 4), a2(), n_strict_eq);
    simple!(ev, "<>", op("<>", 4), a2(), |e, a| {
        let v = n_eq(e, a)?;
        Ok(Value::Logic(!matches!(v, Value::Logic(true))))
    });
    simple!(ev, "<", op("<", 4), a2(), n_lt);
    simple!(ev, "<=", op("<=", 4), a2(), n_le);
    simple!(ev, ">", op(">", 4), a2(), n_gt);
    simple!(ev, ">=", op(">=", 4), a2(), n_ge);
    simple!(ev, "and", op("and", 3), a2(), |_ev, a| Ok(Value::Logic(
        crate::eval::truthy(&a[0]) && crate::eval::truthy(&a[1])
    )));
    simple!(ev, "or", op("or", 1), a2(), |_ev, a| Ok(Value::Logic(
        crate::eval::truthy(&a[0]) || crate::eval::truthy(&a[1])
    )));
    simple!(ev, "xor", op("xor", 2), a2(), n_xor);

    simple!(ev, "abs", None, a1(), n_abs);
    simple!(ev, "negate", None, a1(), n_negate);
    simple!(ev, "min", None, a2(), n_min);
    simple!(ev, "max", None, a2(), n_max);
    simple!(ev, "not", None, a1(), n_not);
    simple!(ev, "print", None, a1(), n_print);
    simple!(ev, "prin", None, a1(), n_prin);
    simple!(ev, "probe", None, a1(), n_probe);
    simple!(ev, "mold", None, a1(), n_mold);
    simple!(ev, "form", None, a1(), n_form);
    simple!(ev, "type?", None, a1(), n_type);
    simple!(ev, "value?", None, vec![ArgSpec::lit("word")], n_value_q);
    simple!(ev, "set?", None, vec![ArgSpec::lit("word")], n_set_q);
    simple!(ev, "get", None, a1(), n_get);
    simple!(ev, "set", None, vec![ArgSpec::lit("word"), ArgSpec::eval("value")], n_set);
    simple!(ev, "in", None, vec![ArgSpec::eval("object"), ArgSpec::lit("word")], n_in);
    simple!(ev, "random", None, a1(), n_random);
    simple!(ev, "now", None, Vec::new(), n_now);

    simple!(ev, "length?", None, a1(), n_length);
    simple!(ev, "pick", None, vec![ArgSpec::eval("series"), ArgSpec::eval("index")], n_pick);
    simple!(ev, "first", None, a1(), n_first);
    simple!(ev, "second", None, a1(), n_second);
    simple!(ev, "third", None, a1(), n_third);
    simple!(ev, "last", None, a1(), n_last);
    simple!(ev, "head", None, a1(), n_head);
    simple!(ev, "tail", None, a1(), n_tail);
    simple!(ev, "next", None, a1(), n_next);
    simple!(ev, "skip", None, vec![ArgSpec::eval("series"), ArgSpec::eval("offset")], n_skip);
    simple!(ev, "append", None, vec![ArgSpec::eval("series"), ArgSpec::eval("value")], n_append);
    simple!(ev, "insert", None, vec![ArgSpec::eval("series"), ArgSpec::eval("value")], n_insert);
    simple!(ev, "remove", None, a1(), n_remove);
    simple!(ev, "clear", None, a1(), n_clear);
    simple!(ev, "copy", None, a1(), n_copy);
    simple!(ev, "part", None, vec![ArgSpec::eval("series"), ArgSpec::eval("length")], n_part);
    simple!(ev, "reverse", None, a1(), n_reverse);
    simple!(ev, "find", None, vec![ArgSpec::eval("series"), ArgSpec::eval("value")], n_find);
    simple!(ev, "select", None, vec![ArgSpec::eval("series"), ArgSpec::eval("value")], n_select);

    special!(ev, "if");
    special!(ev, "unless");
    special!(ev, "either");
    special!(ev, "else");
    special!(ev, "while");
    special!(ev, "until");
    special!(ev, "loop");
    special!(ev, "repeat");
    special!(ev, "for");
    special!(ev, "forall");
    special!(ev, "forskip");
    special!(ev, "all");
    special!(ev, "unset");
    special!(ev, "foreach");
    special!(ev, "do");
    special!(ev, "reduce");
    special!(ev, "compose");
    special!(ev, "break");
    special!(ev, "return");
    special!(ev, "throw");
    special!(ev, "catch");
    special!(ev, "try");
    special!(ev, "func");
    special!(ev, "function");
    special!(ev, "does");
    special!(ev, "make");
    special!(ev, "object");
    special!(ev, "use");
    special!(ev, "quit");
    special!(ev, "halt");
    special!(ev, "exit");
    special!(ev, "?");
    special!(ev, "help");
    special!(ev, "source");
    special!(ev, "what");
    special!(ev, "about");
    special!(ev, "usage");
    special!(ev, "license");
    special!(ev, "what-dir");
    special!(ev, "change-dir");
    special!(ev, "cd");
    special!(ev, "list-dir");
    special!(ev, "dir");
    special!(ev, "remove-each");
    special!(ev, "insert-event-func");
    special!(ev, "remove-event-func");
    special!(ev, "do-events");
    special!(ev, "switch");
    special!(ev, "case");
    special!(ev, "any?");
    special!(ev, "all?");
    special!(ev, "collect");
    special!(ev, "keep");
    special!(ev, "parse");
    special!(ev, "charset");
    special!(ev, "rebol");
    special!(ev, "comment");
    special!(ev, "quote");
    special!(ev, "??");
    special!(ev, "layout");
    special!(ev, "view");
    special!(ev, "unview");
    special!(ev, "forever");
    special!(ev, "rejoin");
    special!(ev, "context");
    simple!(ev, "to-file", None, a1(), |ev, a| {
        let _ = ev;
        Ok(Value::File(Rc::from(crate::format::form(&a[0]).as_str())))
    });
    simple!(ev, "ask", None, a1(), n_ask);
    simple!(ev, "request-text", None, a1(), n_request_text);
    simple!(ev, "alert", None, a1(), n_alert);
    simple!(ev, "confirm", None, a1(), n_confirm);
    simple!(ev, "to-url", None, a1(), |ev, a| {
        let _ = ev;
        Ok(Value::Url(Rc::from(crate::format::form(&a[0]).as_str())))
    });

    simple!(ev, "repend", None, vec![ArgSpec::eval("series"), ArgSpec::eval("value")], n_repend);
    simple!(ev, "join", None, a2(), n_join);
    simple!(ev, "trim", None, a1(), n_trim);
    simple!(ev, "replace", None, vec![ArgSpec::eval("series"), ArgSpec::eval("find"), ArgSpec::eval("replace")], n_replace);
    simple!(ev, "uppercase", None, a1(), n_uppercase);
    simple!(ev, "lowercase", None, a1(), n_lowercase);
    simple!(ev, "load", None, a1(), n_load);
    simple!(ev, "attempt", None, a1(), n_attempt);
    simple!(ev, "disarm", None, a1(), n_disarm);
    simple!(ev, "error?", None, a1(), n_error_q);
    simple!(ev, "words-of", None, a1(), n_words_of);
    simple!(ev, "values-of", None, a1(), n_values_of);
    simple!(ev, "body-of", None, a1(), n_body_of);
    simple!(ev, "bind", None, a1(), n_bind);
    simple!(ev, "read", None, vec![ArgSpec::eval("file"), ArgSpec::refined("data", "binary", ArgMode::Eval)], n_read);
    simple!(ev, "write", None, vec![ArgSpec::eval("file"), ArgSpec::eval("data")], n_write);
    simple!(ev, "save", None, vec![ArgSpec::eval("file"), ArgSpec::eval("data")], n_write);
    simple!(ev, "to-string", None, a1(), n_form);
    simple!(ev, "exists?", None, a1(), n_exists);
    simple!(ev, "delete", None, a1(), n_delete);
    simple!(ev, "sqrt", None, a1(), n_sqrt);
    simple!(ev, "round", None, a1(), n_round);
    simple!(ev, "zero?", None, a1(), n_zero_q);
    simple!(ev, "positive?", None, a1(), n_positive_q);
    simple!(ev, "negative?", None, a1(), n_negative_q);
    simple!(ev, "even?", None, a1(), n_even_q);
    simple!(ev, "odd?", None, a1(), n_odd_q);
    simple!(ev, "split", None, vec![ArgSpec::eval("series"), ArgSpec::eval("delimiter")], n_split);
    simple!(ev, "unique", None, a1(), n_unique);
    simple!(ev, "change", None, vec![ArgSpec::eval("series"), ArgSpec::eval("value")], n_change);
    simple!(ev, "at", None, vec![ArgSpec::eval("series"), ArgSpec::eval("offset")], n_at);
    simple!(ev, "to-integer", None, a1(), n_to_integer);
    simple!(ev, "to-decimal", None, a1(), n_to_decimal);
    type_pred!(ev, "block?", Value::Block(_));
    type_pred!(ev, "string?", Value::String(_));
    type_pred!(ev, "integer?", Value::Integer(_));
    type_pred!(ev, "decimal?", Value::Decimal(_));
    type_pred!(ev, "word?", Value::Word(_));
    type_pred!(ev, "logic?", Value::Logic(_));
    type_pred!(ev, "none?", Value::None);
    type_pred!(ev, "function?", Value::Function(_));
    type_pred!(ev, "native?", Value::Native(_));
    type_pred!(ev, "object?", Value::Object(_));
    type_pred!(ev, "char?", Value::Char(_));
    type_pred!(ev, "series?", Value::Block(_) | Value::String(_) | Value::Binary(_));
    simple!(ev, "sort", None, vec![ArgSpec::eval("series"), ArgSpec::refined("rev", "reverse", ArgMode::Eval)], n_sort);

    for name in ["digit", "letter", "alpha", "alphanum", "whitespace", "space", "upper", "lower", "hex"] {
        if let Some(r) = crate::parse::predefined_charset(name) {
            ev.global.insert(name.to_string(), Value::Charset(Rc::new(r)));
        }
    }

    ev.global.insert("newline".to_string(), Value::string("\n"));
    ev.global.insert("tab".to_string(), Value::Char('\t'));

    let system = make_system_object(ev);
    ev.global.insert("system".to_string(), system);
}
