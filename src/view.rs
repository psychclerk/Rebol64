use crate::error::{Error, Res};
use crate::eval::Eval;
use crate::value::Value;
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

pub fn make_face(style: &str, text: Option<String>, action: Option<Value>, size: Option<(i64, i64)>) -> Value {
    let mut obj: HashMap<String, Value> = HashMap::new();
    obj.insert("style".to_string(), Value::word(style));
    obj.insert(
        "text".to_string(),
        text.map(|t| Value::string(&t)).unwrap_or(Value::None),
    );
    obj.insert("action".to_string(), action.unwrap_or(Value::None));
    obj.insert(
        "size".to_string(),
        size.map(|(w, h)| Value::Pair(w, h)).unwrap_or(Value::None),
    );
    obj.insert("offset".to_string(), Value::Pair(0, 0));
    Value::Object(Rc::new(RefCell::new(obj)))
}

pub fn layout(ev: &mut Eval, spec: &[Value]) -> Res<Value> {
    let mut faces: Vec<Value> = Vec::new();
    let mut i = 0;
    while i < spec.len() {
        match &spec[i] {
            Value::Word(style) => {
                let style = style.to_string();
                let mut text = None;
                let mut action = None;
                let mut size = None;
                i += 1;
                while i < spec.len() {
                    match &spec[i] {
                        Value::String(t) => {
                            text = Some(t.borrow().clone());
                            i += 1;
                        }
                        Value::Block(b) => {
                            action = Some(Value::Block(b.clone()));
                            i += 1;
                        }
                        Value::Pair(w, h) => {
                            size = Some((*w, *h));
                            i += 1;
                        }
                        Value::SetWord(w) if w.as_ref() == "size" => {
                            if let Some(Value::Pair(w2, h2)) = spec.get(i + 1) {
                                size = Some((*w2, *h2));
                                i += 2;
                            } else {
                                i += 1;
                            }
                        }
                        Value::Word(w) if w.as_ref() == "react" => {
                            if let Some(Value::Block(b)) = spec.get(i + 1) {
                                action = Some(Value::Block(b.clone()));
                                i += 2;
                            } else {
                                i += 1;
                            }
                        }
                        _ => break,
                    }
                }
                faces.push(make_face(&style, text, action, size));
            }
            Value::Block(b) => {
                let inner = b.borrow().clone();
                if let Value::Block(pane) = layout(ev, &inner)? {
                    faces.push(Value::Block(pane));
                }
                i += 1;
            }
            _ => {
                i += 1;
            }
        }
    }
    Ok(Value::block(faces))
}

pub fn view(ev: &mut Eval, pane: &Value) -> Res<Value> {
    let _ = ev;
    #[cfg(feature = "gui")]
    {
        if std::env::var_os("DISPLAY").is_none() && std::env::var_os("WAYLAND_DISPLAY").is_none() {
            return Err(Error::new(
                "view: no display available (headless environment)".to_string(),
            ));
        }
        return run_window(pane);
    }
    #[cfg(not(feature = "gui"))]
    {
        let _ = pane;
        Err(Error::new(
            "view: GUI support not compiled in (build with --features gui)".to_string(),
        ))
    }
}

#[cfg(feature = "gui")]
fn run_window(pane: &Value) -> Res<Value> {
    let faces = match pane {
        Value::Block(b) => b.borrow().clone(),
        _ => vec![pane.clone()],
    };
    let app = ViewApp { faces };
    let options = eframe::NativeOptions::default();
    match eframe::run_native("Rebol64", options, Box::new(|_cc| Ok(Box::new(app)))) {
        Ok(_) => Ok(Value::Logic(true)),
        Err(e) => Err(Error::new(format!("view failed: {e}"))),
    }
}

#[cfg(feature = "gui")]
struct ViewApp {
    faces: Vec<Value>,
}

#[cfg(feature = "gui")]
impl eframe::App for ViewApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        ui.heading("Rebol64 View");
        for face in &self.faces {
            if let Value::Object(o) = face {
                let o = o.borrow();
                let style = o
                    .get("style")
                    .map(|v| crate::format::form(v))
                    .unwrap_or_default();
                let text = o
                    .get("text")
                    .map(|v| crate::format::form(v))
                    .unwrap_or_default();
                match style.as_str() {
                    "button" => {
                        let _ = ui.button(if text.is_empty() { "button" } else { &text });
                    }
                    "field" => {
                        let mut t = text.clone();
                        ui.text_edit_singleline(&mut t);
                    }
                    _ => {
                        ui.label(if text.is_empty() { &style } else { &text });
                    }
                }
            }
        }
    }
}
