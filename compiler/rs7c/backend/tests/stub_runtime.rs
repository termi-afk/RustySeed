//! Minimal standalone stub of the `rs7_runtime` contract, used only by the
//! backend tests to rustc-compile and execute generated programs.
#![allow(dead_code, unused_variables, unused_mut)]

use std::cell::RefCell;
use std::fmt;
use std::rc::Rc;

pub type RtResult<T> = Result<T, Signal>;

#[derive(Debug, Clone, PartialEq)]
pub enum Signal {
    Exn(String),
    Exit(i32),
}

impl Signal {
    pub fn exn(name: &str) -> Signal { Signal::Exn(name.to_string()) }
    pub fn is_exn(&self, name: &str) -> bool {
        matches!(self, Signal::Exn(n) if n == name)
    }
}

impl fmt::Display for Signal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Signal::Exn(n) => write!(f, "{}", n),
            Signal::Exit(c) => write!(f, "exit({})", c),
        }
    }
}
impl std::error::Error for Signal {}

pub type Cell = Rc<RefCell<Value>>;

#[derive(Debug)]
pub struct ArrayVal {
    pub start: i64,
    pub elems: Vec<Cell>,
    pub hint: String,
}
#[derive(Debug)]
pub struct HashVal {
    pub entries: Vec<(Value, Cell)>,
    pub key_hint: String,
    pub val_hint: String,
}
#[derive(Debug)]
pub struct StructVal {
    pub type_name: String,
    pub fields: Vec<(String, Cell)>,
}
#[derive(Debug)]
pub struct SetVal {
    pub elems: Vec<Value>,
    pub bit: bool,
}

#[derive(Debug, Clone)]
pub enum Value {
    Void,
    Bool(bool),
    Int(i64),
    BigInt(i64),
    Rational(i64, i64),
    Float(f64),
    Complex { re: f64, im: f64 },
    Char(char),
    Str(String),
    Array(Rc<RefCell<ArrayVal>>),
    Hash(Rc<RefCell<HashVal>>),
    Struct(Rc<RefCell<StructVal>>),
    Set(Rc<RefCell<SetVal>>),
    Bin64(u64),
    Bin32(u32),
    File(String),
    Enum(String, i64),
}

pub fn v_void() -> Value { Value::Void }
pub fn v_bool(b: bool) -> Value { Value::Bool(b) }
pub fn v_int(n: i64) -> Value { Value::Int(n) }
pub fn v_bigint(s: &str) -> Value {
    let t = s.trim().trim_end_matches('_');
    Value::BigInt(t.parse::<i64>().unwrap_or(0))
}
pub fn v_float(f: f64) -> Value { Value::Float(f) }
pub fn v_char(c: char) -> Value { Value::Char(c) }
pub fn v_string(s: &str) -> Value { Value::Str(s.to_string()) }
pub fn v_bin64(n: u64) -> Value { Value::Bin64(n) }
pub fn v_bin32(n: u32) -> Value { Value::Bin32(n) }

fn as_i64(v: &Value) -> Option<i64> {
    match v {
        Value::Int(n) | Value::BigInt(n) => Some(*n),
        Value::Float(f) => Some(*f as i64),
        Value::Char(c) => Some(*c as i64),
        _ => None,
    }
}
fn as_f64(v: &Value) -> Option<f64> {
    match v {
        Value::Int(n) | Value::BigInt(n) => Some(*n as f64),
        Value::Float(f) => Some(*f),
        Value::Rational(n, d) => Some(*n as f64 / *d as f64),
        _ => None,
    }
}
fn as_bool_raw(v: &Value) -> Option<bool> {
    if let Value::Bool(b) = v { Some(*b) } else { None }
}
pub fn as_bool(v: &Value) -> RtResult<bool> {
    as_bool_raw(v).ok_or_else(|| Signal::Exn("TYPE_ERROR:expected boolean".to_string()))
}
fn type_err() -> Signal { Signal::Exn("TYPE_ERROR".to_string()) }
fn idx_err() -> Signal { Signal::Exn("INDEX_ERROR".to_string()) }
fn range_err() -> Signal { Signal::Exn("RANGE_ERROR".to_string()) }
fn num_err() -> Signal { Signal::Exn("NUMERIC_ERROR".to_string()) }

pub fn cell_new(v: Value) -> Cell { Rc::new(RefCell::new(deep_clone(&v))) }
pub fn cell_ro(v: Value) -> Cell { Rc::new(RefCell::new(v)) }
pub fn cell_empty() -> Cell { Rc::new(RefCell::new(Value::Void)) }
pub fn read(c: &Cell) -> Value { c.borrow().clone() }
pub fn read_deep(c: &Cell) -> Value { deep_clone(&c.borrow()) }
pub fn set(c: &Cell, v: Value) { *c.borrow_mut() = deep_clone(&v); }
pub fn set_raw(c: &Cell, v: Value) { *c.borrow_mut() = v; }

pub fn val_eq(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Void, Value::Void) => true,
        (Value::Bool(x), Value::Bool(y)) => x == y,
        (Value::Int(x), Value::Int(y)) => x == y,
        (Value::BigInt(x), Value::BigInt(y)) => x == y,
        (Value::Int(x), Value::BigInt(y)) | (Value::BigInt(x), Value::Int(y)) => *x == *y,
        (Value::Float(x), Value::Float(y)) => x == y,
        (Value::Int(x), Value::Float(y)) | (Value::Float(y), Value::Int(x)) => (*x as f64) == *y,
        (Value::Complex { re: a1, im: a2 }, Value::Complex { re: b1, im: b2 }) => a1 == b1 && a2 == b2,
        (Value::Char(x), Value::Char(y)) => x == y,
        (Value::Str(x), Value::Str(y)) => x == y,
        (Value::Bin64(x), Value::Bin64(y)) => x == y,
        (Value::Bin32(x), Value::Bin32(y)) => x == y,
        (Value::File(x), Value::File(y)) => x == y,
        (Value::Enum(t1, n1), Value::Enum(t2, n2)) => t1 == t2 && n1 == n2,
        (Value::Array(x), Value::Array(y)) => {
            let xb = x.borrow();
            let yb = y.borrow();
            if xb.elems.len() != yb.elems.len() { return false; }
            xb.elems.iter().zip(yb.elems.iter()).all(|(a, b)| val_eq(&a.borrow(), &b.borrow()))
        }
        (Value::Set(x), Value::Set(y)) => {
            let xb = x.borrow();
            let yb = y.borrow();
            if xb.elems.len() != yb.elems.len() { return false; }
            xb.elems.iter().all(|e| yb.elems.iter().any(|f| val_eq(e, f)))
        }
        (Value::Struct(x), Value::Struct(y)) => {
            let xb = x.borrow();
            let yb = y.borrow();
            if xb.type_name != yb.type_name || xb.fields.len() != yb.fields.len() { return false; }
            xb.fields.iter().zip(yb.fields.iter()).all(|((n1, c1), (n2, c2))| n1 == n2 && val_eq(&c1.borrow(), &c2.borrow()))
        }
        (Value::Hash(x), Value::Hash(y)) => {
            let xb = x.borrow();
            let yb = y.borrow();
            if xb.entries.len() != yb.entries.len() { return false; }
            xb.entries.iter().all(|(k, v)| {
                yb.entries.iter().find(|(k2, _)| val_eq(k, k2)).map(|(_, v2)| val_eq(&v.borrow(), &v2.borrow())).unwrap_or(false)
            })
        }
        _ => false,
    }
}

pub fn deep_clone(v: &Value) -> Value {
    match v {
        Value::Array(a) => {
            let ab = a.borrow();
            let elems = ab.elems.iter().map(|c| Rc::new(RefCell::new(deep_clone(&c.borrow())))).collect();
            Value::Array(Rc::new(RefCell::new(ArrayVal { start: ab.start, elems, hint: ab.hint.clone() })))
        }
        Value::Hash(h) => {
            let hb = h.borrow();
            let entries = hb.entries.iter().map(|(k, c)| (deep_clone(k), Rc::new(RefCell::new(deep_clone(&c.borrow()))))).collect();
            Value::Hash(Rc::new(RefCell::new(HashVal { entries, key_hint: hb.key_hint.clone(), val_hint: hb.val_hint.clone() })))
        }
        Value::Struct(s) => {
            let sb = s.borrow();
            let fields = sb.fields.iter().map(|(n, c)| (n.clone(), Rc::new(RefCell::new(deep_clone(&c.borrow()))))).collect();
            Value::Struct(Rc::new(RefCell::new(StructVal { type_name: sb.type_name.clone(), fields })))
        }
        Value::Set(s) => {
            let sb = s.borrow();
            Value::Set(Rc::new(RefCell::new(SetVal { elems: sb.elems.iter().map(deep_clone).collect(), bit: sb.bit })))
        }
        other => other.clone(),
    }
}

pub fn make_array(start: Value, elems: Vec<Value>, elem_hint: &str) -> RtResult<Value> {
    let start_i = as_i64(&start).unwrap_or(1);
    let cells = elems.into_iter().map(|v| Rc::new(RefCell::new(deep_clone(&v)))).collect();
    Ok(Value::Array(Rc::new(RefCell::new(ArrayVal { start: start_i, elems: cells, hint: elem_hint.to_string() }))))
}
pub fn array_lit(elems: Vec<Value>, elem_hint: &str) -> RtResult<Value> {
    make_array(v_int(1), elems, elem_hint)
}
pub fn array_gen_range(start: Value, stop: Value, val: Value, elem_hint: &str) -> RtResult<Value> {
    let a = as_i64(&start).ok_or_else(range_err)?;
    let b = as_i64(&stop).ok_or_else(range_err)?;
    let n = if b >= a { b - a + 1 } else { 0 };
    let elems = (0..n).map(|_| deep_clone(&val)).collect();
    make_array(v_int(a), elems, elem_hint)
}
pub fn array_gen_len(start: Value, n: Value, val: Value, elem_hint: &str) -> RtResult<Value> {
    let a = as_i64(&start).ok_or_else(range_err)?;
    let count = as_i64(&n).ok_or_else(range_err)?;
    if count < 0 { return Err(range_err()); }
    let elems = (0..count).map(|_| deep_clone(&val)).collect();
    make_array(v_int(a), elems, elem_hint)
}
pub fn make_hash(key_hint: &str, val_hint: &str) -> Value {
    Value::Hash(Rc::new(RefCell::new(HashVal { entries: Vec::new(), key_hint: key_hint.to_string(), val_hint: val_hint.to_string() })))
}
pub fn make_struct(name: &str, fields: Vec<(&str, Cell)>) -> Value {
    let fs = fields.into_iter().map(|(n, c)| (n.to_string(), c)).collect();
    Value::Struct(Rc::new(RefCell::new(StructVal { type_name: name.to_string(), fields: fs })))
}
pub fn make_set_empty() -> Value {
    Value::Set(Rc::new(RefCell::new(SetVal { elems: Vec::new(), bit: false })))
}
fn set_add(elems: &mut Vec<Value>, v: &Value) {
    if !elems.iter().any(|e| val_eq(e, v)) {
        elems.push(deep_clone(v));
    }
}
pub fn make_set(elems: Vec<Value>) -> RtResult<Value> {
    let mut out: Vec<Value> = Vec::new();
    for e in elems {
        if let Value::Set(s) = &e {
            for x in &s.borrow().elems { set_add(&mut out, x); }
        } else {
            set_add(&mut out, &e);
        }
    }
    Ok(Value::Set(Rc::new(RefCell::new(SetVal { elems: out, bit: false }))))
}
pub fn set_buffer_char(_cell: &Cell, _v: &Value) -> RtResult<()> { Ok(()) }
pub fn hash_insert_unique(_c: &Cell, _k: Value, _v: Value) -> RtResult<()> { Ok(()) }
pub fn make_type_value(_n: &str) -> Value { Value::Void }
pub fn make_struct_element(_n: &str, _t: &str) -> Value { Value::Void }
pub fn make_program_empty() -> Value { Value::Void }
pub fn make_program(_e: Vec<Value>) -> Value { Value::Void }
pub fn register_json_name_map(_s: &str, _f: &str, _v: &Value) {}
pub fn make_set_flags(elems: Vec<Value>, flags: Vec<bool>) -> RtResult<Value> {
    let mut out: Vec<Value> = Vec::new();
    for (idx, e) in elems.into_iter().enumerate() {
        let flatten = flags.get(idx).copied().unwrap_or(true);
        if flatten {
            if let Value::Set(s) = &e {
                for x in &s.borrow().elems { set_add(&mut out, x); }
                continue;
            }
        }
        set_add(&mut out, &e);
    }
    Ok(Value::Set(Rc::new(RefCell::new(SetVal { elems: out, bit: false }))))
}
pub fn bigint_to_int_value(v: Value) -> RtResult<Value> { Ok(v) }
pub fn ord_of(v: &Value) -> RtResult<i64> {
    match v {
        Value::Bool(b) => Ok(if *b { 1 } else { 0 }),
        Value::Enum(_, o) => Ok(*o),
        Value::Char(c) => Ok(*c as i64),
        Value::Int(n) => Ok(*n),
        _ => Err(Signal::exn("TYPE_ERROR")),
    }
}
pub fn from_ord(template: &Value, n: i64) -> RtResult<Value> {
    match template {
        Value::Bool(_) => Ok(Value::Bool(n != 0)),
        Value::Enum(t, _) => Ok(Value::Enum(t.clone(), n)),
        Value::Char(_) => Ok(Value::Char(char::from_u32(n as u32).unwrap_or('\0'))),
        Value::Int(_) => Ok(Value::Int(n)),
        _ => Err(Signal::exn("TYPE_ERROR")),
    }
}
pub fn make_set_range(start: Value, end: Value) -> RtResult<Value> {
    let mut out = Vec::new();
    match (&start, &end) {
        (Value::Int(a), Value::Int(b)) => {
            let (a, b) = (*a, *b);
            if b >= a {
                let mut i = a;
                while i <= b { out.push(Value::Int(i)); i += 1; }
            }
        }
        (Value::Char(a), Value::Char(b)) => {
            let mut i = *a as u32;
            let eb = *b as u32;
            while i <= eb {
                if let Some(c) = char::from_u32(i) { out.push(Value::Char(c)); }
                i += 1;
            }
        }
        _ => return Err(type_err()),
    }
    Ok(Value::Set(Rc::new(RefCell::new(SetVal { elems: out, bit: false }))))
}

pub fn to_str(v: &Value) -> RtResult<String> {
    match v {
        Value::Void => Ok(String::new()),
        Value::Bool(b) => Ok(if *b { "TRUE".to_string() } else { "FALSE".to_string() }),
        Value::Int(n) | Value::BigInt(n) => Ok(n.to_string()),
        Value::Rational(n, d) => Ok(format!("{}/{}", n, d)),
        Value::Float(f) => Ok(format!("{}", f)),
        Value::Complex { re, im } => Ok(format!("{} + {}i", re, im)),
        Value::Char(c) => Ok(c.to_string()),
        Value::Str(s) => Ok(s.clone()),
        Value::Bin64(n) => Ok(format!("{}", n)),
        Value::Bin32(n) => Ok(format!("{}", n)),
        Value::Enum(n, i) => Ok(format!("{}#{}", n, i)),
        Value::Array(a) => {
            let ab = a.borrow();
            let parts: Vec<String> = ab.elems.iter().map(|c| to_str(&c.borrow()).unwrap_or_default()).collect();
            Ok(format!("[{}]", parts.join(", ")))
        }
        Value::Set(s) => {
            let sb = s.borrow();
            let parts: Vec<String> = sb.elems.iter().map(|v| to_str(v).unwrap_or_default()).collect();
            Ok(format!("{{{}}}", parts.join(", ")))
        }
        Value::Struct(s) => {
            let sb = s.borrow();
            let parts: Vec<String> = sb.fields.iter().map(|(n, c)| format!("{}: {}", n, to_str(&c.borrow()).unwrap_or_default())).collect();
            Ok(format!("{} {{{}}}", sb.type_name, parts.join(", ")))
        }
        Value::Hash(h) => Ok(format!("hash({})", h.borrow().entries.len())),
        Value::File(f) => Ok(f.clone()),
    }
}
pub fn display_str(v: &Value) -> RtResult<String> { to_str(v) }

pub fn value_kind(v: &Value) -> String {
    match v {
        Value::Void => "void".into(),
        Value::Bool(_) => "boolean".into(),
        Value::Int(_) => "integer".into(),
        Value::BigInt(_) => "bigInteger".into(),
        Value::Rational(..) => "rational".into(),
        Value::Float(_) => "float".into(),
        Value::Complex { .. } => "complex".into(),
        Value::Char(_) => "char".into(),
        Value::Str(_) => "string".into(),
        Value::Array(_) => "array".into(),
        Value::Hash(_) => "hash".into(),
        Value::Struct(s) => format!("struct:{}", s.borrow().type_name),
        Value::Set(_) => "set".into(),
        Value::Bin64(_) => "bin64".into(),
        Value::Bin32(_) => "bin32".into(),
        Value::File(_) => "file".into(),
        Value::Enum(..) => "enum".into(),
    }
}

pub fn matches_type(v: &Value, ty: &str) -> bool {
    let ty = ty.trim();
    if let Some(rest) = ty.strip_prefix("struct:") {
        return match v { Value::Struct(s) => s.borrow().type_name == rest, _ => false };
    }
    if ty == "array" || ty.starts_with("array ") {
        return match v {
            Value::Array(a) => {
                let hint = &a.borrow().hint;
                if ty == "array" { true } else {
                    let elem = ty[6..].trim();
                    hint == elem || hint == &format!("struct:{}", elem) || hint.is_empty()
                }
            }
            _ => false,
        };
    }
    if ty == "set" || ty == "bitset" { return matches!(v, Value::Set(_)); }
    if ty == "hash" || ty.starts_with("hash") { return matches!(v, Value::Hash(_)); }
    match ty {
        "void" => matches!(v, Value::Void),
        "boolean" => matches!(v, Value::Bool(_)),
        "integer" => matches!(v, Value::Int(_)),
        "bigInteger" => matches!(v, Value::BigInt(_)),
        "rational" | "bigRational" => matches!(v, Value::Rational(..)),
        "float" => matches!(v, Value::Float(_)),
        "complex" => matches!(v, Value::Complex { .. }),
        "char" => matches!(v, Value::Char(_)),
        "string" => matches!(v, Value::Str(_)),
        "bin64" => matches!(v, Value::Bin64(_)),
        "bin32" => matches!(v, Value::Bin32(_)),
        "file" | "text" => matches!(v, Value::File(_)),
        other => match v { Value::Struct(s) => s.borrow().type_name == other, _ => false },
    }
}

pub fn default_value(type_name: &str) -> RtResult<Value> {
    if type_name.starts_with("array") {
        return make_array(v_int(1), Vec::new(), type_name[5..].trim());
    }
    if type_name.starts_with("hash") {
        return Ok(make_hash("", ""));
    }
    match type_name {
        "integer" => Ok(v_int(0)),
        "float" => Ok(v_float(0.0)),
        "boolean" => Ok(v_bool(false)),
        "char" => Ok(v_char(' ')),
        "string" => Ok(v_string("")),
        "bigInteger" => Ok(Value::BigInt(0)),
        "rational" | "bigRational" => Ok(Value::Rational(0, 1)),
        "complex" => Ok(Value::Complex { re: 0.0, im: 0.0 }),
        "bin64" => Ok(v_bin64(0)),
        "bin32" => Ok(v_bin32(0)),
        "set" | "bitset" => Ok(make_set_empty()),
        "hash" => Ok(make_hash("", "")),
        "array" => make_array(v_int(1), Vec::new(), ""),
        "void" => Ok(v_void()),
        "time" | "duration" | "color" | "point" => Ok(v_int(0)),
        "file" | "text" | "PRIMITIVE_FILE" => Ok(Value::File("stdout".into())),
        other => Err(Signal::Exn(format!("UNKNOWN_TYPE:{}", other))),
    }
}

pub fn const_value(name: &str) -> RtResult<Value> {
    match name {
        "TRUE" => Ok(v_bool(true)),
        "FALSE" => Ok(v_bool(false)),
        "PI" => Ok(v_float(std::f64::consts::PI)),
        "E" => Ok(v_float(std::f64::consts::E)),
        "INFINITY" => Ok(v_float(f64::INFINITY)),
        "NaN" => Ok(v_float(f64::NAN)),
        "EMPTY_SET" => Ok(make_set_empty()),
        "NIL" => Ok(v_void()),
        "STD_OUT" => Ok(Value::File("stdout".into())),
        "STD_ERR" => Ok(Value::File("stderr".into())),
        "STD_IN" | "KEYBOARD" | "GRAPH_KEYBOARD" => Ok(Value::File("stdin".into())),
        "STD_NULL" | "CLIB_NULL_FILE" | "NULL" => Ok(v_void()),
        "PROGRAM" => Ok(v_string("program")),
        "integer.first" => Ok(v_int(i64::MIN)),
        "integer.last" => Ok(v_int(i64::MAX)),
        "integer" => Ok(v_int(0)),
        "float.first" => Ok(v_float(-f64::MAX)),
        "float.last" => Ok(v_float(f64::MAX)),
        "char.first" => Ok(v_char('\0')),
        "char.last" => Ok(v_char('\u{10ffff}')),
        n if n.ends_with("_ERROR") => Ok(v_string(n)),
        other => Err(Signal::Exn(format!("UNKNOWN_CONSTANT:{}", other))),
    }
}

fn cmp_vals(a: &Value, b: &Value) -> Option<std::cmp::Ordering> {
    if let (Some(x), Some(y)) = (as_f64(a), as_f64(b)) {
        return x.partial_cmp(&y);
    }
    match (a, b) {
        (Value::Str(x), Value::Str(y)) => Some(x.cmp(y)),
        (Value::Char(x), Value::Char(y)) => Some(x.cmp(y)),
        (Value::Bool(x), Value::Bool(y)) => Some(x.cmp(y)),
        _ => None,
    }
}

fn floor_div(a: i64, b: i64) -> Option<i64> {
    if b == 0 { return None; }
    let q = a / b;
    let r = a % b;
    if r != 0 && ((a < 0) != (b < 0)) { Some(q - 1) } else { Some(q) }
}
fn ceil_div(a: i64, b: i64) -> Option<i64> {
    if b == 0 { return None; }
    let q = a / b;
    let r = a % b;
    if r != 0 && ((a < 0) == (b < 0)) { Some(q + 1) } else { Some(q) }
}

fn contains(v: &Value, item: &Value) -> RtResult<bool> {
    match v {
        Value::Set(s) => Ok(s.borrow().elems.iter().any(|e| val_eq(e, item))),
        Value::Hash(h) => Ok(h.borrow().entries.iter().any(|(k, _)| val_eq(k, item))),
        Value::Array(a) => Ok(a.borrow().elems.iter().any(|c| val_eq(&c.borrow(), item))),
        Value::Str(s) => match item {
            Value::Char(c) => Ok(s.contains(*c)),
            Value::Str(sub) => Ok(s.contains(sub.as_str())),
            _ => Err(type_err()),
        },
        _ => Err(type_err()),
    }
}

pub fn op_bin(op: &str, a: Value, b: Value) -> RtResult<Value> {
    match op {
        "in" => return Ok(v_bool(contains(&b, &a)?)),
        "not in" => return Ok(v_bool(!contains(&b, &a)?)),
        "=" => return Ok(v_bool(val_eq(&a, &b))),
        "<>" => return Ok(v_bool(!val_eq(&a, &b))),
        "<" | ">" | "<=" | ">=" => {
            let ord = cmp_vals(&a, &b).ok_or_else(type_err)?;
            let r = match op {
                "<" => ord == std::cmp::Ordering::Less,
                ">" => ord == std::cmp::Ordering::Greater,
                "<=" => ord != std::cmp::Ordering::Greater,
                _ => ord != std::cmp::Ordering::Less,
            };
            return Ok(v_bool(r));
        }
        "and" => return Ok(v_bool(as_bool(&a)? && as_bool(&b)?)),
        "or" => return Ok(v_bool(as_bool(&a)? || as_bool(&b)?)),
        "xor" => return Ok(v_bool(as_bool(&a)? ^ as_bool(&b)?)),
        "<&" => {
            let x = to_str(&a)?;
            let y = to_str(&b)?;
            return Ok(v_string(&format!("{}{}", x, y)));
        }
        "&" => {
            if let (Value::Str(x), Value::Str(y)) = (&a, &b) {
                return Ok(v_string(&format!("{}{}", x, y)));
            }
            if let (Value::Char(x), Value::Char(y)) = (&a, &b) {
                return Ok(v_string(&format!("{}{}", x, y)));
            }
            if let (Value::Array(x), Value::Array(y)) = (&a, &b) {
                let mut elems: Vec<Value> = x.borrow().elems.iter().map(|c| c.borrow().clone()).collect();
                elems.extend(y.borrow().elems.iter().map(|c| c.borrow().clone()));
                let hint = x.borrow().hint.clone();
                return make_array(v_int(1), elems, &hint);
            }
            if let (Value::Set(x), Value::Set(y)) = (&a, &b) {
                let mut out: Vec<Value> = Vec::new();
                for e in &x.borrow().elems {
                    if y.borrow().elems.iter().any(|f| val_eq(e, f)) { set_add(&mut out, e); }
                }
                return Ok(Value::Set(Rc::new(RefCell::new(SetVal { elems: out, bit: false }))));
            }
            return Err(type_err());
        }
        "|" => {
            if let (Value::Set(x), Value::Set(y)) = (&a, &b) {
                let mut out: Vec<Value> = Vec::new();
                for e in &x.borrow().elems { set_add(&mut out, e); }
                for e in &y.borrow().elems { set_add(&mut out, e); }
                return Ok(Value::Set(Rc::new(RefCell::new(SetVal { elems: out, bit: false }))));
            }
            if let (Some(x), Some(y)) = (as_i64(&a), as_i64(&b)) { return Ok(v_int(x | y)); }
            return Err(type_err());
        }
        "><" => {
            if let (Value::Set(x), Value::Set(y)) = (&a, &b) {
                let mut out: Vec<Value> = Vec::new();
                for e in &x.borrow().elems { if !y.borrow().elems.iter().any(|f| val_eq(e, f)) { set_add(&mut out, e); } }
                for e in &y.borrow().elems { if !x.borrow().elems.iter().any(|f| val_eq(e, f)) { set_add(&mut out, e); } }
                return Ok(Value::Set(Rc::new(RefCell::new(SetVal { elems: out, bit: false }))));
            }
            if let (Some(x), Some(y)) = (as_i64(&a), as_i64(&b)) { return Ok(v_int(x ^ y)); }
            return Err(type_err());
        }
        "times" => {
            let n = as_i64(&a).ok_or_else(type_err)?;
            if n < 0 { return Err(range_err()); }
            let hint = match &b { Value::Struct(s) => format!("struct:{}", s.borrow().type_name), _ => value_kind(&b) };
            let elems = (0..n).map(|_| deep_clone(&b)).collect();
            return make_array(v_int(1), elems, &hint);
        }
        "<<" | ">>" => {
            let x = as_i64(&a).ok_or_else(type_err)?;
            let y = as_i64(&b).ok_or_else(type_err)?;
            let r = if op == "<<" { x.wrapping_shl(y as u32) } else { x.wrapping_shr(y as u32) };
            return Ok(v_int(r));
        }
        "div" | "rem" | "mdiv" | "mod" | "ceilDiv" => {
            let x = as_i64(&a).ok_or_else(type_err)?;
            let y = as_i64(&b).ok_or_else(type_err)?;
            if y == 0 { return Err(num_err()); }
            let r = match op {
                "div" => x / y,
                "rem" => x % y,
                "mdiv" => floor_div(x, y).ok_or_else(num_err)?,
                "mod" => {
                    let q = floor_div(x, y).ok_or_else(num_err)?;
                    x - q * y
                }
                _ => ceil_div(x, y).ok_or_else(num_err)?,
            };
            return Ok(v_int(r));
        }
        "**" => {
            let x = as_i64(&a).ok_or_else(type_err)?;
            let y = as_i64(&b).ok_or_else(type_err)?;
            if y < 0 { return Ok(v_float((x as f64).powf(y as f64))); }
            return Ok(v_int(x.wrapping_pow(y as u32)));
        }
        "+" | "-" | "*" | "/" => {
            if let (Value::Str(x), _) = (&a, &b) {
                if op == "+" {
                    let y = to_str(&b)?;
                    return Ok(v_string(&format!("{}{}", x, y)));
                }
            }
            if (matches!(a, Value::Float(_)) || matches!(b, Value::Float(_)) || op == "/") && !matches!(a, Value::Char(_)) && !matches!(b, Value::Char(_)) {
                let x = as_f64(&a).ok_or_else(type_err)?;
                let y = as_f64(&b).ok_or_else(type_err)?;
                if op == "/" && y == 0.0 { return Err(num_err()); }
                let r = match op { "+" => x + y, "-" => x - y, "*" => x * y, _ => x / y };
                if op != "/" && (matches!(a, Value::Int(_) | Value::BigInt(_)) && matches!(b, Value::Int(_) | Value::BigInt(_))) {
                    return Ok(v_int(r as i64));
                }
                return Ok(v_float(r));
            }
            let x = as_i64(&a).ok_or_else(type_err)?;
            let y = as_i64(&b).ok_or_else(type_err)?;
            let r = match op {
                "+" => x.checked_add(y).ok_or_else(|| Signal::Exn("OVERFLOW_ERROR".into()))?,
                "-" => x.checked_sub(y).ok_or_else(|| Signal::Exn("OVERFLOW_ERROR".into()))?,
                "*" => x.checked_mul(y).ok_or_else(|| Signal::Exn("OVERFLOW_ERROR".into()))?,
                _ => return Err(type_err()),
            };
            return Ok(v_int(r));
        }
        "lpad" | "rpad" => {
            let s = to_str(&a)?;
            let w = as_i64(&b).ok_or_else(type_err)? as usize;
            let pad = if op == "lpad" { " " } else { " " };
            if s.len() >= w { return Ok(v_string(&s)); }
            if op == "lpad" { return Ok(v_string(&format!("{}{}", pad.repeat(w - s.len()), s))); }
            return Ok(v_string(&format!("{}{}", s, pad.repeat(w - s.len()))));
        }
        _ => {}
    }
    Err(Signal::Exn(format!("UNKNOWN_OP:{}", op)))
}

pub fn op_un(op: &str, a: Value) -> RtResult<Value> {
    match op {
        "+" => Ok(a),
        "-" => match a {
            Value::Int(n) => Ok(v_int(-n)),
            Value::BigInt(n) => Ok(Value::BigInt(-n)),
            Value::Float(f) => Ok(v_float(-f)),
            _ => Err(type_err()),
        },
        "not" => Ok(v_bool(!as_bool(&a)?)),
        "~" => match a {
            Value::Bin64(n) => Ok(v_bin64(!n)),
            Value::Bin32(n) => Ok(v_bin32(!n)),
            Value::Int(n) => Ok(v_int(!n)),
            _ => Err(type_err()),
        },
        "!" => {
            let n = as_i64(&a).ok_or_else(type_err)?;
            if n < 0 { return Err(range_err()); }
            let mut r: i64 = 1;
            for i in 2..=n { r = r.checked_mul(i).ok_or_else(|| Signal::Exn("OVERFLOW_ERROR".into()))?; }
            Ok(v_int(r))
        }
        "conj" => match a {
            Value::Complex { re, im } => Ok(Value::Complex { re, im: -im }),
            _ => Err(type_err()),
        },
        _ => Err(Signal::Exn(format!("UNKNOWN_OP:{}", op))),
    }
}

pub fn assign_op(cell: &Cell, op: &str, rhs: Value) -> RtResult<()> {
    if op == ":=" {
        set(cell, rhs);
        return Ok(());
    }
    let base_op = op.strip_suffix(":=").ok_or_else(|| Signal::Exn(format!("BAD_ASSIGN_OP:{}", op)))?;
    let old = read(cell);
    if base_op == "&" {
        if matches!(old, Value::Str(_)) {
            let mut s = to_str(&old)?;
            match &rhs {
                Value::Str(t) => s.push_str(t),
                Value::Char(c) => s.push(*c),
                _ => s.push_str(&to_str(&rhs)?),
            }
            set(cell, v_string(&s));
            return Ok(());
        }
        if let Value::Array(a) = &old {
            let ab = a.borrow();
            let mut elems: Vec<Value> = ab.elems.iter().map(|c| c.borrow().clone()).collect();
            let hint = ab.hint.clone();
            drop(ab);
            match &rhs {
                Value::Array(rhs_a) => {
                    for c in &rhs_a.borrow().elems {
                        elems.push(c.borrow().clone());
                    }
                }
                _ => elems.push(rhs),
            }
            let nv = make_array(v_int(1), elems, &hint)?;
            set(cell, nv);
            return Ok(());
        }
        let combined = op_bin("&", old, rhs)?;
        set(cell, combined);
        return Ok(());
    }
    let combined = op_bin(base_op, old, rhs)?;
    set(cell, combined);
    Ok(())
}

pub fn at_assign(cell: &Cell, key: Value, rhs: Value) -> RtResult<()> {
    let target = read(cell);
    match &target {
        Value::Hash(h) => {
            let hc = h.clone();
            let mut hb = hc.borrow_mut();
            if let Some((_, c)) = hb.entries.iter().find(|(k, _)| val_eq(k, &key)) {
                set(c, rhs);
            } else {
                let c = cell_new(rhs);
                hb.entries.push((deep_clone(&key), c));
            }
            Ok(())
        }
        Value::Array(a) => {
            let ac = a.clone();
            let mut ab = ac.borrow_mut();
            let idx = match &key { Value::Int(n) => *n, _ => return Err(idx_err()) };
            let pos = idx - ab.start;
            if pos < 0 || pos as usize >= ab.elems.len() { return Err(idx_err()); }
            set(&ab.elems[pos as usize], rhs);
            Ok(())
        }
        _ => Err(type_err()),
    }
}

pub fn field_get(base: &Value, name: &str) -> RtResult<Value> {
    match base {
        Value::Struct(s) => {
            let sb = s.borrow();
            for (n, c) in &sb.fields {
                if n == name { return Ok(c.borrow().clone()); }
            }
            Err(Signal::Exn(format!("FIELD_ERROR:{}", name)))
        }
        Value::Complex { re, im } => match name {
            "re" => Ok(v_float(*re)),
            "im" => Ok(v_float(*im)),
            _ => Err(Signal::Exn(format!("FIELD_ERROR:{}", name))),
        },
        _ => Err(Signal::Exn(format!("FIELD_ERROR:{}", name))),
    }
}

pub fn field_cell(base: &Cell, name: &str) -> RtResult<Cell> {
    let b = base.borrow();
    match &*b {
        Value::Struct(s) => {
            let sb = s.borrow();
            for (n, c) in &sb.fields {
                if n == name { return Ok(c.clone()); }
            }
            Err(Signal::Exn(format!("FIELD_ERROR:{}", name)))
        }
        _ => Err(Signal::Exn(format!("FIELD_ERROR:{}", name))),
    }
}

pub fn index_get(base: &Value, idx: Value) -> RtResult<Value> {
    match base {
        Value::Array(a) => {
            let ab = a.borrow();
            let i = as_i64(&idx).ok_or_else(idx_err)?;
            let pos = i - ab.start;
            if pos < 0 || pos as usize >= ab.elems.len() { return Err(idx_err()); }
            let out = ab.elems[pos as usize].borrow().clone();
            Ok(out)
        }
        Value::Str(s) => {
            let i = as_i64(&idx).ok_or_else(idx_err)?;
            if i < 1 { return Err(idx_err()); }
            let ch = s.chars().nth((i - 1) as usize).ok_or_else(idx_err)?;
            Ok(v_char(ch))
        }
        Value::Hash(h) => {
            let hb = h.borrow();
            for (k, c) in &hb.entries {
                if val_eq(k, &idx) { return Ok(c.borrow().clone()); }
            }
            Err(idx_err())
        }
        Value::Struct(s) => {
            let name = match idx { Value::Str(x) => x, _ => return Err(idx_err()) };
            let sb = s.borrow();
            for (n, c) in &sb.fields {
                if *n == name { return Ok(c.borrow().clone()); }
            }
            Err(idx_err())
        }
        _ => Err(type_err()),
    }
}

pub fn index_cell(base: &Cell, idx: Value) -> RtResult<Cell> {
    let b = base.borrow();
    match &*b {
        Value::Array(a) => {
            let ac = a.clone();
            drop(b);
            let ab = ac.borrow();
            let i = as_i64(&idx).ok_or_else(idx_err)?;
            let pos = i - ab.start;
            if pos < 0 || pos as usize >= ab.elems.len() { return Err(idx_err()); }
            Ok(ab.elems[pos as usize].clone())
        }
        Value::Hash(h) => {
            let hc = h.clone();
            drop(b);
            let hb = hc.borrow();
            for (k, c) in &hb.entries {
                if val_eq(k, &idx) { return Ok(c.clone()); }
            }
            Err(idx_err())
        }
        _ => Err(type_err()),
    }
}

pub fn slice_get(base: &Value, kind: &str, start: Option<Value>, end: Option<Value>, length: Option<Value>) -> RtResult<Value> {
    match base {
        Value::Array(a) => {
            let ab = a.borrow();
            let len = ab.elems.len() as i64;
            let max_idx = ab.start + len - 1;
            let lo = match &start { Some(v) => as_i64(v).ok_or_else(idx_err)?, None => ab.start };
            let hi = match kind {
                ".." => match &end {
                    Some(v) => as_i64(v).ok_or_else(idx_err)?,
                    None => max_idx,
                },
                "len" | "fixLen" => {
                    let n = match &length { Some(v) => as_i64(v).ok_or_else(idx_err)?, None => 0 };
                    if n == 0 { lo - 1 } else { lo + n - 1 }
                }
                _ => return Err(type_err()),
            };
            let mut elems = Vec::new();
            if hi >= lo {
                for i in lo..=hi {
                    let pos = i - ab.start;
                    if pos < 0 || pos >= len { return Err(idx_err()); }
                    elems.push(ab.elems[pos as usize].borrow().clone());
                }
            } else if lo < ab.start || lo > max_idx + 1 {
                return Err(idx_err());
            }
            let hint = ab.hint.clone();
            drop(ab);
            make_array(v_int(1), elems, &hint)
        }
        Value::Str(s) => {
            let chars: Vec<char> = s.chars().collect();
            let len = chars.len() as i64;
            let lo = match &start { Some(v) => as_i64(v).ok_or_else(idx_err)?, None => 1 };
            let hi = match kind {
                ".." => match &end { Some(v) => as_i64(v).ok_or_else(idx_err)?, None => len },
                "len" | "fixLen" => {
                    let n = match &length { Some(v) => as_i64(v).ok_or_else(idx_err)?, None => 0 };
                    if n == 0 { lo - 1 } else { lo + n - 1 }
                }
                _ => return Err(type_err()),
            };
            let mut out = String::new();
            if hi >= lo {
                for i in lo..=hi {
                    if i < 1 || i > len { return Err(idx_err()); }
                    out.push(chars[(i - 1) as usize]);
                }
            } else if lo < 1 || lo > len + 1 {
                return Err(idx_err());
            }
            Ok(v_string(&out))
        }
        _ => Err(type_err()),
    }
}

pub fn iterate_values(v: &Value) -> RtResult<Vec<Value>> {
    match v {
        Value::Array(a) => Ok(a.borrow().elems.iter().map(|c| c.borrow().clone()).collect()),
        Value::Str(s) => Ok(s.chars().map(v_char).collect()),
        Value::Hash(h) => Ok(h.borrow().entries.iter().map(|(_, c)| c.borrow().clone()).collect()),
        Value::Set(s) => Ok(s.borrow().elems.clone()),
        _ => Err(type_err()),
    }
}
pub fn iterate_keys(v: &Value) -> RtResult<Vec<Value>> {
    match v {
        Value::Array(a) => {
            let ab = a.borrow();
            Ok((0..ab.elems.len() as i64).map(|i| v_int(ab.start + i)).collect())
        }
        Value::Str(s) => Ok((1..=s.chars().count() as i64).map(v_int).collect()),
        Value::Hash(h) => Ok(h.borrow().entries.iter().map(|(k, _)| k.clone()).collect()),
        Value::Set(s) => Ok(s.borrow().elems.clone()),
        _ => Err(type_err()),
    }
}
pub fn iterate_pairs(v: &Value) -> RtResult<Vec<(Value, Value)>> {
    match v {
        Value::Array(a) => {
            let ab = a.borrow();
            Ok(ab.elems.iter().enumerate().map(|(i, c)| (c.borrow().clone(), v_int(ab.start + i as i64))).collect())
        }
        Value::Str(s) => Ok(s.chars().enumerate().map(|(i, c)| (v_char(c), v_int(i as i64 + 1))).collect()),
        Value::Hash(h) => Ok(h.borrow().entries.iter().map(|(k, c)| (c.borrow().clone(), k.clone())).collect()),
        Value::Set(s) => Ok(s.borrow().elems.iter().map(|e| (e.clone(), e.clone())).collect()),
        _ => Err(type_err()),
    }
}

pub enum Arg {
    Val(Value),
    Cell(Cell),
}
impl Arg {
    pub fn read(&self) -> Value {
        match self {
            Arg::Val(v) => v.clone(),
            Arg::Cell(c) => c.borrow().clone(),
        }
    }
    pub fn is_cell(&self) -> bool { matches!(self, Arg::Cell(_)) }
}

pub struct Vm {
    pub args: Vec<String>,
}
impl Vm {
    pub fn new() -> Vm { Vm { args: Vec::new() } }
    pub fn set_args(&mut self, args: Vec<String>) { self.args = args; }
}

fn cell_of_arg(a: &Arg) -> Option<Cell> {
    match a { Arg::Cell(c) => Some(c.clone()), Arg::Val(v) => Some(cell_new(v.clone())) }
}

pub fn call_builtin(vm: &mut Vm, name: &str, args: Vec<Arg>) -> RtResult<Value> {
    match name {
        "writeln" => {
            let mut out = String::new();
            for a in &args { out.push_str(&display_str(&a.read())?); }
            println!("{}", out);
            Ok(v_void())
        }
        "write" => {
            let mut out = String::new();
            for a in &args { out.push_str(&display_str(&a.read())?); }
            print!("{}", out);
            Ok(v_void())
        }
        "str" => {
            let v = args.get(0).map(|a| a.read()).unwrap_or(v_void());
            Ok(v_string(&to_str(&v)?))
        }
        "length" => {
            let v = args.get(0).ok_or_else(type_err)?.read();
            match v {
                Value::Array(a) => Ok(v_int(a.borrow().elems.len() as i64)),
                Value::Str(s) => Ok(v_int(s.chars().count() as i64)),
                Value::Hash(h) => Ok(v_int(h.borrow().entries.len() as i64)),
                Value::Set(s) => Ok(v_int(s.borrow().elems.len() as i64)),
                _ => Err(type_err()),
            }
        }
        "integer" => {
            let v = args.get(0).ok_or_else(type_err)?.read();
            match v {
                Value::Int(n) | Value::BigInt(n) => Ok(v_int(n)),
                Value::Float(f) => Ok(v_int(f as i64)),
                Value::Str(s) => s.trim().parse::<i64>().map(v_int).map_err(|_| Signal::Exn("NUMERIC_ERROR".into())),
                Value::Char(c) => Ok(v_int(c as i64)),
                _ => Err(type_err()),
            }
        }
        "bigInteger" => {
            let v = args.get(0).ok_or_else(type_err)?.read();
            let n = match v { Value::Int(n) => n, Value::Str(s) => s.trim().parse::<i64>().unwrap_or(0), _ => 0 };
            Ok(Value::BigInt(n))
        }
        "float" | "flt" => {
            let v = args.get(0).ok_or_else(type_err)?.read();
            match v {
                Value::Int(n) => Ok(v_float(n as f64)),
                Value::Float(f) => Ok(v_float(f)),
                Value::Str(s) => s.trim().parse::<f64>().map(v_float).map_err(|_| Signal::Exn("NUMERIC_ERROR".into())),
                _ => Err(type_err()),
            }
        }
        "char" | "chr" => {
            let v = args.get(0).ok_or_else(type_err)?.read();
            match v {
                Value::Int(n) => char::from_u32(n as u32).map(v_char).ok_or_else(range_err),
                Value::Char(c) => Ok(v_char(c)),
                _ => Err(type_err()),
            }
        }
        "ord" => {
            let v = args.get(0).ok_or_else(type_err)?.read();
            match v { Value::Char(c) => Ok(v_int(c as i64)), _ => Err(type_err()) }
        }
        "abs" => {
            let v = args.get(0).ok_or_else(type_err)?.read();
            match v {
                Value::Int(n) => Ok(v_int(n.abs())),
                Value::Float(f) => Ok(v_float(f.abs())),
                Value::BigInt(n) => Ok(Value::BigInt(n.abs())),
                _ => Err(type_err()),
            }
        }
        "min" | "max" => {
            let a = args.get(0).ok_or_else(type_err)?.read();
            let b = args.get(1).ok_or_else(type_err)?.read();
            let ord = cmp_vals(&a, &b).ok_or_else(type_err)?;
            let take_a = if name == "min" { ord != std::cmp::Ordering::Greater } else { ord != std::cmp::Ordering::Less };
            Ok(if take_a { a } else { b })
        }
        "odd" => {
            let v = args.get(0).ok_or_else(type_err)?.read();
            Ok(v_bool(as_i64(&v).ok_or_else(type_err)? % 2 != 0))
        }
        "succ" | "pred" => {
            let v = args.get(0).ok_or_else(type_err)?.read();
            let d = if name == "succ" { 1 } else { -1 };
            match v {
                Value::Int(n) => Ok(v_int(n + d)),
                Value::Char(c) => char::from_u32((c as i64 + d) as u32).map(v_char).ok_or_else(range_err),
                _ => Err(type_err()),
            }
        }
        "incr" | "decr" => {
            let a = args.get(0).ok_or_else(type_err)?;
            if let Arg::Cell(c) = a {
                let old = read(c);
                let d = if name == "incr" { 1 } else { -1 };
                match old {
                    Value::Int(n) => { set(c, v_int(n + d)); return Ok(v_void()); }
                    Value::Float(f) => { set(c, v_float(f + d as f64)); return Ok(v_void()); }
                    _ => return Err(type_err()),
                }
            }
            Err(type_err())
        }
        "exit" => {
            let code = match args.get(0).map(|a| a.read()) {
                Some(Value::Int(n)) => n as i32,
                Some(Value::Bool(b)) => if b { 0 } else { 1 },
                _ => 0,
            };
            Err(Signal::Exit(code))
        }
        "sqrt" => {
            let v = as_f64(&args.get(0).ok_or_else(type_err)?.read()).ok_or_else(type_err)?;
            Ok(v_float(v.sqrt()))
        }
        "sin" | "cos" | "tan" | "exp" | "ln" | "log" | "floor" | "ceil" => {
            let x = as_f64(&args.get(0).ok_or_else(type_err)?.read()).ok_or_else(type_err)?;
            let r = match name {
                "sin" => x.sin(), "cos" => x.cos(), "tan" => x.tan(),
                "exp" => x.exp(), "ln" | "log" => x.ln(),
                "floor" => x.floor(), _ => x.ceil(),
            };
            Ok(v_float(r))
        }
        "ignore" => Ok(v_void()),
        "getenv" => {
            let name = to_str(&args.get(0).ok_or_else(type_err)?.read())?;
            Ok(v_string(&std::env::var(name).unwrap_or_default()))
        }
        "rand" => {
            let lo = args.get(0).map(|a| as_i64(&a.read()).unwrap_or(0)).unwrap_or(0);
            Ok(v_int(lo))
        }
        "keys" => {
            let v = args.get(0).ok_or_else(type_err)?.read();
            let ks = iterate_keys(&v)?;
            make_array(v_int(1), ks, "")
        }
        "values" => {
            let v = args.get(0).ok_or_else(type_err)?.read();
            let vs = iterate_values(&v)?;
            make_array(v_int(1), vs, "")
        }
        "tail" => {
            let s = to_str(&args.get(0).ok_or_else(type_err)?.read())?;
            let mut it = s.chars();
            it.next();
            Ok(v_string(&it.collect::<String>()))
        }
        "reverse" => {
            let v = args.get(0).ok_or_else(type_err)?.read();
            match v {
                Value::Str(s) => Ok(v_string(&s.chars().rev().collect::<String>())),
                Value::Array(a) => {
                    let ab = a.borrow();
                    let mut elems: Vec<Value> = ab.elems.iter().map(|c| c.borrow().clone()).collect();
                    elems.reverse();
                    let hint = ab.hint.clone();
                    drop(ab);
                    make_array(v_int(1), elems, &hint)
                }
                _ => Err(type_err()),
            }
        }
        "incl" => {
            let a = args.get(0).ok_or_else(type_err)?;
            let item = args.get(1).ok_or_else(type_err)?.read();
            if let Arg::Cell(c) = a {
                let old = read(c);
                if let Value::Set(s) = old {
                    let mut elems = s.borrow().elems.clone();
                    set_add(&mut elems, &item);
                    set(c, Value::Set(Rc::new(RefCell::new(SetVal { elems, bit: false }))));
                    return Ok(v_void());
                }
            }
            Err(type_err())
        }
        _ => Err(Signal::Exn(format!("UNKNOWN_BUILTIN:{}", name))),
    }
}
