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
    String(Rc<str>),
    Word(Rc<str>),
    LitWord(Rc<str>),
    SetWord(Rc<str>),
    GetWord(Rc<str>),
    Refinement(Rc<str>),
    Path(Rc<Vec<PathElem>>),
    Block(Rc<Vec<Value>>),
    Paren(Rc<Vec<Value>>),
    Issue(Rc<str>),
    Pair(i64, i64),
    Time(f64),
    Date(Box<Date>),
    Email(Rc<str>),
    Url(Rc<str>),
    File(Rc<str>),
    Tag(Rc<str>),
    Binary(Rc<Vec<u8>>),
}

impl Value {
    pub fn word(s: &str) -> Value {
        Value::Word(Rc::from(s))
    }
    pub fn string(s: &str) -> Value {
        Value::String(Rc::from(s))
    }
    pub fn block(v: Vec<Value>) -> Value {
        Value::Block(Rc::new(v))
    }
}
