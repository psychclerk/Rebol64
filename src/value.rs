use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

#[derive(Clone, Debug, PartialEq)]
pub struct Date {
    pub year: i32,
    pub month: u32,
    pub day: u32,
    pub time: Option<f64>,
    pub tz: Option<i32>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum PathElem {
    Word(Rc<str>),
    Integer(i64),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ArgMode {
    Eval,
    Lit,
    Get,
    Flag,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ArgSpec {
    pub name: Rc<str>,
    pub refinement: Option<Rc<str>>,
    pub mode: ArgMode,
}

impl ArgSpec {
    pub fn eval(name: &str) -> ArgSpec {
        ArgSpec {
            name: Rc::from(name),
            refinement: None,
            mode: ArgMode::Eval,
        }
    }
    pub fn lit(name: &str) -> ArgSpec {
        ArgSpec {
            name: Rc::from(name),
            refinement: None,
            mode: ArgMode::Lit,
        }
    }
    pub fn get(name: &str) -> ArgSpec {
        ArgSpec {
            name: Rc::from(name),
            refinement: None,
            mode: ArgMode::Get,
        }
    }
    pub fn refined(name: &str, refinement: &str, mode: ArgMode) -> ArgSpec {
        ArgSpec {
            name: Rc::from(name),
            refinement: Some(Rc::from(refinement)),
            mode,
        }
    }
}

pub struct Func {
    pub name: Option<Rc<str>>,
    pub spec: Vec<ArgSpec>,
    pub locals: Vec<Rc<str>>,
    pub refinements: Vec<Rc<str>>,
    pub body: Rc<RefCell<Vec<Value>>>,
}

impl std::fmt::Debug for Func {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Func({:?})", self.name)
    }
}

impl PartialEq for Func {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.body, &other.body)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct ErrorV {
    pub code: Rc<str>,
    pub message: String,
}

pub struct Native {
    pub name: &'static str,
    pub prec: Option<u8>,
    pub right_assoc: bool,
    pub special: bool,
    pub spec: Vec<ArgSpec>,
    pub f: fn(&mut crate::eval::Eval, Vec<Value>) -> crate::error::Res<Value>,
}

impl std::fmt::Debug for Native {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Native({})", self.name)
    }
}

impl PartialEq for Native {
    fn eq(&self, other: &Self) -> bool {
        self.name == other.name
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct ImageData {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    None,
    Unset,
    Logic(bool),
    Integer(i64),
    Decimal(f64),
    Percent(f64),
    Money(f64),
    Char(char),
    String(Rc<RefCell<String>>),
    Word(Rc<str>),
    LitWord(Rc<str>),
    SetWord(Rc<str>),
    GetWord(Rc<str>),
    Refinement(Rc<str>),
    Path(Rc<Vec<PathElem>>),
    SetPath(Rc<Vec<PathElem>>),
    Block(Rc<RefCell<Vec<Value>>>),
    Paren(Rc<RefCell<Vec<Value>>>),
    Issue(Rc<str>),
    Pair(i64, i64),
    Time(f64),
    Date(Box<Date>),
    Email(Rc<str>),
    Url(Rc<str>),
    File(Rc<str>),
    Tag(Rc<str>),
    Binary(Rc<RefCell<Vec<u8>>>),
    Tuple(Rc<Vec<i64>>),
    Function(Rc<Func>),
    Native(Rc<Native>),
    Object(Rc<RefCell<HashMap<String, Value>>>),
    Error(Rc<ErrorV>),
    Charset(Rc<Vec<(char, char)>>),
    Image(Rc<RefCell<ImageData>>),
}

impl Value {
    pub fn word(s: &str) -> Value {
        Value::Word(Rc::from(s))
    }
    pub fn string(s: &str) -> Value {
        Value::String(Rc::new(RefCell::new(s.to_string())))
    }
    pub fn block(v: Vec<Value>) -> Value {
        Value::Block(Rc::new(RefCell::new(v)))
    }
    pub fn str_val(&self) -> Option<String> {
        match self {
            Value::String(s) => Some(s.borrow().clone()),
            _ => None,
        }
    }
}
