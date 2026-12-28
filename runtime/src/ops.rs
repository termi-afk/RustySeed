//! Operators and value conversions.

use crate::value::*;
use num_bigint::BigInt;
use num_integer::Integer;
use num_rational::BigRational;
use num_traits::{Signed, ToPrimitive, Zero};
use std::cmp::Ordering;
use std::collections::BTreeSet;
use std::rc::Rc;

thread_local! {
    static ENUM_REGISTRY: std::cell::RefCell<std::collections::HashMap<String, Vec<String>>> =
        std::cell::RefCell::new(std::collections::HashMap::new());
}

pub fn register_enum(name: &str, vals: &[&str]) {
    ENUM_REGISTRY.with(|r| {
        r.borrow_mut().insert(name.to_string(), vals.iter().map(|v| v.to_string()).collect());
    });
}

/// Ordinal of a boolean/enum/char/integer value (for-loop stepping).
pub fn ord_of(v: &Value) -> RtResult<i64> {
    match v {
        Value::Bool(b) => Ok(if *b { 1 } else { 0 }),
        Value::Enum(_, o) => Ok(*o),
        Value::Char(c) => Ok(*c as i64),
        Value::Int(n) => Ok(*n),
        _ => Err(Signal::exn("TYPE_ERROR")),
    }
}

/// Rebuild a value of the same kind as `template` from an ordinal.
pub fn from_ord(template: &Value, n: i64) -> RtResult<Value> {
    match template {
        Value::Bool(_) => Ok(Value::Bool(n != 0)),
        Value::Enum(t, _) => Ok(Value::Enum(t.clone(), n)),
        Value::Char(_) => match char::from_u32(n as u32) {
            Some(c) => Ok(Value::Char(c)),
            None => Err(Signal::exn("RANGE_ERROR")),
        },
        Value::Int(_) => Ok(Value::Int(n)),
        _ => Err(Signal::exn("TYPE_ERROR")),
    }
}

/// Convert a bigInteger that fits into a plain integer (Seed7 implicit
/// bigInteger -> integer conversion on parameter binding); identity otherwise.
pub fn bigint_to_int_value(v: Value) -> RtResult<Value> {
    match &v {
        Value::BigInt(b) => match b.to_i64() {
            Some(n) => Ok(Value::Int(n)),
            None => Err(Signal::exn("RANGE_ERROR")),
        },
        _ => Ok(v),
    }
}

pub fn enum_len(name: &str) -> Option<i64> {
    ENUM_REGISTRY.with(|r| r.borrow().get(name).map(|v| v.len() as i64))
}

pub fn enum_literal_name(name: &str, ord: i64) -> Option<String> {
    let found = ENUM_REGISTRY.with(|r| r.borrow().get(name).and_then(|v| v.get(ord.max(0) as usize).cloned()));
    if found.is_some() {
        return found;
    }
    // Built-in enum types from skipped stdlib libraries.
    let names: &[&str] = match name {
        "dbCategory" => &[
            "NO_DB", "DB_MYSQL", "DB_SQLITE", "DB_POSTGRESQL", "DB_OCI", "DB_ODBC", "DB_FIRE",
            "DB_DB2", "DB_SQL_SERVER", "DB_TDS", "DB_INFORMIX",
        ],
        "filePermission" => &[
            "EXEC_OTHER", "WRITE_OTHER", "READ_OTHER", "EXEC_GROUP", "WRITE_GROUP", "READ_GROUP",
            "EXEC_USER", "WRITE_USER", "READ_USER",
        ],
        _ => return None,
    };
    names.get(ord.max(0) as usize).map(|s| s.to_string())
}

pub fn enum_ord_of(name: &str, lit: &str) -> Option<i64> {
    ENUM_REGISTRY.with(|r| {
        r.borrow()
            .get(name)
            .and_then(|v| v.iter().position(|x| x == lit).map(|i| i as i64))
    })
}

pub(crate) fn overflow() -> Signal {
    Signal::exn("OVERFLOW_ERROR")
}
pub(crate) fn numeric_error() -> Signal {
    Signal::exn("NUMERIC_ERROR")
}
pub(crate) fn range_error() -> Signal {
    Signal::exn("RANGE_ERROR")
}
pub fn type_error() -> Signal {
    Signal::exn("TYPE_ERROR")
}
pub(crate) fn index_error() -> Signal {
    Signal::exn("INDEX_ERROR")
}

// --------------------------------------------------------------- conversions

pub(crate) fn to_f64(v: &Value) -> Option<f64> {
    match v {
        Value::Int(n) => Some(*n as f64),
        Value::BigInt(b) => b.to_f64(),
        Value::Rational(r) => rat_to_f64(r),
        Value::Float(f) => Some(*f),
        Value::Bin64(n) => Some(*n as f64),
        Value::Bin32(n) => Some(*n as f64),
        _ => None,
    }
}

pub(crate) fn to_bigint(v: &Value) -> Option<BigInt> {
    match v {
        Value::Int(n) => Some(BigInt::from(*n)),
        Value::BigInt(b) => Some(b.clone()),
        _ => None,
    }
}

pub(crate) fn to_rational(v: &Value) -> Option<BigRational> {
    match v {
        Value::Int(n) => Some(BigRational::from_integer(BigInt::from(*n))),
        Value::BigInt(b) => Some(BigRational::from_integer(b.clone())),
        Value::Rational(r) => Some(r.clone()),
        _ => None,
    }
}

#[allow(dead_code)]
pub(crate) fn is_numeric(v: &Value) -> bool {
    matches!(
        v,
        Value::Int(_) | Value::BigInt(_) | Value::Rational(_) | Value::Float(_) | Value::Complex { .. }
    )
}

#[allow(dead_code)]
pub(crate) fn is_float_kind(v: &Value) -> bool {
    matches!(v, Value::Float(_) | Value::Bin64(_) | Value::Bin32(_))
}

pub(crate) fn complex_parts(v: &Value) -> Option<(f64, f64)> {
    match v {
        Value::Complex { re, im } => Some((*re, *im)),
        _ => to_f64(v).map(|x| (x, 0.0)),
    }
}

// ---------------------------------------------------------------- formatting

pub fn float_to_str(f: f64) -> String {
    if f.is_nan() {
        return "NaN".to_string();
    }
    if f.is_infinite() {
        return if f < 0.0 { "-Infinity".to_string() } else { "Infinity".to_string() };
    }
    if f == 0.0 {
        return "0.0".to_string();
    }
    let mut s = format!("{}", f);
    if !s.contains('.') && !s.contains('e') && !s.contains('E') {
        s.push_str(".0");
    }
    s
}

pub fn float_scientific_str(f: f64) -> String {
    if f.is_nan() {
        return "NaN".to_string();
    }
    if f.is_infinite() {
        return if f < 0.0 { "-Infinity".to_string() } else { "Infinity".to_string() };
    }
    if f == 0.0 {
        return "0.0e+0".to_string();
    }
    let s = format!("{:e}", f);
    let (mant, exp) = s.split_once('e').unwrap_or((&s, "0"));
    let mut m = mant.to_string();
    if !m.contains('.') {
        m.push_str(".0");
    }
    let e: i64 = exp.parse().unwrap_or(0);
    format!("{}e{}{}", m, if e >= 0 { "+" } else { "-" }, e.abs())
}

pub fn float_digits_str(f: f64, precision: i64) -> RtResult<String> {
    if precision < 0 {
        return Err(range_error());
    }
    if f.is_nan() {
        return Ok("NaN".to_string());
    }
    if f.is_infinite() {
        return Ok(if f < 0.0 { "-Infinity" } else { "Infinity" }.to_string());
    }
    let p = precision.min(1000) as usize;
    let mut s = format!("{:.*}", p, f);
    if s.starts_with('-') {
        let rest: String = s.chars().filter(|c| *c != '.' && *c != '-').collect();
        if rest.chars().all(|c| c == '0') {
            s.remove(0);
        }
    }
    Ok(s)
}

pub fn float_fixed_sci(f: f64, precision: i64) -> RtResult<String> {
    if precision < 0 {
        return Err(range_error());
    }
    if f.is_nan() {
        return Ok("NaN".to_string());
    }
    if f.is_infinite() {
        return Ok(if f < 0.0 { "-Infinity" } else { "Infinity" }.to_string());
    }
    if f == 0.0 {
        if precision == 0 {
            return Ok("0e+0".to_string());
        }
        return Ok(format!("0.{}e+0", "0".repeat(precision as usize)));
    }
    let p = precision.min(1000) as usize;
    let s = format!("{:.*e}", p, f);
    let (mant, exp) = s.split_once('e').unwrap_or((&s, "0"));
    let mut m = mant.to_string();
    if m.starts_with('-') {
        let rest: String = m.chars().filter(|c| *c != '.' && *c != '-').collect();
        if rest.chars().all(|c| c == '0') {
            m.remove(0);
        }
    }
    let e: i64 = exp.parse().unwrap_or(0);
    Ok(format!("{}e{}{}", m, if e >= 0 { "+" } else { "-" }, e.abs()))
}

pub fn int_sci_str(n: i64, precision: i64) -> RtResult<String> {
    if precision < 0 {
        return Err(range_error());
    }
    if n == 0 {
        if precision == 0 {
            return Ok("0e+0".to_string());
        }
        return Ok(format!("0.{}e+0", "0".repeat(precision as usize)));
    }
    let neg = n < 0;
    let absn: u128 = (n as i128).unsigned_abs();
    let digits = absn.to_string();
    let mut exponent = digits.len() as i64 - 1;
    let mut stri: String;
    if precision >= exponent {
        stri = digits.clone();
        for _ in 0..(precision - exponent) {
            stri.push('0');
        }
    } else {
        let shift = (exponent - precision - 1).max(0) as u32;
        let pow = 10u128.pow(shift);
        let mantissa = (absn / pow + 5) / 10;
        stri = mantissa.to_string();
        if stri.len() as i64 > precision + 1 {
            exponent += 1;
            stri = stri[..(precision + 1) as usize].to_string();
        }
    }
    if precision != 0 {
        if stri.len() < 2 {
            stri = "0".repeat(2 - stri.len()) + &stri;
        }
        let split = stri.len().saturating_sub(precision as usize);
        if split == 0 {
            stri = format!("0.{}", stri);
        } else {
            stri = format!("{}.{}", &stri[..split], &stri[split..]);
        }
    }
    let mut out = String::new();
    if neg {
        out.push('-');
    }
    out.push_str(&stri);
    out.push_str(&format!("e+{}", exponent));
    Ok(out)
}

pub fn bigint_sci_str(n: &BigInt, precision: i64) -> RtResult<String> {
    if precision < 0 {
        return Err(range_error());
    }
    // Use decimal string of the big integer.
    let s = n.abs().to_string();
    if n.is_zero() {
        if precision == 0 {
            return Ok("0e+0".to_string());
        }
        return Ok(format!("0.{}e+0", "0".repeat(precision as usize)));
    }
    let mut exponent = s.len() as i64 - 1;
    let mut digits = s;
    let mut stri = if precision >= exponent {
        digits.push_str(&"0".repeat((precision - exponent) as usize));
        digits
    } else {
        // Reference formula (bigint.s7i): mantissa =
        // (abs div 10^(exponent-precision-1) + 5) div 10, truncated
        // back to precision+1 digits if rounding grew it.
        let keep = (precision + 1) as usize;
        let drop = (exponent - precision - 1) as u32;
        let pow = BigInt::from(10u32).pow(drop);
        let n_abs = n.abs();
        let mant = (n_abs / &pow + BigInt::from(5)) / BigInt::from(10);
        let mut ms = mant.to_string();
        if ms.len() > keep {
            exponent += 1;
            ms.truncate(keep);
        }
        ms
    };
    if precision != 0 {
        stri = format!("{}.{}", &stri[..1], &stri[1..]);
    }
    let sign = if n.is_negative() { "-" } else { "" };
    Ok(format!("{}{}e+{}", sign, stri, exponent))
}

pub fn exp_pad_string(s: &str, exp_digits: i64) -> String {
    // Implements the Seed7 `exp` operator for scientific strings.
    let bytes: Vec<char> = s.chars().collect();
    let mut pos = bytes.len() as i64;
    while pos >= 1 {
        let c = bytes[(pos - 1) as usize];
        if c.is_ascii_digit() {
            pos -= 1;
        } else {
            break;
        }
    }
    if pos >= 2
        && bytes[(pos - 2) as usize] == 'e'
        && (bytes[(pos - 1) as usize] == '+' || bytes[(pos - 1) as usize] == '-')
        && exp_digits > (bytes.len() as i64 - pos)
    {
        let head: String = bytes[..pos as usize].iter().collect();
        let tail: String = bytes[pos as usize..].iter().collect();
        let pad = exp_digits - (bytes.len() as i64 - pos);
        format!("{}{}{}", head, "0".repeat(pad as usize), tail)
    } else {
        s.to_string()
    }
}

pub fn rational_to_str(r: &BigRational) -> String {
    let num = r.numer();
    let den = r.denom();
    if den.is_zero() {
        if num.is_zero() {
            return "NaN".to_string();
        }
        return if num.is_negative() { "-Infinity" } else { "Infinity" }.to_string();
    }
    let neg = num.is_negative();
    let absn = num.abs();
    let q = &absn / den;
    let mut rem = &absn % den;
    let mut s = q.to_string();
    s.push('.');
    if rem.is_zero() {
        s.push('0');
    } else {
        let mut seen: Vec<(BigInt, usize)> = Vec::new();
        let mut frac = String::new();
        while !rem.is_zero() {
            if let Some((_, p)) = seen.iter().find(|(r, _)| r == &rem) {
                let p = *p;
                frac.insert(p, '(');
                frac.push(')');
                break;
            }
            seen.push((rem.clone(), frac.len()));
            rem *= BigInt::from(10);
            let d = &rem / den;
            frac.push_str(&d.to_string());
            rem %= den;
            if frac.len() > 20000 {
                break;
            }
        }
        s.push_str(&frac);
    }
    if neg {
        format!("-{}", s)
    } else {
        s
    }
}

pub fn rational_digits_str(r: &BigRational, precision: i64) -> RtResult<String> {
    if precision < 0 {
        return Err(range_error());
    }
    let num = r.numer();
    let den = r.denom();
    let p = precision as u32;
    let ten = BigInt::from(10u32);
    let mantissa = (num.abs() * ten.pow(p + 1) + den * BigInt::from(5))
        / (den * &ten);
    let neg = num.is_negative() && !mantissa.is_zero();
    let mut s = mantissa.to_string();
    if precision >= s.len() as i64 {
        s = "0".repeat((precision - s.len() as i64 + 1) as usize) + &s;
    }
    if precision != 0 {
        let split = s.len() - precision as usize;
        s = format!("{}.{}", &s[..split], &s[split..]);
    }
    if neg {
        Ok(format!("-{}", s))
    } else {
        Ok(s)
    }
}

pub fn rational_sci_str(r: &BigRational, precision: i64) -> RtResult<String> {
    if precision < 0 {
        return Err(range_error());
    }
    if r.numer().is_zero() {
        if precision == 0 {
            return Ok("0e+0".to_string());
        }
        return Ok(format!("0.{}e+0", "0".repeat(precision as usize)));
    }
    let num = r.numer().abs();
    let den = r.denom();
    // Compute decimal exponent: floor(log10(abs(value))).
    let mut exponent: i64 = if num >= *den {
        let q = &num / den;
        q.to_string().len() as i64 - 1
    } else {
        // value < 1
        let mut e = -1i64;
        let mut scaled = num.clone();
        loop {
            scaled *= BigInt::from(10);
            if scaled >= *den {
                break;
            }
            e -= 1;
            if e < -100000 {
                break;
            }
        }
        e
    };
    // mantissa = round(abs(r) / 10^exponent * 10^precision)
    // = round(num * 10^(precision - exponent) / den)
    let scale_exp = precision - exponent;
    let m = if scale_exp >= 0 {
        let scale = BigInt::from(10u32).pow(scale_exp as u32);
        (&num * scale * BigInt::from(2) + den) / (den * BigInt::from(2))
    } else {
        let scale = BigInt::from(10u32).pow((-scale_exp) as u32);
        let scaled_den = den * &scale;
        (&num * BigInt::from(2) + &scaled_den) / (&scaled_den * BigInt::from(2))
    };
    let mut ms = m.to_string();
    let want = (precision + 1) as usize;
    if ms.len() > want {
        // rounding increased digit count
        exponent += 1;
        ms.truncate(want);
    } else {
        ms = "0".repeat(want - ms.len()) + &ms;
    }
    let mut stri = ms;
    if precision != 0 {
        stri = format!("{}.{}", &stri[..1], &stri[1..]);
    }
    let sign = if r.numer().is_negative() { "-" } else { "" };
    Ok(format!(
        "{}{}e{}{}",
        sign,
        stri,
        if exponent >= 0 { "+" } else { "-" },
        exponent.abs()
    ))
}

fn time_field_i64(s: &StructVal, name: &str) -> i64 {
    s.fields.iter().find(|(n, _)| n == name).and_then(|(_, c)| match &*c.borrow() {
        Value::Int(v) => Some(*v),
        _ => None,
    }).unwrap_or(0)
}

fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let mp = if m > 2 { m - 3 } else { m + 9 };
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146097 + doe - 719468
}

/// Convert a Seed7 time struct into microseconds since the Unix epoch (UTC).
pub fn time_to_micros(v: &Value) -> Option<i64> {
    if let Value::Struct(s) = v {
        let s = s.borrow();
        if s.type_name == "time" {
            let days = days_from_civil(time_field_i64(&s, "year"), time_field_i64(&s, "month"), time_field_i64(&s, "day"));
            let secs = days * 86400 + time_field_i64(&s, "hour") * 3600 + time_field_i64(&s, "minute") * 60 + time_field_i64(&s, "second");
            return Some(secs * 1_000_000 + time_field_i64(&s, "micro_second"));
        }
    }
    None
}

/// Total microseconds of a duration struct (all calendar fields
/// weighted), for time/duration arithmetic.
pub fn duration_to_micros(v: &Value) -> Option<i128> {
    if let Value::Struct(s) = v {
        let s = s.borrow();
        if s.type_name == "duration" {
            const DAY: i128 = 86_400_000_000;
            let mults: &[(&str, i128)] = &[
                ("year_365", 365 * DAY),
                ("year_366", 366 * DAY),
                ("month_28", 28 * DAY),
                ("month_29", 29 * DAY),
                ("month_30", 30 * DAY),
                ("month_31", 31 * DAY),
                ("day", DAY),
                ("hour", 3_600_000_000),
                ("minute", 60_000_000),
                ("second", 1_000_000),
                ("micro_second", 1),
            ];
            let mut total: i128 = 0;
            for (name, mult) in mults {
                total += time_field_i64(&s, name) as i128 * mult;
            }
            return Some(total);
        }
    }
    None
}

/// Inverse of days_from_civil (Howard Hinnant's civil_from_days).
fn civil_from_days(z_in: i64) -> (i64, i64, i64) {
    let z = z_in + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (if m <= 2 { y + 1 } else { y }, m, d)
}

/// Build a time struct from epoch microseconds, keeping the
/// timeZone/daylightSavingTime fields of the template time value.
pub fn time_from_micros(micros: i128, template: &Value) -> Value {
    const DAY_US: i128 = 86_400_000_000;
    let days = micros.div_euclid(DAY_US) as i64;
    let rem = micros.rem_euclid(DAY_US) as i64;
    let (year, month, day) = civil_from_days(days);
    let (mut tz, mut dst) = (Value::Int(0), Value::Bool(false));
    if let Value::Struct(s) = template {
        let s = s.borrow();
        for (n, c) in s.fields.iter() {
            if n == "timeZone" {
                tz = c.borrow().clone();
            } else if n == "daylightSavingTime" {
                dst = c.borrow().clone();
            }
        }
    }
    crate::cells::make_time_struct(
        year,
        month,
        day,
        rem / 3_600_000_000,
        (rem / 60_000_000) % 60,
        (rem / 1_000_000) % 60,
        rem % 1_000_000,
        tz,
        dst,
    )
}

/// JSON representation of a jsonValue struct (str(jsonValue) in json.s7i).
pub fn json_value_str(v: &Value) -> Option<String> {
    let kind = crate::cells::json_struct_kind(v)?;
    let get = |name: &str| crate::cells::field_get(v, name).ok();
    Some(match kind.as_str() {
        "jsonNull" => "null".to_string(),
        "jsonBoolean" => match get("okay") {
            Some(Value::Bool(true)) => "true".to_string(),
            _ => "false".to_string(),
        },
        "jsonNumber" => match get("number") {
            Some(Value::Str(s)) => s,
            _ => String::new(),
        },
        "jsonString" => match get("stri") {
            Some(Value::Str(s)) => {
                let mut out = String::from("\"");
                for c in s.chars() {
                    out.push_str(&crate::builtins::literal_escape_char(c));
                }
                out.push('"');
                out
            }
            _ => "\"\"".to_string(),
        },
        "jsonArray" => {
            let mut out = String::from("[");
            if let Some(Value::Array(a)) = get("elements") {
                let b = a.borrow();
                for (i, e) in b.elems.iter().enumerate() {
                    if i > 0 {
                        out.push(',');
                    }
                    out.push_str(&json_value_str(&e.borrow()).unwrap_or_default());
                }
            }
            out.push(']');
            out
        }
        "jsonObject" => {
            let mut out = String::from("{");
            if let (Some(Value::Array(names)), Some(Value::Hash(h))) =
                (get("elementNames"), get("elements"))
            {
                let hb = h.borrow();
                let nb = names.borrow();
                for (i, ncell) in nb.elems.iter().enumerate() {
                    if i > 0 {
                        out.push(',');
                    }
                    if let Value::Str(name) = &*ncell.borrow() {
                        out.push('"');
                        for c in name.chars() {
                            out.push_str(&crate::builtins::literal_escape_char(c));
                        }
                        out.push('"');
                        out.push(':');
                        if let Some(cell) = hb.map.get(&crate::value::HKey(Value::Str(name.clone()))) {
                            out.push_str(&json_value_str(&cell.borrow()).unwrap_or_default());
                        }
                    }
                }
            }
            out.push('}');
            out
        }
        _ => return None,
    })
}

pub fn value_to_string(v: &Value) -> String {
    match v {
        Value::Void => "empty".to_string(),
        Value::Bool(b) => if *b { "TRUE" } else { "FALSE" }.to_string(),
        Value::Int(n) => n.to_string(),
        Value::BigInt(b) => b.to_string(),
        Value::Rational(r) => rational_to_str(r),
        Value::Float(f) => float_to_str(*f),
        Value::Complex { re, im } => {
            let ims = format!("{}i", float_to_str(*im));
            if ims.starts_with('-') {
                format!("{}{}", float_to_str(*re), ims)
            } else {
                format!("{}+{}", float_to_str(*re), ims)
            }
        }
        Value::Char(c) => {
            if *c == crate::io::EOF_CHAR {
                String::new()
            } else {
                c.to_string()
            }
        }
        Value::Str(s) => s.clone(),
        Value::Array(a) => {
            let a = a.borrow();
            let mut out = String::from("[");
            for (i, e) in a.elems.iter().enumerate() {
                if i > 0 {
                    out.push_str(", ");
                }
                out.push_str(&value_to_string(&e.borrow()));
            }
            out.push(']');
            out
        }
        Value::Hash(h) => {
            let h = h.borrow();
            let mut out = String::from("{");
            for (i, (k, v)) in h.map.iter().enumerate() {
                if i > 0 {
                    out.push_str(", ");
                }
                out.push_str(&value_to_string(&k.0));
                out.push_str(": ");
                out.push_str(&value_to_string(&v.borrow()));
            }
            out.push('}');
            out
        }
        Value::Struct(s) => {
            if let Some(nm) = crate::cells::type_value_name(v) {
                return nm;
            }
            if let Some(js) = json_value_str(v) {
                return js;
            }
            let s = s.borrow();
            if s.type_name == "vector3d" {
                let getf = |name: &str| -> f64 {
                    s.fields
                        .iter()
                        .find(|(n, _)| n == name)
                        .and_then(|(_, c)| match &*c.borrow() {
                            Value::Float(f) => Some(*f),
                            Value::Int(i) => Some(*i as f64),
                            _ => None,
                        })
                        .unwrap_or(0.0)
                };
                return format!(
                    "({:.2}, {:.2}, {:.2})",
                    getf("x"),
                    getf("y"),
                    getf("z")
                );
            }
            if s.type_name == "time" {
                let get = |name: &str| -> i64 {
                    s.fields
                        .iter()
                        .find(|(n, _)| n == name)
                        .and_then(|(_, c)| match &*c.borrow() {
                            Value::Int(n) => Some(*n),
                            _ => None,
                        })
                        .unwrap_or(0)
                };
                format!(
                    "{:04}-{:02}-{:02} {:02}:{:02}:{:02}",
                    get("year"),
                    get("month"),
                    get("day"),
                    get("hour"),
                    get("minute"),
                    get("second")
                )
            } else if s.type_name == "duration" {
                let get = |name: &str| -> i64 {
                    s.fields.iter().find(|(n, _)| n == name).and_then(|(_, c)| match &*c.borrow() {
                        Value::Int(n) => Some(*n), _ => None,
                    }).unwrap_or(0)
                };
                let day = get("day");
                let hour = get("hour");
                let minute = get("minute");
                let second = get("second");
                let micro = get("micro_second");
                let mut out = String::from("P");
                if day != 0 || (hour == 0 && minute == 0 && second == 0 && micro == 0) {
                    out.push_str(&format!("{}D", day));
                }
                if hour != 0 || minute != 0 || second != 0 || micro != 0 {
                    out.push('T');
                    if hour != 0 { out.push_str(&format!("{}H", hour)); }
                    if minute != 0 { out.push_str(&format!("{}M", minute)); }
                    if second != 0 || micro != 0 {
                        if second == 0 && micro < 0 { out.push_str("-0"); } else { out.push_str(&second.to_string()); }
                        if micro != 0 {
                            let mut frac = format!("{:06}", micro.abs());
                            while frac.ends_with('0') { frac.pop(); }
                            out.push('.');
                            out.push_str(&frac);
                        }
                        out.push('S');
                    }
                }
                out
            } else {
                let mut out = String::new();
                out.push_str(&s.type_name);
                out.push('(');
                for (i, (n, c)) in s.fields.iter().enumerate() {
                    if i > 0 {
                        out.push_str(", ");
                    }
                    out.push_str(n);
                    out.push_str(": ");
                    out.push_str(&value_to_string(&c.borrow()));
                }
                out.push(')');
                out
            }
        }
        Value::Set(s) => {
            let s = s.borrow();
            let mut out = String::from("{");
            for (i, k) in s.items.iter().enumerate() {
                if i > 0 {
                    out.push_str(", ");
                }
                out.push_str(&value_to_string(&k.0));
            }
            out.push('}');
            out
        }
        Value::Bin64(n) => n.to_string(),
        Value::Bin32(n) => n.to_string(),
        Value::File(f) => {
            let f = f.borrow();
            if f.path.is_empty() {
                "file".to_string()
            } else {
                f.path.clone()
            }
        }
        Value::Enum(t, ord) => enum_to_string(t, *ord),
    }
}

pub fn enum_to_string(t: &str, ord: i64) -> String {
    match t {
        "EXCEPTION" => exception_name_by_ord(ord).unwrap_or("RANGE_ERROR").to_string(),
        "fileType" => match ord {
            0 => "FILE_ABSENT",
            1 => "FILE_UNKNOWN",
            2 => "FILE_REGULAR",
            3 => "FILE_DIR",
            4 => "FILE_CHAR",
            5 => "FILE_BLOCK",
            6 => "FILE_FIFO",
            7 => "FILE_SYMLINK",
            8 => "FILE_SOCKET",
            _ => "FILE_UNKNOWN",
        }
        .to_string(),
        "signedness" => if ord == 0 { "UNSIGNED" } else { "SIGNED" }.to_string(),
        "endianness" => if ord == 0 { "LE" } else { "BE" }.to_string(),
        "digestAlgorithm" => match ord {
            0 => "NO_DIGEST",
            1 => "MD4",
            2 => "MD5",
            3 => "RIPEMD160",
            4 => "SHA1",
            5 => "SHA224",
            6 => "SHA256",
            7 => "SHA384",
            8 => "SHA512",
            _ => "NO_DIGEST",
        }
        .to_string(),
        _ => {
            if ord == 0 {
                t.to_string()
            } else {
                format!("{}({})", t, ord)
            }
        }
    }
}

pub const EXCEPTION_NAMES: &[&str] = &[
    "OKAY_NO_ERROR",
    "MEMORY_ERROR",
    "ASSERTION_ERROR",
    "NUMERIC_ERROR",
    "OVERFLOW_ERROR",
    "RANGE_ERROR",
    "INDEX_ERROR",
    "FILE_ERROR",
    "DATABASE_ERROR",
    "GRAPHIC_ERROR",
    "ILLEGAL_ACTION",
    "CREATE_ERROR",
    "DESTROY_ERROR",
    "COPY_ERROR",
    "IN_ERROR",
];

pub fn exception_name_by_ord(ord: i64) -> Option<&'static str> {
    EXCEPTION_NAMES.get(ord as usize).copied()
}

pub fn exception_ord(name: &str) -> Option<i64> {
    EXCEPTION_NAMES.iter().position(|n| *n == name).map(|i| i as i64)
}

pub fn value_to_exception_name(v: &Value) -> Option<String> {
    match v {
        Value::Enum(t, ord) if t == "EXCEPTION" => exception_name_by_ord(*ord).map(|s| s.to_string()),
        Value::Enum(t, _) if t.ends_with("_ERROR") => Some(t.clone()),
        Value::Str(s) => Some(s.clone()),
        _ => None,
    }
}

pub fn to_str(v: &Value) -> RtResult<String> {
    Ok(value_to_string(v))
}

pub fn display_str(v: &Value) -> RtResult<String> {
    match v {
        Value::Str(s) => Ok(s.clone()),
        Value::Char(c) => {
            if *c == crate::io::EOF_CHAR {
                Ok(String::new())
            } else {
                Ok(c.to_string())
            }
        }
        _ => Ok(value_to_string(v)),
    }
}

pub fn as_bool(v: &Value) -> RtResult<bool> {
    match v {
        Value::Bool(b) => Ok(*b),
        Value::Enum(t, o) if t == "boolean" => Ok(*o != 0),
        _ => Err(type_error()),
    }
}

pub fn value_kind(v: &Value) -> String {
    match v {
        Value::Void => "void".to_string(),
        Value::Bool(_) => "boolean".to_string(),
        Value::Int(_) => "integer".to_string(),
        Value::BigInt(_) => "bigInteger".to_string(),
        Value::Rational(_) => "rational".to_string(),
        Value::Float(_) => "float".to_string(),
        Value::Complex { .. } => "complex".to_string(),
        Value::Char(_) => "char".to_string(),
        Value::Str(_) => "string".to_string(),
        Value::Array(_) => "array".to_string(),
        Value::Hash(_) => "hash".to_string(),
        Value::Struct(s) => format!("struct:{}", s.borrow().type_name),
        Value::Set(s) => if s.borrow().bit { "bitset" } else { "set" }.to_string(),
        Value::Bin64(_) => "bin64".to_string(),
        Value::Bin32(_) => "bin32".to_string(),
        Value::File(_) => "file".to_string(),
        Value::Enum(t, _) => format!("enum:{}", t),
    }
}

fn normalize_base_name(s: &str) -> String {
    s.trim().to_string()
}

pub fn matches_type(v: &Value, type_name: &str) -> bool {
    let t = normalize_base_name(type_name);
    if t.is_empty() {
        return false;
    }
    // Strip optional index/type parameter decorations for array types.
    match v {
        Value::Void => t == "void",
        Value::Bool(_) => t == "boolean" || t == "bool",
        Value::Int(_) => t == "integer" || t == "int" || t == "color" || t == "pixel",
        Value::BigInt(b) => {
            t == "bigInteger"
                || t == "bigint"
                || t == "big"
                || (t == "integer" && b.to_i64().is_some())
        }
        Value::Rational(_) => t == "rational" || t == "bigRational" || t == "bigrat",
        Value::Float(_) => t == "float",
        Value::Complex { .. } => t == "complex",
        Value::Char(_) => t == "char",
        Value::Str(_) => t == "string",
        Value::Array(a) => {
            if t == "array" || t.starts_with("array ") || t.starts_with("array[") {
                if t == "array" {
                    return true;
                }
                let hint = &a.borrow().hint;
                if hint.is_empty() {
                    return true;
                }
                // Extract the final base type word(s) from the type spelling.
                let base = t.rsplit("] ").next().unwrap_or(&t);
                let base = base.trim_start_matches("array").trim();
                if base == hint || base.ends_with(hint) {
                    return true;
                }
                if hint == "integer" && (base == "integer" || base == "int") {
                    return true;
                }
                if hint == "string" && base == "string" {
                    return true;
                }
                if base.is_empty() {
                    return true;
                }
                // Bitset arrays: elements are bit sets even when the array
                // hint was derived from a set literal ("set of integer").
                if base == "bitset" {
                    let arr = a.borrow();
                    if let Some(first) = arr.elems.first() {
                        if let Value::Set(s) = &*first.borrow() {
                            return s.borrow().bit;
                        }
                    }
                    return hint == "set of integer" || hint == "set of char";
                }
                if hint == "bitset" && (base == "set of integer" || base == "set of char") {
                    return true;
                }
                // Array of an interface type: elements are structs
                // implementing the interface; accept any struct array.
                if base == "interface" {
                    return true;
                }
                false
            } else {
                false
            }
        }
        Value::Hash(h) => {
            t == "hash"
                || t.starts_with("hash ")
                || t.starts_with("hash[")
                || if t == h.borrow().val_hint || t == h.borrow().key_hint {
                    true
                } else {
                    false
                }
        }
        Value::Struct(s) => {
            let name = &s.borrow().type_name;
            t == "struct"
                || t == *name
                || t == format!("struct:{}", name)
                || t == "object"
                || t == "time" && name == "time"
        }
        Value::Set(s) => {
            if t == "set" || t == "bitset" || t == "hashset" {
                return true;
            }
            if t.starts_with("set of") || t.starts_with("set of ") || t.starts_with("bitset(") || t.starts_with("hashset(") {
                return true;
            }
            if s.borrow().bit && (t == "set of integer" || t == "set of char") {
                return true;
            }
            false
        }
        Value::Bin64(_) => t == "bin64",
        Value::Bin32(_) => t == "bin32",
        Value::File(_) => t == "file" || t == "text" || t == "listener" || t == "inetListener",
        Value::Enum(et, _) => {
            t == "enum" || t == "EXCEPTION" && et == "EXCEPTION" || t == *et || t == format!("enum:{}", et)
        }
    }
}

// ------------------------------------------------------------- arithmetic ops

fn checked_i64_add(a: i64, b: i64) -> RtResult<i64> {
    a.checked_add(b).ok_or_else(overflow)
}
fn checked_i64_sub(a: i64, b: i64) -> RtResult<i64> {
    a.checked_sub(b).ok_or_else(overflow)
}
fn checked_i64_mul(a: i64, b: i64) -> RtResult<i64> {
    a.checked_mul(b).ok_or_else(overflow)
}

#[allow(dead_code)]
fn rational_from_parts(n: BigInt, d: BigInt) -> RtResult<BigRational> {
    if d.is_zero() {
        return Err(numeric_error());
    }
    Ok(BigRational::new(n, d))
}

pub(crate) fn int_div(a: i64, b: i64) -> RtResult<i64> {
    if b == 0 {
        return Err(numeric_error());
    }
    if a == i64::MIN && b == -1 {
        return Err(overflow());
    }
    Ok(a / b)
}
pub(crate) fn int_rem(a: i64, b: i64) -> RtResult<i64> {
    if b == 0 {
        return Err(numeric_error());
    }
    if a == i64::MIN && b == -1 {
        return Err(overflow());
    }
    Ok(a % b)
}
pub(crate) fn int_mdiv(a: i64, b: i64) -> RtResult<i64> {
    if b == 0 {
        return Err(numeric_error());
    }
    if a == i64::MIN && b == -1 {
        return Err(overflow());
    }
    let q = a / b;
    let r = a % b;
    if r != 0 && ((r < 0) != (b < 0)) {
        q.checked_sub(1).ok_or_else(overflow)
    } else {
        Ok(q)
    }
}
pub(crate) fn int_mod(a: i64, b: i64) -> RtResult<i64> {
    if b == 0 {
        return Err(numeric_error());
    }
    if a == i64::MIN && b == -1 {
        return Err(overflow());
    }
    let r = a % b;
    if r != 0 && ((r < 0) != (b < 0)) {
        r.checked_add(b).ok_or_else(overflow)
    } else {
        Ok(r)
    }
}
pub(crate) fn int_ceil_div(a: i64, b: i64) -> RtResult<i64> {
    if b == 0 {
        return Err(numeric_error());
    }
    if a == i64::MIN && b == -1 {
        return Err(overflow());
    }
    let q = a / b;
    let r = a % b;
    if r != 0 && ((r < 0) == (b < 0)) {
        q.checked_add(1).ok_or_else(overflow)
    } else {
        Ok(q)
    }
}

pub(crate) fn int_pow(base: i64, exp: i64) -> RtResult<i64> {
    if exp < 0 {
        return Err(numeric_error());
    }
    let mut result: i64 = 1;
    let mut b = base;
    let mut e = exp as u64;
    while e > 0 {
        if e & 1 == 1 {
            result = checked_i64_mul(result, b)?;
        }
        e >>= 1;
        if e > 0 {
            b = checked_i64_mul(b, b)?;
        }
    }
    Ok(result)
}

pub(crate) fn bigint_pow(base: &BigInt, exp: i64) -> RtResult<BigInt> {
    if exp < 0 {
        return Err(numeric_error());
    }
    let mut result = BigInt::from(1);
    let mut b = base.clone();
    let mut e = exp as u64;
    while e > 0 {
        if e & 1 == 1 {
            result *= &b;
        }
        e >>= 1;
        if e > 0 {
            b = &b * &b;
        }
    }
    Ok(result)
}

pub(crate) fn rational_pow(base: &BigRational, exp: i64) -> RtResult<BigRational> {
    if exp >= 0 {
        let e = exp as u32;
        let n = base.numer().pow(e);
        let d = base.denom().pow(e);
        Ok(BigRational::new(n, d))
    } else {
        if base.numer().is_zero() {
            return Err(numeric_error());
        }
        let e = exp.unsigned_abs() as u32;
        let n = base.denom().pow(e);
        let d = base.numer().pow(e);
        Ok(BigRational::new(n, d))
    }
}

fn num_add(a: Value, b: Value) -> RtResult<Value> {
    if let (Value::Int(x), Value::Int(y)) = (&a, &b) {
        return Ok(Value::Int(checked_i64_add(*x, *y)?));
    }
    // Enum range steps: enumValue + integer advances the ordinal.
    match (&a, &b) {
        (Value::Enum(t, o), Value::Int(n)) => {
            return Ok(Value::Enum(t.clone(), o + *n));
        }
        (Value::Int(n), Value::Enum(t, o)) => {
            return Ok(Value::Enum(t.clone(), o + *n));
        }
        _ => {}
    }
    if matches!(a, Value::Complex { .. }) || matches!(b, Value::Complex { .. }) {
        let (ar, ai) = complex_parts(&a).ok_or_else(|| type_error())?;
        let (br, bi) = complex_parts(&b).ok_or_else(|| type_error())?;
        return Ok(Value::Complex { re: ar + br, im: ai + bi });
    }
    if matches!(a, Value::Float(_)) || matches!(b, Value::Float(_)) {
        let x = to_f64(&a).ok_or_else(|| type_error())?;
        let y = to_f64(&b).ok_or_else(|| type_error())?;
        return Ok(Value::Float(x + y));
    }
    if matches!(a, Value::Rational(_)) || matches!(b, Value::Rational(_)) {
        let x = to_rational(&a).ok_or_else(|| type_error())?;
        let y = to_rational(&b).ok_or_else(|| type_error())?;
        return Ok(Value::Rational(x + y));
    }
    if matches!(a, Value::BigInt(_)) || matches!(b, Value::BigInt(_)) {
        let x = to_bigint(&a).ok_or_else(|| type_error())?;
        let y = to_bigint(&b).ok_or_else(|| type_error())?;
        return Ok(Value::BigInt(x + y));
    }
    Err(type_error())
}

fn num_sub(a: Value, b: Value) -> RtResult<Value> {
    if let (Value::Int(x), Value::Int(y)) = (&a, &b) {
        return Ok(Value::Int(checked_i64_sub(*x, *y)?));
    }
    if let (Value::Enum(t, o), Value::Int(n)) = (&a, &b) {
        return Ok(Value::Enum(t.clone(), o - *n));
    }
    if matches!(a, Value::Complex { .. }) || matches!(b, Value::Complex { .. }) {
        let (ar, ai) = complex_parts(&a).ok_or_else(|| type_error())?;
        let (br, bi) = complex_parts(&b).ok_or_else(|| type_error())?;
        return Ok(Value::Complex { re: ar - br, im: ai - bi });
    }
    if matches!(a, Value::Float(_)) || matches!(b, Value::Float(_)) {
        let x = to_f64(&a).ok_or_else(|| type_error())?;
        let y = to_f64(&b).ok_or_else(|| type_error())?;
        return Ok(Value::Float(x - y));
    }
    if matches!(a, Value::Rational(_)) || matches!(b, Value::Rational(_)) {
        let x = to_rational(&a).ok_or_else(|| type_error())?;
        let y = to_rational(&b).ok_or_else(|| type_error())?;
        return Ok(Value::Rational(x - y));
    }
    if matches!(a, Value::BigInt(_)) || matches!(b, Value::BigInt(_)) {
        let x = to_bigint(&a).ok_or_else(|| type_error())?;
        let y = to_bigint(&b).ok_or_else(|| type_error())?;
        return Ok(Value::BigInt(x - y));
    }
    Err(type_error())
}

fn num_mul(a: Value, b: Value) -> RtResult<Value> {
    if let (Value::Int(x), Value::Int(y)) = (&a, &b) {
        return Ok(Value::Int(checked_i64_mul(*x, *y)?));
    }
    if matches!(a, Value::Complex { .. }) || matches!(b, Value::Complex { .. }) {
        let (ar, ai) = complex_parts(&a).ok_or_else(|| type_error())?;
        let (br, bi) = complex_parts(&b).ok_or_else(|| type_error())?;
        return Ok(Value::Complex {
            re: ar * br - ai * bi,
            im: ar * bi + ai * br,
        });
    }
    if matches!(a, Value::Float(_)) || matches!(b, Value::Float(_)) {
        let x = to_f64(&a).ok_or_else(|| type_error())?;
        let y = to_f64(&b).ok_or_else(|| type_error())?;
        return Ok(Value::Float(x * y));
    }
    if matches!(a, Value::Rational(_)) || matches!(b, Value::Rational(_)) {
        let x = to_rational(&a).ok_or_else(|| type_error())?;
        let y = to_rational(&b).ok_or_else(|| type_error())?;
        return Ok(Value::Rational(x * y));
    }
    if matches!(a, Value::BigInt(_)) || matches!(b, Value::BigInt(_)) {
        let x = to_bigint(&a).ok_or_else(|| type_error())?;
        let y = to_bigint(&b).ok_or_else(|| type_error())?;
        return Ok(Value::BigInt(x * y));
    }
    Err(type_error())
}

fn num_div(a: Value, b: Value) -> RtResult<Value> {
    if matches!(a, Value::Complex { .. }) || matches!(b, Value::Complex { .. }) {
        let (ar, ai) = complex_parts(&a).ok_or_else(|| type_error())?;
        let (br, bi) = complex_parts(&b).ok_or_else(|| type_error())?;
        let den = br * br + bi * bi;
        return Ok(Value::Complex {
            re: (ar * br + ai * bi) / den,
            im: (ai * br - ar * bi) / den,
        });
    }
    if matches!(a, Value::Float(_)) || matches!(b, Value::Float(_)) {
        let x = to_f64(&a).ok_or_else(|| type_error())?;
        let y = to_f64(&b).ok_or_else(|| type_error())?;
        return Ok(Value::Float(x / y));
    }
    if let (Value::Int(x), Value::Int(y)) = (&a, &b) {
        if *y == 0 {
            // Seed7 rationals allow a zero denominator (1/0, 0/0).
            return Ok(Value::Rational(BigRational::new_raw(
                BigInt::from(*x),
                BigInt::from(*y),
            )));
        }
        return Ok(Value::Rational(BigRational::new(BigInt::from(*x), BigInt::from(*y))));
    }
    if let (Some(x), Some(y)) = (to_rational(&a), to_rational(&b)) {
        if y.numer().is_zero() {
            return Err(numeric_error());
        }
        return Ok(Value::Rational(x / y));
    }
    Err(type_error())
}

fn float_rem(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() || b == 0.0 || a.is_infinite() {
        return f64::NAN;
    }
    if b.is_infinite() {
        return a;
    }
    a % b
}

fn float_mod(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() || b == 0.0 || a.is_infinite() {
        return f64::NAN;
    }
    if b.is_infinite() {
        return if a == 0.0 {
            a
        } else if (a > 0.0) == (b > 0.0) {
            a
        } else {
            b
        };
    }
    if a == 0.0 {
        return a;
    }
    let r = a - (a / b).floor() * b;
    r
}

#[allow(dead_code)]
fn set_new_from(items: impl IntoIterator<Item = Value>, bit: bool) -> Value {
    let mut s = BTreeSet::new();
    for it in items {
        s.insert(SKey(it));
    }
    Value::Set(Rc::new(std::cell::RefCell::new(SetVal { items: s, bit })))
}

fn set_op(a: &Value, b: &Value, op: &str) -> RtResult<Value> {
    let (sa, sb) = match (a, b) {
        (Value::Set(x), Value::Set(y)) => (x.borrow(), y.borrow()),
        _ => return Err(type_error()),
    };
    let bit = sa.bit;
    let mut out = BTreeSet::new();
    match op {
        "&" => {
            for k in sa.items.iter() {
                if sb.items.contains(k) {
                    out.insert(SKey(deep_clone(&k.0)));
                }
            }
        }
        "|" => {
            for k in sa.items.iter().chain(sb.items.iter()) {
                out.insert(SKey(deep_clone(&k.0)));
            }
        }
        "><" => {
            for k in sa.items.iter() {
                if !sb.items.contains(k) {
                    out.insert(SKey(deep_clone(&k.0)));
                }
            }
            for k in sb.items.iter() {
                if !sa.items.contains(k) {
                    out.insert(SKey(deep_clone(&k.0)));
                }
            }
        }
        "-" => {
            for k in sa.items.iter() {
                if !sb.items.contains(k) {
                    out.insert(SKey(deep_clone(&k.0)));
                }
            }
        }
        _ => return Err(type_error()),
    }
    Ok(Value::Set(Rc::new(std::cell::RefCell::new(SetVal { items: out, bit }))))
}

fn set_compare(a: &Value, b: &Value, op: &str) -> RtResult<bool> {
    let (sa, sb) = match (a, b) {
        (Value::Set(x), Value::Set(y)) => (x.borrow(), y.borrow()),
        _ => return Err(type_error()),
    };
    let subset = sa.items.iter().all(|k| sb.items.contains(k));
    let superset = sb.items.iter().all(|k| sa.items.contains(k));
    let equal = subset && superset;
    Ok(match op {
        "<" => subset && !equal,
        "<=" => subset,
        ">" => superset && !equal,
        ">=" => superset,
        _ => false,
    })
}

fn contains_value(container: &Value, needle: &Value) -> RtResult<bool> {
    if crate::cells::json_struct_kind(container).as_deref() == Some("jsonObject") {
        let elems = crate::cells::field_get(container, "elements")?;
        return contains_value(&elems, needle);
    }
    match container {
        Value::Set(s) => Ok(s.borrow().items.contains(&SKey(needle.clone()))),
        Value::Hash(h) => Ok(h.borrow().map.contains_key(&HKey(needle.clone()))),
        Value::Array(a) => {
            let a = a.borrow();
            Ok(a.elems.iter().any(|c| values_eq(&c.borrow(), needle)))
        }
        Value::Str(s) => match needle {
            Value::Char(c) => Ok(s.contains(*c)),
            Value::Str(sub) => Ok(s.contains(sub.as_str())),
            _ => Ok(false),
        },
        _ => Err(type_error()),
    }
}

fn concat_arrays(a: &Value, b: &Value) -> RtResult<Value> {
    let (aa, bb) = match (a, b) {
        (Value::Array(x), Value::Array(y)) => (x.borrow(), y.borrow()),
        _ => return Err(type_error()),
    };
    let mut elems = Vec::with_capacity(aa.elems.len() + bb.elems.len());
    for c in aa.elems.iter() {
        elems.push(Rc::new(std::cell::RefCell::new(deep_clone(&c.borrow()))));
    }
    for c in bb.elems.iter() {
        elems.push(Rc::new(std::cell::RefCell::new(deep_clone(&c.borrow()))));
    }
    let hint = if aa.hint.is_empty() { bb.hint.clone() } else { aa.hint.clone() };
    Ok(Value::Array(Rc::new(std::cell::RefCell::new(ArrayVal {
        start: aa.start,
        start_char: aa.start_char,
        elems,
        hint,
    }))))
}

fn compare_ordered(a: &Value, b: &Value, op: &str) -> RtResult<bool> {
    if let (Value::Set(_), Value::Set(_)) = (a, b) {
        return set_compare(a, b, op);
    }
    if matches!(a, Value::Float(_)) || matches!(b, Value::Float(_)) {
        if let (Some(x), Some(y)) = (to_f64(a), to_f64(b)) {
            return Ok(match op {
                "<" => x < y,
                ">" => x > y,
                "<=" => x <= y,
                ">=" => x >= y,
                _ => false,
            });
        }
    }
    let ord = cmp_values(a, b);
    Ok(match ord {
        Some(o) => match op {
            "<" => o == Ordering::Less,
            ">" => o == Ordering::Greater,
            "<=" => o != Ordering::Greater,
            ">=" => o != Ordering::Less,
            _ => false,
        },
        None => false,
    })
}

fn value_eq_num(a: &Value, b: &Value) -> bool {
    if matches!(a, Value::Float(_)) || matches!(b, Value::Float(_)) {
        if let (Some(x), Some(y)) = (to_f64(a), to_f64(b)) {
            return x == y;
        }
    }
    values_eq(a, b)
}

fn numeric_pow(a: &Value, b: &Value) -> RtResult<Value> {
    match a {
        Value::Int(base) => {
            let exp = match b {
                Value::Int(e) => *e,
                Value::BigInt(be) => be.to_i64().ok_or_else(overflow)?,
                _ => return Err(type_error()),
            };
            Ok(Value::Int(int_pow(*base, exp)?))
        }
        Value::BigInt(base) => {
            let exp = match b {
                Value::Int(e) => *e,
                Value::BigInt(be) => be.to_i64().ok_or_else(overflow)?,
                _ => return Err(type_error()),
            };
            Ok(Value::BigInt(bigint_pow(base, exp)?))
        }
        Value::Rational(base) => {
            let exp = match b {
                Value::Int(e) => *e,
                Value::BigInt(be) => be.to_i64().ok_or_else(overflow)?,
                _ => return Err(type_error()),
            };
            Ok(Value::Rational(rational_pow(base, exp)?))
        }
        Value::Float(base) => match b {
            Value::Int(e) => {
                let e32 = (*e).clamp(i32::MIN as i64, i32::MAX as i64) as i32;
                if *e > i32::MAX as i64 {
                    Ok(Value::Float(if base.abs() > 1.0 {
                        if *base < 0.0 && e % 2 != 0 { f64::NEG_INFINITY } else { f64::INFINITY }
                    } else if *base == 0.0 {
                        0.0
                    } else if base.abs() < 1.0 {
                        0.0
                    } else {
                        1.0
                    }))
                } else if *e < i32::MIN as i64 {
                    Ok(Value::Float(if base.abs() > 1.0 {
                        0.0
                    } else {
                        f64::INFINITY
                    }))
                } else {
                    Ok(Value::Float(base.powi(e32)))
                }
            }
            Value::Float(e) => Ok(Value::Float(base.powf(*e))),
            Value::BigInt(be) => {
                let e = be.to_f64().ok_or_else(overflow)?;
                Ok(Value::Float(base.powf(e)))
            }
            Value::Rational(r) => {
                let e = rat_to_f64(r).ok_or_else(overflow)?;
                Ok(Value::Float(base.powf(e)))
            }
            _ => Err(type_error()),
        },
        Value::Complex { re, im } => match b {
            Value::Int(e) => {
                let r = (re * re + im * im).sqrt().powi((*e).clamp(i32::MIN as i64, i32::MAX as i64) as i32);
                let phi = im.atan2(*re) * (*e as f64);
                Ok(Value::Complex { re: r * phi.cos(), im: r * phi.sin() })
            }
            Value::Float(e) => {
                let r = (re * re + im * im).sqrt().powf(*e);
                let phi = im.atan2(*re) * *e;
                Ok(Value::Complex { re: r * phi.cos(), im: r * phi.sin() })
            }
            _ => Err(type_error()),
        },
        _ => Err(type_error()),
    }
}

pub fn op_bin(op: &str, a: Value, b: Value) -> RtResult<Value> {
    // Hot path for the overwhelmingly common integer operations.
    if let (Value::Int(x), Value::Int(y)) = (&a, &b) {
        let (x, y) = (*x, *y);
        let bytes = op.as_bytes();
        match bytes.len() {
            1 => match bytes[0] {
                b'+' => return x.checked_add(y).map(Value::Int).ok_or_else(overflow),
                b'-' => return x.checked_sub(y).map(Value::Int).ok_or_else(overflow),
                b'*' => return x.checked_mul(y).map(Value::Int).ok_or_else(overflow),
                b'=' => return Ok(Value::Bool(x == y)),
                b'<' => return Ok(Value::Bool(x < y)),
                b'>' => return Ok(Value::Bool(x > y)),
                b'&' => return Ok(Value::Int(x & y)),
                b'|' => return Ok(Value::Int(x | y)),
                _ => {}
            },
            2 => match bytes {
                b"**" => return int_pow(x, y).map(Value::Int),
                b"<>" => return Ok(Value::Bool(x != y)),
                b"<=" => return Ok(Value::Bool(x <= y)),
                b">=" => return Ok(Value::Bool(x >= y)),
                b"><" => return Ok(Value::Int(x ^ y)),
                b"<<" => {
                    if y < 0 || y >= 64 {
                        return Err(overflow());
                    }
                    let r = (x as i128) << (y as u32);
                    if r < i64::MIN as i128 || r > i64::MAX as i128 {
                        return Err(overflow());
                    }
                    return Ok(Value::Int(r as i64));
                }
                b">>" => {
                    if y < 0 || y >= 64 {
                        return Err(overflow());
                    }
                    return Ok(Value::Int(x >> (y as u32)));
                }
                _ => {}
            },
            3 => match bytes {
                b"div" => return int_div(x, y).map(Value::Int),
                b"rem" => return int_rem(x, y).map(Value::Int),
                b"mod" => return int_mod(x, y).map(Value::Int),
                _ => {}
            },
            4 => {
                if bytes == b"mdiv" {
                    return int_mdiv(x, y).map(Value::Int);
                }
            }
            7 => {
                if bytes == b"ceilDiv" {
                    return int_ceil_div(x, y).map(Value::Int);
                }
            }
            _ => {}
        }
    }
    // vector3d arithmetic (vector3d.s7i operators).
    if let (Some((ax, ay, az)), Some((bx, by, bz))) =
        (crate::cells::vec3_of(&a), crate::cells::vec3_of(&b))
    {
        match op {
            "+" => return Ok(crate::cells::make_vec3(ax + bx, ay + by, az + bz)),
            "-" => return Ok(crate::cells::make_vec3(ax - bx, ay - by, az - bz)),
            "=" => return Ok(Value::Bool(ax == bx && ay == by && az == bz)),
            "<>" => return Ok(Value::Bool(!(ax == bx && ay == by && az == bz))),
            _ => {}
        }
    }
    if let Some((ax, ay, az)) = crate::cells::vec3_of(&a) {
        if let Some(s) = to_f64(&b) {
            match op {
                "*" => return Ok(crate::cells::make_vec3(ax * s, ay * s, az * s)),
                "/" => return Ok(crate::cells::make_vec3(ax / s, ay / s, az / s)),
                "+" => return Ok(crate::cells::make_vec3(ax + s, ay + s, az + s)),
                "-" => return Ok(crate::cells::make_vec3(ax - s, ay - s, az - s)),
                _ => {}
            }
        }
    }
    if let Some((bx, by, bz)) = crate::cells::vec3_of(&b) {
        if op == "*" {
            if let Some(s) = to_f64(&a) {
                return Ok(crate::cells::make_vec3(s * bx, s * by, s * bz));
            }
        }
    }
    match op {
        "+" => {
            if let (Value::Char(c), Value::Int(n)) = (&a, &b) {
                return char_offset(*c, *n);
            }
            if let (Value::Int(n), Value::Char(c)) = (&a, &b) {
                return char_offset(*c, *n);
            }
            if let (Some(ta), Some(db)) =
                (time_to_micros(&a), duration_to_micros(&b))
            {
                return Ok(time_from_micros(ta as i128 + db, &a));
            }
            if let (Some(da), Some(tb)) =
                (duration_to_micros(&a), time_to_micros(&b))
            {
                return Ok(time_from_micros(da + tb as i128, &b));
            }
            if let (Some(da), Some(db)) =
                (duration_to_micros(&a), duration_to_micros(&b))
            {
                let total =
                    (da + db).clamp(i64::MIN as i128, i64::MAX as i128) as i64;
                return Ok(crate::cells::make_duration(total));
            }
            num_add(a, b)
        }
        "-" => {
            if let (Value::Char(c), Value::Int(n)) = (&a, &b) {
                return char_offset(*c, -*n);
            }
            if let (Value::Char(x), Value::Char(y)) = (&a, &b) {
                return Ok(Value::Int(*x as i64 - *y as i64));
            }
            if let (Value::Set(_), Value::Set(_)) = (&a, &b) {
                return set_op(&a, &b, "-");
            }
            if let (Some(ta), Some(tb)) = (time_to_micros(&a), time_to_micros(&b)) {
                return Ok(crate::cells::make_duration(ta - tb));
            }
            if let (Some(ta), Some(db)) =
                (time_to_micros(&a), duration_to_micros(&b))
            {
                return Ok(time_from_micros(ta as i128 - db, &a));
            }
            if let (Some(da), Some(db)) =
                (duration_to_micros(&a), duration_to_micros(&b))
            {
                let total =
                    (da - db).clamp(i64::MIN as i128, i64::MAX as i128) as i64;
                return Ok(crate::cells::make_duration(total));
            }
            num_sub(a, b)
        }
        "parse" => {
            let s = match &b {
                Value::Str(s) => s.clone(),
                Value::Char(c) => c.to_string(),
                _ => return Err(type_error()),
            };
            parse_as_value(&a, &s)
        }
        "*" => num_mul(a, b),
        "/" => num_div(a, b),
        "div" | "rem" | "mdiv" | "ceilDiv" | "mod" => {
            if matches!(a, Value::Float(_)) || matches!(b, Value::Float(_)) {
                let x = to_f64(&a).ok_or_else(|| type_error())?;
                let y = to_f64(&b).ok_or_else(|| type_error())?;
                return match op {
                    "rem" => Ok(Value::Float(float_rem(x, y))),
                    "mod" => Ok(Value::Float(float_mod(x, y))),
                    _ => Err(type_error()),
                };
            }
            if matches!(a, Value::BigInt(_)) || matches!(b, Value::BigInt(_)) {
                let x = to_bigint(&a).ok_or_else(|| type_error())?;
                let y = to_bigint(&b).ok_or_else(|| type_error())?;
                if y.is_zero() {
                    return Err(numeric_error());
                }
                let r = match op {
                    "div" => x / y,
                    "rem" => x % y,
                    "mdiv" => x.div_floor(&y),
                    "mod" => x.mod_floor(&y),
                    "ceilDiv" => -(-x).div_floor(&y),
                    _ => unreachable!(),
                };
                return Ok(Value::BigInt(r));
            }
            let x = match a {
                Value::Int(n) => n,
                _ => return Err(type_error()),
            };
            let y = match b {
                Value::Int(n) => n,
                _ => return Err(type_error()),
            };
            let r = match op {
                "div" => int_div(x, y)?,
                "rem" => int_rem(x, y)?,
                "mdiv" => int_mdiv(x, y)?,
                "mod" => int_mod(x, y)?,
                "ceilDiv" => int_ceil_div(x, y)?,
                _ => unreachable!(),
            };
            Ok(Value::Int(r))
        }
        "divRem" => {
            let x = to_bigint(&a).ok_or_else(|| type_error())?;
            let y = to_bigint(&b).ok_or_else(|| type_error())?;
            if y.is_zero() {
                return Err(numeric_error());
            }
            Ok(crate::cells::make_struct(
                "quotRem",
                vec![
                    ("quotient", cell_new(Value::BigInt(&x / &y))),
                    ("remainder", cell_new(Value::BigInt(&x % &y))),
                ],
            ))
        }
        "**" => numeric_pow(&a, &b),
        "<<" | ">>" => {
            let shift = match b {
                Value::Int(n) => n,
                _ => return Err(type_error()),
            };
            match a {
                Value::Int(n) => {
                    if shift < 0 || shift >= 64 {
                        return Err(overflow());
                    }
                    if op == "<<" {
                        let r = (n as i128) << (shift as u32);
                        if r < i64::MIN as i128 || r > i64::MAX as i128 {
                            return Err(overflow());
                        }
                        Ok(Value::Int(r as i64))
                    } else {
                        Ok(Value::Int(n >> (shift as u32)))
                    }
                }
                Value::BigInt(n) => {
                    // Negative shift counts reverse the direction
                    // (bigint.s7i BIG_LSHIFT/BIG_RSHIFT semantics).
                    let (left, amount) = if shift < 0 {
                        (op == ">>", shift.unsigned_abs() as usize)
                    } else {
                        (op == "<<", shift as usize)
                    };
                    if left {
                        Ok(Value::BigInt(n << amount))
                    } else {
                        Ok(Value::BigInt(n >> amount))
                    }
                }
                Value::Bin64(n) => {
                    if shift < 0 || shift >= 64 {
                        return Err(overflow());
                    }
                    if op == "<<" {
                        Ok(Value::Bin64(n.wrapping_shl(shift as u32)))
                    } else {
                        Ok(Value::Bin64(n.wrapping_shr(shift as u32)))
                    }
                }
                Value::Bin32(n) => {
                    if shift < 0 || shift >= 64 {
                        return Err(overflow());
                    }
                    let pat = n as u32;
                    if shift >= 32 {
                        Ok(Value::Bin32(0))
                    } else if op == "<<" {
                        Ok(Value::Bin32(pat.wrapping_shl(shift as u32) as i64))
                    } else {
                        Ok(Value::Bin32(pat.wrapping_shr(shift as u32) as i64))
                    }
                }
                Value::Float(f) => {
                    let p = 2.0f64.powi(shift.clamp(i32::MIN as i64, i32::MAX as i64) as i32);
                    if op == "<<" {
                        Ok(Value::Float(f * p))
                    } else {
                        Ok(Value::Float(f / p))
                    }
                }
                _ => Err(type_error()),
            }
        }
        "&" => match (&a, &b) {
            // Dialog element composition (dialog.s7i `&`): keep the
            // left element headlessly.
            (Value::Struct(_), _) => Ok(a.clone()),
            (_, Value::Struct(_)) => Ok(b.clone()),
            // Dialog stubs returning Void / numeric sizes compose away.
            (Value::Void, _) => Ok(b.clone()),
            (_, Value::Void) => Ok(a.clone()),
            (Value::Int(x), Value::Int(y)) => Ok(Value::Int(x & y)),
            (Value::Int(_), _) => Ok(b.clone()),
            (_, Value::Int(_)) => Ok(a.clone()),
            (Value::Set(_), Value::Set(_)) => set_op(&a, &b, "&"),
            (Value::Str(_), _) | (_, Value::Str(_)) => {
                let sa = match &a {
                    Value::Str(s) => s.clone(),
                    Value::Char(c) => c.to_string(),
                    _ => return Err(type_error()),
                };
                let sb = match &b {
                    Value::Str(s) => s.clone(),
                    Value::Char(c) => c.to_string(),
                    _ => return Err(type_error()),
                };
                Ok(Value::Str(sa + &sb))
            }
            (Value::Array(_), Value::Array(_)) => concat_arrays(&a, &b),
            (Value::Bool(x), Value::Bool(y)) => Ok(Value::Bool(*x && *y)),
            (Value::Bin64(x), Value::Bin64(y)) => Ok(Value::Bin64(x & y)),
            (Value::Bin32(x), Value::Bin32(y)) => Ok(Value::Bin32(((*x as u32) & (*y as u32)) as i64)),
            _ => Err(type_error()),
        },
        "|" => match (&a, &b) {
            (Value::Set(_), Value::Set(_)) => set_op(&a, &b, "|"),
            (Value::Bool(x), Value::Bool(y)) => Ok(Value::Bool(*x || *y)),
            (Value::Bin64(x), Value::Bin64(y)) => Ok(Value::Bin64(x | y)),
            (Value::Bin32(x), Value::Bin32(y)) => Ok(Value::Bin32(((*x as u32) | (*y as u32)) as i64)),
            (Value::Int(x), Value::Int(y)) => Ok(Value::Int(x | y)),
            _ => Err(type_error()),
        },
        "><" => match (&a, &b) {
            (Value::Set(_), Value::Set(_)) => set_op(&a, &b, "><"),
            (Value::Bool(x), Value::Bool(y)) => Ok(Value::Bool(x ^ y)),
            (Value::Bin64(x), Value::Bin64(y)) => Ok(Value::Bin64(x ^ y)),
            (Value::Bin32(x), Value::Bin32(y)) => Ok(Value::Bin32(((*x as u32) ^ (*y as u32)) as i64)),
            (Value::Int(x), Value::Int(y)) => Ok(Value::Int(x ^ y)),
            _ => Err(type_error()),
        },
        "and" => match (&a, &b) {
            (Value::Bool(x), Value::Bool(y)) => Ok(Value::Bool(*x && *y)),
            _ => Err(type_error()),
        },
        "or" => match (&a, &b) {
            (Value::Bool(x), Value::Bool(y)) => Ok(Value::Bool(*x || *y)),
            _ => Err(type_error()),
        },
        "xor" => match (&a, &b) {
            (Value::Bool(x), Value::Bool(y)) => Ok(Value::Bool(x ^ y)),
            _ => Err(type_error()),
        },
        "=" => Ok(Value::Bool(value_eq_num(&a, &b))),
        "<>" => Ok(Value::Bool(!value_eq_num(&a, &b))),
        "<" | ">" | "<=" | ">=" => Ok(Value::Bool(compare_ordered(&a, &b, op)?)),
        "in" => Ok(Value::Bool(contains_value(&b, &a)?)),
        "not in" => Ok(Value::Bool(!contains_value(&b, &a)?)),
        "times" => {
            // `enumType times template` (enum-indexed array creation
            // such as `boolean times statRecord.value`): one element
            // per enum value.
            if let Value::Struct(s) = &a {
                let is_type_val = s.borrow().type_name == "type";
                if is_type_val {
                    if let Ok(Value::Str(tname)) = crate::cells::field_get(&a, "name") {
                        let count = enum_len(&tname)
                            .or(if tname == "boolean" { Some(2) } else { None });
                        if let Some(n) = count {
                            if n < 0 {
                                return Err(range_error());
                            }
                            let mut elems = Vec::with_capacity(n as usize);
                            for _ in 0..n {
                                elems.push(deep_clone(&b));
                            }
                            let hint = hint_of_value(&b);
                            return Ok(new_array_val(1, elems, &hint));
                        }
                    }
                }
            }
            let n = match a {
                Value::Int(n) => n,
                _ => return Err(type_error()),
            };
            if n < 0 {
                return Err(range_error());
            }
            let mut elems = Vec::with_capacity(n as usize);
            for _ in 0..n {
                elems.push(deep_clone(&b));
            }
            let hint = hint_of_value(&b);
            Ok(new_array_val(1, elems, &hint))
        }
        "mult" => match (&a, &b) {
            (Value::Str(s), Value::Int(n)) => {
                if *n < 0 {
                    return Err(range_error());
                }
                Ok(Value::Str(s.repeat(*n as usize)))
            }
            (Value::Int(n), Value::Str(s)) => {
                if *n < 0 {
                    return Err(range_error());
                }
                Ok(Value::Str(s.repeat(*n as usize)))
            }
            _ => num_mul(a, b),
        },
        "find" => match (&a, &b) {
            (Value::Str(hay), Value::Str(needle)) => {
                if needle.is_empty() {
                    return Ok(Value::Int(0));
                }
                let r = hay.find(needle.as_str()).map(|i| hay[..i].chars().count() as i64 + 1).unwrap_or(0);
                Ok(Value::Int(r))
            }
            (Value::Str(hay), Value::Char(c)) => {
                let r = hay.find(*c).map(|i| hay[..i].chars().count() as i64 + 1).unwrap_or(0);
                Ok(Value::Int(r))
            }
            _ => Err(type_error()),
        },
        "lpad" | "rpad" | "lpad0" => {
            let n = match b {
                Value::Int(n) => n,
                _ => return Err(type_error()),
            };
            let s = match &a {
                Value::Str(s) => s.clone(),
                Value::Char(c) => c.to_string(),
                _ => value_to_string(&a),
            };
            let n = if n <= 0 { 0usize } else { n as usize };
            Ok(Value::Str(pad_string(&s, n, op)))
        }
        "sci" => {
            let p = match b {
                Value::Int(n) => n,
                _ => return Err(type_error()),
            };
            match &a {
                Value::Float(f) => Ok(Value::Str(float_fixed_sci(*f, p)?)),
                Value::Int(n) => Ok(Value::Str(int_sci_str(*n, p)?)),
                Value::BigInt(n) => Ok(Value::Str(bigint_sci_str(n, p)?)),
                Value::Rational(r) => Ok(Value::Str(rational_sci_str(r, p)?)),
                Value::Complex { re, im } => {
                    let rs = float_fixed_sci(*re, p)?;
                    let is = float_fixed_sci(*im, p)?;
                    let ims = format!("{}i", is);
                    if ims.starts_with('-') {
                        Ok(Value::Str(format!("{}{}", rs, ims)))
                    } else {
                        Ok(Value::Str(format!("{}+{}", rs, ims)))
                    }
                }
                _ => Err(type_error()),
            }
        }
        "exp" => {
            let p = match b {
                Value::Int(n) => n,
                _ => return Err(type_error()),
            };
            let s = match &a {
                Value::Str(s) => s.as_str(),
                _ => return Err(type_error()),
            };
            Ok(Value::Str(exp_pad_string(s, p)))
        }
        "radix" | "RADIX" => {
            let base = match b {
                Value::Int(n) => n,
                _ => return Err(type_error()),
            };
            if !(2..=36).contains(&base) {
                return Err(range_error());
            }
            let upper = op == "RADIX";
            let s = match &a {
                Value::Int(n) => format_i64_radix(*n, base as u32, upper),
                Value::BigInt(n) => format_bigint_radix(n, base as u32, upper),
                Value::Bin64(n) => format_u64_radix(*n, base as u32, upper),
                Value::Bin32(n) => format_u64_radix((*n as u32) as u64, base as u32, upper),
                _ => return Err(type_error()),
            };
            Ok(Value::Str(s))
        }
        "digits" => {
            let p = match b {
                Value::Int(n) => n,
                _ => return Err(type_error()),
            };
            match &a {
                Value::Float(f) => Ok(Value::Str(float_digits_str(*f, p)?)),
                Value::Rational(r) => Ok(Value::Str(rational_digits_str(r, p)?)),
                Value::Complex { re, im } => {
                    let rs = float_digits_str(*re, p)?;
                    let is = float_digits_str(*im, p)?;
                    let ims = format!("{}i", is);
                    if ims.starts_with('-') {
                        Ok(Value::Str(format!("{}{}", rs, ims)))
                    } else {
                        Ok(Value::Str(format!("{}+{}", rs, ims)))
                    }
                }
                Value::Int(n) => {
                    if p < 0 {
                        return Err(range_error());
                    }
                    let s = n.to_string();
                    if p == 0 {
                        Ok(Value::Str(s))
                    } else {
                        Ok(Value::Str(format!("{}.{}", s, "0".repeat(p as usize))))
                    }
                }
                _ => Err(type_error()),
            }
        }
        "val" => {
            let s = match &a {
                Value::Str(s) => s.clone(),
                _ => return Err(type_error()),
            };
            let base = match b {
                Value::Int(n) => n,
                _ => 10,
            };
            let v = parse_i64_base(&s, base)?;
            Ok(Value::Int(v))
        }
        "!" => {
            // Binomial coefficient n ! k.
            if matches!(a, Value::BigInt(_)) || matches!(b, Value::BigInt(_)) {
                let n = to_bigint(&a).ok_or_else(|| type_error())?;
                let k = to_bigint(&b).ok_or_else(|| type_error())?;
                return Ok(Value::BigInt(binom_bigint(&n, &k)));
            }
            let n = match &a {
                Value::Int(n) => *n,
                _ => return Err(type_error()),
            };
            let k = match &b {
                Value::Int(k) => *k,
                _ => return Err(type_error()),
            };
            Ok(Value::Int(binom_i64(n, k)?))
        }
        "<&" => {
            let sa = display_str(&a)?;
            let sb = display_str(&b)?;
            Ok(Value::Str(sa + &sb))
        }
        _ => Err(Signal::exn(&format!("UNKNOWN_OPERATOR:{}", op))),
    }
}

fn binom_bigint(n: &BigInt, k: &BigInt) -> BigInt {
    if k.is_negative() {
        return BigInt::from(0);
    }
    fn choose_pos(nn: &BigInt, kk_in: &BigInt) -> BigInt {
        if kk_in.is_negative() || kk_in > nn {
            return BigInt::from(0);
        }
        let kk = std::cmp::min(kk_in.clone(), nn - kk_in);
        let mut acc = BigInt::from(1);
        let mut i = BigInt::from(1);
        while i <= kk {
            acc = acc * (nn - &kk + &i);
            acc /= &i;
            i += 1;
        }
        acc
    }
    if !n.is_negative() {
        choose_pos(n, k)
    } else {
        let pos = choose_pos(&(-n + k - BigInt::from(1)), k);
        if k % 2 == BigInt::from(0) {
            pos
        } else {
            -pos
        }
    }
}

fn binom_i64(n: i64, k: i64) -> RtResult<i64> {
    if k < 0 {
        return Ok(0);
    }
    let choose = |nn: i128, kk: i128| -> BigInt {
        if kk < 0 || kk > nn {
            return BigInt::from(0);
        }
        let kk = kk.min(nn - kk);
        let mut acc = BigInt::from(1);
        for i in 1..=kk {
            acc = acc * BigInt::from(nn - kk + i);
            acc /= BigInt::from(i);
        }
        acc
    };
    let result = if n >= 0 {
        choose(n as i128, k as i128)
    } else {
        let kk = k as i128;
        let pos = choose(-(n as i128) + kk - 1, kk);
        if k % 2 == 0 { pos } else { -pos }
    };
    result.to_i64().ok_or_else(overflow)
}

fn char_offset(c: char, n: i64) -> RtResult<Value> {
    if c == crate::io::EOF_CHAR {
        return Err(range_error());
    }
    let ord = c as i64 + n;
    if ord < 0 || ord > 0x10FFFF {
        return Err(range_error());
    }
    match char::from_u32(ord as u32) {
        Some(ch) => Ok(Value::Char(ch)),
        None => Err(range_error()),
    }
}

fn parse_as_value(a: &Value, s: &str) -> RtResult<Value> {
    match a {
        Value::Int(_) => Ok(Value::Int(parse_i64_base(s, 10)?)),
        Value::BigInt(_) => Ok(Value::BigInt(parse_bigint_base(s, 10)?)),
        Value::Float(_) => parse_float_strict_pub(s).map(Value::Float),
        Value::Char(_) => {
            let mut it = s.chars();
            match (it.next(), it.next()) {
                (Some(c), None) => Ok(Value::Char(c)),
                _ => Err(range_error()),
            }
        }
        Value::Bool(_) => match s {
            "TRUE" => Ok(Value::Bool(true)),
            "FALSE" => Ok(Value::Bool(false)),
            _ => Err(range_error()),
        },
        Value::Str(_) => Ok(Value::Str(s.to_string())),
        Value::Rational(_) => crate::builtins::parse_rational_public(s).map(Value::Rational),
        Value::Complex { .. } => crate::builtins::parse_complex_public(s),
        _ => Err(type_error()),
    }
}

pub fn parse_float_strict_pub(s: &str) -> RtResult<f64> {
    if s.is_empty() {
        return Err(range_error());
    }
    match s {
        "Infinity" | "+Infinity" => return Ok(f64::INFINITY),
        "-Infinity" => return Ok(f64::NEG_INFINITY),
        "NaN" | "+NaN" | "-NaN" => return Ok(f64::NAN),
        _ => {}
    }
    let chars: Vec<char> = s.chars().collect();
    let mut i = 0usize;
    if i < chars.len() && (chars[i] == '+' || chars[i] == '-') {
        i += 1;
    }
    let mut d1 = 0;
    while i < chars.len() && chars[i].is_ascii_digit() {
        i += 1;
        d1 += 1;
    }
    let mut d2 = 0;
    if i < chars.len() && chars[i] == '.' {
        i += 1;
        while i < chars.len() && chars[i].is_ascii_digit() {
            i += 1;
            d2 += 1;
        }
    }
    if d1 == 0 && d2 == 0 {
        return Err(range_error());
    }
    if i < chars.len() && (chars[i] == 'e' || chars[i] == 'E') {
        i += 1;
        if i < chars.len() && (chars[i] == '+' || chars[i] == '-') {
            i += 1;
        }
        let start = i;
        while i < chars.len() && chars[i].is_ascii_digit() {
            i += 1;
        }
        if i == start {
            return Err(range_error());
        }
    }
    if i != chars.len() {
        return Err(range_error());
    }
    s.parse::<f64>().map_err(|_| range_error())
}

pub fn pad_string(s: &str, n: usize, op: &str) -> String {
    let len = s.chars().count();
    if len >= n && op != "lpad0" {
        return s.to_string();
    }
    let pad = n - len;
    match op {
        "lpad" => format!("{}{}", " ".repeat(pad), s),
        "rpad" => format!("{}{}", s, " ".repeat(pad)),
        "lpad0" => {
            let (sign, rest) = if let Some(r) = s.strip_prefix('-') {
                ("-", r)
            } else if let Some(r) = s.strip_prefix('+') {
                ("+", r)
            } else {
                ("", s)
            };
            let rlen = rest.chars().count();
            if rlen >= n {
                s.to_string()
            } else {
                format!("{}{}{}", sign, "0".repeat(n - rlen), rest)
            }
        }
        _ => s.to_string(),
    }
}

pub fn hint_of_value(v: &Value) -> String {
    match v {
        Value::Void => "void".to_string(),
        Value::Bool(_) => "boolean".to_string(),
        Value::Int(_) => "integer".to_string(),
        Value::BigInt(_) => "bigInteger".to_string(),
        Value::Rational(_) => "rational".to_string(),
        Value::Float(_) => "float".to_string(),
        Value::Complex { .. } => "complex".to_string(),
        Value::Char(_) => "char".to_string(),
        Value::Str(_) => "string".to_string(),
        Value::Array(a) => {
            let h = &a.borrow().hint;
            if h.is_empty() {
                "array".to_string()
            } else {
                format!("array {}", h)
            }
        }
        Value::Hash(h) => {
            let b = h.borrow();
            if b.key_hint.is_empty() && b.val_hint.is_empty() {
                "hash".to_string()
            } else {
                format!("hash [{}] {}", b.key_hint, b.val_hint)
            }
        }
        Value::Struct(s) => s.borrow().type_name.clone(),
        Value::Set(s) => if s.borrow().bit { "bitset" } else { "hashset" }.to_string(),
        Value::Bin64(_) => "bin64".to_string(),
        Value::Bin32(_) => "bin32".to_string(),
        Value::File(_) => "file".to_string(),
        Value::Enum(t, _) => t.clone(),
    }
}

pub fn format_i64_radix(n: i64, base: u32, upper: bool) -> String {
    let neg = n < 0;
    let mut x = (n as i128).unsigned_abs() as u128;
    let digits = b"0123456789abcdefghijklmnopqrstuvwxyz";
    let mut buf = Vec::new();
    if x == 0 {
        buf.push(b'0');
    }
    while x > 0 {
        let d = (x % base as u128) as usize;
        buf.push(if upper { digits[d].to_ascii_uppercase() } else { digits[d] });
        x /= base as u128;
    }
    buf.reverse();
    let mut s = String::from_utf8(buf).unwrap_or_default();
    if neg {
        s.insert(0, '-');
    }
    s
}

pub fn format_u64_radix(mut n: u64, base: u32, upper: bool) -> String {
    let digits = b"0123456789abcdefghijklmnopqrstuvwxyz";
    let mut buf = Vec::new();
    if n == 0 {
        buf.push(b'0');
    }
    while n > 0 {
        let d = (n % base as u64) as usize;
        buf.push(if upper { digits[d].to_ascii_uppercase() } else { digits[d] });
        n /= base as u64;
    }
    buf.reverse();
    String::from_utf8(buf).unwrap_or_default()
}

pub fn format_bigint_radix(n: &BigInt, base: u32, upper: bool) -> String {
    let digits = b"0123456789abcdefghijklmnopqrstuvwxyz";
    let neg = n.is_negative();
    let mut x = n.abs();
    let b = BigInt::from(base);
    let zero = BigInt::zero();
    let mut buf = Vec::new();
    if x == zero {
        buf.push(b'0');
    }
    while x > zero {
        let d = (&x % &b).to_u32().unwrap_or(0) as usize;
        buf.push(if upper { digits[d].to_ascii_uppercase() } else { digits[d] });
        x /= &b;
    }
    buf.reverse();
    let mut s = String::from_utf8(buf).unwrap_or_default();
    if neg {
        s.insert(0, '-');
    }
    s
}

pub fn parse_i64_base(s: &str, base: i64) -> RtResult<i64> {
    if !(2..=36).contains(&base) || s.is_empty() {
        return Err(range_error());
    }
    let (neg, rest) = if let Some(r) = s.strip_prefix('-') {
        (true, r)
    } else if let Some(r) = s.strip_prefix('+') {
        (false, r)
    } else {
        (false, s)
    };
    if rest.is_empty() {
        return Err(range_error());
    }
    let mut acc: i128 = 0;
    for c in rest.chars() {
        let d = match c {
            '0'..='9' => c as i64 - '0' as i64,
            'a'..='z' => c as i64 - 'a' as i64 + 10,
            'A'..='Z' => c as i64 - 'A' as i64 + 10,
            _ => return Err(range_error()),
        };
        if d < 0 || d >= base {
            return Err(range_error());
        }
        acc = acc * base as i128 + d as i128;
        if acc > (i64::MAX as i128) + 1 {
            return Err(range_error());
        }
    }
    let val = if neg { -acc } else { acc };
    if val < i64::MIN as i128 || val > i64::MAX as i128 {
        return Err(range_error());
    }
    Ok(val as i64)
}

pub fn parse_bigint_base(s: &str, base: i64) -> RtResult<BigInt> {
    if !(2..=36).contains(&base) || s.is_empty() {
        return Err(range_error());
    }
    let (neg, rest) = if let Some(r) = s.strip_prefix('-') {
        (true, r)
    } else if let Some(r) = s.strip_prefix('+') {
        (false, r)
    } else {
        (false, s)
    };
    if rest.is_empty() {
        return Err(range_error());
    }
    let mut acc = BigInt::zero();
    let b = BigInt::from(base);
    for c in rest.chars() {
        let d = match c {
            '0'..='9' => c as i64 - '0' as i64,
            'a'..='z' => c as i64 - 'a' as i64 + 10,
            'A'..='Z' => c as i64 - 'A' as i64 + 10,
            _ => return Err(range_error()),
        };
        if d < 0 || d >= base {
            return Err(range_error());
        }
        acc = acc * &b + BigInt::from(d);
    }
    Ok(if neg { -acc } else { acc })
}

pub fn op_un(op: &str, a: Value) -> RtResult<Value> {
    if op == "-" {
        if let Some((x, y, z)) = crate::cells::vec3_of(&a) {
            return Ok(crate::cells::make_vec3(-x, -y, -z));
        }
    }
    match op {
        "+" => match a {
            Value::Int(_) | Value::BigInt(_) | Value::Rational(_) | Value::Float(_) | Value::Complex { .. } => Ok(a),
            _ => Err(type_error()),
        },
        "-" => match a {
            Value::Int(n) => Ok(Value::Int(n.checked_neg().ok_or_else(overflow)?)),
            Value::BigInt(b) => Ok(Value::BigInt(-b)),
            Value::Rational(r) => Ok(Value::Rational(-r)),
            Value::Float(f) => Ok(Value::Float(-f)),
            Value::Complex { re, im } => Ok(Value::Complex { re: -re, im: -im }),
            _ => Err(type_error()),
        },
        "not" => match a {
            Value::Bool(b) => Ok(Value::Bool(!b)),
            _ => Err(type_error()),
        },
        "~" => match a {
            Value::Bin64(n) => Ok(Value::Bin64(!n)),
            Value::Bin32(n) => Ok(Value::Bin32((!(n as u32)) as i64)),
            Value::Int(n) => Ok(Value::Int(!n)),
            _ => Err(type_error()),
        },
        "!" => match a {
            Value::Int(n) => {
            if n < 0 {
                return Err(numeric_error());
            }
            let mut acc: i128 = 1;
            for i in 2..=n as i128 {
                acc = acc.checked_mul(i).ok_or_else(numeric_error)?;
                if acc > i64::MAX as i128 {
                    return Err(numeric_error());
                }
            }
            Ok(Value::Int(acc as i64))
        }
            Value::BigInt(n) => {
                if n.is_negative() {
                    return Err(numeric_error());
                }
                let mut acc = BigInt::from(1);
                let mut i = BigInt::from(2);
                while i <= n {
                    acc *= &i;
                    i += 1;
                }
                Ok(Value::BigInt(acc))
            }
            _ => Err(type_error()),
        },
        "conj" => match a {
            Value::Complex { re, im } => Ok(Value::Complex { re, im: -im }),
            Value::Float(_) | Value::Int(_) | Value::BigInt(_) | Value::Rational(_) => Ok(a),
            _ => Err(type_error()),
        },
        _ => Err(Signal::exn(&format!("UNKNOWN_OPERATOR:{}", op))),
    }
}
