//! Cells, containers, indexing, slicing and assignment helpers.

use crate::io;
use crate::ops::*;
use crate::value::*;
use num_bigint::BigInt;
use num_rational::BigRational;
use std::cell::RefCell;
use std::collections::BTreeSet;
use std::rc::Rc;

// ------------------------------------------------------------ constructors

/// Construct a Seed7 `duration` struct value from a signed total of microseconds.
pub fn make_duration(total_micros: i64) -> Value {
    let neg = total_micros < 0;
    let u = total_micros.unsigned_abs();
    let micro = (u % 1_000_000) as i64;
    let mut rem_secs = (u / 1_000_000) as i64;
    let second = rem_secs % 60;
    rem_secs /= 60;
    let minute = rem_secs % 60;
    rem_secs /= 60;
    let hour = rem_secs % 24;
    let day = rem_secs / 24;
    let sgn = |x: i64| if neg { -x } else { x };
    let fields: Vec<(&str, i64)> = vec![
        ("year_365", 0), ("year_366", 0), ("month_28", 0), ("month_29", 0),
        ("month_30", 0), ("month_31", 0), ("day", sgn(day)), ("hour", sgn(hour)),
        ("minute", sgn(minute)), ("second", sgn(second)), ("micro_second", sgn(micro)),
    ];
    let cells = fields.into_iter().map(|(n, v)| (n.to_string(), Rc::new(RefCell::new(Value::Int(v))))).collect();
    Value::Struct(Rc::new(RefCell::new(StructVal { type_name: "duration".to_string(), fields: cells })))
}


/// Duration struct with a single calendar field set (year_365 /
/// month_30), as produced by the `integer . YEARS` / `. MONTHS`
/// operator functions in duration.s7i.
pub fn make_duration_field(field_name: &str, value: i64) -> Value {
    let names = [
        "year_365", "year_366", "month_28", "month_29", "month_30",
        "month_31", "day", "hour", "minute", "second", "micro_second",
    ];
    let cells = names
        .iter()
        .map(|n| {
            (
                n.to_string(),
                Rc::new(RefCell::new(Value::Int(if *n == field_name {
                    value
                } else {
                    0
                }))),
            )
        })
        .collect();
    Value::Struct(Rc::new(RefCell::new(StructVal {
        type_name: "duration".to_string(),
        fields: cells,
    })))
}

/// Duration value for `integer . UNIT` postfix operators
/// (duration.s7i), or None if `name` is not a duration unit.
pub fn duration_from_int_unit(n: i64, name: &str) -> Option<Value> {
    Some(match name {
        "MICRO_SECONDS" => make_duration(n),
        "SECONDS" => make_duration(n.saturating_mul(1_000_000)),
        "MINUTES" => make_duration(n.saturating_mul(60_000_000)),
        "HOURS" => make_duration(n.saturating_mul(3_600_000_000)),
        "DAYS" => make_duration(n.saturating_mul(86_400_000_000)),
        "YEARS" => make_duration_field("year_365", n),
        "MONTHS" => make_duration_field("month_30", n),
        _ => return None,
    })
}

/// Extract (x, y, z) from a vector3d struct value (vector3d.s7i).
pub fn vec3_of(v: &Value) -> Option<(f64, f64, f64)> {
    if let Value::Struct(s) = v {
        let b = s.borrow();
        if b.type_name == "vector3d" {
            let get = |n: &str| {
                b.fields.iter().find(|(x, _)| x == n).and_then(|(_, c)| {
                    match &*c.borrow() {
                        Value::Float(f) => Some(*f),
                        Value::Int(i) => Some(*i as f64),
                        _ => None,
                    }
                })
            };
            if let (Some(x), Some(y), Some(z)) = (get("x"), get("y"), get("z")) {
                return Some((x, y, z));
            }
        }
    }
    None
}

pub fn make_vec3(x: f64, y: f64, z: f64) -> Value {
    make_struct(
        "vector3d",
        vec![
            ("x", cell_new(Value::Float(x))),
            ("y", cell_new(Value::Float(y))),
            ("z", cell_new(Value::Float(z))),
        ],
    )
}

pub fn make_array(start: Value, elems: Vec<Value>, elem_hint: &str) -> RtResult<Value> {
    let (start_i, start_char) = match &start {
        Value::Int(n) => (*n, None),
        Value::Char(c) => (*c as i64, Some(*c)),
        Value::Bool(b) => (*b as i64, None),
        Value::Enum(_, o) => (*o, None),
        _ => return Err(range_error()),
    };
    let cells = elems
        .iter()
        .map(|v| Rc::new(RefCell::new(deep_clone(v))))
        .collect();
    Ok(Value::Array(Rc::new(RefCell::new(ArrayVal {
        start: start_i,
        elems: cells,
        hint: elem_hint.to_string(),
        start_char,
    }))))
}

pub fn array_lit(elems: Vec<Value>, elem_hint: &str) -> RtResult<Value> {
    make_array(Value::Int(1), elems, elem_hint)
}

fn build_array_from_values(
    start_i: i64,
    start_char: Option<char>,
    values: Vec<Value>,
    elem_hint: &str,
) -> Value {
    let cells = values
        .into_iter()
        .map(|v| Rc::new(RefCell::new(v)))
        .collect();
    Value::Array(Rc::new(RefCell::new(ArrayVal {
        start: start_i,
        elems: cells,
        hint: elem_hint.to_string(),
        start_char,
    })))
}

pub fn array_gen_range(
    start: Value,
    stop: Value,
    val: Value,
    elem_hint: &str,
) -> RtResult<Value> {
    match (&start, &stop) {
        (Value::Int(a), Value::Int(b)) => {
            let diff = (*b as i128) - (*a as i128) + 1;
            if diff < 0 {
                return Err(range_error());
            }
            if diff > 100_000_000 {
                return Err(Signal::exn("MEMORY_ERROR"));
            }
            let mut elems = Vec::with_capacity(diff as usize);
            for _ in 0..diff {
                elems.push(deep_clone(&val));
            }
            Ok(build_array_from_values(*a, None, elems, elem_hint))
        }
        (Value::Char(a), Value::Char(b)) => {
            let diff = (*b as i128) - (*a as i128) + 1;
            if diff < 0 {
                return Err(range_error());
            }
            if diff > 100_000_000 {
                return Err(Signal::exn("MEMORY_ERROR"));
            }
            let mut elems = Vec::with_capacity(diff as usize);
            for _ in 0..diff {
                elems.push(deep_clone(&val));
            }
            Ok(build_array_from_values(*a as i64, Some(*a), elems, elem_hint))
        }
        (Value::Bool(a), Value::Bool(b)) => {
            let (ai, bi) = (*a as i64, *b as i64);
            let diff = bi - ai + 1;
            if diff < 0 {
                return Err(range_error());
            }
            let elems = (0..diff).map(|_| deep_clone(&val)).collect();
            Ok(build_array_from_values(ai, None, elems, elem_hint))
        }
        (Value::Enum(_, a), Value::Enum(_, b)) => {
            let diff = (*b as i128) - (*a as i128) + 1;
            if diff < 0 {
                return Err(range_error());
            }
            if diff > 100_000_000 {
                return Err(Signal::exn("MEMORY_ERROR"));
            }
            let elems = (0..diff).map(|_| deep_clone(&val)).collect();
            Ok(build_array_from_values(*a, None, elems, elem_hint))
        }
        _ => Err(range_error()),
    }
}

pub fn array_gen_len(start: Value, n: Value, val: Value, elem_hint: &str) -> RtResult<Value> {
    let count = match n {
        Value::Int(k) => k,
        _ => return Err(range_error()),
    };
    if count < 0 {
        return Err(range_error());
    }
    if count > 100_000_000 {
        return Err(Signal::exn("MEMORY_ERROR"));
    }
    let (start_i, start_char) = match &start {
        Value::Int(x) => (*x, None),
        Value::Char(c) => (*c as i64, Some(*c)),
        Value::Bool(b) => (*b as i64, None),
        Value::Enum(_, o) => (*o, None),
        _ => return Err(range_error()),
    };
    let mut elems = Vec::with_capacity(count as usize);
    for _ in 0..count {
        elems.push(deep_clone(&val));
    }
    Ok(build_array_from_values(start_i, start_char, elems, elem_hint))
}

pub fn make_hash(key_hint: &str, val_hint: &str) -> Value {
    new_hash_val(key_hint, val_hint)
}

/// Insert into a hash literal; duplicate keys raise RANGE_ERROR
/// (Seed7 hash literal semantics).
pub fn hash_insert_unique(cell: &Cell, key: Value, val: Value) -> RtResult<()> {
    match &*cell.borrow() {
        Value::Hash(h) => {
            let mut b = h.borrow_mut();
            if b.map.contains_key(&HKey(key.clone())) {
                return Err(Signal::exn("RANGE_ERROR"));
            }
            b.map.insert(HKey(deep_clone(&key)), Rc::new(RefCell::new(deep_clone(&val))));
            Ok(())
        }
        _ => Err(type_error()),
    }
}

pub fn make_struct(name: &str, fields: Vec<(&str, Cell)>) -> Value {
    let fs = fields
        .into_iter()
        .map(|(n, c)| {
            let v = deep_clone(&c.borrow());
            (n.to_string(), Rc::new(RefCell::new(v)))
        })
        .collect();
    Value::Struct(Rc::new(RefCell::new(StructVal {
        type_name: name.to_string(),
        fields: fs,
    })))
}

pub fn make_set_empty() -> Value {
    new_set_val(true)
}

fn expand_range_into(items: &mut BTreeSet<SKey>, low: &Value, high: &Value) -> RtResult<bool> {
    match (low, high) {
        (Value::Int(a), Value::Int(b)) => {
            if a > b {
                return Ok(true);
            }
            if (*b as i128) - (*a as i128) > 50_000_000 {
                return Err(Signal::exn("MEMORY_ERROR"));
            }
            let mut x = *a;
            loop {
                items.insert(SKey(Value::Int(x)));
                if x == *b {
                    break;
                }
                x = x.checked_add(1).ok_or_else(overflow)?;
            }
            Ok(true)
        }
        (Value::Char(a), Value::Char(b)) => {
            let mut x = *a as u32;
            let end = *b as u32;
            if x > end {
                return Ok(true);
            }
            loop {
                if let Some(ch) = char::from_u32(x) {
                    items.insert(SKey(Value::Char(ch)));
                }
                if x == end {
                    break;
                }
                x += 1;
            }
            Ok(true)
        }
        _ => Err(range_error()),
    }
}

pub fn make_set(elems: Vec<Value>) -> RtResult<Value> {
    make_set_flags(elems, Vec::new())
}

/// Like `make_set`, but a `flags[i]` of true flattens set element `i`
/// (range expansion) while false keeps it as a single (nested) element.
pub fn make_set_flags(elems: Vec<Value>, flags: Vec<bool>) -> RtResult<Value> {
    let mut items: BTreeSet<SKey> = BTreeSet::new();
    let mut all_int_or_char = true;
    let mut any = false;
    for (idx, e) in elems.into_iter().enumerate() {
        let flatten = flags.get(idx).copied().unwrap_or(true);
        match &e {
            Value::Set(s) if flatten => {
                let b = s.borrow();
                for k in b.items.iter() {
                    items.insert(SKey(deep_clone(&k.0)));
                    any = true;
                    if !matches!(k.0, Value::Int(_) | Value::Char(_)) {
                        all_int_or_char = false;
                    }
                }
            }
            Value::Struct(s) if {
                let b = s.borrow();
                b.type_name == "range"
                    || b.type_name == "ARRAY_IDX_RANGE"
                    || b.fields.iter().any(|(n, _)| n == "low")
            } => {
                let b = s.borrow();
                let find = |names: &[&str]| -> Option<Value> {
                    for (n, c) in b.fields.iter() {
                        if names.contains(&n.as_str()) {
                            return Some(c.borrow().clone());
                        }
                    }
                    None
                };
                let low = find(&["low", "start", "minIdx", "lowValue"]);
                let high = find(&["high", "end", "maxIdx", "highValue", "stop"]);
                if let (Some(l), Some(h)) = (low, high) {
                    let ok = expand_range_into(&mut items, &l, &h)?;
                    if ok {
                        any = true;
                        if !matches!(l, Value::Int(_) | Value::Char(_))
                            || !matches!(h, Value::Int(_) | Value::Char(_))
                        {
                            all_int_or_char = false;
                        }
                        continue;
                    }
                }
                items.insert(SKey(deep_clone(&e)));
                any = true;
                all_int_or_char = false;
            }
            Value::Array(a) if a.borrow().hint == "range" => {
                let b = a.borrow();
                if b.elems.len() == 2 {
                    let l = b.elems[0].borrow().clone();
                    let h = b.elems[1].borrow().clone();
                    expand_range_into(&mut items, &l, &h)?;
                    any = true;
                    continue;
                }
                drop(b);
                items.insert(SKey(deep_clone(&e)));
                any = true;
                all_int_or_char = false;
            }
            _ => {
                if !matches!(e, Value::Int(_) | Value::Char(_)) {
                    all_int_or_char = false;
                }
                any = true;
                items.insert(SKey(deep_clone(&e)));
            }
        }
    }
    let bit = !any || all_int_or_char;
    Ok(Value::Set(Rc::new(RefCell::new(SetVal { items, bit }))))
}

pub fn make_set_range(start: Value, end: Value) -> RtResult<Value> {
    let mut items: BTreeSet<SKey> = BTreeSet::new();
    expand_range_into(&mut items, &start, &end)?;
    Ok(Value::Set(Rc::new(RefCell::new(SetVal { items, bit: true }))))
}

pub fn default_time_value() -> Value {
    let fields = vec![
        ("year", Value::Int(0)),
        ("month", Value::Int(1)),
        ("day", Value::Int(1)),
        ("hour", Value::Int(0)),
        ("minute", Value::Int(0)),
        ("second", Value::Int(0)),
        ("micro_second", Value::Int(0)),
        ("timeZone", Value::Int(0)),
        ("daylightSavingTime", Value::Bool(false)),
    ];
    let cells = fields
        .into_iter()
        .map(|(n, v)| (n.to_string(), Rc::new(RefCell::new(v))))
        .collect();
    Value::Struct(Rc::new(RefCell::new(StructVal {
        type_name: "time".to_string(),
        fields: cells,
    })))
}

pub fn make_time_struct(
    year: i64,
    month: i64,
    day: i64,
    hour: i64,
    minute: i64,
    second: i64,
    micro_second: i64,
    time_zone: Value,
    daylight_saving: Value,
) -> Value {
    let fields = vec![
        ("year", Value::Int(year)),
        ("month", Value::Int(month)),
        ("day", Value::Int(day)),
        ("hour", Value::Int(hour)),
        ("minute", Value::Int(minute)),
        ("second", Value::Int(second)),
        ("micro_second", Value::Int(micro_second)),
        ("timeZone", time_zone),
        ("daylightSavingTime", daylight_saving),
    ];
    let cells = fields
        .into_iter()
        .map(|(n, v)| (n.to_string(), Rc::new(RefCell::new(v))))
        .collect();
    Value::Struct(Rc::new(RefCell::new(StructVal {
        type_name: "time".to_string(),
        fields: cells,
    })))
}

/// Default struct value for the bitdata.s7i stream types.
pub fn make_bitstream_struct(type_name: &str) -> Value {
    let cell = |v: Value| Rc::new(RefCell::new(v));
    let fields: Vec<(String, Cell)> = if type_name.ends_with("OutBitStream") {
        vec![
            ("buffer".to_string(), cell(Value::Int(0))),
            ("bitPos".to_string(), cell(Value::Int(0))),
            ("byteString".to_string(), cell(Value::Str(String::new()))),
        ]
    } else {
        let msb = type_name.starts_with("msb");
        vec![
            ("buffer".to_string(), cell(Value::Int(0))),
            ("bitPos".to_string(), cell(Value::Int(if msb { 64 } else { 0 }))),
            ("bytePos".to_string(), cell(Value::Int(1))),
            ("eofBitPos".to_string(), cell(Value::Int(if msb { 64 } else { 0 }))),
            ("eofBytePos".to_string(), cell(Value::Int(i64::MAX))),
            ("eofCheckPos".to_string(), cell(Value::Int(i64::MAX))),
            ("striBuffer".to_string(), cell(Value::Str(String::new()))),
            ("striBufferIncrease".to_string(), cell(Value::Int(4096))),
            ("tailSize".to_string(), cell(Value::Int(0))),
            ("limit".to_string(), cell(Value::Int(0))),
            ("inFile".to_string(), cell(io::std_null())),
        ]
    };
    Value::Struct(Rc::new(RefCell::new(StructVal {
        type_name: type_name.to_string(),
        fields,
    })))
}

pub fn default_value(type_name: &str) -> RtResult<Value> {
    let t = type_name.trim();
    match t {
        "void" | "" => Ok(Value::Void),
        "boolean" | "bool" => Ok(Value::Bool(false)),
        "integer" | "int" => Ok(Value::Int(0)),
        "float" => Ok(Value::Float(0.0)),
        "char" => Ok(Value::Char(' ')),
        "string" | "bstring" => Ok(Value::Str(String::new())),
        "bigInteger" | "bigint" | "big" => Ok(Value::BigInt(BigInt::from(0))),
        "rational" | "bigRational" | "bigrat" => {
            Ok(Value::Rational(BigRational::from_integer(BigInt::from(0))))
        }
        "complex" => Ok(Value::Complex { re: 0.0, im: 0.0 }),
        "bin64" => Ok(Value::Bin64(0)),
        "bin32" | "bin16" => Ok(Value::Bin32(0)),
        "bitset" => Ok(new_set_val(true)),
        "fileMode" => Ok(new_set_val(false)),
        "clib_file" => Ok(io::clib_null()),
        "lsbInBitStream" | "msbInBitStream" | "lsbOutBitStream" | "msbOutBitStream" => {
            Ok(make_bitstream_struct(t))
        }
        "file" | "text" | "listener" | "inetListener" | "socket" | "process" => {
            Ok(io::std_null())
        }
        "cardSuit" => Ok(Value::Enum("cardSuit".to_string(), 0)),
        "cardRank" => Ok(Value::Enum("cardRank".to_string(), 0)),
        "time" => Ok(default_time_value()),
        "duration" => Ok(make_duration(0)),
        "program" => Ok(make_program_empty()),
        "ref_list" => Ok(new_array_val(1, Vec::new(), "ref_list")),
        "jsonValue" | "jsonNull" => Ok(Value::Struct(Rc::new(RefCell::new(StructVal {
            type_name: "jsonNull".to_string(),
            fields: Vec::new(),
        })))),
        "point" | "color" => Ok(Value::Struct(Rc::new(RefCell::new(StructVal {
            type_name: t.to_string(),
            fields: Vec::new(),
        })))),
        _ => {
            let l = t.to_lowercase();
            if l.starts_with("array") {
                // Derive an element hint from the spelling if it is simple.
                let mut rest = t["array".len()..].trim();
                if rest.starts_with('[') {
                    if let Some(end) = rest.find(']') {
                        rest = rest[end + 1..].trim();
                    }
                }
                let hint = if rest.is_empty() { "?" } else { rest };
                Ok(new_array_val(1, Vec::new(), hint))
            } else if l.starts_with("hash [") {
                let rest = t["hash".len()..].trim();
                if rest.starts_with('[') {
                    if let Some(end) = rest.find(']') {
                        let key = rest[1..end].trim();
                        let val = rest[end + 1..].trim();
                        return Ok(new_hash_val(key, val));
                    }
                }
                Ok(new_hash_val("", ""))
            } else if l.starts_with("hashset") {
                Ok(new_set_val(false))
            } else if l.starts_with("hash") {
                Ok(new_hash_val("", ""))
            } else if l.starts_with("set of") {
                let elem = t["set of".len()..].trim();
                let bit = elem == "integer" || elem == "char" || elem == "bitset";
                Ok(new_set_val(bit))
            } else if l.starts_with("bitset") {
                Ok(new_set_val(true))
            } else if l == "file" || l == "text" {
                Ok(io::std_null())
            } else if l == "object" || l == "reference" || l == "reference object" {
                Ok(Value::Void)
            } else {
                // Unknown named type: represent as an empty struct.
                Ok(Value::Struct(Rc::new(RefCell::new(StructVal {
                    type_name: t.to_string(),
                    fields: Vec::new(),
                }))))
            }
        }
    }
}

// --------------------------------------------------------------- field access

pub fn field_get(base: &Value, name: &str) -> RtResult<Value> {
    match base {
        // `integer . SECONDS` etc. (duration.s7i operator functions
        // lowered by the backend to a field access on the integer).
        Value::Int(n) => match duration_from_int_unit(*n, name) {
            Some(v) => Ok(v),
            // Colors are represented as integers; their channel
            // fields (draw.s7i color struct) read as zero.
            None if matches!(name, "redLight" | "greenLight" | "blueLight") => {
                Ok(Value::Int(0))
            }
            None => Err(index_error()),
        },
        Value::BigInt(b) => {
            let n: i64 = b
                .to_string()
                .parse()
                .unwrap_or(if *b < BigInt::from(0) { i64::MIN } else { i64::MAX });
            match duration_from_int_unit(n, name) {
                Some(v) => Ok(v),
                None => Err(index_error()),
            }
        }
        Value::Struct(s) => {
            let b = s.borrow();
            for (n, c) in b.fields.iter() {
                if n == name {
                    return Ok(c.borrow().clone());
                }
            }
            if b.type_name == "ccConf" {
                const ARR_FIELDS: &[&str] = &["CC_FLAGS", "CC_OPT_DEBUG_INFO", "CC_OPT_OPTIMIZE_1", "CC_OPT_OPTIMIZE_2", "CC_OPT_OPTIMIZE_3", "LINKER_FLAGS", "SYSTEM_BIGINT_LIBS", "SYSTEM_CONSOLE_LIBS", "SYSTEM_DATABASE_LIBS", "SYSTEM_DRAW_LIBS", "SYSTEM_LIBS", "SYSTEM_MATH_LIBS", "redirection"];
                const STR_FIELDS: &[&str] = &["BOOLTYPE", "BUILTIN_ADD_OVERFLOW", "BUILTIN_MULT_OVERFLOW", "BUILTIN_SUB_OVERFLOW", "CC_ENVIRONMENT_INI", "CC_OPT_LINK_TIME_OPTIMIZATION", "CC_OPT_NO_WARNINGS", "CC_OPT_POSITION_INDEPENDENT_CODE", "CC_OPT_TRAP_OVERFLOW", "CC_OPT_VERSION_INFO", "COMPILER_LIB", "COMP_DATA_LIB", "CONSOLE_LIB", "CONSTRUCTOR_ATTRIBUTE", "CPLUSPLUS_COMPILER", "C_COMPILER", "C_COMPILER_VERSION", "DATABASE_LIB", "DEFINE_INITIALIZER_MACRO", "DRAW_LIB", "EXECUTABLE_FILE_EXTENSION", "INT128TYPE", "INT32TYPE", "INT32TYPE_LITERAL_SUFFIX", "INT64TYPE", "INT64TYPE_LITERAL_SUFFIX", "INTTYPE_LITERAL_SUFFIX", "LIBRARY_FILE_EXTENSION", "LINKED_PROGRAM_EXTENSION", "LINKER_OPT_DEBUG_INFO", "LINKER_OPT_NO_DEBUG_INFO", "LINKER_OPT_OUTPUT_FILE", "LINKER_OPT_SPECIAL_LIB", "LINKER_OPT_STACK_SIZE", "MACRO_DEFS", "NULL_DEVICE", "OBJECT_FILE_EXTENSION", "OVERFLOW_SIGNAL", "REDIRECT_FILEDES_1", "REDIRECT_FILEDES_2", "RGB_TO_PIXEL_FLAG_NAME", "S7_LIB_DIR", "SEED7_LIB", "SPECIAL_LIB", "TEMP_FILE_PREFIX", "UINT128TYPE", "UINT32TYPE", "UINT64TYPE", "c_compiler_version", "ccVersionFile", "name", "value"];
                if ARR_FIELDS.contains(&name) {
                    return Ok(new_array_val(1, Vec::new(), "string"));
                }
                if STR_FIELDS.contains(&name) {
                    return Ok(Value::Str(String::new()));
                }
                return Ok(Value::Int(0));
            }
            // Missing field on a struct: vivify with a zero default
            // (see field_cell; covers partial factories for structs
            // whose parent lives in a skipped library).
            drop(b);
            if true {
                let mut b = s.borrow_mut();
                if b.fields.iter().all(|(n, _)| n != "__rs7_dummy__") {
                    b.fields.push((
                        "__rs7_dummy__".to_string(),
                        Rc::new(RefCell::new(Value::Void)),
                    ));
                }
                // dialog.s7i button state reads as not-activated
                // headlessly; everything else defaults to Int 0.
                let def = if name == "activated" {
                    Value::Bool(false)
                } else {
                    Value::Int(0)
                };
                b.fields.push((name.to_string(), Rc::new(RefCell::new(def.clone()))));
                return Ok(def);
            }
            Err(index_error())
        }
        Value::Complex { re, im } => match name {
            "re" => Ok(Value::Float(*re)),
            "im" => Ok(Value::Float(*im)),
            _ => Err(index_error()),
        },
        Value::Rational(r) => match name {
            "numerator" => Ok(Value::BigInt(r.numer().clone())),
            "denominator" => Ok(Value::BigInt(r.denom().clone())),
            _ => Err(index_error()),
        },
        Value::File(f) => match name {
            "bufferChar" => {
                let mut b = f.borrow_mut();
                if let Some(c) = b.buf_char {
                    return Ok(Value::Char(c));
                }
                match b.peek() { Some(c) => Ok(Value::Char(c)), None => Ok(Value::Char(io::EOF_CHAR)) }
            }
            _ => Err(index_error()),
        },
        // Dynamic fallback for parameterized type expressions such as
        // `hashset(string).value` which the backend lowers through
        // `field_get(const_value("hashset(string)"), "value")`.
        Value::Set(_) | Value::Array(_) | Value::Hash(_) if name == "value" => {
            Ok(deep_clone(base))
        }
        _ => Err(type_error()),
    }
}

/// Assign to a file's bufferChar (virtual field, used by scanner code).
pub fn set_buffer_char(cell: &Cell, v: &Value) -> RtResult<()> {
    let c = match v {
        Value::Char(c) => *c,
        Value::Int(n) => {
            if *n < 0 {
                io::EOF_CHAR
            } else {
                char::from_u32(*n as u32).unwrap_or(io::EOF_CHAR)
            }
        }
        Value::Str(s) => s.chars().next().unwrap_or(io::EOF_CHAR),
        _ => return Err(type_error()),
    };
    match &*cell.borrow() {
        Value::File(f) => {
            f.borrow_mut().set_buf_char(c);
            Ok(())
        }
        _ => Err(type_error()),
    }
}

pub fn field_cell(base: &Cell, name: &str) -> RtResult<Cell> {
    let v = base.borrow().clone();
    match v {
        Value::Struct(s) => {
            let found = {
                let b = s.borrow();
                b.fields.iter().find(|(n, _)| n == name).map(|(_, c)| c.clone())
            };
            if let Some(c) = found {
                return Ok(c);
            }
            // Missing field: vivify on demand. This covers structs
            // from skipped libraries (e.g. cardType whose parent
            // graphObj lives in skipped draw.s7i) whose factories
            // only carry part of the field set. Valid Seed7 programs
            // never access nonexistent fields.
            {
                let mut b = s.borrow_mut();
                if b.fields.iter().all(|(n, _)| n != "__rs7_dummy__") {
                    b.fields.push((
                        "__rs7_dummy__".to_string(),
                        Rc::new(RefCell::new(Value::Void)),
                    ));
                }
                let def = if name == "activated" {
                    Value::Bool(false)
                } else {
                    Value::Int(0)
                };
                let cell = Rc::new(RefCell::new(def));
                b.fields.push((name.to_string(), cell.clone()));
                return Ok(cell);
            }
        }
        Value::Complex { re, im } => match name {
            "re" => Ok(Rc::new(RefCell::new(Value::Float(re)))),
            "im" => Ok(Rc::new(RefCell::new(Value::Float(im)))),
            _ => Err(index_error()),
        },
        Value::Rational(r) => match name {
            "numerator" => Ok(Rc::new(RefCell::new(Value::BigInt(r.numer().clone())))),
            "denominator" => Ok(Rc::new(RefCell::new(Value::BigInt(r.denom().clone())))),
            _ => Err(index_error()),
        },
        // Colors are represented as integers; their channel fields
        // (draw.s7i color struct) vivify as zero cells.
        Value::Int(_) if matches!(name, "redLight" | "greenLight" | "blueLight") => {
            Ok(Rc::new(RefCell::new(Value::Int(0))))
        }
        _ => Err(type_error()),
    }
}

// -------------------------------------------------------------- index access

fn to_index_i64(v: &Value, char_mode: bool) -> RtResult<i64> {
    match v {
        Value::Int(n) => Ok(*n),
        Value::Char(c) => {
            if char_mode || true {
                Ok(*c as i64)
            } else {
                Ok(*c as i64)
            }
        }
        _ => Err(type_error()),
    }
}

/// A Seed7 `type` value: a struct of type "type" carrying the type name
/// in field "name" and a default instance in field "value".
pub fn make_type_value(name: &str) -> Value {
    let default = default_value(name).unwrap_or(Value::Void);
    make_struct("type", vec![
        ("name", cell_new(Value::Str(name.to_string()))),
        ("value", cell_new(default)),
    ])
}

thread_local! {
    static JSON_NAME_MAP: RefCell<std::collections::HashMap<(String, String), String>> =
        RefCell::new(std::collections::HashMap::new());
}

/// Registers a struct field's JSON element name (from a user
/// `mapStructElementName` function, evaluated by generated init code).
pub fn register_json_name_map(struct_type: &str, field: &str, json_name: &Value) {
    if let Value::Str(s) = json_name {
        JSON_NAME_MAP.with(|m| {
            m.borrow_mut()
                .insert((struct_type.to_string(), field.to_string()), s.clone());
        });
    }
}

pub fn json_name_for_field(struct_type: &str, field: &str) -> String {
    JSON_NAME_MAP.with(|m| {
        m.borrow()
            .get(&(struct_type.to_string(), field.to_string()))
            .cloned()
            .unwrap_or_else(|| field.to_string())
    })
}

pub fn json_field_for_name(struct_type: &str, json_name: &str) -> Option<String> {
    JSON_NAME_MAP.with(|m| {
        let b = m.borrow();
        for ((st, field), jn) in b.iter() {
            if st == struct_type && jn == json_name {
                return Some(field.clone());
            }
        }
        None
    })
}

pub fn make_program_empty() -> Value {
    make_struct(
        "program",
        vec![
            ("empty", cell_new(Value::Bool(true))),
            ("errors", cell_new(new_array_val(1, Vec::new(), "parseError"))),
        ],
    )
}

pub fn make_program(errors: Vec<Value>) -> Value {
    make_struct(
        "program",
        vec![
            ("empty", cell_new(Value::Bool(false))),
            ("errors", cell_new(new_array_val(1, errors, "parseError"))),
        ],
    )
}

pub fn make_struct_element(field_name: &str, type_name: &str) -> Value {
    make_struct("structElement", vec![
        ("name", cell_new(Value::Str(field_name.to_string()))),
        ("type", cell_new(make_type_value(type_name))),
    ])
}

pub fn type_value_name(v: &Value) -> Option<String> {
    if let Value::Struct(st) = v {
        let b = st.borrow();
        if b.type_name == "type" {
            for (n, c) in b.fields.iter() {
                if n == "name" {
                    if let Value::Str(s) = &*c.borrow() {
                        return Some(s.clone());
                    }
                }
            }
        }
    }
    None
}

/// Struct type name if `v` is a JSON DOM value (jsonNull .. jsonObject).
pub fn json_struct_kind(v: &Value) -> Option<String> {
    if let Value::Struct(st) = v {
        let t = st.borrow().type_name.clone();
        if matches!(t.as_str(), "jsonNull" | "jsonBoolean" | "jsonNumber" | "jsonString" | "jsonArray" | "jsonObject") {
            return Some(t);
        }
    }
    None
}

pub fn index_get(base: &Value, idx: Value) -> RtResult<Value> {
    if let Some(kind) = json_struct_kind(base) {
        if kind == "jsonArray" {
            let elems = field_get(base, "elements")?;
            return index_get(&elems, idx);
        }
        if kind == "jsonObject" {
            let elems = field_get(base, "elements")?;
            return index_get(&elems, idx);
        }
        return Err(type_error());
    }
    match base {
        Value::Array(a) => {
            let b = a.borrow();
            let off = b.offset_of(&idx).ok_or_else(index_error)?;
            let out = b.elems[off as usize].borrow().clone();
            Ok(out)
        }
        Value::Str(s) => {
            let pos = match &idx {
                Value::Int(n) => *n,
                Value::Char(c) => *c as i64,
                _ => return Err(type_error()),
            };
            if pos < 1 {
                return Err(index_error());
            }
            match s.chars().nth((pos - 1) as usize) {
                Some(c) => Ok(Value::Char(c)),
                None => Err(index_error()),
            }
        }
        Value::Hash(h) => {
            let b = h.borrow();
            match b.map.get(&HKey(idx)) {
                Some(c) => Ok(c.borrow().clone()),
                None => Err(index_error()),
            }
        }
        Value::Struct(_) => {
            if let Value::Str(name) = idx {
                field_get(base, &name)
            } else {
                Err(index_error())
            }
        }
        _ => Err(type_error()),
    }
}

pub fn index_cell(base: &Cell, idx: Value) -> RtResult<Cell> {
    let v = base.borrow().clone();
    match v {
        Value::Array(a) => {
            let b = a.borrow();
            let off = b.offset_of(&idx).ok_or_else(index_error)?;
            let c = b.elems[off as usize].clone();
            Ok(c)
        }
        Value::Str(s) => {
            let pos = match &idx {
                Value::Int(n) => *n,
                Value::Char(c) => *c as i64,
                _ => return Err(type_error()),
            };
            if pos < 1 {
                return Err(index_error());
            }
            match s.chars().nth((pos - 1) as usize) {
                Some(c) => Ok(Rc::new(RefCell::new(Value::Char(c)))),
                None => Err(index_error()),
            }
        }
        Value::Hash(h) => {
            let b = h.borrow();
            match b.map.get(&HKey(idx)) {
                Some(c) => Ok(c.clone()),
                None => Err(index_error()),
            }
        }
        Value::Struct(_) => {
            if let Value::Str(name) = idx {
                field_cell(base, &name)
            } else {
                Err(index_error())
            }
        }
        _ => Err(index_error()),
    }
}

fn opt_index(v: &Option<Value>, char_mode: bool) -> RtResult<Option<i64>> {
    match v {
        None => Ok(None),
        Some(x) => Ok(Some(to_index_i64(x, char_mode)?)),
    }
}

pub fn slice_get(
    base: &Value,
    kind: &str,
    start: Option<Value>,
    end: Option<Value>,
    length: Option<Value>,
) -> RtResult<Value> {
    match base {
        Value::Str(s) => {
            let chars: Vec<char> = s.chars().collect();
            let n = chars.len() as i64;
            let sub = |a: i64, b: i64| -> String {
                if b <= a {
                    String::new()
                } else {
                    chars[a as usize..b as usize].iter().collect()
                }
            };
            match kind {
                ".." => match (opt_index(&start, false)?, opt_index(&end, false)?) {
                    (Some(st), None) => {
                        if st < 1 {
                            return Err(index_error());
                        }
                        if st > n {
                            return Ok(Value::Str(String::new()));
                        }
                        Ok(Value::Str(sub(st - 1, n)))
                    }
                    (None, Some(en)) => {
                        if en < 0 {
                            return Err(index_error());
                        }
                        Ok(Value::Str(sub(0, en.min(n))))
                    }
                    (Some(st), Some(en)) => {
                        if st < 1 || en < st - 1 {
                            return Err(index_error());
                        }
                        if st > n || en < st {
                            return Ok(Value::Str(String::new()));
                        }
                        Ok(Value::Str(sub(st - 1, en.min(n))))
                    }
                    (None, None) => Ok(Value::Str(s.clone())),
                },
                "len" => {
                    let st = opt_index(&start, false)?.ok_or_else(index_error)?;
                    let ln = opt_index(&length, false)?.ok_or_else(index_error)?;
                    if st < 1 || ln < 0 {
                        return Err(index_error());
                    }
                    if st > n || ln == 0 {
                        return Ok(Value::Str(String::new()));
                    }
                    let stop = ((st as i128 - 1 + ln as i128).min(n as i128)) as i64;
                    Ok(Value::Str(sub(st - 1, stop)))
                }
                "fixLen" => {
                    let st = opt_index(&start, false)?.ok_or_else(index_error)?;
                    let ln = opt_index(&length, false)?.ok_or_else(index_error)?;
                    if st < 1 || st > n || ln < 0 || st as i128 - 1 + ln as i128 > n as i128 {
                        return Err(index_error());
                    }
                    Ok(Value::Str(sub(st - 1, st - 1 + ln)))
                }
                _ => Err(Signal::exn("RANGE_ERROR")),
            }
        }
        Value::Array(a) => {
            let b = a.borrow();
            let n = b.elems.len() as i64;
            let min = b.start;
            let max = b.start + n - 1;
            let char_mode = b.start_char.is_some();
            let mk = |lo: i64, hi: i64| -> Value {
                let mut elems = Vec::new();
                let mut i = lo;
                while i < hi {
                    if i >= 0 && i < n {
                        elems.push(deep_clone(&b.elems[i as usize].borrow()));
                    }
                    i += 1;
                }
                let mut arr = ArrayVal {
                    start: b.start,
                    elems: Vec::new(),
                    hint: b.hint.clone(),
                    start_char: b.start_char,
                };
                arr.elems = elems
                    .into_iter()
                    .map(|v| Rc::new(RefCell::new(v)))
                    .collect();
                Value::Array(Rc::new(RefCell::new(arr)))
            };
            match kind {
                ".." => match (opt_index(&start, char_mode)?, opt_index(&end, char_mode)?) {
                    (Some(st), None) => {
                        if st < min {
                            return Err(index_error());
                        }
                        if st > max {
                            return Ok(mk(0, 0));
                        }
                        Ok(mk(st - min, n))
                    }
                    (None, Some(en)) => {
                        if en < min - 1 {
                            return Err(index_error());
                        }
                        if en < min {
                            return Ok(mk(0, 0));
                        }
                        let stop = (en.min(max) - min + 1).clamp(0, n);
                        Ok(mk(0, stop))
                    }
                    (Some(st), Some(en)) => {
                        if st < min || en < st - 1 {
                            return Err(index_error());
                        }
                        if st > max || en < st {
                            return Ok(mk(0, 0));
                        }
                        let lo = st - min;
                        let stop = (en.min(max) - min + 1).clamp(0, n);
                        Ok(mk(lo, stop))
                    }
                    (None, None) => Ok(mk(0, n)),
                },
                "len" => {
                    let st = opt_index(&start, char_mode)?.ok_or_else(index_error)?;
                    let ln = opt_index(&length, char_mode)?.ok_or_else(index_error)?;
                    if st < min || ln < 0 {
                        return Err(index_error());
                    }
                    if st > max || ln == 0 {
                        return Ok(mk(0, 0));
                    }
                    let lo = st - min;
                    let hi = ((st as i128 - min as i128 + ln as i128).min(n as i128)) as i64;
                    Ok(mk(lo, hi))
                }
                "fixLen" => {
                    let st = opt_index(&start, char_mode)?.ok_or_else(index_error)?;
                    let ln = opt_index(&length, char_mode)?.ok_or_else(index_error)?;
                    if st < min || st > max || ln < 0 || st as i128 + ln as i128 - 1 > max as i128 {
                        return Err(index_error());
                    }
                    let lo = st - min;
                    Ok(mk(lo, lo + ln))
                }
                _ => Err(Signal::exn("RANGE_ERROR")),
            }
        }
        _ => Err(type_error()),
    }
}

// -------------------------------------------------------------- assignments

fn op_for_assign(op: &str) -> Option<&'static str> {
    match op {
        "+:=" => Some("+"),
        "-:=" => Some("-"),
        "*:=" => Some("*"),
        "/:=" => Some("/"),
        "<<:=" => Some("<<"),
        ">>:=" => Some(">>"),
        "&:=" => Some("&"),
        "><:=" => Some("><"),
        "|:=" => Some("|"),
        _ => None,
    }
}

pub fn assign_op(cell: &Cell, op: &str, rhs: Value) -> RtResult<()> {
    if op == ":=" {
        set(cell, rhs);
        return Ok(());
    }
    // Fast path for scalar integer compound assignments (very hot in loops).
    let old_int = match &*cell.borrow() {
        Value::Int(n) => Some(*n),
        _ => None,
    };
    if let (Some(old), Value::Int(r)) = (old_int, &rhs) {
        let newv = match op {
            "+:=" => Some(old.checked_add(*r)),
            "-:=" => Some(old.checked_sub(*r)),
            "*:=" => Some(old.checked_mul(*r)),
            _ => None,
        };
        if let Some(res) = newv {
            let nv = res.ok_or_else(overflow)?;
            *cell.borrow_mut() = Value::Int(nv);
            return Ok(());
        }
    }
    // Vivified placeholder fields (Int 0) used as arrays: treat as
    // empty array start for `&:=` appends (e.g. cardDeck.cards from
    // the skipped cards.s7i, whose factory only carries part of the
    // field set).
    if op == "&:=" && old_int == Some(0) && !matches!(rhs, Value::Int(_) | Value::Str(_) | Value::Char(_)) {
        let arr = match &rhs {
            Value::Array(a) => new_array_val(1, a.borrow().elems.iter().map(|c| deep_clone(&c.borrow())).collect(), &a.borrow().hint),
            v => new_array_val(1, vec![deep_clone(v)], ""),
        };
        *cell.borrow_mut() = arr;
        return Ok(());
    }
    // Bitstream output extension: outStream &:= extension (bitdata.s7i).
    if op == "&:=" {
        let dst_ty = match &*cell.borrow() {
            Value::Struct(s) => Some((s.clone(), s.borrow().type_name.clone())),
            _ => None,
        };
        if let Some((dst, ty)) = dst_ty {
            if ty == "lsbOutBitStream" || ty == "msbOutBitStream" {
                if let Value::Struct(src) = &rhs {
                    crate::builtins::out_stream_extend(&dst, src)?;
                    return Ok(());
                }
                return Err(type_error());
            }
        }
    }
    // Fast paths that mutate strings/arrays in place (important for &:= loops).
    if op == "&:=" {
        let is_str = matches!(&*cell.borrow(), Value::Str(_));
        if is_str {
            let ext: String = match &rhs {
                Value::Str(s) => s.clone(),
                Value::Char(c) => c.to_string(),
                _ => return Err(type_error()),
            };
            if let Value::Str(s) = &mut *cell.borrow_mut() {
                s.push_str(&ext);
            }
            return Ok(());
        }
        let array_rc = match &*cell.borrow() {
            Value::Array(a) => Some(a.clone()),
            _ => None,
        };
        if let Some(rc) = array_rc {
            let hint = rc.borrow().hint.clone();
            let is_concat = match &rhs {
                Value::Array(r) => {
                    let rh = r.borrow().hint.clone();
                    let lh = hint.to_lowercase();
                    let norm = |x: &str| x.replace("bigRational", "rational");
                    let same = norm(&rh) == norm(&hint);
                    if lh.starts_with("array") {
                        same
                    } else if !hint.is_empty() {
                        same || rh.is_empty()
                    } else {
                        true
                    }
                }
                _ => false,
            };
            if is_concat {
                let new_vals: Vec<Value> = match &rhs {
                    Value::Array(r) => r.borrow().elems.iter().map(|c| deep_clone(&c.borrow())).collect(),
                    _ => unreachable!(),
                };
                let mut b = rc.borrow_mut();
                for v in new_vals {
                    b.elems.push(Rc::new(RefCell::new(v)));
                }
            } else {
                let v = deep_clone(&rhs);
                rc.borrow_mut().elems.push(Rc::new(RefCell::new(v)));
            }
            return Ok(());
        }
    }
    let mapped = op_for_assign(op).ok_or_else(|| Signal::exn(&format!("UNKNOWN_OPERATOR:{}", op)))?;
    let old = read(cell);
    let res = op_bin(mapped, old, rhs)?;
    set_raw(cell, res);
    Ok(())
}

pub fn at_assign(cell: &Cell, key: Value, rhs: Value) -> RtResult<()> {
    let cur = cell.borrow().clone();
    match cur {
        Value::Array(a) => {
            let (hint, min, max, char_mode, n) = {
                let b = a.borrow();
                (
                    b.hint.clone(),
                    b.start,
                    b.start + b.elems.len() as i64 - 1,
                    b.start_char.is_some(),
                    b.elems.len() as i64,
                )
            };
            let k = to_index_i64(&key, char_mode)?;
            let hint_is_array = hint.trim_start().to_lowercase().starts_with("array");
            if let Value::Array(rhs_arr) = &rhs {
                if !hint_is_array {
                    // Splice replacement of an array of elements.
                    let r = rhs_arr.borrow();
                    let rlen = r.elems.len() as i64;
                    let off = k - min;
                    if k < min || off > n {
                        return Err(index_error());
                    }
                    if rlen > 0 && (k + rlen - 1 > max) {
                        return Err(index_error());
                    }
                    if rlen == 0 && k > max + 1 {
                        return Err(index_error());
                    }
                    let vals: Vec<Value> = r.elems.iter().map(|c| deep_clone(&c.borrow())).collect();
                    drop(r);
                    let mut b = a.borrow_mut();
                    let start_idx = off as usize;
                    let end_idx = (off + rlen) as usize;
                    let new_cells: Vec<Cell> = vals
                        .into_iter()
                        .map(|v| Rc::new(RefCell::new(v)))
                        .collect();
                    b.elems.splice(start_idx..end_idx, new_cells);
                    return Ok(());
                }
            }
            if k < min || k > max {
                return Err(index_error());
            }
            let off = (k - min) as usize;
            let target = a.borrow().elems[off].clone();
            set(&target, rhs);
            Ok(())
        }
        Value::Hash(h) => {
            let key_copy = deep_clone(&key);
            let value_copy = deep_clone(&rhs);
            let mut b = h.borrow_mut();
            if let Some(existing) = b.map.get(&HKey(key)) {
                *existing.borrow_mut() = value_copy;
            } else {
                b.map
                    .insert(HKey(key_copy), Rc::new(RefCell::new(value_copy)));
            }
            Ok(())
        }
        Value::Str(s) => {
            let mut chars: Vec<char> = s.chars().collect();
            let pos = match &key {
                Value::Int(n) => *n,
                Value::Char(c) => *c as i64,
                _ => return Err(type_error()),
            };
            let len = chars.len() as i64;
            match rhs {
                Value::Char(c) => {
                    if pos < 1 || pos > len {
                        return Err(index_error());
                    }
                    chars[(pos - 1) as usize] = c;
                }
                Value::Str(src) => {
                    let src_chars: Vec<char> = src.chars().collect();
                    if pos < 1 || pos as i128 + src_chars.len() as i128 - 1 > len as i128 {
                        return Err(index_error());
                    }
                    for (i, c) in src_chars.into_iter().enumerate() {
                        chars[(pos - 1) as usize + i] = c;
                    }
                }
                _ => return Err(type_error()),
            }
            let new_s: String = chars.into_iter().collect();
            if let Value::Str(slot) = &mut *cell.borrow_mut() {
                *slot = new_s;
            }
            Ok(())
        }
        Value::Set(s) => {
            let is_elem = match rhs {
                Value::Bool(b) => b,
                _ => return Err(type_error()),
            };
            let mut b = s.borrow_mut();
            if is_elem {
                b.items.insert(SKey(deep_clone(&key)));
            } else {
                b.items.remove(&SKey(key));
            }
            Ok(())
        }
        _ => Err(type_error()),
    }
}

// ---------------------------------------------------------------- iteration

pub fn iterate_values(v: &Value) -> RtResult<Vec<Value>> {
    match v {
        Value::Array(a) => {
            let b = a.borrow();
            Ok(b.elems.iter().map(|c| deep_clone(&c.borrow())).collect())
        }
        Value::Str(s) => Ok(s.chars().map(Value::Char).collect()),
        Value::Hash(h) => {
            let b = h.borrow();
            Ok(b.map.values().map(|c| deep_clone(&c.borrow())).collect())
        }
        Value::Set(s) => {
            let b = s.borrow();
            Ok(b.items.iter().map(|k| deep_clone(&k.0)).collect())
        }
        Value::Struct(s) => {
            let b = s.borrow();
            Ok(b.fields.iter().map(|(_, c)| deep_clone(&c.borrow())).collect())
        }
        _ => Err(type_error()),
    }
}

pub fn iterate_keys(v: &Value) -> RtResult<Vec<Value>> {
    match v {
        Value::Array(a) => {
            let b = a.borrow();
            Ok((0..b.elems.len() as i64)
                .map(|i| match b.start_char {
                    Some(c) => Value::Char(char::from_u32((c as u32).saturating_add(i as u32)).unwrap_or(c)),
                    None => Value::Int(b.start + i),
                })
                .collect())
        }
        Value::Str(s) => Ok((1..=s.chars().count() as i64).map(Value::Int).collect()),
        Value::Hash(h) => {
            let b = h.borrow();
            Ok(b.map.keys().map(|k| deep_clone(&k.0)).collect())
        }
        Value::Set(s) => {
            let b = s.borrow();
            Ok(b.items.iter().map(|k| deep_clone(&k.0)).collect())
        }
        Value::Struct(s) => {
            let b = s.borrow();
            Ok(b.fields.iter().map(|(n, _)| Value::Str(n.clone())).collect())
        }
        _ => Err(type_error()),
    }
}

pub fn iterate_pairs(v: &Value) -> RtResult<Vec<(Value, Value)>> {
    match v {
        Value::Array(a) => {
            let b = a.borrow();
            let mut out = Vec::with_capacity(b.elems.len());
            for (i, c) in b.elems.iter().enumerate() {
                let key = match b.start_char {
                    Some(ch) => Value::Char(char::from_u32((ch as u32).saturating_add(i as u32)).unwrap_or(ch)),
                    None => Value::Int(b.start + i as i64),
                };
                out.push((deep_clone(&c.borrow()), key));
            }
            Ok(out)
        }
        Value::Str(s) => Ok(s
            .chars()
            .enumerate()
            .map(|(i, c)| (Value::Char(c), Value::Int(i as i64 + 1)))
            .collect()),
        Value::Hash(h) => {
            let b = h.borrow();
            Ok(b.map
                .iter()
                .map(|(k, c)| (deep_clone(&c.borrow()), deep_clone(&k.0)))
                .collect())
        }
        Value::Set(s) => {
            let b = s.borrow();
            Ok(b.items
                .iter()
                .map(|k| {
                    let v = deep_clone(&k.0);
                    (v.clone(), v)
                })
                .collect())
        }
        Value::Struct(s) => {
            let b = s.borrow();
            Ok(b.fields
                .iter()
                .map(|(n, c)| (deep_clone(&c.borrow()), Value::Str(n.clone())))
                .collect())
        }
        _ => Err(type_error()),
    }
}
