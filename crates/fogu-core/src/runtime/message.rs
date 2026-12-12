//! What crosses from one thread to another (FDE M2, `docs/architecture/fde-m2.md` §3.5):
//! a tree of owned nodes that are `Send`, built from a value by one walk on the sending
//! thread and turned into values by one walk on the receiving one. No number is
//! formatted or parsed and no buffer is encoded: what arrives is what was sent — NaN,
//! the infinities and `-0.0`, an int beyond 2^53, a tuple at any depth, a sized list of
//! its own kind, a `Duration`, an error and its cause.

use std::cell::RefCell;
use std::rc::Rc;

use super::array::TypedArray;
use super::value::{ErrorValue, Value};

/// A value that can cross to another thread.
#[derive(Debug, Clone)]
pub enum Message {
    Nil,
    Bool(bool),
    Int(i64),
    Float(f64),
    Str(Box<str>),
    Buffer(Vec<u8>),
    Duration(i64),
    Range(i64, i64),
    List(Vec<Message>),
    Array(TypedArray),
    /// Its keys and values, in the order the map gave them.
    Map(Vec<(Box<str>, Message)>),
    Tuple(Vec<Message>),
    Error { message: Box<str>, cause: Box<Message> },
    /// A `sync.Channel`: each thread that receives it gets its own handle.
    Chan(super::shared::InTransit),
}

/// What cannot cross, said once for every way a value crosses (`w.call`, a `sync.Channel`).
fn refused(v: &Value) -> String {
    format!(
        "a value of type '{}' cannot cross to another thread (numbers, text, bools, nil, buffers, lists, maps, tuples, errors and sync.Channel do)",
        v.type_name()
    )
}

impl Message {
    /// `v` as a message. A function, a struct instance, a channel of one thread, a native
    /// object or a module is an error naming its type; so is a value that contains itself.
    pub fn from_value(v: &Value) -> Result<Message, String> {
        Ok(match v {
            Value::Nil => Message::Nil,
            Value::Bool(b) => Message::Bool(*b),
            Value::Int(n) => Message::Int(*n),
            Value::Float(f) => Message::Float(*f),
            Value::Str(s) => Message::Str(Box::from(&**s)),
            Value::Buffer(b) => Message::Buffer(b.borrow().clone()),
            Value::Duration(d) => Message::Duration(*d),
            Value::Range(a, b) => Message::Range(*a, *b),
            Value::Array(a) => Message::Array(a.borrow().clone()),
            Value::Chan(c) if c.shared.is_some() => Message::Chan(super::shared::to_message(c.shared.as_ref().expect("shared"))),
            _ => Self::from_container(v)?,
        })
    }

    #[inline(never)]
    fn from_container(v: &Value) -> Result<Message, String> {
        if !super::sched::stack_ok() {
            return Err("the value contains itself or is nested too deeply".to_string());
        }
        Ok(match v {
            Value::List(l) => Message::List(l.borrow().iter().map(Message::from_value).collect::<Result<_, _>>()?),
            Value::Tuple(t) => Message::Tuple(t.iter().map(Message::from_value).collect::<Result<_, _>>()?),
            Value::Map(m) => {
                let m = m.borrow();
                let mut out = Vec::with_capacity(m.len());
                for (k, item) in m.iter() {
                    out.push((Box::from(&**k), Message::from_value(item)?));
                }
                Message::Map(out)
            }
            Value::Error(e) => Message::Error {
                message: Box::from(e.message.as_str()),
                cause: Box::new(Message::from_value(&e.cause)?),
            },
            other => return Err(refused(other)),
        })
    }

    /// The value this message stands for, on the thread that calls it.
    pub fn into_value(self) -> Value {
        match self {
            Message::Nil => Value::Nil,
            Message::Bool(b) => Value::Bool(b),
            Message::Int(n) => Value::Int(n),
            Message::Float(f) => Value::Float(f),
            Message::Str(s) => Value::str(&*s),
            Message::Buffer(b) => Value::buffer(b),
            Message::Duration(d) => Value::Duration(d),
            Message::Range(a, b) => Value::Range(a, b),
            Message::Array(a) => Value::Array(Rc::new(RefCell::new(a))),
            Message::List(items) => Value::List(Rc::new(RefCell::new(items.into_iter().map(Message::into_value).collect()))),
            Message::Tuple(items) => Value::tuple(items.into_iter().map(Message::into_value).collect()),
            Message::Map(items) => {
                let mut m = ahash::AHashMap::with_capacity(items.len());
                for (k, item) in items {
                    m.insert(super::fstr::Str::from(&*k), item.into_value());
                }
                Value::Map(Rc::new(RefCell::new(m)))
            }
            Message::Error { message, cause } => Value::Error(Rc::new(ErrorValue {
                message: message.into_string(),
                cause: cause.into_value(),
                trace: Vec::new(),
            })),
            Message::Chan(t) => t.into_value(),
        }
    }
}
