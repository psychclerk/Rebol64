use crate::error::Res;
#[cfg(any(not(feature = "gui"), all(feature = "gui", not(windows))))]
use crate::error::Error;
use crate::eval::Eval;
use crate::value::{ImageData, Value};
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

const VID_WORDS: &[&str] = &[
    "h1", "h2", "h3", "h4", "label", "text", "bold", "italic", "underline", "button", "field",
    "area", "text-list", "drop-list", "image", "box", "panel", "slider", "progress", "check",
    "radio",
];

const FACET_WORDS: &[&str] = &[
    "size", "at", "origin", "offset", "text", "data", "color", "image", "font", "font-size",
    "font-name", "font-color", "rate", "options", "action", "react", "feel", "words", "visible",
    "enabled", "tooltip", "cursor",
];

pub fn make_face(style: &str) -> Value {
    let mut obj: HashMap<String, Value> = HashMap::new();
    obj.insert("style".to_string(), Value::word(style));
    obj.insert("text".to_string(), Value::None);
    obj.insert("data".to_string(), Value::None);
    obj.insert("action".to_string(), Value::None);
    obj.insert("size".to_string(), Value::None);
    obj.insert("offset".to_string(), Value::Pair(0, 0));
    obj.insert("color".to_string(), Value::None);
    obj.insert("image".to_string(), Value::None);
    obj.insert("font".to_string(), Value::None);
    obj.insert("words".to_string(), Value::None);
    obj.insert("visible".to_string(), Value::Logic(true));
    Value::Object(Rc::new(RefCell::new(obj)))
}

fn set_facet(face: &Value, key: &str, v: Value) {
    if let Value::Object(o) = face {
        o.borrow_mut().insert(key.to_string(), v);
    }
}

fn is_directive(w: &str) -> bool {
    matches!(w, "return" | "across" | "below" | "back" | "space" | "pad" | "at" | "origin" | "size")
}

pub fn layout(ev: &mut Eval, spec: &[Value]) -> Res<Value> {
    // VID-faithful flow layout: default direction is "below" (faces stack in
    // a column); `across` switches the current container to a horizontal row;
    // `return` starts a new column (below mode) or a new row at the origin x
    // (across mode); `at`/`origin` set absolute positions; `space` sets the
    // gap. A set-word before a style binds the face to that word.
    let mut faces: Vec<Value> = Vec::new();
    let mut i = 0;
    let mut origin = (20i64, 20i64);
    let mut space = (8i64, 8i64);
    let mut cursor = origin;
    let mut horizontal = false;
    let mut col_x = origin.0;
    let mut col_w = 0i64;
    let mut row_y = origin.1;
    let mut row_h = 0i64;
    let mut pending_name: Option<String> = None;
    while i < spec.len() {
        if let Value::SetWord(w) = &spec[i] {
            pending_name = Some(w.to_string());
            i += 1;
            continue;
        }
        let style = match &spec[i] {
            Value::Word(w) => Some(w.to_string()),
            Value::LitWord(w) => Some(w.to_string()),
            _ => None,
        };
        let style = match style {
            Some(s) if !is_directive(&s.to_lowercase()) => s,
            Some(s) => {
                let sl = s.to_lowercase();
                match sl.as_str() {
                    "size" => {
                        if let Some(Value::Pair(w, h)) = spec.get(i + 1) {
                            if faces.is_empty() {
                                PANE_SIZE.with(|p| p.set(Some((*w, *h))));
                            }
                            i += 2;
                        } else {
                            i += 1;
                        }
                    }
                    "at" => {
                        if let Some(Value::Pair(x, y)) = spec.get(i + 1) {
                            cursor = (*x, *y);
                            col_x = *x;
                            col_w = 0;
                            row_y = *y;
                            row_h = 0;
                            i += 2;
                        } else {
                            i += 1;
                        }
                    }
                    "origin" => {
                        if let Some(Value::Pair(x, y)) = spec.get(i + 1) {
                            origin = (*x, *y);
                            cursor = origin;
                            col_x = *x;
                            col_w = 0;
                            row_y = *y;
                            row_h = 0;
                            i += 2;
                        } else {
                            i += 1;
                        }
                    }
                    "space" => {
                        if let Some(Value::Pair(x, y)) = spec.get(i + 1) {
                            space = (*x, *y);
                            i += 2;
                        } else {
                            i += 1;
                        }
                    }
                    "return" => {
                        if horizontal {
                            cursor = (origin.0, row_y + row_h + space.1);
                            row_h = 0;
                            row_y = cursor.1;
                        } else {
                            col_x = col_x + col_w + space.0;
                            cursor = (col_x, origin.1);
                            col_w = 0;
                        }
                        i += 1;
                    }
                    "across" => {
                        horizontal = true;
                        row_y = cursor.1;
                        row_h = 0;
                        i += 1;
                    }
                    "below" => {
                        horizontal = false;
                        col_x = cursor.0;
                        col_w = 0;
                        i += 1;
                    }
                    _ => {
                        i += 1;
                    }
                }
                continue;
            }
            None => {
                if let Value::Block(b) = &spec[i] {
                    let inner = b.borrow().clone();
                    faces.push(layout(ev, &inner)?);
                }
                i += 1;
                continue;
            }
        };
        i += 1;
        let face = make_face(&style.to_lowercase());
        set_facet(&face, "offset", Value::Pair(cursor.0, cursor.1));
        let mut action: Option<Value> = None;
        let mut fsize = default_size(&style);
        let mut explicit_size = false;
        while i < spec.len() {
            match &spec[i] {
                Value::String(t) => {
                    set_facet(&face, "text", Value::string(&t.borrow()));
                    i += 1;
                }
                Value::Pair(w, h) => {
                    set_facet(&face, "size", Value::Pair(*w, *h));
                    fsize = (*w, *h);
                    explicit_size = true;
                    i += 1;
                }
                Value::Block(b) => {
                    action = Some(Value::Block(b.clone()));
                    i += 1;
                }
                Value::Image(_) => {
                    set_facet(&face, "image", spec[i].clone());
                    if let Value::Image(im) = &spec[i] {
                        let im = im.borrow();
                        fsize = (im.width as i64, im.height as i64);
                        explicit_size = true;
                    }
                    i += 1;
                }
                Value::Tuple(_) => {
                    set_facet(&face, "color", spec[i].clone());
                    i += 1;
                }
                Value::Integer(n) => {
                    // bare integer is a width: text 62 ...
                    fsize.0 = *n;
                    i += 1;
                }
                Value::Word(w) | Value::LitWord(w) => {
                    let fw = w.to_lowercase();
                    if is_directive(&fw) {
                        break;
                    }
                    match fw.as_str() {
                        "bold" | "italic" | "underline" => {
                            set_facet(&face, fw.as_str(), Value::Logic(true));
                            i += 1;
                        }
                        "size" | "at" | "origin" | "offset" | "data" | "color" | "image"
                        | "font" | "font-size" | "react" | "words" | "options" => {
                            // consume the following value if there is one that
                            // is not another keyword; otherwise the facet word
                            // itself is the value (e.g. a bound color word)
                            let next_is_value = match spec.get(i + 1) {
                                Some(Value::Word(w2)) | Some(Value::LitWord(w2)) => {
                                    let w2l = w2.to_lowercase();
                                    !is_directive(&w2l)
                                        && !matches!(
                                            w2l.as_str(),
                                            "size" | "at" | "origin" | "offset" | "data"
                                            | "color" | "image" | "font" | "font-size"
                                            | "react" | "words" | "options" | "bold"
                                            | "italic" | "underline"
                                        )
                                }
                                Some(_) => true,
                                None => false,
                            };
                            if fw == "react" {
                                if let Value::Block(b) = &spec[i + 1] {
                                    action = Some(Value::Block(b.clone()));
                                    i += 2;
                                } else {
                                    i += 1;
                                }
                                continue;
                            }
                            let v = if next_is_value {
                                i += 1;
                                crate::eval::eval_expr_slice(ev, spec, &mut i)?
                            } else {
                                let v = crate::eval::eval_expr_slice(ev, spec, &mut i)?;
                                v
                            };
                            // a word facet value may itself name a color word
                            let v = match &v {
                                Value::Word(w2) | Value::LitWord(w2) => {
                                    ev.lookup(w2).unwrap_or(v.clone())
                                }
                                _ => v,
                            };
                            let key = if fw == "at" || fw == "origin" || fw == "offset" {
                                "offset"
                            } else if fw == "font-size" {
                                "font"
                            } else {
                                fw.as_str()
                            };
                            if key == "size" {
                                if let Value::Pair(w2, h2) = &v {
                                    fsize = (*w2, *h2);
                                    explicit_size = true;
                                }
                            }
                            if key == "color" {
                                if let Value::Tuple(_) = &v {
                                    set_facet(&face, "color", v);
                                }
                            } else {
                                set_facet(&face, key, v);
                            }
                        }
                        _ => {
                            // a bare color word (red, aqua, ...) sets the color
                            // facet; any other word starts the next face
                            match ev.lookup(&fw) {
                                Some(v0) => {
                                    let v = match &v0 {
                                        Value::Word(w2) | Value::LitWord(w2) => {
                                            ev.lookup(w2).unwrap_or(v0.clone())
                                        }
                                        _ => v0,
                                    };
                                    match v {
                                        Value::Tuple(_) => {
                                            set_facet(&face, "color", v);
                                            i += 1;
                                        }
                                        Value::Pair(x, y) => {
                                            fsize = (x, y);
                                            explicit_size = true;
                                            i += 1;
                                        }
                                        _ => break,
                                    }
                                }
                                None => break,
                            }
                        }
                    }
                }
                _ => {
                    i += 1;
                }
            }
        }
        if let Some(a) = action {
            set_facet(&face, "action", a);
        }
        let sl = style.to_lowercase();
        if !explicit_size {
            if sl == "text-list" || sl == "drop-list" {
                if let Value::Object(o) = &face {
                    if let Some(Value::Block(d)) = o.borrow().get("data") {
                        let rows = d.borrow().len() as i64;
                        fsize.1 = (rows * 20).max(fsize.1);
                    }
                }
            }
            if sl == "text" || sl == "label" || sl.starts_with('h') {
                if let Value::Object(o) = &face {
                    if let Some(Value::String(t)) = o.borrow().get("text") {
                        let w = t.borrow().chars().count() as i64 * 8 + 8;
                        fsize.0 = fsize.0.max(w);
                    }
                }
            }
        }
        set_facet(&face, "size", Value::Pair(fsize.0, fsize.1));
        if horizontal {
            row_h = row_h.max(fsize.1);
            cursor.0 += fsize.0 + space.0;
        } else {
            col_w = col_w.max(fsize.0);
            cursor.1 += fsize.1 + space.1;
        }
        if let Some(name) = pending_name.take() {
            ev.set_word(&name, face.clone());
        }
        faces.push(face);
    }
    Ok(Value::block(faces))
}

fn default_size(style: &str) -> (i64, i64) {
    match style.to_lowercase().as_str() {
        "h1" => (40, 34),
        "h2" => (40, 30),
        "h3" => (40, 26),
        "h4" => (40, 24),
        "area" => (200, 100),
        "text-list" | "drop-list" => (120, 100),
        "image" | "box" | "panel" => (24, 24),
        _ => (80, 24),
    }
}

thread_local! {
    static PANE_SIZE: std::cell::Cell<Option<(i64, i64)>> = const { std::cell::Cell::new(None) };
}

pub fn take_pane_size() -> Option<(i64, i64)> {
    PANE_SIZE.with(|p| p.take())
}

fn solid_image(w: u32, h: u32, r: u8, g: u8, b: u8) -> Value {
    let mut rgba = Vec::with_capacity((w * h * 4) as usize);
    for _ in 0..w * h {
        rgba.extend_from_slice(&[r, g, b, 255]);
    }
    Value::Image(Rc::new(RefCell::new(ImageData {
        width: w,
        height: h,
        rgba,
    })))
}

pub fn make_svv() -> Value {
    let mut svv: HashMap<String, Value> = HashMap::new();
    svv.insert(
        "vid-words".to_string(),
        Value::block(VID_WORDS.iter().map(|w| Value::word(w)).collect()),
    );
    let mut styles: Vec<Value> = Vec::new();
    for w in VID_WORDS {
        let mut so: HashMap<String, Value> = HashMap::new();
        so.insert(
            "words".to_string(),
            match *w {
                "text-list" | "drop-list" => Value::block(vec![Value::word("data")]),
                "image" => Value::block(vec![Value::word("image")]),
                "button" | "field" | "area" => Value::block(vec![Value::word("action")]),
                _ => Value::None,
            },
        );
        styles.push(Value::word(w));
        styles.push(Value::Object(Rc::new(RefCell::new(so))));
    }
    svv.insert("vid-styles".to_string(), Value::block(styles));
    svv.insert(
        "facet-words".to_string(),
        Value::block(FACET_WORDS.iter().map(|w| Value::word(w)).collect()),
    );
    let stock_colors: [(&str, u8, u8, u8); 8] = [
        ("red", 255, 0, 0),
        ("green", 0, 200, 0),
        ("blue", 0, 0, 255),
        ("yellow", 255, 255, 0),
        ("cyan", 0, 255, 255),
        ("magenta", 255, 0, 255),
        ("orange", 255, 160, 0),
        ("gray", 128, 128, 128),
    ];
    let mut stock: Vec<Value> = Vec::new();
    for (label, r, g, b) in stock_colors {
        stock.push(Value::string(label));
        stock.push(solid_image(24, 24, r, g, b));
    }
    svv.insert("image-stock".to_string(), Value::block(stock));
    svv.insert("screen-size".to_string(), Value::Pair(1024, 768));
    Value::Object(Rc::new(RefCell::new(svv)))
}

pub fn set_face(_ev: &mut Eval, face: &Value, val: &Value) -> Res<Value> {
    if let Value::Object(_) = face {
        set_facet(face, "text", val.clone());
        #[cfg(all(feature = "gui", windows))]
        crate::win_ui::on_face_text(face, val);
    }
    Ok(face.clone())
}

pub fn focus(_ev: &mut Eval, face: &Value) -> Res<Value> {
    Ok(face.clone())
}

pub fn center_face(_ev: &mut Eval, pane: &Value) -> Res<Value> {
    if let Value::Object(o) = pane {
        let (sw, sh) = (1024i64, 768i64);
        let (w, h) = match o.borrow().get("size") {
            Some(Value::Pair(w, h)) => (*w, *h),
            _ => (sw, sh),
        };
        o.borrow_mut()
            .insert("offset".to_string(), Value::Pair((sw - w) / 2, (sh - h) / 2));
    }
    Ok(pane.clone())
}

pub fn show_hide(_ev: &mut Eval, face: &Value, visible: bool) -> Res<Value> {
    set_facet(face, "visible", Value::Logic(visible));
    #[cfg(all(feature = "gui", windows))]
    crate::win_ui::on_face_visible(face, visible);
    Ok(face.clone())
}

pub fn view(ev: &mut Eval, pane: &Value) -> Res<Value> {
    #[cfg(feature = "gui")]
    {
        let title = ev
            .global
            .get("system")
            .and_then(|s| match s {
                Value::Object(o) => o.borrow().get("script").cloned(),
                _ => None,
            })
            .and_then(|sc| match &sc {
                Value::Object(o) => o.borrow().get("title").cloned(),
                _ => None,
            })
            .map(|t| crate::format::form(&t))
            .filter(|t| !t.is_empty())
            .unwrap_or_else(|| "Rebol64".to_string());
        return run_app(ev, pane, title);
    }
    #[cfg(not(feature = "gui"))]
    {
        let _ = (ev, pane);
        Err(Error::new(
            "view: GUI support not compiled in (build with --features gui)".to_string(),
        ))
    }
}

#[cfg(all(feature = "gui", windows))]
pub fn run_app(ev: &mut Eval, pane: &Value, title: String) -> Res<Value> {
    crate::win_ui::run_app(ev, pane, title)
}

#[cfg(all(feature = "gui", not(windows)))]
pub fn run_app(_ev: &mut Eval, _pane: &Value, _title: String) -> Res<Value> {
    Err(Error::new(
        "view: the gui feature uses winsafe and is only available on Windows".to_string(),
    ))
}
