use crate::value::{Date, PathElem, Value};

pub fn mold(v: &Value) -> String {
    match v {
        Value::None => "none".to_string(),
        Value::Unset => "unset!".to_string(),
        Value::Logic(b) => b.to_string(),
        Value::Integer(i) => i.to_string(),
        Value::Decimal(f) => fmt_decimal(*f),
        Value::Percent(f) => format!("{}%", trim_decimal(fmt_decimal(f * 100.0))),
        Value::Money(f) => format!("${}", fmt_decimal(*f)),
        Value::Char(c) => format!("#\"{}\"", escape_char(*c)),
        Value::String(s) => format!("\"{}\"", escape_str(&s.borrow())),
        Value::Word(w) => w.to_string(),
        Value::LitWord(w) => format!("'{w}"),
        Value::SetWord(w) => format!("{w}:"),
        Value::GetWord(w) => format!(":{w}"),
        Value::Refinement(r) => format!("/{r}"),
        Value::Path(elems) => mold_path(elems, ""),
        Value::SetPath(elems) => mold_path(elems, ":"),
        Value::Block(items) => mold_series(&items.borrow(), "[", "]"),
        Value::Paren(items) => mold_series(&items.borrow(), "(", ")"),
        Value::Issue(s) => format!("#{s}"),
        Value::Pair(x, y) => format!("{x}x{y}"),
        Value::Time(t) => fmt_time(*t),
        Value::Date(d) => fmt_date(d),
        Value::Email(s) => s.to_string(),
        Value::Url(s) => s.to_string(),
        Value::File(s) => format!("%{s}"),
        Value::Tag(s) => format!("<{s}>"),
        Value::Tuple(t) => t
            .iter()
            .map(|x| x.to_string())
            .collect::<Vec<_>>()
            .join("."),
        Value::Binary(b) => {
            let hex: String = b.borrow().iter().map(|byte| format!("{byte:02X}")).collect();
            format!("#{{{hex}}}")
        }
        Value::Function(f) => format!("func [{}] [...]", spec_mold(&f.spec)),
        Value::Native(n) => n.name.to_string(),
        Value::Object(_) => "make object! [...]".to_string(),
        Value::Error(e) => format!("** {} Error: {}", e.code, e.message),
        Value::Charset(ranges) => {
            let chars: String = ranges
                .iter()
                .flat_map(|(a, b)| (*a..=*b).take(64))
                .collect();
            format!("charset {:?}", chars)
        }
        Value::Image(img) => {
            let img = img.borrow();
            let hex: String = img.rgba.iter().map(|b| format!("{b:02X}")).collect();
            format!("make image! [{}x{} #{{{}}}]", img.width, img.height, hex)
        }
    }
}

fn spec_mold(spec: &[crate::value::ArgSpec]) -> String {
    spec.iter()
        .map(|a| mold(&match a.mode {
            crate::value::ArgMode::Flag => Value::Refinement(a.name.clone()),
            crate::value::ArgMode::Lit => Value::LitWord(a.name.clone()),
            crate::value::ArgMode::Get => Value::GetWord(a.name.clone()),
            crate::value::ArgMode::Eval => Value::Word(a.name.clone()),
        }))
        .collect::<Vec<_>>()
        .join(" ")
}

fn mold_path(elems: &[PathElem], suffix: &str) -> String {
    let parts: Vec<String> = elems
        .iter()
        .map(|e| match e {
            PathElem::Word(w) => w.to_string(),
            PathElem::Integer(i) => i.to_string(),
        })
        .collect();
    format!("{}{}", parts.join("/"), suffix)
}

pub fn form(v: &Value) -> String {
    match v {
        Value::String(s) => s.borrow().clone(),
        Value::Char(c) => c.to_string(),
        Value::Block(items) => items
            .borrow()
            .iter()
            .map(form)
            .collect::<Vec<_>>()
            .join(" "),
        Value::Image(img) => {
            let img = img.borrow();
            format!("{}x{}", img.width, img.height)
        }
        other => mold(other),
    }
}

fn mold_series(items: &[Value], open: &str, close: &str) -> String {
    let inner: Vec<String> = items.iter().map(mold).collect();
    format!("{}{}{}", open, inner.join(" "), close)
}

fn trim_decimal(s: String) -> String {
    s.strip_suffix(".0").unwrap_or(&s).to_string()
}

pub fn fmt_decimal(f: f64) -> String {
    if f.is_nan() {
        return "nan".to_string();
    }
    if f.is_infinite() {
        return if f > 0.0 { "inf" } else { "-inf" }.to_string();
    }
    if f != 0.0 && (f.abs() >= 1e15 || f.abs() < 1e-6) {
        return fmt_exponent(f);
    }
    let s = format!("{f:.15}");
    let s = s.trim_end_matches('0').to_string();
    let s = s.strip_suffix('.').map(|x| format!("{x}.0")).unwrap_or(s);
    s
}

fn fmt_exponent(f: f64) -> String {
    let s = format!("{f:e}");
    let (mant, exp) = s.split_once('e').unwrap();
    let (sign, digits) = if let Some(d) = exp.strip_prefix('-') {
        ("-", d)
    } else if let Some(d) = exp.strip_prefix('+') {
        ("+", d)
    } else {
        ("+", exp)
    };
    let mant = mant.strip_suffix(".0").unwrap_or(mant);
    format!("{mant}e{sign}{:02}", digits.parse::<u32>().unwrap_or(0))
}

fn fmt_time(t: f64) -> String {
    let neg = t < 0.0;
    let t = t.abs();
    let h = (t / 3600.0).floor() as u64;
    let m = ((t % 3600.0) / 60.0).floor() as u64;
    let s = t % 60.0;
    let base = if s.fract() == 0.0 {
        format!("{h}:{m:02}:{s:02.0}")
    } else {
        format!("{h}:{m:02}:{}", fmt_decimal(s))
    };
    if neg {
        format!("-{base}")
    } else {
        base
    }
}

fn fmt_date(d: &Date) -> String {
    const MONTHS: &[&str] = &[
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ];
    let mon = MONTHS
        .get((d.month as usize).saturating_sub(1))
        .copied()
        .unwrap_or("???");
    let mut s = format!("{}-{mon}-{}", d.day, d.year);
    if let Some(t) = d.time {
        s.push('/');
        s.push_str(&fmt_time(t));
    }
    if let Some(tz) = d.tz {
        s.push_str(&format!("{tz:+}"));
    }
    s
}

fn escape_char(c: char) -> String {
    match c {
        '\n' => "^/".to_string(),
        '\t' => "^-".to_string(),
        '\r' => "^M".to_string(),
        '"' => "^\"".to_string(),
        '^' => "^^".to_string(),
        c if (c as u32) < 32 => format!("^{}", (b'A' + c as u8 - 1) as char),
        c => c.to_string(),
    }
}

fn escape_str(s: &str) -> String {
    s.chars().map(escape_char).collect()
}
