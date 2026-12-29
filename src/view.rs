use crate::error::{Error, Res};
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
    matches!(w, "return" | "across" | "back" | "space" | "pad" | "at" | "origin" | "size")
}

pub fn layout(ev: &mut Eval, spec: &[Value]) -> Res<Value> {
    let mut faces: Vec<Value> = Vec::new();
    let mut i = 0;
    let mut cursor = (0i64, 0i64);
    let mut horizontal = false;
    let line_h = 24i64;
    while i < spec.len() {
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
                        if matches!(spec.get(i + 1), Some(Value::Pair(_, _))) {
                            i += 2;
                        } else {
                            i += 1;
                        }
                    }
                    "at" | "origin" => {
                        if let Some(Value::Pair(x, y)) = spec.get(i + 1) {
                            cursor = (*x, *y);
                            i += 2;
                        } else {
                            i += 1;
                        }
                    }
                    "space" => {
                        if let Some(Value::Pair(x, y)) = spec.get(i + 1) {
                            cursor.0 += x;
                            cursor.1 += y;
                            i += 2;
                        } else {
                            i += 1;
                        }
                    }
                    "return" => {
                        cursor = (0, cursor.1 + line_h);
                        horizontal = false;
                        i += 1;
                    }
                    "across" => {
                        horizontal = true;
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
        let mut fsize = (80i64, line_h);
        while i < spec.len() {
            match &spec[i] {
                Value::String(t) => {
                    set_facet(&face, "text", Value::string(&t.borrow()));
                    i += 1;
                }
                Value::Pair(w, h) => {
                    set_facet(&face, "size", Value::Pair(*w, *h));
                    fsize = (*w, *h);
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
                    }
                    i += 1;
                }
                Value::Tuple(_) => {
                    set_facet(&face, "color", spec[i].clone());
                    i += 1;
                }
                Value::Word(w) | Value::LitWord(w) => {
                    let fw = w.to_lowercase();
                    if is_directive(&fw) {
                        break;
                    }
                    match fw.as_str() {
                        "size" | "at" | "origin" | "offset" | "data" | "color" | "image"
                        | "font" | "font-size" | "react" | "words" | "options" => {
                            i += 1;
                            if i >= spec.len() {
                                break;
                            }
                            if fw == "react" {
                                if let Value::Block(b) = &spec[i] {
                                    action = Some(Value::Block(b.clone()));
                                    i += 1;
                                }
                                continue;
                            }
                            let v = crate::eval::eval_expr_slice(ev, spec, &mut i)?;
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
                                }
                            }
                            set_facet(&face, key, v);
                        }
                        _ => break,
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
        if style.to_lowercase() == "text-list" || style.to_lowercase() == "drop-list" {
            if let Value::Object(o) = &face {
                if let Some(Value::Block(d)) = o.borrow().get("data") {
                    let rows = d.borrow().len() as i64;
                    fsize.1 = fsize.1.max(rows * 20);
                }
            }
        }
        if horizontal {
            cursor.0 += fsize.0 + 4;
        } else {
            cursor.1 += fsize.1.max(line_h);
        }
        faces.push(face);
    }
    Ok(Value::block(faces))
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
    Ok(face.clone())
}

pub fn view(ev: &mut Eval, pane: &Value) -> Res<Value> {
    #[cfg(feature = "gui")]
    {
        if cfg!(unix)
            && std::env::var_os("DISPLAY").is_none()
            && std::env::var_os("WAYLAND_DISPLAY").is_none()
        {
            return Err(Error::new(
                "view: no display available. Run on a desktop session (X11/Wayland), e.g. set DISPLAY, or use xvfb-run. Headless console build: rebol without --features gui.".to_string(),
            ));
        }
        return run_window(ev, pane);
    }
    #[cfg(not(feature = "gui"))]
    {
        let _ = (ev, pane);
        Err(Error::new(
            "view: GUI support not compiled in (build with --features gui)".to_string(),
        ))
    }
}

#[cfg(feature = "gui")]
fn color32(v: &Value) -> Option<egui::Color32> {
    match v {
        Value::Tuple(t) => Some(egui::Color32::from_rgb(
            t[0].clamp(0, 255) as u8,
            t.get(1).copied().unwrap_or(0).clamp(0, 255) as u8,
            t.get(2).copied().unwrap_or(0).clamp(0, 255) as u8,
        )),
        Value::String(s) => {
            let n = s.borrow().to_lowercase();
            let rgb: Option<(u8, u8, u8)> = match n.as_str() {
                "black" => Some((0, 0, 0)),
                "white" => Some((255, 255, 255)),
                "red" => Some((255, 0, 0)),
                "green" => Some((0, 128, 0)),
                "lime" => Some((0, 255, 0)),
                "blue" => Some((0, 0, 255)),
                "yellow" => Some((255, 255, 0)),
                "cyan" | "aqua" => Some((0, 255, 255)),
                "magenta" | "fuchsia" => Some((255, 0, 255)),
                "gray" | "grey" => Some((128, 128, 128)),
                "silver" => Some((192, 192, 192)),
                "maroon" => Some((128, 0, 0)),
                "olive" => Some((128, 128, 0)),
                "purple" => Some((128, 0, 128)),
                "teal" => Some((0, 128, 128)),
                "navy" => Some((0, 0, 128)),
                "orange" => Some((255, 165, 0)),
                "brown" => Some((165, 42, 42)),
                "pink" => Some((255, 192, 203)),
                "gold" => Some((255, 215, 0)),
                "ivory" => Some((255, 255, 240)),
                "violet" => Some((238, 130, 238)),
                _ => None,
            };
            rgb.map(|(r, g, b)| egui::Color32::from_rgb(r, g, b))
        }
        _ => None,
    }
}

#[cfg(feature = "gui")]
fn run_window(ev: &mut Eval, pane: &Value) -> Res<Value> {
    let faces = match pane {
        Value::Block(b) => b.borrow().clone(),
        _ => vec![pane.clone()],
    };
    let mut extent = (640i64, 480i64);
    for f in &faces {
        if let Value::Object(o) = f {
            let o = o.borrow();
            let (mut w, mut h) = (0i64, 0i64);
            if let Some(Value::Pair(x, y)) = o.get("offset") {
                w += x;
                h += y;
            }
            if let Some(Value::Pair(x, y)) = o.get("size") {
                w += x;
                h += y;
            }
            extent.0 = extent.0.max(w + 20);
            extent.1 = extent.1.max(h + 20);
        }
    }
    let win_size = egui::vec2(extent.0 as f32, extent.1 as f32);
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
    let app = ViewApp {
        ev: std::rc::Rc::new(std::cell::RefCell::new(Eval::new())),
        faces,
        event_funcs: ev.event_funcs.clone(),
        status: String::new(),
    };
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title(title)
            .with_inner_size(win_size),
        ..Default::default()
    };
    match eframe::run_native("Rebol64", options, Box::new(|_cc| Ok(Box::new(app)))) {
        Ok(_) => Ok(Value::Logic(true)),
        Err(e) => Err(Error::new(format!("view failed: {e}"))),
    }
}

#[cfg(feature = "gui")]
struct ViewApp {
    ev: Rc<RefCell<Eval>>,
    faces: Vec<Value>,
    event_funcs: Vec<Value>,
    status: String,
}

#[cfg(feature = "gui")]
impl ViewApp {
    fn dispatch_key(&mut self, key: char) {
        let mut ev = self.ev.borrow_mut();
        let mut eobj: HashMap<String, Value> = HashMap::new();
        eobj.insert("type".to_string(), Value::word("key"));
        eobj.insert("key".to_string(), Value::Char(key));
        let event = Value::Object(Rc::new(RefCell::new(eobj)));
        let funcs = self.event_funcs.clone();
        for f in funcs {
            if let Value::Function(fc) = &f {
                let args = vec![f.clone(), event.clone()];
                let _ = crate::eval::apply_pub(&mut ev, fc, args);
            }
        }
        let out = std::mem::take(&mut ev.out);
        if !out.is_empty() {
            print!("{out}");
            use std::io::Write;
            let _ = std::io::stdout().flush();
        }
    }

    fn run_action(&mut self, face: &Value, action: &Value, value: Option<Value>) {
        if let Value::Block(a) = action {
            let inner = a.borrow().clone();
            let mut ev = self.ev.borrow_mut();
            if let Some(v) = value {
                ev.set_word("value", v);
            }
            let _ = crate::eval::eval_series(&mut ev, &inner);
            let out = std::mem::take(&mut ev.out);
            if !out.is_empty() {
                self.status = out.trim_end().to_string();
                print!("{out}");
                use std::io::Write;
                let _ = std::io::stdout().flush();
            }
        }
        let _ = face;
    }
}

#[cfg(feature = "gui")]
impl eframe::App for ViewApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        for key in [
            egui::Key::A,
            egui::Key::B,
            egui::Key::C,
            egui::Key::Enter,
            egui::Key::Space,
        ] {
            if ui.input(|i| i.key_pressed(key)) {
                let c = match key {
                    egui::Key::Enter => '\n',
                    egui::Key::Space => ' ',
                    other => other.name().chars().next().unwrap_or('?').to_ascii_lowercase(),
                };
                self.dispatch_key(c);
            }
        }
        let faces = self.faces.clone();
        for face in &faces {
            let Value::Object(o) = face else { continue };
            let (style, text, color, size, offset, action, data, image) = {
                let o = o.borrow();
                (
                    o.get("style").map(|v| crate::format::form(v)).unwrap_or_default(),
                    o.get("text").map(|v| crate::format::form(v)).unwrap_or_default(),
                    o.get("color").and_then(color32),
                    o.get("size").cloned(),
                    o.get("offset").cloned(),
                    o.get("action").cloned(),
                    o.get("data").cloned(),
                    o.get("image").cloned(),
                )
            };
            let (ox, oy) = match &offset {
                Some(Value::Pair(x, y)) => (*x as f32, *y as f32),
                _ => (0.0, 0.0),
            };
            let default_size = match style.as_str() {
                "button" => (90.0, 26.0),
                "field" => (200.0, 26.0),
                "area" => (300.0, 120.0),
                "text-list" | "drop-list" => (150.0, 200.0),
                "image" => (24.0, 24.0),
                _ => ((text.len().max(4) as f32 * 8.0).min(500.0), 22.0),
            };
            let (sw, sh) = match &size {
                Some(Value::Pair(w, h)) => (*w as f32, *h as f32),
                _ => default_size,
            };
            let fallback = egui::Color32::from_gray(225);
            let rich = |t: &str| {
                let mut r = egui::RichText::new(t);
                r = r.color(color.unwrap_or(fallback));
                r
            };
            let origin = ui.next_widget_position() + egui::vec2(ox, oy);
            let rect = egui::Rect::from_min_size(origin, egui::vec2(sw, sh));
            match style.as_str() {
                "h1" => {
                    ui.put(rect, egui::Label::new(rich(&text).heading()).selectable(false));
                }
                "h2" => {
                    ui.put(rect, egui::Label::new(rich(&text).size(22.0).strong()).selectable(false));
                }
                "h3" | "h4" => {
                    ui.put(rect, egui::Label::new(rich(&text).size(17.0).strong()).selectable(false));
                }
                "bold" => {
                    ui.put(rect, egui::Label::new(rich(&text).strong()).selectable(false));
                }
                "underline" => {
                    ui.put(rect, egui::Label::new(rich(&text).underline()).selectable(false));
                }
                "button" => {
                    let label = if text.is_empty() { "button".to_string() } else { text.clone() };
                    let resp = ui.put(rect, egui::Button::new(rich(&label)));
                    if resp.clicked() {
                        if let Some(a) = action {
                            self.run_action(face, &a, None);
                        }
                    }
                }
                "field" => {
                    let mut t = text.clone();
                    ui.put(rect, egui::TextEdit::singleline(&mut t).desired_width(sw));
                }
                "area" => {
                    let mut t = text.clone();
                    ui.put(rect, egui::TextEdit::multiline(&mut t).desired_width(sw).desired_rows(((sh / 20.0) as usize).max(2)));
                }
                "text-list" | "drop-list" => {
                    if let Some(Value::Block(d)) = &data {
                        let items = d.borrow().clone();
                        let row_h = 20.0f32;
                        for (idx, item) in items.iter().enumerate() {
                            let r = egui::Rect::from_min_size(
                                origin + egui::vec2(0.0, idx as f32 * row_h),
                                egui::vec2(sw, row_h),
                            );
                            let resp = ui.put(r, egui::Label::new(rich(&crate::format::form(item))).selectable(true));
                            if resp.clicked() {
                                if let Some(a) = &action {
                                    let a = a.clone();
                                    self.run_action(face, &a, Some(item.clone()));
                                }
                            }
                        }
                    }
                }
                "image" => {
                    if let Some(Value::Image(img)) = &image {
                        let img = img.borrow();
                        let ci = egui::ColorImage::from_rgba_unmultiplied(
                            [img.width as usize, img.height as usize],
                            &img.rgba,
                        );
                        let tex = ui.ctx().load_texture(
                            format!("img-{}-{}", img.width, img.height),
                            ci,
                            Default::default(),
                        );
                        ui.put(
                            rect,
                            egui::Image::new(egui::load::SizedTexture::new(
                                tex.id(),
                                egui::vec2(img.width as f32, img.height as f32),
                            )),
                        );
                    }
                }
                _ => {
                    if !text.is_empty() {
                        ui.put(rect, egui::Label::new(rich(&text)).selectable(false));
                    }
                }
            }
        }
        ui.allocate_space(egui::vec2(0.0, 600.0));
        if !self.status.is_empty() {
            let status = self.status.clone();
            ui.with_layout(egui::Layout::bottom_up(egui::Align::LEFT), |ui| {
                ui.label(egui::RichText::new(format!("> {status}")).color(egui::Color32::from_rgb(255, 220, 120)));
            });
        }
    }
}
