use crate::error::{Error, Res};
use crate::format::{form, mold};
use crate::natives;
use crate::reader;
use crate::value::{ArgMode, ArgSpec, Func, PathElem, Value};
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

pub struct Eval {
    pub global: HashMap<String, Value>,
    pub frames: Vec<HashMap<String, Value>>,
    pub out: String,
    pub break_requested: bool,
    pub return_value: Option<Value>,
    pub halt_code: Option<i32>,
    pub last_cond: Option<bool>,
    pub collect: Vec<Vec<Value>>,
    pub event_funcs: Vec<Value>,
}

impl Eval {
    pub fn new() -> Eval {
        let mut ev = Eval {
            global: HashMap::new(),
            frames: Vec::new(),
            out: String::new(),
            break_requested: false,
            return_value: None,
            halt_code: None,
            last_cond: None,
            collect: Vec::new(),
            event_funcs: Vec::new(),
        };
        natives::register(&mut ev);
        crate::dict::register_extended(&mut ev);
        crate::api::register_api(&mut ev);
        if let Some(Value::Object(sys)) = ev.global.get("system").cloned() {
            let mut words: Vec<Value> = ev
                .global
                .keys()
                .map(|k| Value::word(k))
                .collect();
            words.sort_by(|x, y| crate::format::mold(x).cmp(&crate::format::mold(y)));
            sys.borrow_mut().insert("words".to_string(), Value::block(words));
        }
        let mezz = include_str!("mezz.reb");
        if let Err(e) = run(mezz, &mut ev) {
            panic!("mezzanine boot failed: {}", e.message);
        }
        ev
    }

    pub fn lookup(&self, name: &str) -> Option<Value> {
        let key = norm(name);
        for frame in self.frames.iter().rev() {
            if let Some(v) = frame.get(&key) {
                return Some(v.clone());
            }
        }
        self.global.get(&key).cloned()
    }

    pub fn set_word(&mut self, name: &str, v: Value) {
        let key = norm(name);
        if let Some(frame) = self.frames.last_mut() {
            frame.insert(key, v);
        } else {
            self.global.insert(key, v);
        }
    }

    pub fn current_frame(&mut self) -> &mut HashMap<String, Value> {
        if self.frames.is_empty() {
            &mut self.global
        } else {
            self.frames.last_mut().unwrap()
        }
    }
}

pub fn run(src: &str, ev: &mut Eval) -> Res<Value> {
    let vals = reader::load(src).map_err(Error::new)?;
    eval_series(ev, &vals)
}

pub fn norm(s: &str) -> String {
    s.to_lowercase()
}

pub fn truthy(v: &Value) -> bool {
    match v {
        Value::Logic(b) => *b,
        Value::None => false,
        _ => true,
    }
}

fn usage_line(name: &str, spec: &[crate::value::ArgSpec]) -> String {
    let mut s = name.to_string();
    for a in spec {
        s.push(' ');
        if let Some(r) = &a.refinement {
            s.push('/');
            s.push_str(r);
        } else {
            match a.mode {
                crate::value::ArgMode::Lit => s.push('\''),
                crate::value::ArgMode::Get => s.push(':'),
                _ => {}
            }
            s.push_str(&a.name);
        }
    }
    s
}

fn print_help(ev: &mut Eval, name: &str) {
    if name.is_empty() {
        ev.out.push_str(
            "Help topics: ? <word> | what | about | usage | license | source <word> | what-dir | list-dir\n",
        );
        return;
    }
    let key = norm(name);
    match ev.global.get(&key) {
        Some(Value::Native(n)) if n.name == "stub" => {
            ev.out.push_str(&format!(
                "{name}: registered but not available in console build\n"
            ));
        }
        Some(Value::Native(n)) => {
            ev.out
                .push_str(&format!("USAGE:\n    {}\n", usage_line(&n.name, &n.spec)));
        }
        Some(Value::Function(f)) => {
            ev.out.push_str(&format!(
                "USAGE:\n    {}\nBODY:\n    {}\n",
                usage_line(name, &f.spec),
                mold(&Value::Block(f.body.clone()))
            ));
        }
        Some(other) => {
            ev.out.push_str(&format!("{name}: {}\n", mold(other)));
        }
        None => {
            ev.out.push_str(&format!("{name}: unset\n"));
        }
    }
}

fn current_dir_value() -> Res<Value> {
    let p = std::env::current_dir()
        .map_err(|e| Error::new(format!("cannot get current dir: {e}")))?;
    let mut s = p.to_string_lossy().replace('\\', "/");
    if !s.ends_with('/') {
        s.push('/');
    }
    Ok(Value::File(Rc::from(s)))
}

pub fn eval_expr_slice(ev: &mut Eval, vals: &[Value], pos: &mut usize) -> Res<Value> {
    parse_expr(ev, vals, pos, 0)
}

pub fn apply_pub(ev: &mut Eval, f: &Rc<crate::value::Func>, args: Vec<Value>) -> Res<Value> {
    apply_func(ev, f, args, Vec::new())
}

pub fn eval_series(ev: &mut Eval, vals: &[Value]) -> Res<Value> {
    if vals.is_empty() {
        return Ok(Value::None);
    }
    let mut pos = 0;
    let mut last = parse_expr(ev, vals, &mut pos, 0)?;
    while pos < vals.len() {
        last = parse_expr(ev, vals, &mut pos, 0)?;
    }
    Ok(last)
}

fn parse_expr(ev: &mut Eval, vals: &[Value], pos: &mut usize, min_prec: u8) -> Res<Value> {
    let mut left = parse_primary(ev, vals, pos)?;
    loop {
        if *pos >= vals.len() {
            break;
        }
        let nat = match &vals[*pos] {
            Value::Word(w) => match ev.lookup(w) {
                Some(Value::Native(n)) if n.prec.is_some() => n.clone(),
                _ => break,
            },
            _ => break,
        };
        let prec = nat.prec.unwrap();
        if prec < min_prec {
            break;
        }
        *pos += 1;
        let next_min = if nat.right_assoc { prec } else { prec + 1 };
        let right = if nat.name == "and" || nat.name == "or" {
            let eval_right = if nat.name == "and" {
                truthy(&left)
            } else {
                !truthy(&left)
            };
            if eval_right {
                parse_expr(ev, vals, pos, next_min)?
            } else {
                skip_expr(vals, pos, next_min);
                Value::Logic(false)
            }
        } else {
            parse_expr(ev, vals, pos, next_min)?
        };
        left = (nat.f)(ev, vec![left, right])?;
    }
    Ok(left)
}

fn parse_arg(ev: &mut Eval, vals: &[Value], pos: &mut usize) -> Res<Value> {
    let mut left = parse_primary(ev, vals, pos)?;
    let mut first_prec: Option<u8> = None;
    loop {
        if *pos >= vals.len() {
            break;
        }
        let nat = match &vals[*pos] {
            Value::Word(w) => match ev.lookup(w) {
                Some(Value::Native(n)) if n.prec.is_some() => n.clone(),
                _ => break,
            },
            _ => break,
        };
        let prec = nat.prec.unwrap();
        let consume = match first_prec {
            None => prec > 4,
            Some(p0) => {
                if nat.right_assoc {
                    prec >= p0
                } else {
                    prec > p0
                }
            }
        };
        if !consume {
            break;
        }
        first_prec = Some(prec);
        *pos += 1;
        let next_min = if nat.right_assoc { prec } else { prec + 1 };
        let right = parse_expr(ev, vals, pos, next_min)?;
        left = (nat.f)(ev, vec![left, right])?;
    }
    Ok(left)
}

fn skip_expr(vals: &[Value], pos: &mut usize, min_prec: u8) {
    if *pos >= vals.len() {
        return;
    }
    *pos += 1;
    loop {
        if *pos >= vals.len() {
            break;
        }
        let prec = match &vals[*pos] {
            Value::Word(w) => match w.as_ref() {
                "or" => Some(1u8),
                "xor" => Some(2),
                "and" => Some(3),
                "=" | "==" | "<>" | "<" | "<=" | ">" | ">=" => Some(4),
                "+" | "-" => Some(5),
                "*" | "/" | "//" | "%" => Some(6),
                "**" => Some(7),
                _ => None,
            },
            _ => None,
        };
        match prec {
            Some(p) if p >= min_prec => {
                *pos += 1;
            }
            _ => break,
        }
    }
}

fn parse_primary(ev: &mut Eval, vals: &[Value], pos: &mut usize) -> Res<Value> {
    if *pos >= vals.len() {
        return Err(Error::new("unexpected end of block"));
    }
    match vals[*pos].clone() {
        Value::Word(w) => {
            let resolved = ev
                .lookup(&w)
                .ok_or_else(|| Error::new(format!("{w} has no value")))?;
            match resolved {
                Value::Native(n) if n.special => {
                    return dispatch_special(ev, n.name, vals, pos);
                }
                Value::Native(n) => {
                    let required = n.spec.iter().filter(|a| a.refinement.is_none()).count();
                    if *pos + 1 >= vals.len() && required > 0 {
                        *pos += 1;
                        return Ok(Value::Native(n));
                    }
                    let (args, _enabled, new_pos) =
                        gather_args_with(ev, &n.spec, vals, *pos, Vec::new(), false)?;
                    *pos = new_pos;
                    return (n.f)(ev, args);
                }
                Value::Function(f) => {
                    let required = f.spec.iter().filter(|a| a.refinement.is_none()).count();
                    if *pos + 1 >= vals.len() && required > 0 {
                        *pos += 1;
                        return Ok(Value::Function(f));
                    }
                    let (args, enabled, new_pos) = gather_args(ev, &f.spec, vals, *pos)?;
                    *pos = new_pos;
                    return apply_func(ev, &f, args, enabled);
                }
                other => {
                    *pos += 1;
                    Ok(other)
                }
            }
        }
        Value::LitWord(w) => {
            *pos += 1;
            Ok(Value::Word(w))
        }
        Value::GetWord(w) => {
            *pos += 1;
            ev.lookup(&w)
                .ok_or_else(|| Error::new(format!("{w} has no value")))
        }
        Value::Block(b) => {
            *pos += 1;
            Ok(Value::Block(b))
        }
        Value::Paren(p) => {
            *pos += 1;
            let inner = p.borrow().clone();
            eval_series(ev, &inner)
        }
        Value::SetWord(w) => {
            *pos += 1;
            let v = parse_expr(ev, vals, pos, 0)?;
            ev.set_word(&w, v.clone());
            Ok(v)
        }
        Value::SetPath(elems) => {
            *pos += 1;
            let v = parse_expr(ev, vals, pos, 0)?;
            set_path(ev, &elems, v.clone())?;
            Ok(v)
        }
        Value::Path(elems) => {
            if let PathElem::Word(w) = &elems[0] {
                if let Some(resolved) = ev.lookup(w) {
                    let all_words = elems[1..]
                        .iter()
                        .all(|e| matches!(e, PathElem::Word(_)));
                    match resolved {
                        Value::Function(f) if all_words && elems.len() > 1 => {
                            let preset: Vec<String> = elems[1..]
                                .iter()
                                .map(|e| match e {
                                    PathElem::Word(r) => norm(r),
                                    _ => String::new(),
                                })
                                .collect();
                            let (args, enabled, new_pos) =
                                gather_args_with(ev, &f.spec, vals, *pos, preset, true)?;
                            *pos = new_pos;
                            return apply_func(ev, &f, args, enabled);
                        }
                        Value::Native(n) if !n.special && all_words && elems.len() > 1 => {
                            let preset: Vec<String> = elems[1..]
                                .iter()
                                .map(|e| match e {
                                    PathElem::Word(r) => norm(r),
                                    _ => String::new(),
                                })
                                .collect();
                            let (args, _enabled, new_pos) =
                                gather_args_with(ev, &n.spec, vals, *pos, preset, false)?;
                            *pos = new_pos;
                            return (n.f)(ev, args);
                        }
                        Value::Native(n) if n.special && all_words && elems.len() > 1 => {
                            let preset: Vec<String> = elems[1..]
                                .iter()
                                .map(|e| match e {
                                    PathElem::Word(r) => norm(r),
                                    _ => String::new(),
                                })
                                .collect();
                            return dispatch_special_with(ev, n.name, vals, pos, preset);
                        }
                        _ => {}
                    }
                }
            }
            *pos += 1;
            eval_path(ev, &elems)
        }
        other => {
            *pos += 1;
            Ok(other)
        }
    }
}

fn lit_transform(v: &Value) -> Value {
    match v {
        Value::Word(w) => Value::LitWord(w.clone()),
        other => other.clone(),
    }
}

fn gather_args(
    ev: &mut Eval,
    spec: &[ArgSpec],
    vals: &[Value],
    word_pos: usize,
) -> Res<(Vec<Value>, Vec<String>, usize)> {
    gather_args_with(ev, spec, vals, word_pos, Vec::new(), true)
}

fn gather_args_with(
    ev: &mut Eval,
    spec: &[ArgSpec],
    vals: &[Value],
    word_pos: usize,
    preset: Vec<String>,
    consume_ref_args: bool,
) -> Res<(Vec<Value>, Vec<String>, usize)> {
    let mut i = word_pos + 1;
    let mut enabled: Vec<String> = preset;
    while i < vals.len() {
        if let Value::Refinement(r) = &vals[i] {
            enabled.push(norm(r));
            i += 1;
        } else {
            break;
        }
    }
    let mut args = Vec::new();
    for arg in spec {
        if let Some(r) = &arg.refinement {
            if !enabled.iter().any(|e| e == &norm(r)) {
                args.push(Value::None);
                continue;
            }
            if !consume_ref_args {
                if arg.mode == crate::value::ArgMode::Flag {
                    args.push(Value::Logic(true));
                    continue;
                }
            }
        }
        if i >= vals.len() {
            if arg.refinement.is_some() {
                args.push(Value::None);
                continue;
            }
            return Err(Error::new(format!("missing argument {}", arg.name)));
        }
        let v = match arg.mode {
            ArgMode::Eval => parse_arg(ev, vals, &mut i)?,
            ArgMode::Flag => {
                args.push(Value::Logic(true));
                continue;
            }
            ArgMode::Lit => {
                let v = lit_transform(&vals[i]);
                i += 1;
                v
            }
            ArgMode::Get => {
                let v = match &vals[i] {
                    Value::Word(w) => ev
                        .lookup(w)
                        .ok_or_else(|| Error::new(format!("{w} has no value")))?,
                    Value::GetWord(w) => ev
                        .lookup(w)
                        .ok_or_else(|| Error::new(format!("{w} has no value")))?,
                    other => other.clone(),
                };
                i += 1;
                v
            }
        };
        args.push(v);
    }
    Ok((args, enabled, i))
}

fn apply_func(ev: &mut Eval, f: &Rc<Func>, args: Vec<Value>, enabled: Vec<String>) -> Res<Value> {
    let mut frame: HashMap<String, Value> = HashMap::new();
    for r in &f.refinements {
        frame.insert(
            norm(r),
            Value::Logic(enabled.iter().any(|e| norm(e) == norm(r))),
        );
    }
    for (arg, v) in f.spec.iter().zip(args.into_iter()) {
        frame.insert(norm(&arg.name), v);
    }
    for local in &f.locals {
        frame.insert(norm(local), Value::Unset);
    }
    ev.frames.push(frame);
    let body = f.body.borrow().clone();
    let result = eval_series(ev, &body);
    ev.frames.pop();
    if let Some(v) = ev.return_value.take() {
        return Ok(v);
    }
    result
}

pub fn eval_path(ev: &mut Eval, elems: &[PathElem]) -> Res<Value> {
    let first = match &elems[0] {
        PathElem::Word(w) => ev
            .lookup(w)
            .ok_or_else(|| Error::new(format!("{w} has no value")))?,
        PathElem::Integer(_) => return Err(Error::new("path must start with a word")),
    };
    let mut cur = first;
    for e in &elems[1..] {
        cur = match (&cur, e) {
            (Value::Object(o), PathElem::Word(w)) => o
                .borrow()
                .get(&norm(w))
                .cloned()
                .ok_or_else(|| Error::new(format!("object has no field {w}")))?,
            (Value::Block(b), PathElem::Integer(i)) => {
                let b = b.borrow();
                let idx = path_index(*i, b.len())?;
                b.get(idx)
                    .cloned()
                    .ok_or_else(|| Error::new("path index out of range"))?
            }
            (Value::String(s), PathElem::Integer(i)) => {
                let s = s.borrow();
                let idx = path_index(*i, s.chars().count())?;
                Value::Char(
                    s.chars()
                        .nth(idx)
                        .ok_or_else(|| Error::new("path index out of range"))?,
                )
            }
            _ => return Err(Error::new("cannot use path on this value")),
        };
    }
    Ok(cur)
}

fn path_index(i: i64, len: usize) -> Res<usize> {
    let n = len as i64;
    let idx = if i > 0 {
        i - 1
    } else if i < 0 {
        n + i
    } else {
        return Err(Error::new("path index 0 out of range"));
    };
    if idx < 0 || idx >= n {
        return Err(Error::new("path index out of range"));
    }
    Ok(idx as usize)
}

fn set_path(ev: &mut Eval, elems: &[PathElem], v: Value) -> Res<()> {
    let base = match &elems[0] {
        PathElem::Word(w) => ev
            .lookup(w)
            .ok_or_else(|| Error::new(format!("{w} has no value")))?,
        PathElem::Integer(_) => return Err(Error::new("set-path must start with a word")),
    };
    let (last, parents) = elems.split_last().unwrap();
    let mut cur = base;
    for e in parents[1..].iter() {
        cur = match (&cur, e) {
            (Value::Object(o), PathElem::Word(w)) => o
                .borrow()
                .get(&norm(w))
                .cloned()
                .ok_or_else(|| Error::new(format!("object has no field {w}")))?,
            (Value::Block(b), PathElem::Integer(i)) => {
                let b = b.borrow();
                let idx = path_index(*i, b.len())?;
                b.get(idx)
                    .cloned()
                    .ok_or_else(|| Error::new("path index out of range"))?
            }
            _ => return Err(Error::new("cannot use set-path on this value")),
        };
    }
    match (&cur, last) {
        (Value::Object(o), PathElem::Word(w)) => {
            o.borrow_mut().insert(norm(w), v);
            Ok(())
        }
        (Value::Block(b), PathElem::Integer(i)) => {
            let mut b = b.borrow_mut();
            let idx = path_index(*i, b.len())?;
            b[idx] = v;
            Ok(())
        }
        _ => Err(Error::new("cannot set-path on this value")),
    }
}

fn parse_func_spec(spec_block: &[Value]) -> Res<(Vec<ArgSpec>, Vec<Rc<str>>, Vec<Rc<str>>)> {
    let mut spec = Vec::new();
    let mut locals = Vec::new();
    let mut refinements = Vec::new();
    let mut local_mode = false;
    let mut current_ref: Option<Rc<str>> = None;
    for v in spec_block {
        match v {
            Value::Refinement(r) if r.as_ref() == "local" => {
                local_mode = true;
                current_ref = None;
            }
            Value::Refinement(r) if r.as_ref() == "with" => {
                local_mode = false;
                current_ref = None;
            }
            Value::Refinement(r) => {
                local_mode = false;
                refinements.push(Rc::from(norm(r).as_str()));
                current_ref = Some(Rc::from(norm(r).as_str()));
            }
            Value::Word(w) => {
                if local_mode {
                    locals.push(w.clone());
                } else if let Some(r) = &current_ref {
                    spec.push(ArgSpec::refined(w, r, ArgMode::Eval));
                } else {
                    spec.push(ArgSpec::eval(w));
                }
            }
            Value::LitWord(w) => {
                if let Some(r) = &current_ref {
                    spec.push(ArgSpec::refined(w, r, ArgMode::Lit));
                } else {
                    spec.push(ArgSpec::lit(w));
                }
            }
            Value::GetWord(w) => {
                if let Some(r) = &current_ref {
                    spec.push(ArgSpec::refined(w, r, ArgMode::Get));
                } else {
                    spec.push(ArgSpec::get(w));
                }
            }
            _ => {}
        }
    }
    Ok((spec, locals, refinements))
}

fn raw_block_arg(vals: &[Value], pos: &mut usize, what: &str) -> Res<Rc<std::cell::RefCell<Vec<Value>>>> {
    if *pos >= vals.len() {
        return Err(Error::new(format!("{what} needs a block")));
    }
    match &vals[*pos] {
        Value::Block(b) => {
            *pos += 1;
            Ok(b.clone())
        }
        _ => Err(Error::new(format!("{what} needs a block"))),
    }
}

fn eval_raw(ev: &mut Eval, v: &Value) -> Res<Value> {
    match v {
        Value::Block(b) => {
            let inner = b.borrow().clone();
            eval_series(ev, &inner)
        }
        Value::Paren(p) => {
            let inner = p.borrow().clone();
            eval_series(ev, &inner)
        }
        Value::String(s) => Ok(Value::String(s.clone())),
        Value::File(f) => {
            let src = std::fs::read_to_string(f.as_ref())
                .map_err(|e| Error::new(format!("cannot read {f}: {e}")))?;
            run(&src, ev)
        }
        other => parse_primary_value(ev, other),
    }
}

fn parse_primary_value(ev: &mut Eval, v: &Value) -> Res<Value> {
    let vals = [v.clone()];
    let mut pos = 0;
    parse_primary(ev, &vals, &mut pos)
}

fn dispatch_special(ev: &mut Eval, name: &str, vals: &[Value], pos: &mut usize) -> Res<Value> {
    dispatch_special_with(ev, name, vals, pos, Vec::new())
}

fn dispatch_special_with(ev: &mut Eval, name: &str, vals: &[Value], pos: &mut usize, preset: Vec<String>) -> Res<Value> {
    *pos += 1;
    match name {
        "if" | "unless" => {
            let cond = parse_expr(ev, vals, pos, 0)?;
            let cond = if name == "unless" { !truthy(&cond) } else { truthy(&cond) };
            ev.last_cond = Some(cond);
            let b = raw_block_arg(vals, pos, name)?;
            if cond {
                let inner = b.borrow().clone();
                eval_series(ev, &inner)
            } else {
                Ok(Value::None)
            }
        }
        "either" => {
            let cond = parse_expr(ev, vals, pos, 0)?;
            let b1 = raw_block_arg(vals, pos, "either")?;
            let b2 = raw_block_arg(vals, pos, "either")?;
            let b = if truthy(&cond) { b1 } else { b2 };
            let inner = b.borrow().clone();
            eval_series(ev, &inner)
        }
        "else" => {
            let b = raw_block_arg(vals, pos, "else")?;
            if ev.last_cond == Some(true) {
                return Ok(Value::None);
            }
            let inner = b.borrow().clone();
            eval_series(ev, &inner)
        }
        "while" => {
            let cond_start = *pos;
            parse_expr(ev, vals, pos, 0)?;
            let body = raw_block_arg(vals, pos, "while")?;
            loop {
                let mut p = cond_start;
                let c = parse_expr(ev, vals, &mut p, 0)?;
                let c = match c {
                    Value::Block(b) => {
                        let inner = b.borrow().clone();
                        eval_series(ev, &inner)?
                    }
                    other => other,
                };
                if !truthy(&c) {
                    break;
                }
                let inner = body.borrow().clone();
                eval_series(ev, &inner)?;
                if ev.break_requested {
                    ev.break_requested = false;
                    break;
                }
            }
            Ok(Value::None)
        }
        "until" => {
            let body = raw_block_arg(vals, pos, "until")?;
            loop {
                let inner = body.borrow().clone();
                let v = eval_series(ev, &inner)?;
                if truthy(&v) {
                    break;
                }
                if ev.break_requested {
                    ev.break_requested = false;
                    break;
                }
            }
            Ok(Value::None)
        }
        "rejoin" => {
            let b = raw_block_arg(vals, pos, "rejoin")?;
            let inner = b.borrow().clone();
            let mut out = String::new();
            for v in &inner {
                let r = eval_raw(ev, v)?;
                out.push_str(&form(&r));
            }
            Ok(Value::string(&out))
        }
        "forever" => {
            let body = raw_block_arg(vals, pos, "forever")?;
            loop {
                let inner = body.borrow().clone();
                eval_series(ev, &inner)?;
                if ev.break_requested {
                    ev.break_requested = false;
                    break;
                }
            }
            Ok(Value::None)
        }
        "loop" => {
            let n = parse_expr(ev, vals, pos, 0)?;
            let n = as_int(&n, "loop")?;
            let body = raw_block_arg(vals, pos, "loop")?;
            for _ in 0..n {
                let inner = body.borrow().clone();
                eval_series(ev, &inner)?;
                if ev.break_requested {
                    ev.break_requested = false;
                    break;
                }
            }
            Ok(Value::None)
        }
        "forall" => {
            let series = parse_arg(ev, vals, pos)?;
            let body = raw_block_arg(vals, pos, "forall")?;
            let items = series_items(&series)?;
            for _ in &items {
                let inner = body.borrow().clone();
                eval_series(ev, &inner)?;
                if ev.break_requested {
                    ev.break_requested = false;
                    break;
                }
            }
            Ok(Value::None)
        }
        "forskip" => {
            let series = parse_arg(ev, vals, pos)?;
            let step = as_int(&parse_expr(ev, vals, pos, 0)?, "forskip")?;
            let body = raw_block_arg(vals, pos, "forskip")?;
            let items = series_items(&series)?;
            let step = if step == 0 { 1 } else { step as usize };
            let mut i = 0;
            while i < items.len() {
                let inner = body.borrow().clone();
                eval_series(ev, &inner)?;
                if ev.break_requested {
                    ev.break_requested = false;
                    break;
                }
                i += step;
            }
            Ok(Value::None)
        }
        "for" => {
            let var = match vals.get(*pos) {
                Some(Value::Word(w)) => w.clone(),
                _ => return Err(Error::new("for needs a word")),
            };
            *pos += 1;
            let start = crate::eval::as_int(&parse_expr(ev, vals, pos, 0)?, "for")?;
            let end = crate::eval::as_int(&parse_expr(ev, vals, pos, 0)?, "for")?;
            let step = crate::eval::as_int(&parse_expr(ev, vals, pos, 0)?, "for")?;
            let body = raw_block_arg(vals, pos, "for")?;
            if step == 0 {
                return Err(Error::new("for: step cannot be zero"));
            }
            let mut i = start;
            while if step > 0 { i <= end } else { i >= end } {
                ev.set_word(&var, Value::Integer(i));
                let inner = body.borrow().clone();
                eval_series(ev, &inner)?;
                if ev.break_requested {
                    ev.break_requested = false;
                    break;
                }
                i += step;
            }
            Ok(Value::None)
        }
        "repeat" => {
            let var = match vals.get(*pos) {
                Some(Value::Word(w)) => w.clone(),
                _ => return Err(Error::new("repeat needs a word")),
            };
            *pos += 1;
            let n = parse_expr(ev, vals, pos, 0)?;
            let n = as_int(&n, "repeat")?;
            let body = raw_block_arg(vals, pos, "repeat")?;
            for i in 1..=n {
                ev.set_word(&var, Value::Integer(i));
                let inner = body.borrow().clone();
                eval_series(ev, &inner)?;
                if ev.break_requested {
                    ev.break_requested = false;
                    break;
                }
            }
            Ok(Value::None)
        }
        "foreach" => {
            let mut vars: Vec<Rc<str>> = Vec::new();
            while let Some(Value::Word(w)) = vals.get(*pos) {
                if !vars.is_empty() && !matches!(vals.get(*pos + 1), Some(Value::Word(_))) {
                    break;
                }
                vars.push(w.clone());
                *pos += 1;
            }
            if vars.is_empty() {
                return Err(Error::new("foreach needs at least one word"));
            }
            let series = parse_expr(ev, vals, pos, 0)?;
            let body = raw_block_arg(vals, pos, "foreach")?;
            let items = series_items(&series)?;
            let width = vars.len();
            let mut k = 0;
            while k + width <= items.len() {
                for (j, var) in vars.iter().enumerate() {
                    ev.set_word(var, items[k + j].clone());
                }
                let inner = body.borrow().clone();
                eval_series(ev, &inner)?;
                if ev.break_requested {
                    ev.break_requested = false;
                    break;
                }
                k += width;
            }
            Ok(Value::None)
        }
        "do" => {
            if *pos >= vals.len() {
                return Err(Error::new("do needs an argument"));
            }
            let v = vals[*pos].clone();
            *pos += 1;
            match v {
                Value::String(s) => run(&s.borrow(), ev),
                Value::File(f) => {
                    let src = std::fs::read_to_string(f.as_ref())
                        .map_err(|e| Error::new(format!("cannot read {f}: {e}")))?;
                    run(&src, ev)
                }
                other => eval_raw(ev, &other),
            }
        }
        "reduce" => {
            let b = raw_block_arg(vals, pos, "reduce")?;
            let inner = b.borrow().clone();
            let mut out = Vec::new();
            let mut p = 0;
            while p < inner.len() {
                let v = parse_expr(ev, &inner, &mut p, 0)?;
                out.push(v);
            }
            Ok(Value::block(out))
        }
        "compose" => {
            let deep = preset.iter().any(|r| r == "deep");
            let b = raw_block_arg(vals, pos, "compose")?;
            let inner = b.borrow().clone();
            fn compose_inner(
                ev: &mut Eval,
                vals: &[Value],
                deep: bool,
            ) -> Res<Vec<Value>> {
                let mut out = Vec::new();
                for v in vals {
                    match v {
                        Value::Paren(p) => {
                            let pi = p.borrow().clone();
                            out.push(eval_series(ev, &pi)?);
                        }
                        Value::Block(b) if deep => {
                            let bi = b.borrow().clone();
                            let sub = compose_inner(ev, &bi, deep)?;
                            out.push(Value::block(sub));
                        }
                        other => out.push(other.clone()),
                    }
                }
                Ok(out)
            }
            let out = compose_inner(ev, &inner, deep)?;
            Ok(Value::block(out))
        }
        "break" => {
            if preset.iter().any(|r| r == "return") {
                let v = parse_expr(ev, vals, pos, 0).unwrap_or(Value::None);
                ev.return_value = Some(v.clone());
                ev.break_requested = true;
                return Ok(v);
            }
            ev.break_requested = true;
            Ok(Value::None)
        }
        "++" | "--" => {
            let delta = if name == "++" { 1i64 } else { -1 };
            let w = match vals.get(*pos) {
                Some(Value::Word(w)) => {
                    let w = w.clone();
                    *pos += 1;
                    w
                }
                Some(Value::LitWord(w)) => {
                    let w = w.clone();
                    *pos += 1;
                    w
                }
                _ => return Err(Error::new(format!("{name} needs a word"))),
            };
            let cur = ev.lookup(&w).unwrap_or(Value::Integer(0));
            let old = match &cur {
                Value::Integer(i) => *i,
                _ => return Err(Error::new(format!("{name} needs an integer word"))),
            };
            ev.set_word(&w, Value::Integer(old + delta));
            Ok(Value::Integer(old))
        }
        "default" => {
            let w = match vals.get(*pos) {
                Some(Value::Word(w)) => {
                    let w = w.clone();
                    *pos += 1;
                    w
                }
                Some(Value::LitWord(w)) => {
                    let w = w.clone();
                    *pos += 1;
                    w
                }
                Some(Value::GetWord(w)) => {
                    let w = w.clone();
                    *pos += 1;
                    w
                }
                _ => return Err(Error::new("default needs a word")),
            };
            if ev.lookup(&w).is_none() {
                let v = parse_expr(ev, vals, pos, 0)?;
                ev.set_word(&w, v);
            }
            Ok(Value::None)
        }
        "map-each" => {
            let mut vars: Vec<Rc<str>> = Vec::new();
            while let Some(Value::Word(w)) = vals.get(*pos) {
                if !vars.is_empty() && !matches!(vals.get(*pos + 1), Some(Value::Word(_))) {
                    break;
                }
                vars.push(w.clone());
                *pos += 1;
            }
            if vars.is_empty() {
                return Err(Error::new("map-each needs at least one word"));
            }
            let series = parse_expr(ev, vals, pos, 0)?;
            let body = raw_block_arg(vals, pos, "map-each")?;
            let items = series_items(&series)?;
            let width = vars.len();
            let mut out: Vec<Value> = Vec::new();
            let mut k = 0;
            while k + width <= items.len() {
                for (j, var) in vars.iter().enumerate() {
                    ev.set_word(var, items[k + j].clone());
                }
                let inner = body.borrow().clone();
                out.push(eval_series(ev, &inner)?);
                if ev.break_requested {
                    ev.break_requested = false;
                    break;
                }
                k += width;
            }
            Ok(Value::block(out))
        }
        "return" => {
            let v = parse_expr(ev, vals, pos, 0)?;
            ev.return_value = Some(v.clone());
            Ok(v)
        }
        "throw" => {
            let v = parse_expr(ev, vals, pos, 0)?;
            Err(Error::throw(v))
        }
        "catch" => {
            let b = raw_block_arg(vals, pos, "catch")?;
            if preset.iter().any(|r| r == "name") {
                match vals.get(*pos) {
                    Some(Value::Word(_)) | Some(Value::LitWord(_)) | Some(Value::GetWord(_)) => {
                        *pos += 1;
                    }
                    _ => {}
                }
            }
            let inner = b.borrow().clone();
            match eval_series(ev, &inner) {
                Ok(v) => Ok(v),
                Err(e) => match e.kind {
                    crate::error::ErrorKind::Throw(v) => Ok(v),
                    _ => Err(e),
                },
            }
        }
        "try" => {
            let b = raw_block_arg(vals, pos, "try")?;
            let inner = b.borrow().clone();
            match eval_series(ev, &inner) {
                Ok(v) => Ok(v),
                Err(e) => Ok(Value::Error(Rc::new(crate::value::ErrorV {
                    code: Rc::from("script"),
                    message: e.message,
                }))),
            }
        }
        "func" | "function" | "funct" => {
            let spec_b = raw_block_arg(vals, pos, "func")?;
            let body_b = raw_block_arg(vals, pos, "func")?;
            let spec_inner = spec_b.borrow().clone();
            let (spec, locals, refinements) = parse_func_spec(&spec_inner)?;
            Ok(Value::Function(Rc::new(Func {
                name: None,
                spec,
                locals,
                refinements,
                body: body_b,
            })))
        }
        "does" => {
            let body_b = raw_block_arg(vals, pos, "does")?;
            Ok(Value::Function(Rc::new(Func {
                name: None,
                spec: Vec::new(),
                locals: Vec::new(),
                refinements: Vec::new(),
                body: body_b,
            })))
        }
        "has" => {
            let locals_b = raw_block_arg(vals, pos, "has")?;
            let body_b = raw_block_arg(vals, pos, "has")?;
            let locals: Vec<Rc<str>> = locals_b
                .borrow()
                .iter()
                .filter_map(|v| match v {
                    Value::Word(w) => Some(w.clone()),
                    _ => None,
                })
                .collect();
            Ok(Value::Function(Rc::new(Func {
                name: None,
                spec: Vec::new(),
                locals,
                refinements: Vec::new(),
                body: body_b,
            })))
        }
        "any" => {
            let b = raw_block_arg(vals, pos, "any")?;
            let inner = b.borrow().clone();
            let mut i = 0;
            while i < inner.len() {
                let mut p = i;
                let r = parse_expr(ev, &inner, &mut p, 0)?;
                i = p;
                if truthy(&r) && !matches!(r, Value::Logic(false) | Value::None) {
                    return Ok(r);
                }
            }
            Ok(Value::Logic(false))
        }
        "context" => {
            let spec_b = raw_block_arg(vals, pos, "context")?;
            let inner = spec_b.borrow().clone();
            let mut obj: HashMap<String, Value> = HashMap::new();
            let mut i = 0;
            while i < inner.len() {
                if let Value::SetWord(w) = &inner[i] {
                    let mut p = i + 1;
                    let val = parse_expr(ev, &inner, &mut p, 0)?;
                    obj.insert(norm(w), val);
                    i = p;
                } else {
                    i += 1;
                }
            }
            Ok(Value::Object(Rc::new(RefCell::new(obj))))
        }
        "make" | "object" => {
            let type_word = match vals.get(*pos) {
                Some(Value::Word(w)) => w.to_string(),
                _ => return Err(Error::new("make needs a datatype word")),
            };
            *pos += 1;
            if type_word == "error!" {
                if *pos >= vals.len() {
                    return Err(Error::new("make error! needs a message"));
                }
                let msg = form(&vals[*pos]);
                *pos += 1;
                return Ok(Value::Error(Rc::new(crate::value::ErrorV {
                    code: Rc::from("user"),
                    message: msg,
                })));
            }
            if type_word != "object!" {
                return Err(Error::new(format!("make {type_word} not supported yet")));
            }
            let spec_b = raw_block_arg(vals, pos, "make object!")?;
            let inner = spec_b.borrow().clone();
            let mut obj: HashMap<String, Value> = HashMap::new();
            for v in &inner {
                if let Value::SetWord(w) = v {
                    obj.insert(norm(w), Value::Unset);
                }
            }
            let mut i = 0;
            while i < inner.len() {
                if let Value::SetWord(w) = &inner[i] {
                    let mut p = i + 1;
                    let val = parse_expr(ev, &inner, &mut p, 0)?;
                    obj.insert(norm(w), val);
                    i = p;
                } else {
                    i += 1;
                }
            }
            Ok(Value::Object(Rc::new(std::cell::RefCell::new(obj))))
        }
        "use" => {
            let vars_b = raw_block_arg(vals, pos, "use")?;
            let vars_inner = vars_b.borrow().clone();
            for v in &vars_inner {
                if let Value::Word(w) = v {
                    let w = w.clone();
                    ev.set_word(&w, Value::Unset);
                }
            }
            let body = raw_block_arg(vals, pos, "use")?;
            let inner = body.borrow().clone();
            eval_series(ev, &inner)
        }
        "quit" | "halt" | "q" => {
            if preset.iter().any(|r| r == "return") {
                if let Some(Value::Integer(i)) = vals.get(*pos) {
                    ev.halt_code = Some(*i as i32);
                    *pos += 1;
                    return Ok(Value::None);
                }
            }
            ev.halt_code = Some(0);
            Ok(Value::None)
        }
        "exit" => {
            let code = match vals.get(*pos) {
                Some(Value::Integer(i)) => {
                    let c = *i as i32;
                    *pos += 1;
                    c
                }
                _ => 0,
            };
            ev.halt_code = Some(code);
            Ok(Value::None)
        }
        "?" | "help" => {
            let name = match vals.get(*pos) {
                Some(Value::Word(w)) => {
                    let w = w.to_string();
                    *pos += 1;
                    w
                }
                Some(Value::LitWord(w)) => {
                    let w = w.to_string();
                    *pos += 1;
                    w
                }
                Some(Value::GetWord(w)) => {
                    let w = w.to_string();
                    *pos += 1;
                    w
                }
                Some(Value::String(s)) => {
                    let s = s.borrow().clone();
                    *pos += 1;
                    s
                }
                _ => String::new(),
            };
            print_help(ev, &name);
            Ok(Value::None)
        }
        "source" => {
            let name = match vals.get(*pos) {
                Some(Value::Word(w)) => {
                    let w = w.to_string();
                    *pos += 1;
                    w
                }
                Some(Value::LitWord(w)) => {
                    let w = w.to_string();
                    *pos += 1;
                    w
                }
                Some(Value::String(s)) => {
                    let s = s.borrow().clone();
                    *pos += 1;
                    s
                }
                _ => return Err(Error::new("source needs a word")),
            };
            let key = norm(&name);
            match ev.global.get(&key) {
                Some(Value::Function(f)) => {
                    ev.out.push_str(&mold(&Value::Block(f.body.clone())));
                    ev.out.push('\n');
                }
                Some(Value::Native(n)) => {
                    ev.out.push_str(&format!("{} is a native!\n", n.name));
                }
                Some(other) => {
                    ev.out.push_str(&format!("{}\n", mold(other)));
                }
                None => return Err(Error::new(format!("{name} is unset"))),
            }
            Ok(Value::None)
        }
        "what" => {
            let mut words: Vec<&String> = ev
                .global
                .iter()
                .filter(|(_, v)| matches!(v, Value::Native(n) if !n.special))
                .map(|(k, _)| k)
                .collect();
            words.sort();
            ev.out.push_str(&format!("{} native words:\n", words.len()));
            let mut line = String::new();
            for w in words {
                line.push_str(w);
                line.push(' ');
                if line.len() >= 72 {
                    ev.out.push_str(&line);
                    ev.out.push('\n');
                    line.clear();
                }
            }
            if !line.is_empty() {
                ev.out.push_str(&line);
                ev.out.push('\n');
            }
            Ok(Value::None)
        }
        "about" => {
            ev.out
                .push_str("Rebol64 — REBOL v2 compatible interpreter (Rust) 0.1.0\n");
            if let Some(Value::Object(sys)) = ev.global.get("system") {
                if let Some(p) = sys.borrow().get("platform") {
                    ev.out.push_str(&format!("Platform: {}\n", mold(p)));
                }
            }
            ev.out.push_str("License: Apache-2.0 (see: license)\n");
            Ok(Value::None)
        }
        "usage" => {
            ev.out.push_str(
                "Usage: rebol [options] [script.r [args...]]\n  -q, --quiet    suppress banner\n  -c, --do CODE  evaluate code string\n  (no script)    interactive REPL\n",
            );
            Ok(Value::None)
        }
        "license" => {
            ev.out.push_str(
                "Rebol64 — REBOL v2 compatible interpreter (Rust)\nLicensed under the Apache License, Version 2.0.\nSee https://www.apache.org/licenses/LICENSE-2.0\n",
            );
            Ok(Value::None)
        }
        "what-dir" => current_dir_value(),
        "change-dir" | "cd" => {
            let v = parse_expr(ev, vals, pos, 0)?;
            let p = match &v {
                Value::File(f) => f.to_string(),
                Value::String(s) => s.borrow().clone(),
                _ => return Err(Error::new("change-dir needs a file! or string!")),
            };
            std::env::set_current_dir(&p)
                .map_err(|e| Error::new(format!("cannot change dir to {p}: {e}")))?;
            current_dir_value()
        }
        "list-dir" | "dir" => {
            let path = match vals.get(*pos) {
                Some(Value::File(f)) => {
                    let f = f.to_string();
                    *pos += 1;
                    f
                }
                Some(Value::String(s)) => {
                    let s = s.borrow().clone();
                    *pos += 1;
                    s
                }
                _ => ".".to_string(),
            };
            let rd = std::fs::read_dir(&path)
                .map_err(|e| Error::new(format!("cannot list {path}: {e}")))?;
            let mut items: Vec<Value> = Vec::new();
            for e in rd.flatten() {
                let mut nm = e.file_name().to_string_lossy().to_string();
                let is_dir = e.file_type().map(|t| t.is_dir()).unwrap_or(false);
                if is_dir {
                    nm.push('/');
                }
                items.push(Value::File(Rc::from(nm)));
            }
            items.sort_by(|a, b| mold(a).cmp(&mold(b)));
            if name == "dir" {
                for it in &items {
                    ev.out.push_str(&format!("{}\n", mold(it)));
                }
            }
            Ok(Value::block(items))
        }
        "remove-each" => {
            let var = match vals.get(*pos) {
                Some(Value::Word(w)) => {
                    let w = w.clone();
                    *pos += 1;
                    w
                }
                _ => return Err(Error::new("remove-each needs a word")),
            };
            let series = parse_expr(ev, vals, pos, 0)?;
            let body = raw_block_arg(vals, pos, "remove-each")?;
            match &series {
                Value::Block(b) => {
                    let items = b.borrow().clone();
                    let mut kept: Vec<Value> = Vec::with_capacity(items.len());
                    for it in items {
                        ev.set_word(&var, it.clone());
                        let inner = body.borrow().clone();
                        let r = eval_series(ev, &inner)?;
                        if !truthy(&r) {
                            kept.push(it);
                        }
                        if ev.break_requested {
                            ev.break_requested = false;
                            break;
                        }
                    }
                    *b.borrow_mut() = kept;
                }
                Value::String(s) => {
                    let chars: Vec<char> = s.borrow().chars().collect();
                    let mut kept: Vec<char> = Vec::with_capacity(chars.len());
                    for c in chars {
                        ev.set_word(&var, Value::Char(c));
                        let inner = body.borrow().clone();
                        let r = eval_series(ev, &inner)?;
                        if !truthy(&r) {
                            kept.push(c);
                        }
                        if ev.break_requested {
                            ev.break_requested = false;
                            break;
                        }
                    }
                    *s.borrow_mut() = kept.into_iter().collect();
                }
                _ => return Err(Error::new("remove-each needs a block! or string!")),
            }
            Ok(series)
        }
        "insert-event-func" => {
            let v = parse_expr(ev, vals, pos, 0)?;
            ev.event_funcs.push(v.clone());
            Ok(v)
        }
        "remove-event-func" => {
            let v = parse_expr(ev, vals, pos, 0)?;
            ev.event_funcs
                .retain(|f| !crate::natives::values_equal(f, &v));
            Ok(Value::None)
        }
        "do-events" => Ok(Value::None),
        "switch" => {
            let all_mode = preset.iter().any(|r| r == "all");
            let v = parse_expr(ev, vals, pos, 0)?;
            let cases = raw_block_arg(vals, pos, "switch")?;
            let cases = cases.borrow().clone();
            let mut i = 0;
            let mut last = Value::None;
            while i < cases.len() {
                if matches!(&cases[i], Value::Word(w) if norm(w) == "default") {
                    if i + 1 < cases.len() {
                        return eval_raw(ev, &cases[i + 1]);
                    }
                    break;
                }
                let mut p = i;
                let c = parse_expr(ev, &cases, &mut p, 0)?;
                i = p;
                if i >= cases.len() {
                    break;
                }
                if crate::natives::values_equal(&c, &v) {
                    last = eval_raw(ev, &cases[i])?;
                    if !all_mode {
                        return Ok(last);
                    }
                }
                i += 1;
            }
            Ok(last)
        }
        "case" => {
            let all_mode = preset.iter().any(|r| r == "all");
            let cases = raw_block_arg(vals, pos, "case")?;
            let cases = cases.borrow().clone();
            let mut i = 0;
            let mut last = Value::None;
            while i < cases.len() {
                let mut p = i;
                let c = parse_expr(ev, &cases, &mut p, 0)?;
                i = p;
                if i >= cases.len() {
                    break;
                }
                if truthy(&c) {
                    last = eval_raw(ev, &cases[i])?;
                    if !all_mode {
                        return Ok(last);
                    }
                }
                i += 1;
            }
            Ok(last)
        }
        "all" => {
            let b = raw_block_arg(vals, pos, "all")?;
            let inner = b.borrow().clone();
            let mut i = 0;
            let mut last = Value::Logic(true);
            while i < inner.len() {
                let mut p = i;
                let r = parse_expr(ev, &inner, &mut p, 0)?;
                i = p;
                if !truthy(&r) {
                    return Ok(Value::Logic(false));
                }
                last = r;
            }
            Ok(last)
        }
        "unset" => {
            if let Some(Value::Word(w) | Value::LitWord(w)) = vals.get(*pos) {
                let w = w.clone();
                *pos += 1;
                ev.set_word(&w, Value::Unset);
                return Ok(Value::Unset);
            }
            Ok(Value::Unset)
        }
        "any?" | "all?" => {
            let b = raw_block_arg(vals, pos, name)?;
            let inner = b.borrow().clone();
            let want_any = name == "any?";
            let mut i = 0;
            while i < inner.len() {
                let mut p = i;
                let r = parse_expr(ev, &inner, &mut p, 0)?;
                i = p;
                if truthy(&r) {
                    if want_any {
                        return Ok(r);
                    }
                } else if !want_any {
                    return Ok(Value::Logic(false));
                }
            }
            Ok(Value::Logic(want_any == false))
        }
        "parse" => {
            let mut opts = crate::parse::ParseOpts { case: false, all: false };
            for r in &preset {
                match r.as_ref() {
                    "case" => opts.case = true,
                    "all" => opts.all = true,
                    _ => {}
                }
            }
            while *pos < vals.len() {
                if let Value::Refinement(r) = &vals[*pos] {
                    match r.as_ref() {
                        "case" => opts.case = true,
                        "all" => opts.all = true,
                        _ => {}
                    }
                    *pos += 1;
                } else {
                    break;
                }
            }
            let series = parse_arg(ev, vals, pos)?;
            let input = crate::parse::to_input(&series)?;
            if let Some(Value::String(delim)) = vals.get(*pos) {
                let delims: Vec<char> = delim.borrow().chars().collect();
                let mut parts: Vec<Value> = Vec::new();
                let mut cur: Vec<Value> = Vec::new();
                for v in &input {
                    if let Value::Char(c) = v {
                        if delims.contains(c) {
                            parts.push(crate::parse::parse_segment(&cur));
                            cur.clear();
                            continue;
                        }
                    }
                    cur.push(v.clone());
                }
                parts.push(crate::parse::parse_segment(&cur));
                *pos += 1;
                return Ok(Value::block(parts));
            }
            let rules_b = raw_block_arg(vals, pos, "parse")?;
            let rules = rules_b.borrow().clone();
            crate::parse::run_parse(ev, &input, &rules, &opts)
        }
        "charset" => {
            let v = parse_arg(ev, vals, pos)?;
            crate::parse::build_charset(ev, &v)
        }
        "layout" => {
            let inner = match vals.get(*pos) {
                Some(Value::Block(_)) => {
                    let spec = raw_block_arg(vals, pos, "layout")?;
                    let inner = spec.borrow().clone();
                    inner
                }
                _ => match parse_expr(ev, vals, pos, 0)? {
                    Value::Block(b) => b.borrow().clone(),
                    _ => return Err(Error::new("layout needs a block")),
                },
            };
            crate::view::layout(ev, &inner)
        }
        "view" => {
            let pane = parse_arg(ev, vals, pos)?;
            crate::view::view(ev, &pane)
        }
        "unview" => {
            parse_arg(ev, vals, pos)?;
            Ok(Value::Logic(true))
        }
        "quote" => {
            if *pos >= vals.len() {
                return Err(Error::new("quote needs a value"));
            }
            let v = vals[*pos].clone();
            *pos += 1;
            Ok(match v {
                Value::Word(w) => Value::LitWord(w),
                other => other,
            })
        }
        "comment" => {
            let _ = raw_block_arg(vals, pos, "comment")?;
            Ok(Value::None)
        }
        "??" => {
            if *pos >= vals.len() {
                return Err(Error::new("?? needs a word"));
            }
            let v = vals[*pos].clone();
            *pos += 1;
            let name = match &v {
                Value::Word(w) => w.to_string(),
                Value::LitWord(w) => w.to_string(),
                other => mold(other),
            };
            let val = match &v {
                Value::Word(w) => ev
                    .lookup(w)
                    .map(|x| mold(&x))
                    .unwrap_or_else(|| "unset".to_string()),
                other => mold(other),
            };
            ev.out.push_str(&format!("{name}: {val}\n"));
            Ok(v)
        }
        "rebol" => {
            let header = raw_block_arg(vals, pos, "REBOL")?;
            let inner = header.borrow().clone();
            let mut obj: HashMap<String, Value> = HashMap::new();
            let mut i = 0;
            while i < inner.len() {
                if let Value::SetWord(w) = &inner[i] {
                    let mut p = i + 1;
                    let val = parse_expr(ev, &inner, &mut p, 0)?;
                    obj.insert(norm(w), val);
                    i = p;
                } else {
                    i += 1;
                }
            }
            if let Some(Value::Object(sys)) = ev.global.get("system").cloned() {
                sys.borrow_mut()
                    .insert("script".to_string(), Value::Object(Rc::new(RefCell::new(obj))));
            }
            Ok(Value::None)
        }
        "collect" => {
            let b = raw_block_arg(vals, pos, "collect")?;
            ev.collect.push(Vec::new());
            let inner = b.borrow().clone();
            let r = eval_series(ev, &inner);
            let collected = ev.collect.pop().unwrap_or_default();
            r?;
            Ok(Value::block(collected))
        }
        "keep" => {
            let v = parse_arg(ev, vals, pos)?;
            if let Some(top) = ev.collect.last_mut() {
                top.push(v.clone());
            }
            Ok(v)
        }
        other => Err(Error::new(format!("unimplemented special form {other}"))),
    }
}

pub fn as_int(v: &Value, ctx: &str) -> Res<i64> {
    match v {
        Value::Integer(i) => Ok(*i),
        Value::Decimal(f) if f.fract() == 0.0 => Ok(*f as i64),
        _ => Err(Error::new(format!("{ctx} needs an integer"))),
    }
}

pub fn series_items(v: &Value) -> Res<Vec<Value>> {
    match v {
        Value::Block(b) => Ok(b.borrow().clone()),
        Value::String(s) => Ok(s
            .borrow()
            .chars()
            .map(Value::Char)
            .collect()),
        Value::Binary(b) => Ok(b.borrow().iter().map(|x| Value::Integer(*x as i64)).collect()),
        _ => Err(Error::new("not a series")),
    }
}

pub fn eval_value_pub(ev: &mut Eval, v: &Value) -> Res<Value> {
    eval_raw(ev, v)
}

pub fn gather_args_pub(
    ev: &mut Eval,
    spec: &[crate::value::ArgSpec],
    vals: &[Value],
    pos: usize,
    preset: Vec<String>,
) -> Res<(Vec<Value>, Vec<String>, usize)> {
    gather_args_with(ev, spec, vals, pos, preset, false)
}
