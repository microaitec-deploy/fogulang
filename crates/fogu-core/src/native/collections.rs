//! Built-in methods of list / map / str and equivalent global functions
//! (`xs.push(1)` and `push(xs, 1)`), plus `error` and `panic`.

use std::cell::RefCell;
use std::cmp::Ordering;
use ahash::AHashMap as HashMap;
use std::rc::Rc;

use crate::runtime::Interpreter;
use crate::runtime::value::{wr, ErrorValue, Str, Value};

use crate::native::context::NativeContext;

fn list(v: Vec<Value>) -> Value {
    Value::List(Rc::new(RefCell::new(v)))
}

fn idx(v: &Value, len: usize, what: &str) -> Result<usize, String> {
    match v {
        Value::Int(given) => {
            let i = if *given < 0 { *given + len as i64 } else { *given };
            // (the index the program wrote, not the one counted from the end — B17)
            if i < 0 || i as usize > len {
                Err(format!("{}: index {} out of bounds (length {})", what, given, len))
            } else {
                Ok(i as usize)
            }
        }
        o => Err(format!("{}: index must be int, got '{}'", what, o.type_name())),
    }
}

/// A `slice` bound: counted from the end when negative, then kept within
/// `0..=len` (as in Python and JavaScript: an index from outside never stops
/// the program).
fn slice_idx(v: &Value, len: usize) -> Result<usize, String> {
    match v {
        Value::Int(given) => {
            let i = if *given < 0 { given.saturating_add(len as i64) } else { *given };
            Ok(i.clamp(0, len as i64) as usize)
        }
        o => Err(format!("slice: index must be int, got '{}'", o.type_name())),
    }
}

fn need(args: &[Value], n: usize, name: &str) -> Result<(), String> {
    if args.len() < n {
        Err(format!("'{}' expects at least {} argument(s)", name, n))
    } else {
        Ok(())
    }
}

/// The position of the first item `== x` (the same equality as the operator,
/// `equals(other)` of structs included).
fn position(it: Option<&Interpreter>, l: &RefCell<Vec<Value>>, x: &Value) -> Result<Option<usize>, String> {
    use crate::runtime::interpreter::values_equal;
    match (it, x) {
        // a struct's `equals` may run any code: compare against a copy of the items
        (Some(it), Value::Struct(_) | Value::List(_) | Value::Map(_)) => {
            let items = l.borrow().clone();
            for (i, v) in items.iter().enumerate() {
                if it.equal(x, v, it.globals_ref())? {
                    return Ok(Some(i));
                }
            }
            Ok(None)
        }
        _ => Ok(l.borrow().iter().position(|v| values_equal(x, v))),
    }
}

fn natural(a: &Value, b: &Value) -> Result<Ordering, String> {
    match (a, b) {
        (Value::Int(x), Value::Int(y)) => Ok(x.cmp(y)),
        (Value::Str(x), Value::Str(y)) => Ok(x.cmp(y)),
        (Value::Int(_) | Value::Float(_), Value::Int(_) | Value::Float(_)) => {
            let f = |v: &Value| match v {
                Value::Int(i) => *i as f64,
                Value::Float(f) => *f,
                _ => 0.0,
            };
            let (x, y) = (f(a), f(b));
            // NaN after every number: still a total order
            Ok(match (x.is_nan(), y.is_nan()) {
                (true, true) => Ordering::Equal,
                (true, false) => Ordering::Greater,
                (false, true) => Ordering::Less,
                _ => x.partial_cmp(&y).unwrap_or(Ordering::Equal),
            })
        }
        (Value::Duration(x), Value::Duration(y)) => Ok(x.cmp(y)),
        _ => Err(format!(
            "sort: cannot compare '{}' with '{}'",
            a.type_name(),
            b.type_name()
        )),
    }
}

fn call_fn(it: Option<&Interpreter>, f: &Value, args: Vec<Value>, name: &str) -> Result<Value, String> {
    match it {
        Some(it) => it.call_value(f.clone(), args, it.globals_ref().clone()),
        None => Err(format!("'{}' with a function can only be used as a method", name)),
    }
}

/// Dispatches `recv.name(args)`. `None` if the method does not exist.
/// Does `recv` (a str, list, map, buffer) have the method `name`? For `fogu check`:
/// asked of an empty value, so the answer costs nothing and changes nothing.
pub fn has_method(recv: &Value, name: &str) -> bool {
    dispatch(None, recv, name, &[]).is_some()
}

pub fn call_method(
    it: &Interpreter,
    recv: &Value,
    name: &str,
    args: &[Value],
) -> Option<Result<Value, String>> {
    dispatch(Some(it), recv, name, args)
}

fn dispatch(
    it: Option<&Interpreter>,
    recv: &Value,
    name: &str,
    args: &[Value],
) -> Option<Result<Value, String>> {
    match recv {
        Value::List(l) => list_method(it, l, recv, name, args),
        Value::Array(a) => array_method(it, a, recv, name, args),
        Value::Map(m) => map_method(m, name, args),
        Value::Buffer(b) => crate::native::buffer::method(b, name, args),
        Value::Str(s) if name == "len" => Some(Ok(Value::Int(s.char_len() as i64))),
        Value::Str(s) => str_method(s, name, args),
        _ => None,
    }
}

/// The methods of a sized list (`list<u8>`…): the list's, on its compact
/// storage. Methods that build lists of any values (`map`, `filter`, `join`,
/// `concat`, `sort(fn)`…) run on its values as an ordinary list.
fn array_method(
    it: Option<&Interpreter>,
    a: &Rc<RefCell<crate::runtime::array::TypedArray>>,
    recv: &Value,
    name: &str,
    args: &[Value],
) -> Option<Result<Value, String>> {
    use crate::runtime::interpreter::{array_mismatch, values_equal};
    let wrap = |t: crate::runtime::array::TypedArray| Value::Array(Rc::new(RefCell::new(t)));
    let r = (|| -> Result<Value, String> {
        Ok(match name {
            "len" => Value::Int(a.borrow().len() as i64),
            // the numbers themselves: both copies are the same
            "clone" | "deepClone" => wrap(a.borrow().clone()),
            "push" => {
                let mut b = wr(a)?;
                for v in args {
                    b.push(v).map_err(|why| array_mismatch(&b, &why))?;
                }
                drop(b);
                recv.clone()
            }
            "pop" => wr(a)?.pop().unwrap_or(Value::Nil),
            "shift" => {
                let mut b = wr(a)?;
                if b.is_empty() { Value::Nil } else { b.remove(0) }
            }
            "unshift" => {
                let mut b = wr(a)?;
                for (i, v) in args.iter().enumerate() {
                    b.insert(i, v).map_err(|why| array_mismatch(&b, &why))?;
                }
                drop(b);
                recv.clone()
            }
            "insert" => {
                need(args, 2, name)?;
                let n = a.borrow().len();
                let i = idx(&args[0], n, "insert")?;
                let mut b = wr(a)?;
                b.insert(i, &args[1]).map_err(|why| array_mismatch(&b, &why))?;
                drop(b);
                recv.clone()
            }
            "remove" => {
                need(args, 1, name)?;
                let n = a.borrow().len();
                let i = idx(&args[0], n, "remove")?;
                if i >= n {
                    return Err(format!("remove: index {} out of bounds (length {})", i, n));
                }
                wr(a)?.remove(i)
            }
            "clear" => {
                wr(a)?.clear();
                Value::Nil
            }
            "first" => {
                let b = a.borrow();
                if b.is_empty() { Value::Nil } else { b.get(0) }
            }
            "last" => {
                let b = a.borrow();
                if b.is_empty() { Value::Nil } else { b.get(b.len() - 1) }
            }
            "contains" | "index_of" => {
                need(args, 1, name)?;
                let b = a.borrow();
                let at = (0..b.len()).find(|&i| values_equal(&b.get(i), &args[0]));
                if name == "contains" {
                    Value::Bool(at.is_some())
                } else {
                    Value::Int(at.map(|i| i as i64).unwrap_or(-1))
                }
            }
            "reverse" => {
                let mut t = a.borrow().clone();
                t.reverse();
                wrap(t)
            }
            "sort" if args.is_empty() => {
                let mut t = a.borrow().clone();
                t.sort();
                wrap(t)
            }
            "slice" => {
                let b = a.borrow();
                let n = b.len();
                let x = match args.first() { Some(v) => slice_idx(v, n)?, None => 0 };
                let y = match args.get(1) { Some(v) => slice_idx(v, n)?, None => n };
                wrap(b.slice(x, y.max(x)))
            }
            _ => {
                let as_list = list(a.borrow().to_values());
                let Value::List(l) = &as_list else { unreachable!() };
                return match list_method(it, l, &as_list, name, args) {
                    Some(r) => r,
                    None => Err(format!("method '{}' does not exist on list", name)),
                };
            }
        })
    })();
    Some(r)
}

fn list_method(
    it: Option<&Interpreter>,
    l: &Rc<RefCell<Vec<Value>>>,
    recv: &Value,
    name: &str,
    args: &[Value],
) -> Option<Result<Value, String>> {
    let r = (|| -> Result<Value, String> {
        Ok(match name {
            "len" => Value::Int(l.borrow().len() as i64),
            // clone(): a new list of the same elements (shared, as map.clone())
            "clone" => list(l.borrow().clone()),
            "deepClone" => deep_clone(recv),
            "push" => {
                wr(l)?.extend(args.iter().cloned());
                recv.clone()
            }
            "pop" => wr(l)?.pop().unwrap_or(Value::Nil),
            "shift" => {
                let mut b = wr(l)?;
                if b.is_empty() { Value::Nil } else { b.remove(0) }
            }
            "unshift" => {
                let mut b = wr(l)?;
                for (i, v) in args.iter().enumerate() {
                    b.insert(i, v.clone());
                }
                drop(b);
                recv.clone()
            }
            "insert" => {
                need(args, 2, name)?;
                let n = l.borrow().len();
                let i = idx(&args[0], n, "insert")?;
                wr(l)?.insert(i, args[1].clone());
                recv.clone()
            }
            "remove" => {
                need(args, 1, name)?;
                let n = l.borrow().len();
                let i = idx(&args[0], n, "remove")?;
                if i >= n {
                    return Err(format!("remove: index {} out of bounds (length {})", i, n));
                }
                wr(l)?.remove(i)
            }
            "clear" => {
                wr(l)?.clear();
                Value::Nil
            }
            "first" => l.borrow().first().cloned().unwrap_or(Value::Nil),
            "last" => l.borrow().last().cloned().unwrap_or(Value::Nil),
            "contains" => {
                need(args, 1, name)?;
                Value::Bool(position(it, l, &args[0])?.is_some())
            }
            "index_of" => {
                need(args, 1, name)?;
                Value::Int(position(it, l, &args[0])?.map(|i| i as i64).unwrap_or(-1))
            }
            "join" => {
                let sep = match args.first() {
                    Some(Value::Str(s)) => s.clone(),
                    None => String::new().into(),
                    Some(o) => return Err(format!("join: separator must be str, got '{}'", o.type_name())),
                };
                // one buffer; strings are copied as they are
                let items = l.borrow();
                let mut out = String::with_capacity(items.iter().map(|v| if let Value::Str(s) = v { s.len() } else { 8 }).sum::<usize>() + sep.len() * items.len());
                for (i, v) in items.iter().enumerate() {
                    if i > 0 {
                        out.push_str(&sep);
                    }
                    match v {
                        Value::Str(s) => out.push_str(s),
                        other => out.push_str(&other.to_display_string()),
                    }
                }
                Value::Str(out.into())
            }
            "reverse" => {
                let mut v = l.borrow().clone();
                v.reverse();
                list(v)
            }
            "slice" => {
                let n = l.borrow().len();
                let a = match args.first() { Some(v) => slice_idx(v, n)?, None => 0 };
                let b = match args.get(1) { Some(v) => slice_idx(v, n)?, None => n };
                list(if a >= b { vec![] } else { l.borrow()[a..b].to_vec() })
            }
            "concat" => {
                let mut v = l.borrow().clone();
                for a in args {
                    match a {
                        Value::List(o) => v.extend(o.borrow().iter().cloned()),
                        o => v.push(o.clone()),
                    }
                }
                list(v)
            }
            "sort" => {
                let cmp = args.first().cloned();
                // ints in their natural order: read straight from the list
                // (no copy of its values first) and sorted as plain numbers
                if cmp.is_none() {
                    let src = l.borrow();
                    let mut ints: Vec<i64> = Vec::with_capacity(src.len());
                    for x in src.iter() {
                        match x {
                            Value::Int(i) => ints.push(*i),
                            _ => break,
                        }
                    }
                    if ints.len() == src.len() {
                        drop(src);
                        sort_ints(&mut ints);
                        return Ok(list(ints.into_iter().map(Value::Int).collect()));
                    }
                }
                let mut v = l.borrow().clone();
                // the natural order of plain numbers or strings: the standard sorts
                if cmp.is_none() {
                    if v.iter().all(|x| matches!(x, Value::Str(_))) {
                        v.sort_by(|a, b| match (a, b) {
                            (Value::Str(x), Value::Str(y)) => x.cmp(y),
                            _ => Ordering::Equal,
                        });
                        return Ok(list(v));
                    }
                    let num = |x: &Value| match x {
                        Value::Int(i) => Some(*i as f64),
                        Value::Float(f) if !f.is_nan() => Some(*f),
                        _ => None,
                    };
                    if v.iter().all(|x| num(x).is_some()) {
                        // no NaN: a total order, so the stable std sort is safe
                        v.sort_by(|a, b| num(a).partial_cmp(&num(b)).unwrap_or(Ordering::Equal));
                        return Ok(list(v));
                    }
                }
                // `less(a, b)`: the comparator's answer (a bool, or a number < 0), or the natural order
                let mut less = |a: &Value, b: &Value| -> Result<bool, String> {
                    match &cmp {
                        None => natural(a, b).map(|o| o == Ordering::Less),
                        Some(f) => call_fn(it, f, vec![a.clone(), b.clone()], name).map(|r| match r {
                            Value::Bool(b) => b,
                            Value::Int(i) => i < 0,
                            Value::Float(f) => f < 0.0,
                            _ => false,
                        }),
                    }
                };
                list(merge_sort(v, &mut less)?)
            }
            "map" | "filter" | "each" | "find" | "any" | "all" | "reduce" => {
                need(args, 1, name)?;
                let items = l.borrow().clone();
                let f = &args[0];
                match name {
                    "map" => {
                        let mut o = Vec::with_capacity(items.len());
                        for x in items { o.push(call_fn(it, f, vec![x], name)?); }
                        list(o)
                    }
                    "filter" => {
                        let mut o = Vec::new();
                        for x in items { if call_fn(it, f, vec![x.clone()], name)?.is_truthy() { o.push(x); } }
                        list(o)
                    }
                    "each" => {
                        // the index too when the callback takes it: `(v) => …` gets the item only
                        let index = match f {
                            Value::Fn(func) => {
                                func.params.len() >= 2 || func.params.iter().any(|p| p.starts_with(crate::runtime::ast::REST_PREFIX))
                            }
                            _ => true,
                        };
                        for (i, x) in items.into_iter().enumerate() {
                            let a = if index { vec![x, Value::Int(i as i64)] } else { vec![x] };
                            call_fn(it, f, a, name)?;
                        }
                        Value::Nil
                    }
                    "find" => {
                        for x in items { if call_fn(it, f, vec![x.clone()], name)?.is_truthy() { return Ok(x); } }
                        Value::Nil
                    }
                    "any" => {
                        for x in items { if call_fn(it, f, vec![x], name)?.is_truthy() { return Ok(Value::Bool(true)); } }
                        Value::Bool(false)
                    }
                    "all" => {
                        for x in items { if !call_fn(it, f, vec![x], name)?.is_truthy() { return Ok(Value::Bool(false)); } }
                        Value::Bool(true)
                    }
                    _ => {
                        let mut iter = items.into_iter();
                        let mut acc = match args.get(1) {
                            Some(v) => v.clone(),
                            None => iter.next().ok_or("reduce of an empty list without an initial value")?,
                        };
                        for x in iter { acc = call_fn(it, f, vec![acc, x], name)?; }
                        acc
                    }
                }
            }
            _ => return Err(String::from("\u{0}nomethod")),
        })
    })();
    match r {
        Err(e) if e == "\u{0}nomethod" => None,
        other => Some(other),
    }
}

fn map_method(
    m: &Rc<RefCell<HashMap<Str, Value>>>,
    name: &str,
    args: &[Value],
) -> Option<Result<Value, String>> {
    let key = |args: &[Value]| -> Result<Str, String> {
        match args.first() {
            Some(Value::Str(s)) => Ok(s.clone()),
            Some(o) => Err(format!("map key must be str, got '{}'", o.type_name())),
            None => Err(format!("'{}' expects a key", name)),
        }
    };
    let sorted = || {
        let b = m.borrow();
        let mut ks: Vec<Str> = b.keys().cloned().collect();
        ks.sort();
        ks
    };
    Some((|| -> Result<Value, String> {
        Ok(match name {
            "len" => Value::Int(m.borrow().len() as i64),
            "keys" => list(sorted().into_iter().map(Value::str).collect()),
            "values" => {
                let b = m.borrow();
                list(sorted().iter().map(|k| b[k].clone()).collect())
            }
            "entries" => {
                let b = m.borrow();
                list(sorted().iter().map(|k| list(vec![Value::Str(k.clone().into()), b[k].clone()])).collect())
            }
            "has" => Value::Bool(m.borrow().contains_key(&key(args)?)),
            "get" => m.borrow().get(&key(args)?).cloned().unwrap_or_else(|| args.get(1).cloned().unwrap_or(Value::Nil)),
            "set" => {
                need(args, 2, name)?;
                wr(m)?.insert(key(args)?, args[1].clone());
                Value::Map(Rc::clone(m))
            }
            "remove" => wr(m)?.remove(&key(args)?).unwrap_or(Value::Nil),
            "clear" => { wr(m)?.clear(); Value::Nil }
            // clone(): a new map with the same entries (the values themselves are shared)
            "clone" => Value::Map(Rc::new(RefCell::new(m.borrow().clone()))),
            // deepClone(): nothing shared that can change (`deep_clone`)
            "deepClone" => deep_clone(&Value::Map(Rc::clone(m))),
            "merge" => {
                let mut out = m.borrow().clone();
                for a in args {
                    if let Value::Map(o) = a {
                        for (k, v) in o.borrow().iter() { out.insert(k.clone(), v.clone()); }
                    } else {
                        return Err("merge expects maps".into());
                    }
                }
                Value::Map(Rc::new(RefCell::new(out)))
            }
            _ => return Err(String::from("\u{0}nomethod")),
        })
    })())
    .and_then(|r| match r { Err(e) if e == "\u{0}nomethod" => None, o => Some(o) })
}

/// A copy that shares nothing changeable with `v` (`deepClone()`, `types.clone`;
/// `docs/architecture/copies.md`): every list, sized list, map, struct instance,
/// buffer and tuple is copied, and the copies are never frozen. A container met
/// twice is copied once (two references to one list stay two references to one
/// list in the copy), so a value that contains itself is copied as such. What
/// cannot change or cannot be copied is shared: str, numbers, functions,
/// errors, channels, native objects (a connection, a file), modules.
pub fn deep_clone(v: &Value) -> Value {
    // Iterative: a list nested a million deep is copied on a task's stack too. `shell` makes
    // each container's empty copy and queues it; the loop fills the queued copies. Only
    // tuples inside tuples recurse (a tuple cannot be built empty, nor contain itself).
    let mut done: HashMap<usize, Value> = HashMap::default();
    let mut jobs: Vec<(Value, Value)> = Vec::new();
    let top = deep_shell(v, &mut done, &mut jobs);
    while let Some((src, dst)) = jobs.pop() {
        match (&src, &dst) {
            (Value::List(s), Value::List(d)) => {
                let items: Vec<Value> = s.borrow().iter().map(|x| deep_shell(x, &mut done, &mut jobs)).collect();
                *d.borrow_mut() = items;
            }
            (Value::Map(s), Value::Map(d)) => {
                let entries: Vec<(Str, Value)> =
                    s.borrow().iter().map(|(k, x)| (k.clone(), deep_shell(x, &mut done, &mut jobs))).collect();
                d.borrow_mut().extend(entries);
            }
            (Value::Struct(s), Value::Struct(d)) => {
                let values: Vec<Value> = s.borrow().values.iter().map(|x| deep_shell(x, &mut done, &mut jobs)).collect();
                d.borrow_mut().values = values;
            }
            _ => unreachable!(),
        }
    }
    top
}

/// The copy of `v` for `deep_clone`: an empty container queued in `jobs` to be filled,
/// the copy made before (`done`, by address), or `v` itself when it cannot change.
fn deep_shell(v: &Value, done: &mut HashMap<usize, Value>, jobs: &mut Vec<(Value, Value)>) -> Value {
    let addr = match v {
        Value::List(l) => Rc::as_ptr(l) as usize,
        Value::Map(m) => Rc::as_ptr(m) as usize,
        Value::Struct(s) => Rc::as_ptr(s) as usize,
        Value::Array(a) => Rc::as_ptr(a) as *const u8 as usize,
        Value::Buffer(b) => Rc::as_ptr(b) as *const u8 as usize,
        Value::Tuple(t) => {
            let items: Vec<Value> = t.iter().map(|x| deep_shell(x, done, jobs)).collect();
            return Value::Tuple(items.into());
        }
        other => return other.clone(),
    };
    if let Some(copy) = done.get(&addr) {
        return copy.clone();
    }
    let copy = match v {
        Value::List(_) => Value::List(Rc::new(RefCell::new(Vec::new()))),
        Value::Map(_) => Value::Map(Rc::new(RefCell::new(HashMap::default()))),
        Value::Struct(s) => {
            let layout = Rc::clone(&s.borrow().layout);
            Value::Struct(Rc::new(RefCell::new(crate::runtime::value::StructInstance { layout, values: Vec::new() })))
        }
        Value::Array(a) => Value::Array(Rc::new(RefCell::new(a.borrow().clone()))),
        Value::Buffer(b) => Value::buffer(b.borrow().clone()),
        _ => unreachable!(),
    };
    done.insert(addr, copy.clone());
    if matches!(v, Value::List(_) | Value::Map(_) | Value::Struct(_)) {
        jobs.push((v.clone(), copy.clone()));
    }
    copy
}

fn str_arg<'a>(args: &'a [Value], i: usize, name: &str) -> Result<&'a str, String> {
    match args.get(i) {
        Some(Value::Str(s)) => Ok(s),
        Some(o) => Err(format!("'{}': argument {} must be str, got '{}'", name, i + 1, o.type_name())),
        None => Err(format!("'{}' expects more arguments", name)),
    }
}

fn str_method(s: &str, name: &str, args: &[Value]) -> Option<Result<Value, String>> {
    Some((|| -> Result<Value, String> {
        Ok(match name {
            "len" => Value::Int(s.chars().count() as i64),
            "upper" => Value::Str(s.to_uppercase().into()),
            "lower" => Value::Str(s.to_lowercase().into()),
            "trim" => Value::Str(s.trim().to_string().into()),
            "split" => {
                let sep = str_arg(args, 0, name)?;
                if sep.is_empty() {
                    list(s.chars().map(|c| Value::Str(c.to_string().into())).collect())
                } else {
                    list(s.split(sep).map(|p| Value::Str(p.to_string().into())).collect())
                }
            }
            "lines" => list(s.lines().map(|p| Value::Str(p.to_string().into())).collect()),
            "chars" => list(s.chars().map(|c| Value::Str(c.to_string().into())).collect()),
            // code(): the code point of the first character ("A".code() == 65; char(65) == "A")
            "code" => match s.chars().next() {
                Some(c) => Value::Int(c as i64),
                None => return Err("str.code(): the text is empty".into()),
            },
            "contains" => Value::Bool(s.contains(str_arg(args, 0, name)?)),
            "starts_with" => Value::Bool(s.starts_with(str_arg(args, 0, name)?)),
            "ends_with" => Value::Bool(s.ends_with(str_arg(args, 0, name)?)),
            "index_of" => {
                let n = str_arg(args, 0, name)?;
                Value::Int(s.find(n).map(|b| s[..b].chars().count() as i64).unwrap_or(-1))
            }
            "replace" => Value::Str(s.replace(str_arg(args, 0, name)?, str_arg(args, 1, name)?).into()),
            "repeat" => match args.first() {
                Some(Value::Int(n)) if *n >= 0 => Value::Str(crate::native::util::repeat_str(s, *n as usize, "repeat")?.into()),
                _ => return Err("repeat expects an int >= 0".into()),
            },
            "slice" => {
                let cs: Vec<char> = s.chars().collect();
                let a = match args.first() { Some(v) => slice_idx(v, cs.len())?, None => 0 };
                let b = match args.get(1) { Some(v) => slice_idx(v, cs.len())?, None => cs.len() };
                Value::Str(if a >= b { String::new().into() } else { cs[a..b].iter().collect::<String>().into() })
            }
            _ => return Err(String::from("\u{0}nomethod")),
        })
    })())
    .and_then(|r| match r { Err(e) if e == "\u{0}nomethod" => None, o => Some(o) })
}

macro_rules! global_method {
    ($ctx:expr, $($name:literal),+ $(,)?) => {
        $( $ctx.define_global_variadic($name, 1, |args| {
            match dispatch(None, &args[0], $name, &args[1..]) {
                Some(r) => r,
                None => Err(format!("'{}' is not applicable to '{}'", $name, args[0].type_name())),
            }
        }); )+
    };
}

pub fn install(ctx: &mut NativeContext) {
    global_method!(
        ctx, "push", "pop", "shift", "unshift", "insert", "remove", "clear", "first", "last",
        "contains", "index_of", "join", "reverse", "slice", "concat", "keys", "values",
        "entries", "has", "get", "merge", "upper", "lower", "trim", "split", "lines", "chars",
        "starts_with", "ends_with", "replace", "repeat"
    );

    // error(msg, cause?) — spec §29 · error(msg, { data }): what the error carries (`e.data`)
    ctx.define_global_variadic("error", 1, |args| {
        if args.len() > 2 {
            return Err(format!("native function 'error' expects at most 2 arguments, got {}", args.len()));
        }
        let message = args[0].to_display_string();
        let cause = args.get(1).cloned().unwrap_or(Value::Nil);
        if !matches!(cause, Value::Nil | Value::Error(_) | Value::Map(_)) {
            return Err(format!("error: the second argument is the cause (an error) or the data (a map), got '{}'", cause.type_name()));
        }
        Ok(Value::Error(Rc::new(ErrorValue { message, cause, trace: Vec::new() })))
    });

    // panic(msg) — unrecoverable failure (spec §31).
    ctx.define_global_variadic("panic", 0, |args| {
        let msg: Vec<String> = args.iter().map(|v| v.to_display_string()).collect();
        Err(format!("panic: {}", msg.join(" ")))
    });
}

/// A stable merge sort (O(n log n)) with a comparator that may fail; unlike the
/// standard library's sort it never panics when the comparator is inconsistent.
fn merge_sort(v: Vec<Value>, less: &mut dyn FnMut(&Value, &Value) -> Result<bool, String>) -> Result<Vec<Value>, String> {
    let n = v.len();
    if n < 2 {
        return Ok(v);
    }
    let mut src = v;
    // short runs first: a binary insertion sort of each block of 16
    const RUN: usize = 16;
    for start in (0..n).step_by(RUN) {
        let end = (start + RUN).min(n);
        for i in start + 1..end {
            let (mut lo, mut hi) = (start, i);
            while lo < hi {
                let mid = (lo + hi) / 2;
                if less(&src[i], &src[mid])? { hi = mid } else { lo = mid + 1 }
            }
            src[lo..=i].rotate_right(1);
        }
    }
    let mut buf: Vec<Value> = Vec::with_capacity(n);
    let mut width = RUN;
    while width < n {
        buf.clear();
        let mut i = 0;
        while i < n {
            let mid = (i + width).min(n);
            let end = (i + 2 * width).min(n);
            let (mut a, mut b) = (i, mid);
            while a < mid && b < end {
                // stable: the right side goes first only when strictly smaller
                if less(&src[b], &src[a])? {
                    buf.push(src[b].clone());
                    b += 1;
                } else {
                    buf.push(src[a].clone());
                    a += 1;
                }
            }
            buf.extend_from_slice(&src[a..mid]);
            buf.extend_from_slice(&src[b..end]);
            i = end;
        }
        std::mem::swap(&mut src, &mut buf);
        width *= 2;
    }
    Ok(src)
}

/// Sorts ints. Long lists are sorted by their bytes (a radix sort, least
/// significant byte first): a few linear passes instead of comparisons, about
/// three times faster than the comparison sort on a few hundred thousand
/// values. Bytes that are the same in every value (the high bytes of small
/// numbers) cost nothing.
pub(crate) fn sort_ints(v: &mut Vec<i64>) {
    const MIN_RADIX: usize = 2048;
    if v.len() < MIN_RADIX {
        v.sort_unstable();
        return;
    }
    // flipping the sign bit makes the unsigned order of the bits the order
    // of the ints
    let key = |x: i64| (x as u64) ^ (1 << 63);
    let mut counts = [[0usize; 256]; 8];
    for &x in v.iter() {
        let k = key(x);
        for (b, c) in counts.iter_mut().enumerate() {
            c[((k >> (8 * b)) & 0xff) as usize] += 1;
        }
    }
    let n = v.len();
    let mut other = vec![0i64; n];
    let (mut from, mut to) = (&mut v[..], &mut other[..]);
    let mut swapped = false;
    for (b, c) in counts.iter().enumerate() {
        if c.iter().any(|&k| k == n) {
            continue; // every value has the same byte here
        }
        let mut at = [0usize; 256];
        let mut sum = 0;
        for (i, &k) in c.iter().enumerate() {
            at[i] = sum;
            sum += k;
        }
        for &x in from.iter() {
            let d = ((key(x) >> (8 * b)) & 0xff) as usize;
            to[at[d]] = x;
            at[d] += 1;
        }
        std::mem::swap(&mut from, &mut to);
        swapped = !swapped;
    }
    if swapped {
        // the sorted values ended in the scratch buffer
        *v = other;
    }
}

#[cfg(test)]
mod sort_tests {
    use super::sort_ints;

    #[test]
    fn radix_matches_the_comparison_sort() {
        let mut x: u64 = 0x2545_F491_4F6C_DD1D;
        let mut next = move || {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            x as i64
        };
        for (n, shift) in [(0usize, 0u32), (1, 0), (2047, 0), (2048, 0), (5000, 0), (5000, 33), (5000, 56), (70_000, 40), (4096, 63)] {
            let mut v: Vec<i64> = (0..n).map(|_| next() >> shift).collect();
            if n > 10 {
                v[3] = i64::MIN;
                v[7] = i64::MAX;
                v[9] = 0;
                v[5] = -1;
            }
            let mut want = v.clone();
            want.sort_unstable();
            sort_ints(&mut v);
            assert_eq!(v, want, "n = {}, shift = {}", n, shift);
        }
        let mut same = vec![7i64; 3000];
        sort_ints(&mut same);
        assert!(same.iter().all(|&x| x == 7));
    }
}
