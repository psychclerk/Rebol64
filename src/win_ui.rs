//! Win32 GUI backend via the `winsafe` crate (Windows only, `--features gui`).
//!
//! The VID face tree becomes a native window with child controls: STATIC for
//! text/labels, BUTTON for buttons/checkboxes, EDIT for fields/areas, LISTBOX
//! for text-list/drop-list, and owner-drawn STATICs for images and boxes.
//! `WM_COMMAND` clicks dispatch the face's `action` block into the evaluator
//! (with `value` bound to the selected list item), and `WM_KEYDOWN` goes to
//! `insert-event-func` handlers as a `{type: 'key key: ...}` event object.
//!
//! Safety note: `view` runs on the main thread and so does the Win32 message
//! loop below, so the thread-local evaluator pointer is only ever touched
//! from one thread at a time.

use crate::error::{Error, Res};
use crate::eval::Eval;
use crate::value::Value;
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;
use winsafe::co;
use winsafe::msg::WndMsg;
use winsafe::prelude::*;
use winsafe::{AtomStr, IdMenu, WString, COLORREF, HBRUSH, HDC, HFONT, HINSTANCE, HWND, MSG, RECT, WNDCLASSEX};

thread_local! {
    static EV_PTR: Cell<*mut Eval> = const { Cell::new(std::ptr::null_mut()) };
    static FACES: RefCell<Vec<Value>> = const { RefCell::new(Vec::new()) };
    static CTRLS: RefCell<HashMap<isize, usize>> = RefCell::new(HashMap::new());
    static ID2HWND: RefCell<HashMap<isize, HWND>> = RefCell::new(HashMap::new());
    static CLASS_ATOM: Cell<u16> = const { Cell::new(0) };
}

const CLASS_NAME: &str = "Rebol64Window";
const DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2: isize = -4;

#[link(name = "user32")]
extern "system" {
    fn SetProcessDpiAwarenessContext(ctx: isize) -> i32;
}

fn make_dpi_aware() {
    // Prefer per-monitor v2; fall back to system DPI aware.
    if unsafe { SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) } == 0 {
        let _ = winsafe::SetProcessDPIAware();
    }
}
const LB_ADDSTRING: u16 = 0x0180;
const LB_GETCURSEL: u16 = 0x0188;
const WM_SETFONT: u16 = 0x0030;
const BN_CLICKED: usize = 0;
const LBN_SELCHANGE: usize = 1;

fn with_ev<R>(f: impl FnOnce(&mut Eval) -> R) -> Option<R> {
    EV_PTR.with(|p| {
        let ptr = p.get();
        if ptr.is_null() {
            None
        } else {
            // SAFETY: set only in run_app on the main thread; the message loop
            // and window procedure also run on the main thread.
            Some(f(unsafe { &mut *ptr }))
        }
    })
}

fn rgb(r: u8, g: u8, b: u8) -> COLORREF {
    COLORREF::new(r, g, b)
}

fn face_facet(face: &Value, key: &str) -> Option<Value> {
    match face {
        Value::Object(o) => o.borrow().get(key).cloned(),
        _ => None,
    }
}

fn facet_str(face: &Value, key: &str) -> String {
    match face_facet(face, key) {
        Some(Value::None) | None => String::new(),
        Some(v) => crate::format::form(&v),
    }
}

fn face_ctrl_id(face: &Value) -> Option<isize> {
    FACES.with(|f| {
        f.borrow()
            .iter()
            .position(|x| matches!((x, face), (Value::Object(a), Value::Object(b)) if Rc::ptr_eq(a, b)))
            .map(|i| (100 + i) as isize)
    })
}

fn ctrl_hwnd(id: isize) -> Option<HWND> {
    ID2HWND.with(|m| m.borrow().get(&id).map(|h| unsafe { h.raw_copy() }))
}

pub fn on_face_text(face: &Value, val: &Value) {
    if let Some(id) = face_ctrl_id(face) {
        if let Some(hwnd) = ctrl_hwnd(id) {
            let s = crate::format::form(val);
            let ws = WString::from_str(&s);
            let _ = unsafe {
                hwnd.SendMessage(WndMsg::new(co::WM::from_raw(0x000C), 0, ws.as_ptr() as isize))
            };
        }
    }
}

pub fn on_face_visible(face: &Value, visible: bool) {
    if let Some(id) = face_ctrl_id(face) {
        if let Some(hwnd) = ctrl_hwnd(id) {
            hwnd.ShowWindow(if visible { co::SW::SHOW } else { co::SW::HIDE });
        }
    }
}

fn facet_pair(face: &Value, key: &str, def: (i64, i64)) -> (i64, i64) {
    match face_facet(face, key) {
        Some(Value::Pair(x, y)) => (x, y),
        _ => def,
    }
}

fn facet_rgb(face: &Value) -> Option<(u8, u8, u8)> {
    match face_facet(face, "color") {
        Some(Value::Tuple(t)) if t.len() >= 3 => Some((t[0] as u8, t[1] as u8, t[2] as u8)),
        _ => None,
    }
}

fn dispatch_action(ctrl_id: isize, value_idx: Option<usize>) {
    with_ev(|ev| {
        let face_idx = CTRLS.with(|c| c.borrow().get(&ctrl_id).copied());
        let Some(face_idx) = face_idx else { return };
        let faces = FACES.with(|f| f.borrow().clone());
        let Some(face) = faces.get(face_idx).cloned() else { return };
        let Some(Value::Block(a)) = face_facet(&face, "action") else {
            return;
        };
        if let Some(i) = value_idx {
            if let Some(Value::Block(d)) = face_facet(&face, "data") {
                if let Some(item) = d.borrow().get(i) {
                    ev.set_word("value", item.clone());
                }
            }
        }
        let inner = a.borrow().clone();
        let _ = crate::eval::eval_series(ev, &inner);
        let out = std::mem::take(&mut ev.out);
        if !out.is_empty() {
            print!("{out}");
            use std::io::Write;
            let _ = std::io::stdout().flush();
        }
    });
}

fn dispatch_key(vk: usize) {
    let name: Option<Value> = match vk {
        0x0D => Some(Value::word("enter")),
        0x1B => Some(Value::word("escape")),
        0x08 => Some(Value::word("backspace")),
        0x2E => Some(Value::word("delete")),
        0x25 => Some(Value::word("left")),
        0x26 => Some(Value::word("up")),
        0x27 => Some(Value::word("right")),
        0x28 => Some(Value::word("down")),
        0x24 => Some(Value::word("home")),
        0x23 => Some(Value::word("end")),
        0x21 => Some(Value::word("page-up")),
        0x22 => Some(Value::word("page-down")),
        0x09 => Some(Value::word("tab")),
        0x20 => Some(Value::Char(' ')),
        c if (0x30..=0x5A).contains(&c) => {
            Some(Value::Char(char::from_u32(c as u32).unwrap_or('?')))
        }
        _ => None,
    };
    let Some(key) = name else { return };
    with_ev(|ev| {
        let mut eobj: HashMap<String, Value> = HashMap::new();
        eobj.insert("type".to_string(), Value::word("key"));
        eobj.insert("key".to_string(), key);
        let event = Value::Object(Rc::new(RefCell::new(eobj)));
        let funcs = ev.event_funcs.clone();
        for f in funcs {
            if let Value::Function(fc) = &f {
                let _ = crate::eval::apply_pub(ev, fc, vec![f.clone(), event.clone()]);
            }
        }
        let out = std::mem::take(&mut ev.out);
        if !out.is_empty() {
            print!("{out}");
            use std::io::Write;
            let _ = std::io::stdout().flush();
        }
    });
}

#[repr(C)]
struct DrawItemStruct {
    ctl_type: u32,
    ctl_id: u32,
    item_id: u32,
    item_action: u32,
    item_state: u32,
    hwnd_item: isize,
    hdc: isize,
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
    item_data: usize,
}

extern "system" fn wnd_proc(hwnd: HWND, msg: co::WM, wparam: usize, lparam: isize) -> isize {
    match msg {
        co::WM::COMMAND => {
            let code = (wparam >> 16) & 0xFFFF;
            let id = (wparam & 0xFFFF) as isize;
            if code == BN_CLICKED {
                dispatch_action(id, None);
            } else if code == LBN_SELCHANGE {
                let sel = unsafe {
                    HWND::from_ptr(lparam as _)
                        .SendMessage(WndMsg::new(co::WM::from_raw(LB_GETCURSEL as u32), 0, 0))
                };
                if sel >= 0 {
                    dispatch_action(id, Some(sel as usize));
                }
            }
            0
        }
        co::WM::CTLCOLORSTATIC | co::WM::CTLCOLOREDIT => {
            let ctrl = unsafe { HWND::from_ptr(lparam as _) };
            let hdc = unsafe { HDC::from_ptr(wparam as _) };
            let face_idx = CTRLS.with(|c| c.borrow().get(&(ctrl.ptr() as isize)).copied());
            if let Some(idx) = face_idx {
                let faces = FACES.with(|f| f.borrow().clone());
                if let Some(face) = faces.get(idx) {
                    if let Some((r, g, b)) = facet_rgb(face) {
                        let _ = hdc.SetTextColor(rgb(r, g, b));
                    }
                }
            }
            let _ = hdc.SetBkMode(co::BKMODE::TRANSPARENT);
            match HBRUSH::GetSysColorBrush(co::COLOR::BTNFACE) {
                Ok(br) => br.ptr() as isize,
                Err(_) => 0,
            }
        }
        co::WM::DRAWITEM => {
            let dis = unsafe { &*(lparam as *const DrawItemStruct) };
            let hdc = unsafe { HDC::from_ptr(dis.hdc as _) };
            let face_idx = CTRLS.with(|c| c.borrow().get(&(dis.ctl_id as isize)).copied());
            let color = face_idx
                .and_then(|idx| {
                    FACES.with(|f| f.borrow().get(idx).cloned())
                })
                .and_then(|face| {
                    facet_rgb(&face).or_else(|| {
                        match face_facet(&face, "image") {
                            Some(Value::Image(im)) => {
                                let im = im.borrow();
                                if im.rgba.len() >= 4 {
                                    Some((im.rgba[0], im.rgba[1], im.rgba[2]))
                                } else {
                                    None
                                }
                            }
                            _ => None,
                        }
                    })
                })
                .unwrap_or((200, 200, 200));
            if let Ok(br) = HBRUSH::CreateSolidBrush(rgb(color.0, color.1, color.2)) {
                let rc = RECT {
                    left: dis.left,
                    top: dis.top,
                    right: dis.right,
                    bottom: dis.bottom,
                };
                let _ = hdc.FillRect(rc, &br);
            }
            0
        }
        co::WM::KEYDOWN => {
            dispatch_key(wparam);
            0
        }
        co::WM::DPICHANGED => {
            let rc = unsafe { *(lparam as *const RECT) };
            let _ = hwnd.SetWindowPos(
                winsafe::HwndPlace::Place(co::HWND_PLACE::TOP),
                winsafe::POINT::new(rc.left, rc.top),
                winsafe::SIZE::new(rc.right - rc.left, rc.bottom - rc.top),
                co::SWP::NOZORDER | co::SWP::NOACTIVATE,
            );
            0
        }
        co::WM::CLOSE => {
            let _ = hwnd.DestroyWindow();
            0
        }
        co::WM::DESTROY => {
            winsafe::PostQuitMessage(0);
            0
        }
        _ => hwnd.DefWindowProc(WndMsg::new(msg, wparam, lparam)),
    }
}

fn register_class(hinst: &HINSTANCE) -> Res<winsafe::ATOM> {
    let cached = CLASS_ATOM.with(|a| a.get());
    if cached != 0 {
        return Ok(unsafe { winsafe::ATOM::from_raw(cached) });
    }
    let mut class_buf = WString::from_str(CLASS_NAME);
    let mut wcx = WNDCLASSEX::default();
    wcx.style = co::CS::HREDRAW | co::CS::VREDRAW;
    wcx.lpfnWndProc = Some(wnd_proc);
    wcx.hInstance = unsafe { hinst.raw_copy() };
    let cursor = HINSTANCE::NULL
        .LoadCursor(winsafe::IdIdcStr::Idc(co::IDC::ARROW))
        .map_err(|e| Error::new(format!("LoadCursor failed: {e}")))?;
    wcx.hCursor = unsafe { cursor.raw_copy() };
    std::mem::forget(cursor);
    wcx.hbrBackground = HBRUSH::GetSysColorBrush(co::COLOR::BTNFACE)
        .map_err(|e| Error::new(format!("GetSysColorBrush failed: {e}")))?;
    wcx.set_lpszClassName(Some(&mut class_buf));
    let atom = unsafe { winsafe::RegisterClassEx(&wcx) }
        .map_err(|e| Error::new(format!("RegisterClassEx failed: {e}")))?;
    CLASS_ATOM.with(|a| a.set(u16::from(atom)));
    Ok(atom)
}

fn font_for(style: &str) -> Option<HFONT> {
    let (h, bold) = match style {
        "h1" => (30, true),
        "h2" => (26, true),
        "h3" => (22, true),
        "h4" => (19, true),
        "bold" => (16, true),
        _ => (16, false),
    };
    let weight = if bold { co::FW::BOLD } else { co::FW::NORMAL };
    let font = HFONT::CreateFont(
        winsafe::SIZE::new(0, -h),
        0,
        0,
        weight,
        false,
        false,
        false,
        co::CHARSET::DEFAULT,
        co::OUT_PRECIS::DEFAULT,
        co::CLIP::DEFAULT_PRECIS,
        co::QUALITY::DEFAULT,
        co::PITCH::DEFAULT,
        "Segoe UI",
    )
    .ok()?;
    let raw = unsafe { font.raw_copy() };
    std::mem::forget(font);
    Some(raw)
}

fn make_control(
    hinst: &HINSTANCE,
    parent: &HWND,
    id: u16,
    face: &Value,
) -> Res<HWND> {
    let style = facet_str(face, "style").to_lowercase();
    let text = facet_str(face, "text");
    let (x, y) = facet_pair(face, "offset", (0, 0));
    let (w, h) = facet_pair(face, "size", (80, 24));
    let pos = winsafe::POINT::new(x as i32, y as i32);
    let size = winsafe::SIZE::new(w.max(10) as i32, h.max(10) as i32);
    let base = co::WS::CHILD | co::WS::VISIBLE;
    let (class, cstyle): (&str, co::WS) = match style.as_str() {
        "button" => ("BUTTON", base | co::WS::TABSTOP | co::BS::PUSHBUTTON.into()),
        "check" => ("BUTTON", base | co::WS::TABSTOP | co::BS::CHECKBOX.into()),
        "radio" => ("BUTTON", base | co::WS::TABSTOP | co::BS::RADIOBUTTON.into()),
        "field" => ("EDIT", base | co::WS::TABSTOP | co::WS::BORDER | co::ES::AUTOHSCROLL.into()),
        "area" => (
            "EDIT",
            base | co::WS::TABSTOP | co::WS::BORDER | co::WS::VSCROLL
                | co::ES::MULTILINE.into() | co::ES::AUTOVSCROLL.into(),
        ),
        "text-list" | "drop-list" => (
            "LISTBOX",
            base | co::WS::TABSTOP | co::WS::BORDER | co::WS::VSCROLL | co::LBS::NOTIFY.into(),
        ),
        "image" | "box" | "panel" => ("STATIC", base | co::SS::OWNERDRAW.into()),
        _ => ("STATIC", base | co::SS::LEFT.into()),
    };
    let ctrl = unsafe {
        HWND::CreateWindowEx(
            co::WS_EX::default(),
            AtomStr::from_str(class),
            if text.is_empty() { None } else { Some(&text) },
            cstyle,
            pos,
            size,
            Some(parent),
            IdMenu::Id(id),
            hinst,
            None,
        )
    }
    .map_err(|e| Error::new(format!("CreateWindowEx({class}) failed: {e}")))?;
    if style == "text-list" || style == "drop-list" {
        if let Some(Value::Block(d)) = face_facet(face, "data") {
            for item in d.borrow().iter() {
                let s = crate::format::form(item);
                let ws = WString::from_str(&s);
                let _ = ctrl.SendMessage(WndMsg::new(
                    unsafe { co::WM::from_raw(LB_ADDSTRING as u32) },
                    0,
                    ws.as_ptr() as isize,
                ));
            }
        }
    }
    if let Some(font) = font_for(&style) {
        let _ = ctrl.SendMessage(WndMsg::new(
            unsafe { co::WM::from_raw(WM_SETFONT as u32) },
            font.ptr() as usize,
            1,
        ));
    }
    Ok(ctrl)
}

pub fn run_app(ev: &mut Eval, pane: &Value, title: String) -> Res<Value> {
    let faces: Vec<Value> = match pane {
        Value::Block(b) => b.borrow().clone(),
        other => vec![other.clone()],
    };
    FACES.with(|f| *f.borrow_mut() = faces.clone());
    EV_PTR.with(|p| p.set(ev as *mut Eval));

    let result = run_app_inner(&faces, &title);

    EV_PTR.with(|p| p.set(std::ptr::null_mut()));
    CTRLS.with(|c| c.borrow_mut().clear());
    ID2HWND.with(|m| m.borrow_mut().clear());
    result
}

fn run_app_inner(faces: &[Value], title: &str) -> Res<Value> {
    make_dpi_aware();
    let hinst = HINSTANCE::GetModuleHandle(None)
        .map_err(|e| Error::new(format!("GetModuleHandle failed: {e}")))?;
    let atom = register_class(&hinst)?;

    let (mut cw, mut ch) = match crate::view::take_pane_size() {
        Some((w, h)) => (w as i32, h as i32),
        None => (320, 200),
    };
    for f in faces {
        let (x, y) = facet_pair(f, "offset", (0, 0));
        let (w, h) = facet_pair(f, "size", (80, 24));
        cw = cw.max((x + w + 16) as i32);
        ch = ch.max((y + h + 16) as i32);
    }
    cw = cw.min(1600);
    ch = ch.min(1200);

    let mut rc = RECT {
        left: 0,
        top: 0,
        right: cw,
        bottom: ch,
    };
    let _ = winsafe::AdjustWindowRectEx(&mut rc, co::WS::OVERLAPPEDWINDOW, false, co::WS_EX::default());
    let ww = rc.right - rc.left;
    let wh = rc.bottom - rc.top;
    let sx = winsafe::GetSystemMetrics(co::SM::CXSCREEN);
    let sy = winsafe::GetSystemMetrics(co::SM::CYSCREEN);
    let pos = winsafe::POINT::new((sx - ww) / 2, (sy - wh) / 2);

    let main = unsafe {
        HWND::CreateWindowEx(
            co::WS_EX::default(),
            AtomStr::Atom(atom),
            Some(title),
            co::WS::OVERLAPPEDWINDOW,
            pos,
            winsafe::SIZE::new(ww, wh),
            None,
            IdMenu::None,
            &hinst,
            None,
        )
    }
    .map_err(|e| Error::new(format!("CreateWindowEx(main) failed: {e}")))?;

    for (i, face) in faces.iter().enumerate() {
        if matches!(face_facet(face, "visible"), Some(Value::Logic(false))) {
            continue;
        }
        let id = (100 + i) as u16;
        let ctrl = make_control(&hinst, &main, id, face)?;
        CTRLS.with(|c| {
            c.borrow_mut().insert(ctrl.ptr() as isize, i);
            c.borrow_mut().insert(id as isize, i);
        });
        ID2HWND.with(|m| {
            m.borrow_mut().insert(id as isize, ctrl);
        });
    }

    main.ShowWindow(co::SW::SHOW);
    let _ = main.UpdateWindow();

    let mut msg = MSG::default();
    loop {
        match winsafe::GetMessage(&mut msg, None, 0, 0) {
            Ok(true) => {
                winsafe::TranslateMessage(&msg);
                unsafe {
                    winsafe::DispatchMessage(&msg);
                }
            }
            Ok(false) => break,
            Err(_) => break,
        }
    }
    Ok(Value::Logic(true))
}
