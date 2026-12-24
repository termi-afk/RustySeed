//! Core value model: `Signal`, `Value`, containers, cells, deep cloning, equality/ordering.

use crate::io::FileVal;
use indexmap::IndexMap;
use num_bigint::BigInt;
use num_rational::BigRational;
use num_traits::{ToPrimitive, Zero};
use std::cell::RefCell;
use std::cmp::Ordering;
use std::collections::BTreeSet;
use std::fmt;
use std::hash::{Hash, Hasher};
use std::rc::Rc;

pub type RtResult<T> = Result<T, Signal>;

#[derive(Debug, Clone, PartialEq)]
pub enum Signal {
    Exn(String),
    Exit(i32),
}

impl Signal {
    pub fn exn(name: &str) -> Signal {
        Signal::Exn(name.to_string())
    }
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
    /// Set when the array is indexed by characters (array [char] ...).
    pub start_char: Option<char>,
}

impl ArrayVal {
    pub fn len(&self) -> i64 {
        self.elems.len() as i64
    }
    pub fn is_empty(&self) -> bool {
        self.elems.is_empty()
    }
    pub fn max_idx(&self) -> i64 {
        self.start + self.elems.len() as i64 - 1
    }
    pub fn start_char(&self) -> Option<char> {
        self.start_char
    }
    pub fn min_idx_value(&self) -> Value {
        match self.start_char {
            Some(c) => Value::Char(c),
            None => Value::Int(self.start),
        }
    }
    pub fn max_idx_value(&self) -> Value {
        match self.start_char {
            Some(c) => {
                if self.elems.is_empty() {
                    Value::Char(c)
                } else {
                    Value::Char(char::from_u32((c as u32).saturating_add(self.elems.len() as u32 - 1)).unwrap_or(c))
                }
            }
            None => Value::Int(self.max_idx()),
        }
    }
    /// Convert an index value (Int or Char) to the relative element offset.
    pub fn offset_of(&self, idx: &Value) -> Option<i64> {
        let pos: i64 = match (idx, self.start_char) {
            (Value::Int(n), None) => *n,
            (Value::Char(c), Some(_)) => *c as i64,
            (Value::Char(c), None) => *c as i64,
            (Value::Int(n), Some(_)) => *n,
            (Value::Bool(b), _) => *b as i64,
            (Value::Enum(_, o), _) => *o,
            _ => return None,
        };
        let off = pos - self.start;
        if off < 0 || off >= self.elems.len() as i64 {
            None
        } else {
            Some(off)
        }
    }
}

/// Hash key wrapper (structural equality / hashing of a `Value`).
#[derive(Debug, Clone)]
pub struct HKey(pub Value);

impl PartialEq for HKey {
    fn eq(&self, o: &HKey) -> bool {
        values_eq(&self.0, &o.0)
    }
}
impl Eq for HKey {}
impl Hash for HKey {
    fn hash<H: Hasher>(&self, h: &mut H) {
        hash_value(&self.0, h)
    }
}

pub fn hash_value<H: Hasher>(v: &Value, h: &mut H) {
    match v {
        Value::Void => 0u8.hash(h),
        Value::Bool(b) => b.hash(h),
        Value::Int(n) => n.hash(h),
        Value::BigInt(b) => match b.to_i64() {
            Some(n) => n.hash(h),
            None => b.hash(h),
        },
        Value::Rational(r) => {
            r.numer().hash(h);
            r.denom().hash(h);
        }
        Value::Float(f) => f.to_bits().hash(h),
        Value::Complex { re, im } => {
            re.to_bits().hash(h);
            im.to_bits().hash(h);
        }
        Value::Char(c) => c.hash(h),
        Value::Str(s) => s.hash(h),
        Value::Array(a) => {
            for e in a.borrow().elems.iter() {
                hash_value(&e.borrow(), h);
            }
        }
        Value::Hash(x) => (x.borrow().map.len()).hash(h),
        Value::Struct(s) => {
            for (_, c) in s.borrow().fields.iter() {
                hash_value(&c.borrow(), h);
            }
        }
        Value::Set(s) => {
            for k in s.borrow().items.iter() {
                hash_value(&k.0, h);
            }
        }
        Value::Bin64(n) => n.hash(h),
        Value::Bin32(n) => (*n as u64).hash(h),
        Value::File(_) => 1u8.hash(h),
        Value::Enum(_, n) => n.hash(h),
    }
}

#[derive(Debug)]
pub struct HashVal {
    pub map: IndexMap<HKey, Cell>,
    pub key_hint: String,
    pub val_hint: String,
}

#[derive(Debug)]
pub struct StructVal {
    pub type_name: String,
    pub fields: Vec<(String, Cell)>,
}

/// Set element wrapper ordered by `total_cmp`.
#[derive(Debug, Clone)]
pub struct SKey(pub Value);
impl PartialEq for SKey {
    fn eq(&self, o: &SKey) -> bool {
        total_cmp(&self.0, &o.0) == Ordering::Equal
    }
}
impl Eq for SKey {}
impl PartialOrd for SKey {
    fn partial_cmp(&self, o: &SKey) -> Option<Ordering> {
        Some(self.cmp(o))
    }
}
impl Ord for SKey {
    fn cmp(&self, o: &SKey) -> Ordering {
        total_cmp(&self.0, &o.0)
    }
}

#[derive(Debug, Default)]
pub struct SetVal {
    pub items: BTreeSet<SKey>,
    /// true for bitset (integer-only) sets, false for `set of X` / hashset
    pub bit: bool,
}

#[derive(Debug, Clone)]
pub enum Value {
    Void,
    Bool(bool),
    Int(i64),
    BigInt(BigInt),
    Rational(BigRational),
    Float(f64),
    Complex { re: f64, im: f64 },
    Char(char),
    Str(String),
    Array(Rc<RefCell<ArrayVal>>),
    Hash(Rc<RefCell<HashVal>>),
    Struct(Rc<RefCell<StructVal>>),
    Set(Rc<RefCell<SetVal>>),
    Bin64(u64),
    Bin32(i64),
    File(Rc<RefCell<FileVal>>),
    Enum(String, i64),
}

// ---------------------------------------------------------------- constructors

pub fn v_void() -> Value {
    Value::Void
}
pub fn v_bool(b: bool) -> Value {
    Value::Bool(b)
}
pub fn v_int(n: i64) -> Value {
    Value::Int(n)
}
pub fn v_bigint(s: &str) -> Value {
    match s.trim().parse::<BigInt>() {
        Ok(b) => Value::BigInt(b),
        Err(_) => Value::BigInt(BigInt::zero()),
    }
}
pub fn v_float(f: f64) -> Value {
    Value::Float(f)
}
pub fn v_char(c: char) -> Value {
    Value::Char(c)
}
pub fn v_string(s: &str) -> Value {
    Value::Str(s.to_string())
}
pub fn v_bin64(n: u64) -> Value {
    Value::Bin64(n)
}
pub fn v_bin32(n: u32) -> Value {
    Value::Bin32(n as i64)
}

pub fn new_array_val(start: i64, elems: Vec<Value>, hint: &str) -> Value {
    Value::Array(Rc::new(RefCell::new(ArrayVal {
        start,
        elems: elems
            .into_iter()
            .map(|v| Rc::new(RefCell::new(v)))
            .collect(),
        hint: hint.to_string(),
        start_char: None,
    })))
}

pub fn new_array_val_char(start: char, elems: Vec<Value>, hint: &str) -> Value {
    Value::Array(Rc::new(RefCell::new(ArrayVal {
        start: start as i64,
        elems: elems
            .into_iter()
            .map(|v| Rc::new(RefCell::new(v)))
            .collect(),
        hint: hint.to_string(),
        start_char: Some(start),
    })))
}

pub fn new_hash_val(key_hint: &str, val_hint: &str) -> Value {
    Value::Hash(Rc::new(RefCell::new(HashVal {
        map: IndexMap::new(),
        key_hint: key_hint.to_string(),
        val_hint: val_hint.to_string(),
    })))
}

pub fn new_set_val(bit: bool) -> Value {
    Value::Set(Rc::new(RefCell::new(SetVal {
        items: BTreeSet::new(),
        bit,
    })))
}

pub fn str_array(items: Vec<String>) -> Value {
    new_array_val(1, items.into_iter().map(Value::Str).collect(), "string")
}

// ------------------------------------------------------------------- cells

#[inline]
pub fn cell_new(v: Value) -> Cell {
    Rc::new(RefCell::new(deep_clone(&v)))
}
#[inline]
pub fn cell_ro(v: Value) -> Cell {
    Rc::new(RefCell::new(v))
}
#[inline]
pub fn cell_empty() -> Cell {
    Rc::new(RefCell::new(Value::Void))
}
#[inline]
pub fn read(c: &Cell) -> Value {
    c.borrow().clone()
}
#[inline]
pub fn read_deep(c: &Cell) -> Value {
    deep_clone(&c.borrow())
}
#[inline]
pub fn set(c: &Cell, v: Value) {
    let nv = match v {
        Value::Void | Value::Bool(_) | Value::Int(_) | Value::BigInt(_) | Value::Rational(_)
        | Value::Float(_) | Value::Complex { .. } | Value::Char(_) | Value::Bin64(_)
        | Value::Bin32(_) | Value::Enum(_, _) => v,
        Value::Str(s) => Value::Str(s),
        other => deep_clone(&other),
    };
    *c.borrow_mut() = nv;
}
#[inline]
pub fn set_raw(c: &Cell, v: Value) {
    *c.borrow_mut() = v;
}

pub fn deep_clone(v: &Value) -> Value {
    match v {
        Value::Array(a) => {
            let a = a.borrow();
            let elems = a
                .elems
                .iter()
                .map(|c| Rc::new(RefCell::new(deep_clone(&c.borrow()))))
                .collect();
            Value::Array(Rc::new(RefCell::new(ArrayVal {
                start: a.start,
                elems,
                hint: a.hint.clone(),
                start_char: a.start_char,
            })))
        }
        Value::Hash(h) => {
            let h = h.borrow();
            let mut map = IndexMap::with_capacity(h.map.len());
            for (k, c) in h.map.iter() {
                map.insert(
                    HKey(deep_clone(&k.0)),
                    Rc::new(RefCell::new(deep_clone(&c.borrow()))),
                );
            }
            Value::Hash(Rc::new(RefCell::new(HashVal {
                map,
                key_hint: h.key_hint.clone(),
                val_hint: h.val_hint.clone(),
            })))
        }
        Value::Struct(s) => {
            let s = s.borrow();
            let fields = s
                .fields
                .iter()
                .map(|(n, c)| (n.clone(), Rc::new(RefCell::new(deep_clone(&c.borrow())))))
                .collect();
            Value::Struct(Rc::new(RefCell::new(StructVal {
                type_name: s.type_name.clone(),
                fields,
            })))
        }
        Value::Set(s) => {
            let s = s.borrow();
            let items = s.items.iter().map(|k| SKey(deep_clone(&k.0))).collect();
            Value::Set(Rc::new(RefCell::new(SetVal { items, bit: s.bit })))
        }
        other => other.clone(),
    }
}

// ------------------------------------------------------------ equality / order

fn kind_rank(v: &Value) -> u8 {
    match v {
        Value::Void => 0,
        Value::Bool(_) => 1,
        Value::Int(_) | Value::BigInt(_) | Value::Rational(_) | Value::Float(_) => 2,
        Value::Complex { .. } => 3,
        Value::Char(_) => 4,
        Value::Str(_) => 5,
        Value::Bin64(_) | Value::Bin32(_) => 6,
        Value::Enum(..) => 7,
        Value::Array(_) => 8,
        Value::Hash(_) => 9,
        Value::Struct(_) => 10,
        Value::Set(_) => 11,
        Value::File(_) => 12,
    }
}

fn to_rational(v: &Value) -> Option<BigRational> {
    match v {
        Value::Int(n) => Some(BigRational::from_integer(BigInt::from(*n))),
        Value::BigInt(b) => Some(BigRational::from_integer(b.clone())),
        Value::Rational(r) => Some(r.clone()),
        _ => None,
    }
}

fn float_of(v: &Value) -> Option<f64> {
    match v {
        Value::Int(n) => Some(*n as f64),
        Value::BigInt(b) => b.to_f64(),
        Value::Rational(r) => rat_to_f64(r),
        Value::Float(f) => Some(*f),
        _ => None,
    }
}

pub fn rat_to_f64(r: &BigRational) -> Option<f64> {
    let n = r.numer().to_f64()?;
    let d = r.denom().to_f64()?;
    if n.is_finite() && d.is_finite() && d != 0.0 {
        Some(n / d)
    } else {
        // huge values: scale down
        let nb = r.numer().bits() as i64;
        let db = r.denom().bits() as i64;
        let shift = (nb.max(db) - 1000).max(0) as usize;
        let n2 = (r.numer() >> shift).to_f64()?;
        let d2 = (r.denom() >> shift).to_f64()?;
        Some(n2 / d2)
    }
}

/// Partial comparison (None for NaN / incomparable kinds).
pub fn cmp_values(a: &Value, b: &Value) -> Option<Ordering> {
    use Value::*;
    match (a, b) {
        (Int(x), Int(y)) => Some(x.cmp(y)),
        (Str(x), Str(y)) => Some(x.cmp(y)),
        (Char(x), Char(y)) => Some(x.cmp(y)),
        (Float(x), Float(y)) => x.partial_cmp(y),
        (Bool(x), Bool(y)) => Some(x.cmp(y)),
        (Bin64(x), Bin64(y)) => Some(x.cmp(y)),
        (Bin32(x), Bin32(y)) => Some(x.cmp(y)),
        (Enum(_, x), Enum(_, y)) => Some(x.cmp(y)),
        (BigInt(x), BigInt(y)) => Some(x.cmp(y)),
        (Int(_) | BigInt(_) | Rational(_), Int(_) | BigInt(_) | Rational(_)) => {
            if let (BigInt(x), Int(y)) = (a, b) {
                return Some(x.cmp(&num_bigint::BigInt::from(*y)));
            }
            Some(to_rational(a)?.cmp(&to_rational(b)?))
        }
        (Float(_), Int(_) | BigInt(_) | Rational(_)) | (Int(_) | BigInt(_) | Rational(_), Float(_)) => {
            float_of(a)?.partial_cmp(&float_of(b)?)
        }
        (Complex { re: r1, im: i1 }, Complex { re: r2, im: i2 }) => match r1.partial_cmp(r2) {
            Some(Ordering::Equal) => i1.partial_cmp(i2),
            o => o,
        },
        (Char(x), Int(y)) => Some((*x as i64).cmp(y)),
        (Int(x), Char(y)) => Some(x.cmp(&(*y as i64))),
        (Array(x), Array(y)) => {
            if Rc::ptr_eq(x, y) {
                return Some(Ordering::Equal);
            }
            let (x, y) = (x.borrow(), y.borrow());
            for (p, q) in x.elems.iter().zip(y.elems.iter()) {
                match cmp_values(&p.borrow(), &q.borrow()) {
                    Some(Ordering::Equal) => {}
                    o => return o,
                }
            }
            Some(x.elems.len().cmp(&y.elems.len()))
        }
        (Struct(x), Struct(y)) => {
            let (x, y) = (x.borrow(), y.borrow());
            for (p, q) in x.fields.iter().zip(y.fields.iter()) {
                match cmp_values(&p.1.borrow(), &q.1.borrow()) {
                    Some(Ordering::Equal) => {}
                    o => return o,
                }
            }
            Some(Ordering::Equal)
        }
        (Set(x), Set(y)) => {
            // Seed7 setCmp: compare from the highest element downwards.
            let (x, y) = (x.borrow(), y.borrow());
            Some(x.items.iter().rev().cmp(y.items.iter().rev()))
        }
        (Void, Void) => Some(Ordering::Equal),
        (File(x), File(y)) => {
            if crate::io::file_eq(&x.borrow(), &y.borrow(), Rc::ptr_eq(x, y)) {
                Some(Ordering::Equal)
            } else {
                None
            }
        }
        (Hash(x), Hash(y)) => {
            if hash_eq(&x.borrow(), &y.borrow()) {
                Some(Ordering::Equal)
            } else {
                None
            }
        }
        _ => None,
    }
}

fn hash_eq(x: &HashVal, y: &HashVal) -> bool {
    if x.map.len() != y.map.len() {
        return false;
    }
    for (k, c) in x.map.iter() {
        match y.map.get(k) {
            Some(c2) => {
                if !values_eq(&c.borrow(), &c2.borrow()) {
                    return false;
                }
            }
            None => return false,
        }
    }
    true
}

/// Deep structural equality.
pub fn values_eq(a: &Value, b: &Value) -> bool {
    use Value::*;
    match (a, b) {
        (Int(x), Int(y)) => x == y,
        (Str(x), Str(y)) => x == y,
        (Char(x), Char(y)) => x == y,
        (Float(x), Float(y)) => x == y,
        (Bool(x), Bool(y)) => x == y,
        (Array(x), Array(y)) => {
            if Rc::ptr_eq(x, y) {
                return true;
            }
            let (x, y) = (x.borrow(), y.borrow());
            x.start_char == y.start_char
                && x.start == y.start
                && x.elems.len() == y.elems.len()
                && x.elems
                    .iter()
                    .zip(y.elems.iter())
                    .all(|(p, q)| values_eq(&p.borrow(), &q.borrow()))
        }
        (Hash(x), Hash(y)) => Rc::ptr_eq(x, y) || hash_eq(&x.borrow(), &y.borrow()),
        (Struct(x), Struct(y)) => {
            if Rc::ptr_eq(x, y) {
                return true;
            }
            let (x, y) = (x.borrow(), y.borrow());
            x.type_name == y.type_name
                && x.fields.len() == y.fields.len()
                && x.fields
                    .iter()
                    .zip(y.fields.iter())
                    .all(|(p, q)| p.0 == q.0 && values_eq(&p.1.borrow(), &q.1.borrow()))
        }
        (Set(x), Set(y)) => {
            if Rc::ptr_eq(x, y) {
                return true;
            }
            let (x, y) = (x.borrow(), y.borrow());
            x.items.len() == y.items.len() && x.items.iter().zip(y.items.iter()).all(|(p, q)| p == q)
        }
        (Complex { re: r1, im: i1 }, Complex { re: r2, im: i2 }) => r1 == r2 && i1 == i2,
        (Void, Void) => true,
        _ => cmp_values(a, b) == Some(Ordering::Equal),
    }
}

/// Total ordering used for sets and `sort`: NaN sorts last, different kinds by rank.
pub fn total_cmp(a: &Value, b: &Value) -> Ordering {
    if let Some(o) = cmp_values(a, b) {
        return o;
    }
    if let (Value::Float(x), Value::Float(y)) = (a, b) {
        return x.total_cmp(y);
    }
    let (ra, rb) = (kind_rank(a), kind_rank(b));
    if ra != rb {
        return ra.cmp(&rb);
    }
    Ordering::Equal
}

pub fn is_zero_value(v: &Value) -> bool {
    match v {
        Value::Int(n) => *n == 0,
        Value::BigInt(b) => b.is_zero(),
        Value::Float(f) => *f == 0.0,
        _ => false,
    }
}
