use crate::error::{Error, Res};
use crate::eval::Eval;
use crate::value::Value;
use std::rc::Rc;

pub struct ParseOpts {
    pub case: bool,
    pub all: bool,
}

pub fn parse_segment(seg: &[Value]) -> Value {
    segment_value(seg)
}

pub fn to_input(v: &Value) -> Res<Vec<Value>> {
    match v {
        Value::String(s) => Ok(s.borrow().chars().map(Value::Char).collect()),
        Value::Block(b) => Ok(b.borrow().clone()),
        Value::Binary(b) => Ok(b.borrow().iter().map(|x| Value::Integer(*x as i64)).collect()),
        _ => Err(Error::new("parse needs a string or block")),
    }
}

pub fn run_parse(
    ev: &mut Eval,
    input: &[Value],
    rules: &[Value],
    opts: &ParseOpts,
) -> Res<Value> {
    let mut pos = 0usize;
    let mut copies = Vec::new();
    let ok = match_seq(ev, rules, input, &mut pos, opts, &mut copies)?;
    if !ok || pos != input.len() {
        return Ok(Value::Logic(false));
    }
    if opts.all {
        Ok(Value::block(copies))
    } else {
        Ok(Value::Logic(true))
    }
}

fn lit_eq(a: &Value, b: &Value, case: bool) -> bool {
    if case {
        if let (Value::Char(x), Value::Char(y)) = (a, b) {
            return x.to_lowercase().eq(y.to_lowercase());
        }
        if let (Value::String(x), Value::String(y)) = (a, b) {
            return x.borrow().to_lowercase() == y.borrow().to_lowercase();
        }
    }
    crate::natives::values_equal(a, b)
}

fn as_literal(v: &Value) -> Vec<Value> {
    match v {
        Value::String(s) => s.borrow().chars().map(Value::Char).collect(),
        other => vec![other.clone()],
    }
}

fn resolve_rule_value(ev: &mut Eval, v: &Value) -> Res<Value> {
    match v {
        Value::Word(w) => ev
            .lookup(w)
            .ok_or_else(|| Error::new(format!("{w} has no value"))),
        Value::Paren(p) => {
            let inner = p.borrow().clone();
            crate::eval::eval_series(ev, &inner)
        }
        other => Ok(other.clone()),
    }
}

fn match_seq(
    ev: &mut Eval,
    rules: &[Value],
    input: &[Value],
    pos: &mut usize,
    opts: &ParseOpts,
    copies: &mut Vec<Value>,
) -> Res<bool> {
    let mut alts: Vec<&[Value]> = Vec::new();
    let mut start = 0;
    for (i, r) in rules.iter().enumerate() {
        if matches!(r, Value::Word(w) if w.as_ref() == "|") {
            alts.push(&rules[start..i]);
            start = i + 1;
        }
    }
    alts.push(&rules[start..]);
    for alt in alts {
        if alt.is_empty() {
            return Ok(true);
        }
        let save = *pos;
        if match_alt(ev, alt, input, pos, opts, copies)? {
            return Ok(true);
        }
        *pos = save;
    }
    Ok(false)
}

fn keyword(w: &str) -> bool {
    matches!(
        w,
        "to" | "thru" | "skip" | "some" | "any" | "opt" | "not" | "copy" | "set" | "if" | "while"
    )
}

fn find_target(input: &[Value], target: &[Value], from: usize, case: bool) -> Option<usize> {
    if target.is_empty() || from > input.len() {
        return None;
    }
    (from..=input.len() - target.len()).find(|&i| {
        input[i..i + target.len()]
            .iter()
            .zip(target.iter())
            .all(|(a, b)| lit_eq(a, b, case))
    })
}

fn match_alt(
    ev: &mut Eval,
    rules: &[Value],
    input: &[Value],
    pos: &mut usize,
    opts: &ParseOpts,
    copies: &mut Vec<Value>,
) -> Res<bool> {
    let mut i = 0;
    while i < rules.len() {
        let r = &rules[i];
        match r {
            Value::Word(w) if keyword(w) => {
                let kw = w.as_ref();
                if kw != "skip" && i + 1 >= rules.len() {
                    return Err(Error::new(format!("parse: {kw} needs an argument")));
                }
                let arg = rules.get(i + 1).unwrap_or(r);
                match kw {
                    "to" | "thru" => {
                        let target_v = resolve_rule_value(ev, arg)?;
                        let target = as_literal(&target_v);
                        match find_target(input, &target, *pos, opts.case) {
                            Some(at) => {
                                *pos = if kw == "to" { at } else { at + target.len() };
                                i += 2;
                            }
                            None => return Ok(false),
                        }
                    }
                    "skip" => {
                        if *pos < input.len() {
                            *pos += 1;
                            i += 1;
                        } else {
                            return Ok(false);
                        }
                    }
                    "some" | "any" | "opt" => {
                        let sub = as_rule_slice(arg);
                        let min = if kw == "some" { 1 } else { 0 };
                        let mut count = 0;
                        loop {
                            let save = *pos;
                            if !match_seq(ev, &sub, input, pos, opts, copies)? {
                                *pos = save;
                                break;
                            }
                            count += 1;
                            if kw == "opt" {
                                break;
                            }
                        }
                        if count < min {
                            return Ok(false);
                        }
                        i += 2;
                    }
                    "not" => {
                        let sub = as_rule_slice(arg);
                        let save = *pos;
                        let matched = match_seq(ev, &sub, input, pos, opts, copies)?;
                        *pos = save;
                        if matched {
                            return Ok(false);
                        }
                        i += 2;
                    }
                    "copy" | "set" => {
                        if let Value::Word(var) = arg {
                            if i + 2 >= rules.len() {
                                return Err(Error::new("parse: copy/set needs a rule"));
                            }
                            let span = match &rules[i + 2] {
                                Value::Word(w) if keyword(w) && w.as_ref() != "skip" => 4,
                                _ => 3,
                            };
                            let end = (i + span).min(rules.len());
                            let sub: Vec<Value> = rules[i + 2..end].to_vec();
                            let save = *pos;
                            if match_seq(ev, &sub, input, pos, opts, copies)? {
                                let seg = &input[save..*pos];
                                let val = if kw == "copy" {
                                    segment_value(seg)
                                } else {
                                    seg.last().cloned().unwrap_or(Value::None)
                                };
                                ev.set_word(var, val.clone());
                                if opts.all {
                                    copies.push(val.clone());
                                }
                                i += span;
                            } else {
                                *pos = save;
                                return Ok(false);
                            }
                        } else {
                            return Err(Error::new("parse: copy/set needs a word"));
                        }
                    }
                    "if" => {
                        let cond = as_rule_slice(arg);
                        let body = rules.get(i + 2).cloned();
                        let c = crate::eval::eval_series(ev, &cond)?;
                        if crate::eval::truthy(&c) {
                            if let Some(b) = body {
                                let sub = as_rule_slice(&b);
                                if !match_seq(ev, &sub, input, pos, opts, copies)? {
                                    return Ok(false);
                                }
                            }
                            i += 2;
                        } else {
                            return Ok(false);
                        }
                    }
                    "while" => {
                        let cond = as_rule_slice(arg);
                        let body = rules.get(i + 2).cloned();
                        loop {
                            let c = crate::eval::eval_series(ev, &cond)?;
                            if !crate::eval::truthy(&c) {
                                break;
                            }
                            if let Some(b) = &body {
                                let sub = as_rule_slice(b);
                                if !match_seq(ev, &sub, input, pos, opts, copies)? {
                                    return Ok(false);
                                }
                            }
                        }
                        i += 2;
                    }
                    _ => return Err(Error::new(format!("parse: unknown keyword {kw}"))),
                }
            }
            Value::Integer(n) => {
                if i + 1 < rules.len() && !matches!(rules[i + 1], Value::Integer(_)) {
                    let sub = as_rule_slice(&rules[i + 1]);
                    for _ in 0..*n {
                        if !match_seq(ev, &sub, input, pos, opts, copies)? {
                            return Ok(false);
                        }
                    }
                    i += 2;
                } else {
                    if *pos >= input.len() || !lit_eq(&input[*pos], r, opts.case) {
                        return Ok(false);
                    }
                    *pos += 1;
                    i += 1;
                }
            }
            Value::Word(w) if w.ends_with('!') && ev.lookup(w).is_none() => {
                let want = w.trim_end_matches('!');
                if *pos >= input.len() {
                    return Ok(false);
                }
                if crate::natives::type_name(&input[*pos]) != w.as_ref() {
                    return Ok(false);
                }
                let _ = want;
                *pos += 1;
                i += 1;
            }
            Value::Word(_) | Value::LitWord(_) | Value::Paren(_) => {
                let v = resolve_rule_value(ev, r)?;
                if !match_single(ev, &v, input, pos, opts, copies)? {
                    return Ok(false);
                }
                i += 1;
            }
            other => {
                if !match_single(ev, other, input, pos, opts, copies)? {
                    return Ok(false);
                }
                i += 1;
            }
        }
    }
    Ok(true)
}

fn as_rule_slice(v: &Value) -> Vec<Value> {
    match v {
        Value::Block(b) => b.borrow().clone(),
        Value::Paren(p) => p.borrow().clone(),
        other => vec![other.clone()],
    }
}

fn segment_value(seg: &[Value]) -> Value {
    if seg.iter().all(|v| matches!(v, Value::Char(_))) {
        Value::string(&seg.iter().map(|v| match v {
            Value::Char(c) => *c,
            _ => '?',
        }).collect::<String>())
    } else {
        Value::block(seg.to_vec())
    }
}

fn match_single(
    ev: &mut Eval,
    rule: &Value,
    input: &[Value],
    pos: &mut usize,
    opts: &ParseOpts,
    copies: &mut Vec<Value>,
) -> Res<bool> {
    match rule {
        Value::Block(b) => {
            let inner = b.borrow().clone();
            match_seq(ev, &inner, input, pos, opts, copies)
        }
        Value::Charset(ranges) => {
            if *pos >= input.len() {
                return Ok(false);
            }
            match &input[*pos] {
                Value::Char(c) => {
                    if ranges.iter().any(|(a, b)| *c >= *a && *c <= *b) {
                        *pos += 1;
                        Ok(true)
                    } else {
                        Ok(false)
                    }
                }
                _ => Ok(false),
            }
        }
        Value::String(_) => {
            let lit = as_literal(rule);
            if *pos + lit.len() > input.len() {
                return Ok(false);
            }
            let ok = input[*pos..*pos + lit.len()]
                .iter()
                .zip(lit.iter())
                .all(|(a, b)| lit_eq(a, b, opts.case));
            if ok {
                *pos += lit.len();
            }
            Ok(ok)
        }
        other => {
            if *pos >= input.len() {
                return Ok(false);
            }
            if lit_eq(&input[*pos], other, opts.case) {
                *pos += 1;
                Ok(true)
            } else {
                Ok(false)
            }
        }
    }
}

pub fn build_charset(_ev: &mut Eval, v: &Value) -> Res<Value> {
    let mut ranges: Vec<(char, char)> = Vec::new();
    match v {
        Value::String(s) => {
            for c in s.borrow().chars() {
                ranges.push((c, c));
            }
        }
        Value::Block(b) => {
            let items = b.borrow().clone();
            let mut i = 0;
            while i < items.len() {
                match &items[i] {
                    Value::Char(c) => {
                        if i + 2 < items.len()
                            && matches!(&items[i + 1], Value::Word(w) if w.as_ref() == "-")
                            && matches!(&items[i + 2], Value::Char(_))
                        {
                            let c2 = match &items[i + 2] {
                                Value::Char(c2) => *c2,
                                _ => *c,
                            };
                            ranges.push((*c, c2));
                            i += 3;
                        } else {
                            ranges.push((*c, *c));
                            i += 1;
                        }
                    }
                    Value::Word(w) => {
                        if let Some(r) = predefined_charset(w) {
                            ranges.extend(r);
                        }
                        i += 1;
                    }
                    _ => i += 1,
                }
            }
        }
        _ => return Err(Error::new("charset needs a string or block")),
    }
    Ok(Value::Charset(Rc::new(ranges)))
}

pub fn predefined_charset(w: &str) -> Option<Vec<(char, char)>> {
    let r = match w {
        "digit" => vec![('0', '9')],
        "alpha" | "letter" => vec![('a', 'z'), ('A', 'Z')],
        "alphanum" => vec![('a', 'z'), ('A', 'Z'), ('0', '9')],
        "whitespace" | "space" => vec![(' ', ' '), ('\t', '\t'), ('\n', '\n')],
        "upper" => vec![('A', 'Z')],
        "lower" => vec![('a', 'z')],
        "hex" => vec![('0', '9'), ('a', 'f'), ('A', 'F')],
        _ => return None,
    };
    Some(r)
}
