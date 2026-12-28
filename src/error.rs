use crate::value::Value;

#[derive(Clone, Debug, PartialEq)]
pub enum ErrorKind {
    Normal,
    Throw(Value),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Error {
    pub kind: ErrorKind,
    pub message: String,
}

impl Error {
    pub fn new(message: impl Into<String>) -> Error {
        Error {
            kind: ErrorKind::Normal,
            message: message.into(),
        }
    }
    pub fn throw(value: Value) -> Error {
        let message = format!("** Throw: {}", crate::format::mold(&value));
        Error {
            kind: ErrorKind::Throw(value),
            message,
        }
    }
}

pub type Res<T> = Result<T, Error>;
