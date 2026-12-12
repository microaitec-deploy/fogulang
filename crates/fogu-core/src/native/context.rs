use std::cell::RefCell;
use ahash::AHashMap as HashMap;
use std::rc::Rc;

use crate::runtime::value::{ModuleValue, NativeFnValue, Value};

pub struct NativeContext {
    globals: HashMap<String, Value>,
    /// Native modules, built the first time they are imported (startup stays fast).
    modules: RefCell<HashMap<String, Slot>>,
}

enum Slot {
    Built(Rc<ModuleValue>),
    Lazy(fn() -> ModuleValue),
}

impl NativeContext {
    pub fn new() -> Self {
        let mut ctx = Self {
            globals: HashMap::new(),
            modules: RefCell::new(HashMap::new()),
        };
        ctx.install_core();
        if let Some(host) = crate::host::get() {
            host.install(&mut ctx);
        }
        ctx
    }

    pub fn define_global(
        &mut self,
        name: &str,
        arity: usize,
        f: fn(&[Value]) -> Result<Value, String>,
    ) {
        self.globals.insert(
            name.to_string(),
            Value::NativeFn(Rc::new(NativeFnValue {
                name: name.to_string(),
                arity,
                variadic: false,
                func: f,
                intercept: Default::default(),
                typed: None,
            })),
        );
    }

    pub fn define_global_variadic(
        &mut self,
        name: &str,
        min_arity: usize,
        f: fn(&[Value]) -> Result<Value, String>,
    ) {
        self.globals.insert(
            name.to_string(),
            Value::NativeFn(Rc::new(NativeFnValue {
                name: name.to_string(),
                arity: min_arity,
                variadic: true,
                func: f,
                intercept: Default::default(),
                typed: None,
            })),
        );
    }

    pub fn define_module(&mut self, name: &str, module: ModuleValue) {
        self.modules.get_mut().insert(name.to_string(), Slot::Built(Rc::new(module)));
    }

    /// Defines a global value (e.g. the `Fogu` object).
    pub fn define_value(&mut self, name: &str, value: Value) {
        self.globals.insert(name.to_string(), value);
    }

    /// Registers a module that is built on its first import.
    pub fn define_lazy(&mut self, name: &str, build: fn() -> ModuleValue) {
        self.modules.get_mut().insert(name.to_string(), Slot::Lazy(build));
    }

    pub fn globals(&self) -> Vec<(String, Value)> {
        self.globals
            .iter()
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect()
    }

    /// Is there a built-in module `fogu:name`? (Without building it.)
    pub fn has_module(&self, name: &str) -> bool {
        self.modules.borrow().contains_key(name)
    }

    /// The built-in module meant by a name that is not one (`scylladb`,
    /// `htpp`): one it starts with, or one a typo or two away.
    pub fn similar_module(&self, name: &str) -> Option<String> {
        let mods = self.modules.borrow();
        let mut names: Vec<&String> = mods.keys().collect();
        names.sort();
        if let Some(n) = names.iter().filter(|n| n.len() >= 3 && name.starts_with(n.as_str())).max_by_key(|n| n.len()) {
            return Some(n.to_string());
        }
        let max = (name.chars().count() / 3).clamp(1, 2);
        names
            .into_iter()
            .map(|n| (crate::runtime::resolver::distance(name, n), n))
            .filter(|(d, _)| *d <= max)
            .min()
            .map(|(_, n)| n.clone())
    }

    pub fn get_module(&self, name: &str) -> Option<Rc<ModuleValue>> {
        let build = match self.modules.borrow().get(name)? {
            Slot::Built(m) => return Some(Rc::clone(m)),
            Slot::Lazy(f) => *f,
        };
        let m = Rc::new(build());
        self.modules.borrow_mut().insert(name.to_string(), Slot::Built(Rc::clone(&m)));
        Some(m)
    }

    /// The language globals and the core modules; the host adds the rest.
    fn install_core(&mut self) {
        self.define_lazy("math", crate::native::math::build);
        self.define_lazy("json", crate::native::json::build);
        self.define_lazy("events", crate::native::events::build);
        self.define_lazy("test", crate::native::test::build);
        self.define_lazy("stream", crate::native::vstream::build);

        self.define_global_variadic("print", 0, |args| {
            let parts: Vec<String> = args
                .iter()
                .map(|v| v.to_display_string())
                .collect();
            println!("{}", parts.join(" "));
            Ok(Value::Nil)
        });

        self.define_global("len", 1, |args| match &args[0] {
            Value::Str(s) => Ok(Value::Int(s.char_len() as i64)),
            Value::List(l) => Ok(Value::Int(l.borrow().len() as i64)),
            Value::Array(a) => Ok(Value::Int(a.borrow().len() as i64)),
            Value::Tuple(t) => Ok(Value::Int(t.len() as i64)),
            Value::Buffer(b) => Ok(Value::Int(b.borrow().len() as i64)),
            Value::Map(m) => Ok(Value::Int(m.borrow().len() as i64)),
            Value::Chan(c) => Ok(Value::Int(match &c.shared {
                Some(core) => crate::runtime::shared::len(core),
                None => c.queue.borrow().len(),
            } as i64)),
            other => Err(format!("'len' not applicable to '{}'", other.type_name())),
        });

        // close(ch): closes a channel; receives drain the buffer and then
        // end; sends start failing.
        self.define_global("close", 1, |args| match &args[0] {
            Value::Chan(c) => {
                c.close();
                Ok(Value::Nil)
            }
            other => Err(format!("'close' expects a channel, got '{}'", other.type_name())),
        });

        // timeout(d): channel that receives `nil` after `d` (spec §36).
        self.define_global("timeout", 1, |args| {
            let d = crate::native::util::duration_arg(&args[0], "timeout")?;
            let deadline = crate::native::util::deadline_after(d);
            Ok(Value::Chan(Rc::new(crate::runtime::value::ChanValue::timeout(deadline))))
        });

        // bytes(str | size | [byte] | buffer, encoding = "utf8") → buffer
        self.define_global_variadic("bytes", 0, crate::native::buffer::bytes);

        self.define_global("typeof", 1, |args| {
            Ok(Value::Str(args[0].type_name().to_string().into()))
        });

        self.define_global("str", 1, |args| {
            Ok(Value::Str(args[0].to_display_string().into()))
        });

        self.define_global("int", 1, |args| match &args[0] {
            Value::Int(n) => Ok(Value::Int(*n)),
            Value::Float(f) => crate::runtime::ops::float_to_int(f.trunc()).map(Value::Int).map_err(String::from),
            Value::Str(s) => s
                .parse::<i64>()
                .map(Value::Int)
                // text is data (a form field, a file, a query): what is not a number is an
                // error value the program decides about, not the end of the program
                .map_err(|_| io_err!("cannot convert '{}' to int", s)),
            Value::Bool(b) => Ok(Value::Int(if *b { 1 } else { 0 })),
            other => Err(format!(
                "cannot convert '{}' to int",
                other.type_name()
            )),
        });

        self.define_global("float", 1, |args| match &args[0] {
            Value::Float(f) => Ok(Value::Float(*f)),
            Value::Int(n) => Ok(Value::Float(*n as f64)),
            Value::Str(s) => s
                .parse::<f64>()
                .map(Value::Float)
                .map_err(|_| io_err!("cannot convert '{}' to float", s)),
            other => Err(format!(
                "cannot convert '{}' to float",
                other.type_name()
            )),
        });

        // char(x): one character — from its code point (char(65) == "A") or
        // from a text that is exactly one character long
        self.define_global("char", 1, |args| match &args[0] {
            Value::Int(n) => u32::try_from(*n)
                .ok()
                .and_then(char::from_u32)
                .map(Value::str)
                .ok_or_else(|| format!("cannot convert {} to char: not a Unicode character", n)),
            Value::Str(s) if s.char_len() == 1 => Ok(Value::Str(s.clone())),
            Value::Str(s) => Err(format!("cannot convert a str of {} characters to char (a char is one character)", s.char_len())),
            other => Err(format!("cannot convert '{}' to char", other.type_name())),
        });

        // int8(x) … uint64(x), byte(x), rune(x), float32(x), float64(x): the
        // conversions of Go (an integer keeps its low bits: int8(200) == -56)
        macro_rules! sized {
            ($($name:literal),*) => {$(
                self.define_global($name, 1, |args| sized_convert($name, &args[0]));
            )*};
        }
        sized!("int8", "int16", "int32", "int64", "uint8", "uint16", "uint32", "uint64", "uint", "uintptr", "byte", "rune", "float32", "float64");
        sized!("i8", "i16", "i32", "i64", "u8", "u16", "u32", "u64", "f32", "f64");

        crate::native::collections::install(self);

        // `{ [k]: v }`: a map from [key, value] pairs (the parser writes this call)
        self.define_global(crate::runtime::parser::MAP_OF, 1, |args| {
            let mut m = ahash::AHashMap::new();
            if let Some(Value::List(pairs)) = args.first() {
                for p in pairs.borrow().iter() {
                    if let Value::List(kv) = p {
                        let kv = kv.borrow();
                        if let (Some(k), Some(v)) = (kv.first(), kv.get(1)) {
                            let key: crate::runtime::value::Str = match k {
                                Value::Str(s) => s.clone(),
                                other => other.to_display_string().into(),
                            };
                            m.insert(key, v.clone());
                        }
                    }
                }
            }
            Ok(Value::Map(std::rc::Rc::new(std::cell::RefCell::new(m))))
        });
        self.define_global("clock", 0, |_| {
            let d = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_err(|e| e.to_string())?
                .as_secs_f64();
            Ok(Value::Float(d))
        });
    }
}

impl Default for NativeContext {
    fn default() -> Self {
        Self::new()
    }
}
/// `int8(x)` … `float64(x)` (see `runtime::ops::Sized`).
fn sized_convert(name: &'static str, v: &Value) -> Result<Value, String> {
    use crate::runtime::ops::{self, Sized};
    let kind = Sized::from_name(name).expect("a sized type name");
    if kind.is_float() {
        return match v {
            Value::Float(f) => Ok(Value::Float(kind.round(*f))),
            // through f64, like the JIT (one rounding rule everywhere)
            Value::Int(n) => Ok(Value::Float(kind.round(*n as f64))),
            Value::Str(s) => s
                .trim()
                .parse::<f64>()
                .map(|f| Value::Float(kind.round(f)))
                .map_err(|_| format!("cannot convert '{}' to {}", s, name)),
            other => Err(format!("cannot convert '{}' to {}", other.type_name(), name)),
        };
    }
    let wrap = |n: i64| kind.wrap(n).map(Value::Int).ok_or_else(|| ops::err_negative(name));
    match v {
        Value::Int(n) => wrap(*n),
        // toward zero, then the low bits (int() saturates the same way)
        Value::Float(f) => wrap(*f as i64),
        Value::Bool(b) => Ok(Value::Int(*b as i64)),
        // text is a number being read, not bits: it must fit
        Value::Str(s) => match s.trim().parse::<i64>() {
            Ok(n) if kind.fits(n) => Ok(Value::Int(n)),
            Ok(_) => Err(format!("cannot convert '{}' to {}: out of range", s, name)),
            Err(_) => Err(format!("cannot convert '{}' to {}", s, name)),
        },
        other => Err(format!("cannot convert '{}' to {}", other.type_name(), name)),
    }
}
