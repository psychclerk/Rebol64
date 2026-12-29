//! Tauri-based GUI backend (compiled only with `--features gui`).
//!
//! The VID face tree is serialized to JSON and rendered by the embedded
//! WebView (`assets/index.html`). Clicks and key presses come back as Tauri
//! events (`rebol-action`, `rebol-key`) and are dispatched into the evaluator:
//! action blocks run with `value` bound to the clicked list item, and key
//! events go to `insert-event-func` handlers as `{type: 'key, key: ...}`.
//!
//! Safety note: `view` runs on the main thread and so does the Tauri event
//! loop, so the thread-local evaluator pointer below is only ever touched
//! from one thread at a time.

use crate::error::{Error, Res};
use crate::eval::Eval;
use crate::value::Value;
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;
use tauri::{Emitter, Listener};

thread_local! {
    static EV_PTR: Cell<*mut Eval> = const { Cell::new(std::ptr::null_mut()) };
    static FACES: RefCell<Vec<Value>> = const { RefCell::new(Vec::new()) };
    static APP: RefCell<Option<tauri::AppHandle>> = const { RefCell::new(None) };
}

fn with_ev<R>(f: impl FnOnce(&mut Eval) -> R) -> Option<R> {
    EV_PTR.with(|p| {
        let ptr = p.get();
        if ptr.is_null() {
            None
        } else {
            // SAFETY: set only in run_app on the main thread; Tauri callbacks
            // also run on the main thread, so no aliasing across threads.
            Some(f(unsafe { &mut *ptr }))
        }
    })
}

fn b64(data: &[u8]) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::new();
    for chunk in data.chunks(3) {
        let b = [chunk[0], *chunk.get(1).unwrap_or(&0), *chunk.get(2).unwrap_or(&0)];
        let n = ((b[0] as u32) << 16) | ((b[1] as u32) << 8) | b[2] as u32;
        out.push(T[(n >> 18) as usize & 63] as char);
        out.push(T[(n >> 12) as usize & 63] as char);
        out.push(if chunk.len() > 1 { T[(n >> 6) as usize & 63] as char } else { '=' });
        out.push(if chunk.len() > 2 { T[n as usize & 63] as char } else { '=' });
    }
    out
}

/// Uncompressed 24-bit BMP (browsers accept `data:image/bmp`).
fn rgba_to_bmp(w: u32, h: u32, rgba: &[u8]) -> Vec<u8> {
    let row = (w * 3 + 3) & !3;
    let img_size = row * h;
    let size = 54 + img_size;
    let mut out = Vec::with_capacity(size as usize);
    out.extend_from_slice(b"BM");
    out.extend_from_slice(&size.to_le_bytes());
    out.extend_from_slice(&[0; 4]);
    out.extend_from_slice(&54u32.to_le_bytes());
    out.extend_from_slice(&40u32.to_le_bytes());
    out.extend_from_slice(&(w as i32).to_le_bytes());
    out.extend_from_slice(&(h as i32).to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&24u16.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&img_size.to_le_bytes());
    out.extend_from_slice(&2835u32.to_le_bytes());
    out.extend_from_slice(&2835u32.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    for y in (0..h).rev() {
        let mut line = vec![0u8; row as usize];
        for x in 0..w {
            let i = ((y * w + x) * 4) as usize;
            line[(x * 3) as usize] = rgba[i + 2];
            line[(x * 3) as usize + 1] = rgba[i + 1];
            line[(x * 3) as usize + 2] = rgba[i];
        }
        out.extend_from_slice(&line);
    }
    out
}

fn face_json(face: &Value) -> serde_json::Value {
    let Value::Object(o) = face else {
        return serde_json::json!({"style": "text", "text": crate::format::form(face)});
    };
    let o = o.borrow();
    let get_str = |k: &str| o.get(k).map(|v| crate::format::form(v)).unwrap_or_default();
    let pair = |k: &str| -> (i64, i64) {
        match o.get(k) {
            Some(Value::Pair(x, y)) => (*x, *y),
            _ => (0, 0),
        }
    };
    let (x, y) = pair("offset");
    let (w, h) = pair("size");
    let color = match o.get("color") {
        Some(Value::Tuple(t)) => serde_json::json!(t.iter().collect::<Vec<_>>()),
        Some(other) => serde_json::json!(crate::format::form(other)),
        None => serde_json::Value::Null,
    };
    let data = match o.get("data") {
        Some(Value::Block(b)) => {
            serde_json::json!(b.borrow().iter().map(crate::format::form).collect::<Vec<_>>())
        }
        _ => serde_json::Value::Null,
    };
    let image = match o.get("image") {
        Some(Value::Image(im)) => {
            let im = im.borrow();
            serde_json::json!(b64(&rgba_to_bmp(im.width, im.height, &im.rgba)))
        }
        _ => serde_json::Value::Null,
    };
    serde_json::json!({
        "style": get_str("style"),
        "text": get_str("text"),
        "color": color,
        "x": x, "y": y, "w": w, "h": h,
        "data": data,
        "image": image,
        "has_action": matches!(o.get("action"), Some(Value::Block(_))),
    })
}

pub fn pane_json(pane: &Value) -> serde_json::Value {
    match pane {
        Value::Block(b) => serde_json::json!(b.borrow().iter().map(face_json).collect::<Vec<_>>()),
        other => serde_json::json!([face_json(other)]),
    }
}

fn emit_status(out: String) {
    if !out.is_empty() {
        APP.with(|h| {
            if let Some(app) = h.borrow().as_ref() {
                let _ = app.emit("rebol-status", out.trim_end().to_string());
            }
        });
    }
}

fn dispatch_action(face_idx: usize, value_idx: Option<usize>) {
    with_ev(|ev| {
        let faces = FACES.with(|f| f.borrow().clone());
        let Some(face) = faces.get(face_idx).cloned() else { return };
        let action = match &face {
            Value::Object(o) => o.borrow().get("action").cloned(),
            _ => None,
        };
        let Some(Value::Block(a)) = action else { return };
        if let Some(i) = value_idx {
            if let Value::Object(o) = &face {
                if let Some(Value::Block(d)) = o.borrow().get("data") {
                    if let Some(item) = d.borrow().get(i) {
                        ev.set_word("value", item.clone());
                    }
                }
            }
        }
        let inner = a.borrow().clone();
        let _ = crate::eval::eval_series(ev, &inner);
        emit_status(std::mem::take(&mut ev.out));
    });
}

fn dispatch_key(key: String) {
    with_ev(|ev| {
        let mut eobj: HashMap<String, Value> = HashMap::new();
        eobj.insert("type".to_string(), Value::word("key"));
        eobj.insert(
            "key".to_string(),
            if key.chars().count() == 1 {
                Value::Char(key.chars().next().unwrap())
            } else {
                Value::word(&key)
            },
        );
        let event = Value::Object(Rc::new(RefCell::new(eobj)));
        let funcs = ev.event_funcs.clone();
        for f in funcs {
            if let Value::Function(fc) = &f {
                let _ = crate::eval::apply_pub(ev, fc, vec![f.clone(), event.clone()]);
            }
        }
        emit_status(std::mem::take(&mut ev.out));
    });
}

pub fn run_app(ev: &mut Eval, pane: &Value, title: String) -> Res<Value> {
    let faces_json = pane_json(pane).to_string();
    let faces_store: Vec<Value> = match pane {
        Value::Block(b) => b.borrow().clone(),
        other => vec![other.clone()],
    };
    FACES.with(|f| *f.borrow_mut() = faces_store);
    EV_PTR.with(|p| p.set(ev as *mut Eval));

    let result = tauri::Builder::default()
        .setup(move |app| {
            APP.with(|h| *h.borrow_mut() = Some(app.handle().clone()));
            let win = tauri::WebviewWindowBuilder::new(
                app,
                "main",
                tauri::WebviewUrl::App("index.html".into()),
            )
            .title(title)
            .inner_size(720.0, 520.0)
            .build()?;
            win.listen("rebol-action", |ev| {
                if let Ok(v) = serde_json::from_str::<serde_json::Value>(ev.payload()) {
                    let face = v["face"].as_u64().unwrap_or(0) as usize;
                    let value = v["value"].as_u64().map(|x| x as usize);
                    dispatch_action(face, value);
                }
            });
            win.listen("rebol-key", |ev| {
                if let Ok(v) = serde_json::from_str::<serde_json::Value>(ev.payload()) {
                    if let Some(k) = v["key"].as_str() {
                        dispatch_key(k.to_string());
                    }
                }
            });
            let _ = win.emit("rebol-faces", faces_json.clone());
            Ok(())
        })
        .build(tauri::generate_context!());
    match result {
        Ok(app) => {
            app.run(|_app, _event| {});
            EV_PTR.with(|p| p.set(std::ptr::null_mut()));
            Ok(Value::Logic(true))
        }
        Err(e) => Err(Error::new(format!("view failed: {e}"))),
    }
}
