//! Builtin function dispatcher and implementations.

use crate::cells::*;
use crate::crypto;
use crate::io;
use crate::ops::*;
use crate::value::*;
use num_bigint::BigInt;
use num_integer::Integer;
use num_rational::BigRational;
use num_traits::{Signed, ToPrimitive, Zero};
use std::cell::RefCell;
use std::cmp::Ordering;
use std::collections::BTreeSet;
use std::rc::Rc;
use std::time::{SystemTime, UNIX_EPOCH};

// ----------------------------------------------------------------------- Vm

pub struct Vm {
    args: Vec<String>,
    rng_state: u64,
    pub program_path: Option<String>,
}

impl Vm {
    pub fn new() -> Vm {
        Vm {
            args: Vec::new(),
            rng_state: 0x9E37_79B9_7F4A_7C15,
            program_path: None,
        }
    }
    pub fn set_args(&mut self, args: Vec<String>) {
        self.args = args;
    }
    pub fn args(&self) -> &[String] {
        &self.args
    }
    fn next_u64(&mut self) -> u64 {
        let mut x = self.rng_state;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.rng_state = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }
    fn rand_range(&mut self, low: i64, high: i64) -> RtResult<i64> {
        if low > high {
            return Err(range_error());
        }
        let span = (high as i128 - low as i128 + 1) as u128;
        if span == 0 {
            return Ok(low);
        }
        let r = (self.next_u64() as u128) % span;
        Ok((low as i128 + r as i128) as i64)
    }
    fn rand_f64(&mut self) -> f64 {
        (self.next_u64() >> 11) as f64 / ((1u64 << 53) as f64)
    }
}

impl Default for Vm {
    fn default() -> Self {
        Vm::new()
    }
}

// ---------------------------------------------------------------------- Arg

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
    pub fn is_cell(&self) -> bool {
        matches!(self, Arg::Cell(_))
    }
    pub fn as_cell(&self) -> Option<&Cell> {
        match self {
            Arg::Cell(c) => Some(c),
            _ => None,
        }
    }
}

fn wrong_args(name: &str) -> Signal {
    Signal::exn(&format!("WRONG_ARGUMENTS:{}", name))
}

fn need_args(name: &str, args: &[Arg], n: usize) -> RtResult<()> {
    if args.len() < n {
        Err(wrong_args(name))
    } else {
        Ok(())
    }
}

fn val(args: &[Arg], i: usize) -> RtResult<Value> {
    args.get(i)
        .map(|a| a.read())
        .ok_or_else(|| Signal::exn("WRONG_ARGUMENTS"))
}

fn cell_arg<'a>(args: &'a [Arg], i: usize) -> RtResult<&'a Cell> {
    match args.get(i) {
        Some(Arg::Cell(c)) => Ok(c),
        _ => Err(Signal::exn("ARG_NOT_LVALUE")),
    }
}

fn as_int(v: &Value) -> RtResult<i64> {
    match v {
        Value::Int(n) => Ok(*n),
        Value::Char(c) => Ok(*c as i64),
        _ => Err(type_error()),
    }
}

fn as_str(v: &Value) -> RtResult<String> {
    match v {
        Value::Str(s) => Ok(s.clone()),
        Value::Char(c) => Ok(c.to_string()),
        _ => Err(type_error()),
    }
}

fn as_f64(v: &Value) -> RtResult<f64> {
    to_f64(v).ok_or_else(|| type_error())
}

fn owned(v: Value) -> Value {
    match &v {
        Value::Array(_) | Value::Hash(_) | Value::Struct(_) | Value::Set(_) | Value::File(_) => {
            deep_clone(&v)
        }
        _ => v,
    }
}

fn value_from_big(x: BigInt, prefer_int: bool) -> Value {
    if prefer_int {
        if let Some(n) = x.to_i64() {
            return Value::Int(n);
        }
    }
    Value::BigInt(x)
}
#[allow(dead_code)]
fn _unused_value_from_big_marker() { let _ = value_from_big; }

fn float_of_big(b: &BigInt) -> f64 {
    b.to_f64().unwrap_or(if b.is_negative() {
        f64::NEG_INFINITY
    } else {
        f64::INFINITY
    })
}

fn parse_float_strict(s: &str) -> RtResult<f64> {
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
    let mut digits_before = 0;
    while i < chars.len() && chars[i].is_ascii_digit() {
        i += 1;
        digits_before += 1;
    }
    let mut digits_after = 0;
    if i < chars.len() && chars[i] == '.' {
        i += 1;
        while i < chars.len() && chars[i].is_ascii_digit() {
            i += 1;
            digits_after += 1;
        }
    }
    if digits_before == 0 && digits_after == 0 {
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

fn sqrt_big(n: &BigInt) -> RtResult<BigInt> {
    if n.is_negative() {
        return Err(numeric_error());
    }
    if n.is_zero() {
        return Ok(BigInt::from(0));
    }
    let bits = n.bits();
    let mut x = BigInt::from(1) << ((bits + 1) / 2);
    loop {
        let y = (&x + n / &x) >> 1;
        if y >= x {
            return Ok(x);
        }
        x = y;
    }
}

fn isqrt_u64(n: u64) -> u64 {
    let mut x = (n as f64).sqrt() as u64;
    loop {
        let x1 = (x + n / x.max(1)) / 2;
        if x1 >= x {
            break;
        }
        x = x1;
    }
    while (x as u128 + 1) * (x as u128 + 1) <= n as u128 {
        x += 1;
    }
    while (x as u128) * (x as u128) > n as u128 {
        x -= 1;
    }
    x
}

fn bit_length_i64(n: i64) -> i64 {
    if n >= 0 {
        (64 - (n as u64).leading_zeros()) as i64
    } else {
        let inv = (!n) as u64;
        (64 - inv.leading_zeros()) as i64
    }
}

fn bit_length_big(n: &BigInt) -> i64 {
    if n.is_negative() {
        bit_length_big(&(-n - 1))
    } else {
        n.bits() as i64
    }
}

fn lowest_set_bit_i64(n: i64) -> i64 {
    if n == 0 {
        -1
    } else {
        let u = if n < 0 { (!n as u64).wrapping_add(1) } else { n as u64 };
        // two's complement trailing zeros = trailing_zeros of abs for all n
        let a = (n as i128).unsigned_abs() as u64;
        let _ = u;
        a.trailing_zeros() as i64
    }
}

fn lowest_set_bit_big(n: &BigInt) -> i64 {
    if n.is_zero() {
        return -1;
    }
    let a = n.abs();
    let tz = a.trailing_zeros().unwrap_or(0);
    tz as i64
}

fn complex_abs(re: f64, im: f64) -> f64 {
    (re * re + im * im).sqrt()
}

fn get_file(v: &Value) -> RtResult<Rc<RefCell<io::FileVal>>> {
    match v {
        Value::File(f) => {
            if f.borrow().is_closed() {
                return Err(Signal::exn("FILE_ERROR"));
            }
            Ok(f.clone())
        }
        _ => Err(type_error()),
    }
}

fn write_to_file(f: &Rc<RefCell<io::FileVal>>, s: &str) -> RtResult<()> {
    let mut b = f.borrow_mut();
    b.write_str(s)
}

fn std_out_rc() -> Rc<RefCell<io::FileVal>> {
    match io::std_out() {
        Value::File(f) => f,
        _ => unreachable!(),
    }
}

fn make_time_now() -> Value {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    let secs = now.as_secs() as i64;
    let micros = now.subsec_micros() as i64;
    let days = secs.div_euclid(86400);
    let rem = secs.rem_euclid(86400);
    let hour = rem / 3600;
    let minute = (rem % 3600) / 60;
    let second = rem % 60;
    // Convert days since 1970-01-01 to civil date (Howard Hinnant's algorithm).
    let z = days + 719468;
    let era = if z >= 0 { z } else { z - 146096 } / 146097;
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = if m <= 2 { y + 1 } else { y };
    let fields = vec![
        ("year", Value::Int(year)),
        ("month", Value::Int(m)),
        ("day", Value::Int(d)),
        ("hour", Value::Int(hour)),
        ("minute", Value::Int(minute)),
        ("second", Value::Int(second)),
        ("micro_second", Value::Int(micros)),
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

#[cfg(unix)]
#[repr(C)]
struct CDIR {
    _priv: [u8; 0],
}
#[cfg(unix)]
#[repr(C)]
struct CDirent {
    d_ino: u64,
    d_off: i64,
    d_reclen: u16,
    d_type: u8,
    d_name: [u8; 256],
}
#[cfg(unix)]
extern "C" {
    fn openat(dirfd: i32, path: *const u8, flags: i32) -> i32;
    fn fdopendir(fd: i32) -> *mut CDIR;
    fn readdir(dir: *mut CDIR) -> *mut CDirent;
    fn closedir(dir: *mut CDIR) -> i32;
    fn close(fd: i32) -> i32;
}

/// Directory listing without updating the directory atime (O_NOATIME),
/// falling back to std::fs::read_dir when not permitted.
fn os_read_dir(path: &str) -> RtResult<Vec<String>> {
    #[cfg(unix)]
    {
        let cpath = std::ffi::CString::new(path).map_err(|_| Signal::exn("FILE_ERROR"))?;
        const O_RDONLY: i32 = 0;
        const O_DIRECTORY: i32 = 0x10000;
        const O_CLOEXEC: i32 = 0x80000;
        const O_NOATIME: i32 = 0x40000;
        let mut fd = unsafe { openat(-100, cpath.as_ptr() as *const u8, O_RDONLY | O_DIRECTORY | O_CLOEXEC | O_NOATIME) };
        if fd < 0 {
            fd = unsafe { openat(-100, cpath.as_ptr() as *const u8, O_RDONLY | O_DIRECTORY | O_CLOEXEC) };
        }
        if fd < 0 {
            return Err(Signal::exn("FILE_ERROR"));
        }
        let dirp = unsafe { fdopendir(fd) };
        if dirp.is_null() {
            unsafe { close(fd) };
            return Err(Signal::exn("FILE_ERROR"));
        }
        let mut names = Vec::new();
        loop {
            let ent = unsafe { readdir(dirp) };
            if ent.is_null() {
                break;
            }
            let name_bytes: Vec<u8> = unsafe {
                let base = (*ent).d_name.as_ptr();
                let mut v = Vec::new();
                let mut i = 0;
                while *base.add(i) != 0 {
                    v.push(*base.add(i));
                    i += 1;
                }
                v
            };
            let name = String::from_utf8_lossy(&name_bytes).to_string();
            if name != "." && name != ".." {
                names.push(name);
            }
        }
        unsafe { closedir(dirp) };
        return Ok(names);
    }
    #[cfg(not(unix))]
    {
        let rd = std::fs::read_dir(path).map_err(|_| Signal::exn("FILE_ERROR"))?;
        let mut names = Vec::new();
        for ent in rd.flatten() {
            names.push(ent.file_name().to_string_lossy().to_string());
        }
        Ok(names)
    }
}

// ------------------------------------------------------------ bitdata streams
// Ports of lib/bitdata.s7i (lsb/msb in/out bit streams) over Struct values
// created by make_bitstream_struct (runtime/src/cells.rs).

fn bs_get_i64(st: &Rc<RefCell<StructVal>>, name: &str) -> i64 {
    let b = st.borrow();
    for (n, c) in b.fields.iter() {
        if n == name {
            if let Value::Int(x) = &*c.borrow() {
                return *x;
            }
        }
    }
    0
}
fn bs_set_i64(st: &Rc<RefCell<StructVal>>, name: &str, v: i64) {
    let b = st.borrow();
    for (n, c) in b.fields.iter() {
        if n == name {
            *c.borrow_mut() = Value::Int(v);
            return;
        }
    }
}
fn bs_get_str(st: &Rc<RefCell<StructVal>>, name: &str) -> String {
    let b = st.borrow();
    for (n, c) in b.fields.iter() {
        if n == name {
            if let Value::Str(s) = &*c.borrow() {
                return s.clone();
            }
        }
    }
    String::new()
}
fn bs_set_str(st: &Rc<RefCell<StructVal>>, name: &str, v: String) {
    let b = st.borrow();
    for (n, c) in b.fields.iter() {
        if n == name {
            *c.borrow_mut() = Value::Str(v);
            return;
        }
    }
}
fn bs_get_file(st: &Rc<RefCell<StructVal>>, name: &str) -> Option<Rc<RefCell<io::FileVal>>> {
    let b = st.borrow();
    for (n, c) in b.fields.iter() {
        if n == name {
            if let Value::File(f) = &*c.borrow() {
                return Some(f.clone());
            }
        }
    }
    None
}
fn bs_set_file(st: &Rc<RefCell<StructVal>>, name: &str, f: &Rc<RefCell<io::FileVal>>) {
    let b = st.borrow();
    for (n, c) in b.fields.iter() {
        if n == name {
            *c.borrow_mut() = Value::File(f.clone());
            return;
        }
    }
}
fn bs_type(st: &Rc<RefCell<StructVal>>) -> String {
    st.borrow().type_name.clone()
}
fn bs_is_msb(st: &Rc<RefCell<StructVal>>) -> bool {
    bs_type(st).starts_with("msb")
}
fn bs_stream(v: &Value) -> RtResult<Rc<RefCell<StructVal>>> {
    match v {
        Value::Struct(s) => Ok(s.clone()),
        _ => Err(type_error()),
    }
}

/// Pack bytes (as chars) into a signed integer, LE or BE, like Seed7 bytes2Int.
fn bs_bytes2int(chars: &[char], be: bool) -> i64 {
    let mut u: u64 = 0;
    if be {
        for c in chars {
            u = (u << 8) | ((*c as u32 & 0xff) as u64);
        }
    } else {
        for (i, c) in chars.iter().enumerate() {
            u |= ((*c as u32 & 0xff) as u64) << (8 * i);
        }
    }
    let bits = chars.len() * 8;
    if bits == 0 {
        return 0;
    }
    if bits < 64 && (u >> (bits - 1)) & 1 == 1 {
        u |= u64::MAX << bits;
    }
    u as i64
}

/// Seed7 stri[start fixLen len] (1-based, zero-padded at the end).
fn bs_slice_fixlen(chars: &[char], start1: i64, len: i64) -> Vec<char> {
    let mut out = Vec::new();
    let s0 = (start1 - 1).max(0) as usize;
    for i in 0..len.max(0) as usize {
        out.push(chars.get(s0 + i).copied().unwrap_or('\0'));
    }
    out
}
/// Seed7 stri[start ..] (1-based to end).
fn bs_slice_from(chars: &[char], start1: i64) -> Vec<char> {
    let s0 = (start1 - 1).max(0) as usize;
    if s0 >= chars.len() {
        Vec::new()
    } else {
        chars[s0..].to_vec()
    }
}

fn bs_fill_stri_buffer(st: &Rc<RefCell<StructVal>>) -> RtResult<()> {
    let byte_pos = bs_get_i64(st, "bytePos");
    let increase = bs_get_i64(st, "striBufferIncrease");
    let mut buf: Vec<char> = bs_get_str(st, "striBuffer").chars().collect();
    let tail = bs_slice_from(&buf, byte_pos);
    buf = tail;
    if let Some(f) = bs_get_file(st, "inFile") {
        let more = f.borrow_mut().gets(increase.max(0) as usize);
        buf.extend(more.chars());
        let has_next = f.borrow_mut().has_next();
        if !has_next {
            buf.extend(std::iter::repeat('\u{ff}').take(8));
            bs_set_i64(st, "tailSize", bs_get_i64(st, "tailSize") + 8);
            let tail_size = bs_get_i64(st, "tailSize");
            let len = buf.len() as i64;
            bs_set_i64(st, "eofBytePos", len + 1 - tail_size);
            bs_set_i64(st, "eofCheckPos", (len - tail_size - 6).max(1));
        }
    }
    let len = buf.len() as i64;
    bs_set_i64(st, "limit", (len - 7).max(0));
    bs_set_str(st, "striBuffer", buf.iter().collect());
    bs_set_i64(st, "bytePos", 1);
    Ok(())
}

fn bs_fill_buffer(st: &Rc<RefCell<StructVal>>) -> RtResult<()> {
    if bs_get_i64(st, "bytePos") > bs_get_i64(st, "limit") {
        bs_fill_stri_buffer(st)?;
    }
    let byte_pos = bs_get_i64(st, "bytePos");
    let chars: Vec<char> = bs_get_str(st, "striBuffer").chars().collect();
    let slice = bs_slice_fixlen(&chars, byte_pos, 8);
    let v = bs_bytes2int(&slice, bs_is_msb(st));
    bs_set_i64(st, "buffer", v);
    Ok(())
}

fn bs_open_in(arg: &Value, msb: bool) -> RtResult<Value> {
    let ty = if msb { "msbInBitStream" } else { "lsbInBitStream" };
    let st = match make_bitstream_struct(ty) {
        Value::Struct(s) => s,
        _ => unreachable!(),
    };
    match arg {
        Value::File(f) => {
            bs_set_file(&st, "inFile", f);
            bs_fill_buffer(&st)?;
        }
        Value::Str(s) => {
            let mut buf: Vec<char> = s.chars().collect();
            buf.extend(std::iter::repeat('\u{ff}').take(8));
            let len = buf.len() as i64;
            bs_set_str(&st, "striBuffer", buf.iter().collect());
            bs_set_i64(&st, "tailSize", 8);
            bs_set_i64(&st, "eofBytePos", len + 1 - 8);
            bs_set_i64(&st, "eofCheckPos", (len - 8 - 6).max(1));
            bs_set_i64(&st, "limit", len - 7);
            bs_fill_buffer(&st)?;
        }
        _ => return Err(type_error()),
    }
    Ok(Value::Struct(st))
}

fn bs_close_in(st: &Rc<RefCell<StructVal>>) -> RtResult<()> {
    if let Some(f) = bs_get_file(st, "inFile") {
        let is_null = f.borrow().is_null();
        if !is_null {
            let msb = bs_is_msb(st);
            let mut byte_pos = bs_get_i64(st, "bytePos");
            let bit_pos = bs_get_i64(st, "bitPos");
            if msb {
                if bit_pos != 64 {
                    byte_pos += (71 - bit_pos).div_euclid(8);
                }
            } else if bit_pos != 0 {
                byte_pos += (bit_pos + 7).div_euclid(8);
            }
            bs_set_i64(st, "bytePos", byte_pos);
            let buf_len = bs_get_str(st, "striBuffer").chars().count() as i64;
            let tail_size = bs_get_i64(st, "tailSize");
            let tell = f.borrow_mut().tell()?;
            let target = tell - (buf_len - byte_pos - tail_size + 1);
            f.borrow_mut().seek(target)?;
        }
    }
    Ok(())
}

fn bs_reload_after_advance(st: &Rc<RefCell<StructVal>>, byte_pos_delta: i64) -> RtResult<()> {
    // Shared reload logic after bytePos advanced past the 32-bit window.
    if bs_get_i64(st, "bytePos") > bs_get_i64(st, "limit") {
        bs_fill_stri_buffer(st)?;
    }
    let byte_pos = bs_get_i64(st, "bytePos");
    let chars: Vec<char> = bs_get_str(st, "striBuffer").chars().collect();
    let old_buffer = bs_get_i64(st, "buffer");
    if bs_is_msb(st) {
        let v = if byte_pos_delta == 4 {
            let hi = (old_buffer as u64 & 0xFFFF_FFFF) << 32;
            let lo = bs_bytes2int(&bs_slice_fixlen(&chars, byte_pos + 4, 4), true) as u64 & 0xFFFF_FFFF;
            (hi | lo) as i64
        } else {
            bs_bytes2int(&bs_slice_fixlen(&chars, byte_pos, 8), true)
        };
        bs_set_i64(st, "buffer", v);
    } else {
        let v = if byte_pos_delta == 4 {
            (old_buffer >> 32).rem_euclid(1i64 << 32)
                .wrapping_add(bs_bytes2int(&bs_slice_fixlen(&chars, byte_pos + 4, 4), false).wrapping_shl(32))
        } else if byte_pos_delta == 5 {
            (old_buffer >> 40).rem_euclid(1i64 << 24)
                .wrapping_add(bs_bytes2int(&bs_slice_fixlen(&chars, byte_pos + 3, 5), false).wrapping_shl(24))
        } else {
            bs_bytes2int(&bs_slice_fixlen(&chars, byte_pos, 8), false)
        };
        bs_set_i64(st, "buffer", v);
    }
    Ok(())
}

fn bs_get_bit(st: &Rc<RefCell<StructVal>>) -> RtResult<i64> {
    if bs_is_msb(st) {
        let mut bit_pos = bs_get_i64(st, "bitPos") - 1;
        bs_set_i64(st, "bitPos", bit_pos);
        let result = (bs_get_i64(st, "buffer") >> bit_pos).rem_euclid(2);
        if bit_pos <= 32 {
            bit_pos += 32;
            bs_set_i64(st, "bitPos", bit_pos);
            bs_set_i64(st, "bytePos", bs_get_i64(st, "bytePos") + 4);
            bs_reload_after_advance(st, 4)?;
        }
        Ok(result)
    } else {
        let mut bit_pos = bs_get_i64(st, "bitPos");
        let result = (bs_get_i64(st, "buffer") >> bit_pos).rem_euclid(2);
        bit_pos += 1;
        bs_set_i64(st, "bitPos", bit_pos);
        if bit_pos >= 32 {
            bs_set_i64(st, "bitPos", bit_pos - 32);
            bs_set_i64(st, "bytePos", bs_get_i64(st, "bytePos") + 4);
            bs_reload_after_advance(st, 4)?;
        }
        Ok(result)
    }
}

fn bs_get_bits(st: &Rc<RefCell<StructVal>>, width: i64) -> RtResult<i64> {
    let modulus: i64 = if width >= 63 { i64::MAX } else { 1i64 << width };
    if bs_is_msb(st) {
        let mut bit_pos = bs_get_i64(st, "bitPos") - width;
        bs_set_i64(st, "bitPos", bit_pos);
        let result = (bs_get_i64(st, "buffer") >> bit_pos).rem_euclid(modulus.max(1));
        if bit_pos <= 32 {
            let delta = 7 - (bit_pos - 1).div_euclid(8);
            bit_pos += 8 * delta;
            bs_set_i64(st, "bitPos", bit_pos);
            bs_set_i64(st, "bytePos", bs_get_i64(st, "bytePos") + delta);
            bs_reload_after_advance(st, delta)?;
        }
        Ok(result)
    } else {
        let mut bit_pos = bs_get_i64(st, "bitPos");
        let result = (bs_get_i64(st, "buffer") >> bit_pos).rem_euclid(modulus.max(1));
        bit_pos += width;
        bs_set_i64(st, "bitPos", bit_pos);
        if bit_pos >= 32 {
            let delta = bit_pos.div_euclid(8);
            bs_set_i64(st, "bitPos", bit_pos - 8 * delta);
            bs_set_i64(st, "bytePos", bs_get_i64(st, "bytePos") + delta);
            bs_reload_after_advance(st, delta)?;
        }
        Ok(result)
    }
}

fn bs_peek_bits(st: &Rc<RefCell<StructVal>>, width: i64) -> i64 {
    let modulus: i64 = if width >= 63 { i64::MAX } else { 1i64 << width };
    if bs_is_msb(st) {
        (bs_get_i64(st, "buffer") >> (bs_get_i64(st, "bitPos") - width)).rem_euclid(modulus.max(1))
    } else {
        (bs_get_i64(st, "buffer") >> bs_get_i64(st, "bitPos")).rem_euclid(modulus.max(1))
    }
}

fn bs_skip_bits(st: &Rc<RefCell<StructVal>>, width: i64) -> RtResult<()> {
    if bs_is_msb(st) {
        let mut bit_pos = bs_get_i64(st, "bitPos") - width;
        bs_set_i64(st, "bitPos", bit_pos);
        if bit_pos <= 32 {
            let delta = 7 - (bit_pos - 1).div_euclid(8);
            bit_pos += 8 * delta;
            bs_set_i64(st, "bitPos", bit_pos);
            bs_set_i64(st, "bytePos", bs_get_i64(st, "bytePos") + delta);
            bs_reload_after_advance(st, if delta == 4 { 4 } else { 0 })?;
        }
    } else {
        let mut bit_pos = bs_get_i64(st, "bitPos") + width;
        bs_set_i64(st, "bitPos", bit_pos);
        if bit_pos >= 32 {
            let delta = bit_pos.div_euclid(8);
            bs_set_i64(st, "bitPos", bit_pos - 8 * delta);
            bs_set_i64(st, "bytePos", bs_get_i64(st, "bytePos") + delta);
            bs_reload_after_advance(st, delta)?;
        }
    }
    Ok(())
}

fn bs_eof(st: &Rc<RefCell<StructVal>>) -> bool {
    let byte_pos = bs_get_i64(st, "bytePos");
    if byte_pos >= bs_get_i64(st, "eofCheckPos") {
        let eof_byte = bs_get_i64(st, "eofBytePos");
        if byte_pos > eof_byte {
            return true;
        }
        let bit_pos = bs_get_i64(st, "bitPos");
        if bs_is_msb(st) {
            return bit_pos < 64 - 8 * (eof_byte - byte_pos);
        }
        return bit_pos > 8 * (eof_byte - byte_pos);
    }
    false
}

fn bs_gets(st: &Rc<RefCell<StructVal>>, max_len: i64) -> RtResult<Value> {
    if max_len < 0 {
        return Err(range_error());
    }
    let msb = bs_is_msb(st);
    let mut byte_pos = bs_get_i64(st, "bytePos");
    let mut bit_pos = bs_get_i64(st, "bitPos");
    if msb {
        if bit_pos != 64 {
            byte_pos += (71 - bit_pos).div_euclid(8);
            bit_pos = 64;
        }
    } else if bit_pos != 0 {
        byte_pos += (bit_pos + 7).div_euclid(8);
        bit_pos = 0;
    }
    bs_set_i64(st, "bytePos", byte_pos);
    bs_set_i64(st, "bitPos", bit_pos);
    let mut stri_read: Vec<char> = Vec::new();
    if max_len != 0 {
        let chars: Vec<char> = bs_get_str(st, "striBuffer").chars().collect();
        let avail = chars.len() as i64 - byte_pos + 1;
        if max_len <= avail + 0 {
            // striBuffer[bytePos fixLen maxLength]
            stri_read = bs_slice_fixlen(&chars, byte_pos, max_len);
            bs_set_i64(st, "bytePos", byte_pos + max_len);
        } else {
            stri_read = bs_slice_from(&chars, byte_pos);
            let need = max_len - avail;
            if let Some(f) = bs_get_file(st, "inFile") {
                let more = f.borrow_mut().gets(need.max(0) as usize);
                stri_read.extend(more.chars());
            }
            bs_set_str(st, "striBuffer", String::new());
            bs_set_i64(st, "limit", 0);
            bs_set_i64(st, "bytePos", 1);
        }
    }
    bs_fill_buffer(st)?;
    Ok(Value::Str(stri_read.iter().collect()))
}

// ---- output streams ----

fn bs_put_bits(st: &Rc<RefCell<StructVal>>, bits: i64, width: i64) {
    if bs_is_msb(st) {
        let mut buffer = bs_get_i64(st, "buffer").wrapping_shl(width as u32).wrapping_add(bits);
        let mut bit_pos = bs_get_i64(st, "bitPos") + width;
        let mut byte_string = bs_get_str(st, "byteString");
        if bit_pos >= 8 {
            let mut shift = bit_pos;
            loop {
                shift -= 8;
                let byte = ((buffer >> shift) as u64 & 0xff) as u32;
                byte_string.push(char::from_u32(byte).unwrap_or('\0'));
                if shift < 8 {
                    break;
                }
            }
            bit_pos = shift;
            buffer = buffer.rem_euclid(1i64 << shift.max(0));
        }
        bs_set_i64(st, "buffer", buffer);
        bs_set_i64(st, "bitPos", bit_pos);
        bs_set_str(st, "byteString", byte_string);
    } else {
        let mut buffer = bs_get_i64(st, "buffer").wrapping_add(bits.wrapping_shl(bs_get_i64(st, "bitPos") as u32));
        let mut bit_pos = bs_get_i64(st, "bitPos") + width;
        let mut byte_string = bs_get_str(st, "byteString");
        while bit_pos >= 8 {
            let byte = (buffer.rem_euclid(256)) as u32;
            byte_string.push(char::from_u32(byte).unwrap_or('\0'));
            bit_pos -= 8;
            buffer >>= 8;
        }
        bs_set_i64(st, "buffer", buffer);
        bs_set_i64(st, "bitPos", bit_pos);
        bs_set_str(st, "byteString", byte_string);
    }
}

fn bs_flush_out(st: &Rc<RefCell<StructVal>>) {
    let bit_pos = bs_get_i64(st, "bitPos");
    if bit_pos != 0 {
        let buffer = bs_get_i64(st, "buffer");
        let byte = if bs_is_msb(st) {
            (buffer.wrapping_shl((8 - bit_pos) as u32)) as u64 & 0xff
        } else {
            (buffer as u64) & 0xff
        };
        let mut s = bs_get_str(st, "byteString");
        s.push(char::from_u32(byte as u32).unwrap_or('\0'));
        bs_set_str(st, "byteString", s);
        bs_set_i64(st, "bitPos", 0);
    }
    bs_set_i64(st, "buffer", 0);
}

pub fn out_stream_extend(dst: &Rc<RefCell<StructVal>>, src: &Rc<RefCell<StructVal>>) -> RtResult<()> {
    let bytes = bs_get_str(src, "byteString");
    for ch in bytes.chars() {
        bs_put_bits(dst, ch as i64, 8);
    }
    bs_put_bits(dst, bs_get_i64(src, "buffer"), bs_get_i64(src, "bitPos"));
    Ok(())
}

fn bs_truncate_out(st: &Rc<RefCell<StructVal>>, length: i64) -> RtResult<()> {
    if length < 0 {
        return Err(range_error());
    }
    let msb = bs_is_msb(st);
    let byte_pos = length.div_euclid(8);
    let bit_pos = length.rem_euclid(8);
    let chars: Vec<char> = bs_get_str(st, "byteString").chars().collect();
    let clen = chars.len() as i64;
    if byte_pos < clen {
        let cur = chars[byte_pos as usize] as i64;
        let new_buffer = if msb {
            if bit_pos == 0 { 0 } else { cur >> (8 - bit_pos) }
        } else {
            cur.rem_euclid(1i64 << bit_pos)
        };
        bs_set_i64(st, "buffer", new_buffer);
        bs_set_str(st, "byteString", chars[..byte_pos as usize].iter().collect());
    } else if byte_pos == clen {
        let cur_pos = bs_get_i64(st, "bitPos");
        if bit_pos < cur_pos {
            let buffer = bs_get_i64(st, "buffer");
            let new_buffer = if msb {
                buffer >> (cur_pos - bit_pos)
            } else {
                buffer.rem_euclid(1i64 << bit_pos)
            };
            bs_set_i64(st, "buffer", new_buffer);
        } else if bit_pos > cur_pos {
            let buffer = bs_get_i64(st, "buffer");
            let new_buffer = if msb {
                buffer.wrapping_shl((bit_pos - cur_pos) as u32)
            } else {
                buffer
            };
            bs_set_i64(st, "buffer", new_buffer);
        }
    } else {
        // bytePos > clen: flush pending byte, then pad with zero bytes.
        let buffer = bs_get_i64(st, "buffer");
        let cur_pos = bs_get_i64(st, "bitPos");
        let mut s: Vec<char> = chars;
        if msb {
            let byte = (buffer.wrapping_shl((8 - cur_pos) as u32)) as u64 & 0xff;
            s.push(char::from_u32(byte as u32).unwrap_or('\0'));
        } else {
            s.push(char::from_u32((buffer as u64 & 0xff) as u32).unwrap_or('\0'));
        }
        while (s.len() as i64) < byte_pos {
            s.push('\0');
        }
        bs_set_str(st, "byteString", s.iter().collect());
        bs_set_i64(st, "buffer", 0);
    }
    bs_set_i64(st, "bitPos", bit_pos);
    Ok(())
}

// ------------------------------------------------------------ TOML scanner
// Port of lib/scantoml.s7i over a materialized char cursor. String sources
// write the remainder back to the inout string cell; file sources are
// synced back via seek + bufferChar afterwards.

struct TomlCursor {
    chars: Vec<char>,
    pos: usize,
}

impl TomlCursor {
    fn cur(&self) -> Option<char> {
        self.chars.get(self.pos).copied()
    }
    fn at(&self, idx: usize) -> Option<char> {
        self.chars.get(idx).copied()
    }
    fn eof(&self) -> bool {
        self.pos >= self.chars.len()
    }
}

enum TomlSync {
    Stri(Cell),
    File(Rc<RefCell<io::FileVal>>, i64),
}

fn toml_materialize(args: &[Arg]) -> RtResult<(TomlCursor, TomlSync)> {
    let v = val(args, 0)?;
    match v {
        Value::Str(s) => {
            let cell = cell_arg(args, 0)?;
            Ok((TomlCursor { chars: s.chars().collect(), pos: 0 }, TomlSync::Stri(cell.clone())))
        }
        Value::File(f) => {
            let (had_buf, start0) = {
                let tell_before = f.borrow_mut().tell()?;
                let had_buf = f.borrow().buf_char.is_some();
                let start0 = if had_buf { (tell_before - 2).max(0) } else { (tell_before - 1).max(0) };
                (had_buf, start0)
            };
            let _ = had_buf;
            let mut chars: Vec<char> = Vec::new();
            let first = f.borrow_mut().cur_char();
            if first != io::EOF_CHAR {
                chars.push(first);
                loop {
                    match f.borrow_mut().getc() {
                        Some(c) => chars.push(c),
                        None => break,
                    }
                }
            }
            Ok((TomlCursor { chars, pos: 0 }, TomlSync::File(f, start0)))
        }
        _ => Err(type_error()),
    }
}

fn toml_sync_back(cur: &TomlCursor, sync: &TomlSync) -> RtResult<()> {
    match sync {
        TomlSync::Stri(cell) => {
            let rest: String = cur.chars[cur.pos.min(cur.chars.len())..].iter().collect();
            set(cell, Value::Str(rest));
            Ok(())
        }
        TomlSync::File(f, start0) => {
            let target = start0 + cur.pos as i64 + 1;
            f.borrow_mut().seek(target)?;
            let c = cur.chars.get(cur.pos).copied().unwrap_or(io::EOF_CHAR);
            f.borrow_mut().set_buf_char(c);
            Ok(())
        }
    }
}

fn toml_is_digit(c: char) -> bool {
    c.is_ascii_digit()
}
fn toml_is_letter(c: char) -> bool {
    c.is_ascii_alphabetic()
}
fn toml_is_alnum(c: char) -> bool {
    c.is_ascii_alphanumeric()
}
fn toml_is_ws(c: char) -> bool {
    matches!(c, ' ' | '\t' | '\n' | '\r')
}
fn toml_is_space_tab(c: char) -> bool {
    matches!(c, ' ' | '\t')
}
fn toml_days_in_month(year: i64, month: i64) -> i64 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 => {
            if (year % 4 == 0 && year % 100 != 0) || year % 400 == 0 {
                29
            } else {
                28
            }
        }
        _ => 31,
    }
}

fn toml_unicode(hex: &[char], eight: bool) -> RtResult<char> {
    let s: String = hex.iter().collect();
    if eight && !s.starts_with("00") {
        return Err(range_error());
    }
    let v = i64::from_str_radix(&s, 16).map_err(|_| range_error())?;
    if (0xD800..=0xDFFF).contains(&v) || v > 0x10FFFF || v < 0 {
        return Err(range_error());
    }
    char::from_u32(v as u32).ok_or_else(range_error)
}

fn toml_illegal_control_basic(c: char) -> bool {
    let o = c as u32;
    o <= 8 || (10..=31).contains(&o) || o == 127
}
fn toml_illegal_control_multi(c: char) -> bool {
    let o = c as u32;
    o <= 8 || (11..=12).contains(&o) || (14..=31).contains(&o) || o == 127
}

fn toml_escape_char(cur: &mut TomlCursor, symbol: &mut String) -> RtResult<()> {
    // cur.pos points at the char after the backslash.
    match cur.cur() {
        Some('"') | Some('\\') => {
            symbol.push(cur.cur().unwrap());
            cur.pos += 1;
        }
        Some('b') => { symbol.push('\u{8}'); cur.pos += 1; }
        Some('f') => { symbol.push('\u{c}'); cur.pos += 1; }
        Some('n') => { symbol.push('\n'); cur.pos += 1; }
        Some('r') => { symbol.push('\r'); cur.pos += 1; }
        Some('t') => { symbol.push('\t'); cur.pos += 1; }
        Some('u') => {
            if cur.pos + 5 <= cur.chars.len() {
                let hex: Vec<char> = cur.chars[cur.pos + 1..cur.pos + 5].to_vec();
                symbol.push(toml_unicode(&hex, false)?);
                cur.pos += 5;
            } else {
                return Err(range_error());
            }
        }
        Some('U') => {
            if cur.pos + 9 <= cur.chars.len() {
                let hex: Vec<char> = cur.chars[cur.pos + 1..cur.pos + 9].to_vec();
                symbol.push(toml_unicode(&hex, true)?);
                cur.pos += 9;
            } else {
                return Err(range_error());
            }
        }
        _ => return Err(range_error()),
    }
    Ok(())
}

fn toml_basic_string(cur: &mut TomlCursor) -> RtResult<String> {
    let mut symbol = String::from("\"");
    // Assume cur char is the opening quote; move past it.
    debug_assert_eq!(cur.cur(), Some('"'));
    cur.pos += 1;
    loop {
        // scan a run of ordinary chars
        let start = cur.pos;
        while let Some(c) = cur.cur() {
            if c == '"' || c == '\\' || toml_illegal_control_basic(c) {
                break;
            }
            cur.pos += 1;
        }
        symbol.extend(&cur.chars[start..cur.pos]);
        match cur.cur() {
            None => return Err(range_error()),
            Some(c) if toml_illegal_control_basic(c) => return Err(range_error()),
            Some('\\') => {
                cur.pos += 1;
                if cur.cur().is_none() {
                    return Err(range_error());
                }
                toml_escape_char(cur, &mut symbol)?;
            }
            Some('"') => break,
            Some(_) => unreachable!(),
        }
    }
    symbol.push('"');
    cur.pos += 1;
    Ok(symbol)
}

fn toml_multiline_escape(cur: &mut TomlCursor, symbol: &mut String) -> RtResult<()> {
    // cur.pos is after the backslash.
    match cur.cur() {
        Some('"') | Some('\\') => {
            symbol.push(cur.cur().unwrap());
            cur.pos += 1;
            Ok(())
        }
        Some('b') => { symbol.push('\u{8}'); cur.pos += 1; Ok(()) }
        Some('f') => { symbol.push('\u{c}'); cur.pos += 1; Ok(()) }
        Some('n') => { symbol.push('\n'); cur.pos += 1; Ok(()) }
        Some('r') => { symbol.push('\r'); cur.pos += 1; Ok(()) }
        Some('t') => { symbol.push('\t'); cur.pos += 1; Ok(()) }
        Some('u') => {
            if cur.pos + 5 <= cur.chars.len() {
                let hex: Vec<char> = cur.chars[cur.pos + 1..cur.pos + 5].to_vec();
                symbol.push(toml_unicode(&hex, false)?);
                cur.pos += 5;
                Ok(())
            } else {
                Err(range_error())
            }
        }
        Some('U') => {
            if cur.pos + 9 <= cur.chars.len() {
                let hex: Vec<char> = cur.chars[cur.pos + 1..cur.pos + 9].to_vec();
                symbol.push(toml_unicode(&hex, true)?);
                cur.pos += 9;
                Ok(())
            } else {
                Err(range_error())
            }
        }
        Some('\n') => {
            while let Some(c) = cur.cur() {
                if toml_is_ws(c) {
                    cur.pos += 1;
                } else {
                    break;
                }
            }
            Ok(())
        }
        Some('\r') => {
            if cur.at(cur.pos + 1) == Some('\n') {
                while let Some(c) = cur.cur() {
                    if toml_is_ws(c) {
                        cur.pos += 1;
                    } else {
                        break;
                    }
                }
                Ok(())
            } else {
                Err(range_error())
            }
        }
        Some(' ') | Some('\t') => {
            while matches!(cur.cur(), Some(' ') | Some('\t')) {
                cur.pos += 1;
            }
            match cur.cur() {
                Some('\n') => {
                    while let Some(c) = cur.cur() {
                        if toml_is_ws(c) { cur.pos += 1; } else { break; }
                    }
                    Ok(())
                }
                Some('\r') => {
                    cur.pos += 1;
                    if cur.cur() == Some('\n') {
                        while let Some(c) = cur.cur() {
                            if toml_is_ws(c) { cur.pos += 1; } else { break; }
                        }
                        Ok(())
                    } else {
                        Err(range_error())
                    }
                }
                _ => Err(range_error()),
            }
        }
        _ => Err(range_error()),
    }
}

fn toml_multiline_basic_string(cur: &mut TomlCursor) -> RtResult<String> {
    let mut symbol = String::from("\"");
    // cur at first '"' of opening triple quote; move past it.
    cur.pos += 1;
    if cur.cur() == Some('\n') {
        cur.pos += 1;
    } else if cur.cur() == Some('\r') && cur.at(cur.pos + 1) == Some('\n') {
        cur.pos += 2;
    }
    'outer: loop {
        loop {
            // inner repeat
            loop {
                let start = cur.pos;
                while let Some(c) = cur.cur() {
                    if c == '"' || c == '\\' || c == '\r' || toml_illegal_control_multi(c) {
                        break;
                    }
                    cur.pos += 1;
                }
                symbol.extend(&cur.chars[start..cur.pos]);
                match cur.cur() {
                    None => return Err(range_error()),
                    Some(c) if toml_illegal_control_multi(c) => return Err(range_error()),
                    Some('\\') => {
                        cur.pos += 1;
                        if cur.cur().is_some() {
                            toml_multiline_escape(cur, &mut symbol)?;
                        }
                    }
                    Some('\r') => {
                        if cur.at(cur.pos + 1) == Some('\n') {
                            symbol.push('\n');
                            cur.pos += 2;
                        } else {
                            symbol.push('\r');
                            cur.pos += 1;
                        }
                    }
                    Some(_) => {}
                }
                if cur.cur() == Some('"') {
                    break;
                }
            }
            cur.pos += 1; // consume first closing quote
            if cur.cur() != Some('"') {
                symbol.push('"');
                continue 'outer;
            }
            break;
        }
        cur.pos += 1; // consume second closing quote
        if cur.cur() != Some('"') {
            symbol.push_str("\"\"");
            continue 'outer;
        }
        break;
    }
    cur.pos += 1; // consume third closing quote
    while cur.cur() == Some('"') {
        symbol.push('"');
        cur.pos += 1;
    }
    symbol.push('"');
    Ok(symbol)
}

fn toml_literal_string(cur: &mut TomlCursor) -> RtResult<String> {
    let start = cur.pos;
    cur.pos += 1;
    while let Some(c) = cur.cur() {
        if c == '\'' || toml_illegal_control_basic(c) {
            break;
        }
        cur.pos += 1;
    }
    match cur.cur() {
        Some('\'') => {
            cur.pos += 1;
            Ok(cur.chars[start..cur.pos].iter().collect())
        }
        _ => Err(range_error()),
    }
}

fn toml_multiline_literal_string(cur: &mut TomlCursor) -> RtResult<String> {
    // Literal transliteration of the reference (1-based pos relative to
    // the current char, which the reference passes as a sliced string).
    let base = cur.pos as i64;
    let leng = (cur.chars.len() as i64) - base;
    let get = |p: i64| -> Option<char> {
        if p >= 1 && p <= leng {
            cur.chars.get((base + p - 1) as usize).copied()
        } else {
            None
        }
    };
    let mut pos: i64 = 2;
    if get(pos) == Some('\n') {
        pos += 1;
    } else if get(pos) == Some('\r') && get(pos + 1) == Some('\n') {
        pos += 2;
    }
    let start_pos = pos;
    loop {
        loop {
            while pos <= leng {
                match get(pos) {
                    Some(c) if c == '\'' || toml_illegal_control_multi(c) => break,
                    Some(_) => pos += 1,
                    None => break,
                }
            }
            match get(pos) {
                Some(c) if !toml_illegal_control_multi(c) => {
                    pos += 1;
                }
                _ => return Err(range_error()),
            }
            if pos <= leng && get(pos) == Some('\'') {
                break;
            }
        }
        pos += 1;
        if pos <= leng && get(pos) == Some('\'') {
            break;
        }
    }
    pos += 1;
    while pos <= leng && get(pos) == Some('\'') {
        pos += 1;
    }
    let mut symbol = String::from("'");
    let from = (base + start_pos - 1).max(0) as usize;
    let to = (base + pos - 3).max(from as i64) as usize;
    symbol.extend(&cur.chars[from..to.min(cur.chars.len())]);
    cur.pos = (base + pos - 1).max(0) as usize;
    Ok(symbol)
}

fn toml_string(cur: &mut TomlCursor) -> RtResult<String> {
    match cur.cur() {
        Some('"') => {
            let symbol = toml_basic_string(cur)?;
            if symbol == "\"\"" && cur.cur() == Some('"') {
                toml_multiline_basic_string(cur)
            } else {
                Ok(symbol)
            }
        }
        Some('\'') => {
            let symbol = toml_literal_string(cur)?;
            if symbol == "''" && cur.cur() == Some('\'') {
                toml_multiline_literal_string(cur)
            } else {
                Ok(symbol)
            }
        }
        _ => Ok(String::new()),
    }
}

fn toml_prefixed_integer(cur: &mut TomlCursor, prefix: &str, digit_pred: fn(char) -> bool) -> RtResult<String> {
    let mut symbol = prefix.to_string();
    cur.pos += 2;
    match cur.cur() {
        Some(c) if digit_pred(c) => {}
        _ => return Err(range_error()),
    }
    loop {
        symbol.push(cur.cur().unwrap());
        cur.pos += 1;
        if cur.cur() == Some('_') {
            cur.pos += 1;
            match cur.cur() {
                Some(c) if digit_pred(c) => {}
                _ => return Err(range_error()),
            }
        }
        match cur.cur() {
            Some(c) if digit_pred(c) => continue,
            _ => break,
        }
    }
    if let Some(c) = cur.cur() {
        if toml_is_alnum(c) {
            return Err(range_error());
        }
    }
    Ok(symbol)
}

fn toml_dec_integer(cur: &mut TomlCursor) -> RtResult<String> {
    let mut symbol = String::new();
    if matches!(cur.cur(), Some('+') | Some('-')) {
        symbol.push(cur.cur().unwrap());
        cur.pos += 1;
    }
    match cur.cur() {
        Some(c) if toml_is_digit(c) => {
            if c == '0' {
                symbol.push('0');
                cur.pos += 1;
                if let Some(n) = cur.cur() {
                    if (toml_is_alnum(n) && n != 'E' && n != 'e') || n == '_' {
                        return Err(range_error());
                    }
                }
            } else {
                loop {
                    symbol.push(cur.cur().unwrap());
                    cur.pos += 1;
                    if cur.cur() == Some('_') {
                        cur.pos += 1;
                        match cur.cur() {
                            Some(d) if toml_is_digit(d) => {}
                            _ => return Err(range_error()),
                        }
                    }
                    match cur.cur() {
                        Some(d) if toml_is_digit(d) => continue,
                        _ => break,
                    }
                }
            }
        }
        Some(c) if toml_is_letter(c) => {
            while let Some(l) = cur.cur() {
                if toml_is_letter(l) {
                    symbol.push(l);
                    cur.pos += 1;
                } else {
                    break;
                }
            }
            if symbol != "+inf" && symbol != "-inf" && symbol != "+nan" && symbol != "-nan" {
                return Err(range_error());
            }
        }
        _ => return Err(range_error()),
    }
    Ok(symbol)
}

fn toml_integer(cur: &mut TomlCursor) -> RtResult<String> {
    if cur.cur() == Some('0') {
        match cur.at(cur.pos + 1) {
            Some('x') => return toml_prefixed_integer(cur, "0x", |c| c.is_ascii_hexdigit()),
            Some('o') => return toml_prefixed_integer(cur, "0o", |c| ('0'..='7').contains(&c)),
            Some('b') => return toml_prefixed_integer(cur, "0b", |c| c == '0' || c == '1'),
            Some(c) if toml_is_letter(c) && c != 'E' && c != 'e' || c == '_' => {
                return Err(range_error());
            }
            _ => {
                let mut symbol = String::from("0");
                cur.pos += 1;
                // NOTE: reference getTomlInteger else-branch re-reads digits
                // into symbol starting after the leading 0.
                while let Some(d) = cur.cur() {
                    if toml_is_digit(d) {
                        symbol.push(d);
                        cur.pos += 1;
                    } else {
                        break;
                    }
                }
                return Ok(symbol);
            }
        }
    }
    toml_dec_integer(cur)
}

fn toml_float(cur: &mut TomlCursor, integer_part: &str) -> RtResult<String> {
    let mut symbol = integer_part.to_string();
    if cur.cur() == Some('.') {
        symbol.push('.');
        cur.pos += 1;
        match cur.cur() {
            Some(c) if toml_is_digit(c) => {}
            _ => return Err(range_error()),
        }
        loop {
            symbol.push(cur.cur().unwrap());
            cur.pos += 1;
            if cur.cur() == Some('_') {
                cur.pos += 1;
                match cur.cur() {
                    Some(d) if toml_is_digit(d) => {}
                    _ => return Err(range_error()),
                }
            }
            match cur.cur() {
                Some(d) if toml_is_digit(d) => continue,
                _ => break,
            }
        }
        if cur.cur() == Some('.') {
            return Err(range_error());
        }
    }
    if matches!(cur.cur(), Some('E') | Some('e')) {
        symbol.push(cur.cur().unwrap());
        cur.pos += 1;
        if matches!(cur.cur(), Some('+') | Some('-')) {
            symbol.push(cur.cur().unwrap());
            cur.pos += 1;
        }
        match cur.cur() {
            Some(c) if toml_is_digit(c) => {}
            _ => return Err(range_error()),
        }
        loop {
            symbol.push(cur.cur().unwrap());
            cur.pos += 1;
            if cur.cur() == Some('_') {
                cur.pos += 1;
                match cur.cur() {
                    Some(d) if toml_is_digit(d) => {}
                    _ => return Err(range_error()),
                }
            }
            match cur.cur() {
                Some(d) if toml_is_digit(d) => continue,
                _ => break,
            }
        }
        if matches!(cur.cur(), Some('E') | Some('e') | Some('.') | Some('_')) {
            return Err(range_error());
        }
    }
    Ok(symbol)
}

fn toml_name(cur: &mut TomlCursor) -> RtResult<String> {
    let mut symbol = String::new();
    while let Some(c) = cur.cur() {
        if ('a'..='z').contains(&c) {
            symbol.push(c);
            cur.pos += 1;
        } else {
            break;
        }
    }
    if symbol != "false" && symbol != "true" && symbol != "nan" && symbol != "inf" {
        Err(range_error())
    } else {
        Ok(symbol)
    }
}

fn toml_two_digits(cur: &mut TomlCursor, minimum: i64, maximum: i64) -> RtResult<String> {
    let d1 = cur.cur();
    let d2 = cur.at(cur.pos + 1);
    match (d1, d2) {
        (Some(a), Some(b)) if toml_is_digit(a) && toml_is_digit(b) => {
            let s: String = [a, b].iter().collect();
            let n: i64 = s.parse().map_err(|_| range_error())?;
            if n >= minimum && n <= maximum {
                cur.pos += 2;
                Ok(s)
            } else {
                Err(range_error())
            }
        }
        _ => Err(range_error()),
    }
}

fn toml_date(cur: &mut TomlCursor, year_stri: &str) -> RtResult<String> {
    // Reference starts at pos=2, skipping the '-' after the year.
    if cur.cur() == Some('-') {
        cur.pos += 1;
    }
    if year_stri.chars().count() != 4 {
        return Err(range_error());
    }
    let year: i64 = year_stri.parse().map_err(|_| range_error())?;
    let mut symbol = year_stri.to_string();
    // month: two digits 1..12 at cur
    let month_str = toml_two_digits(cur, 1, 12)?;
    let month: i64 = month_str.parse().unwrap_or(1);
    symbol.push('-');
    symbol.push_str(&month_str);
    if cur.cur() != Some('-') {
        return Err(range_error());
    }
    cur.pos += 1;
    symbol.push('-');
    let max_day = toml_days_in_month(year, month);
    symbol.push_str(&toml_two_digits(cur, 1, max_day)?);
    // optional time part
    let has_t = matches!(cur.cur(), Some('T') | Some('t'))
        || (cur.cur() == Some(' ') && cur.at(cur.pos + 1).map(|c| toml_is_digit(c)).unwrap_or(false));
    if has_t {
        cur.pos += 1;
        symbol.push('T');
        symbol.push_str(&toml_two_digits(cur, 0, 23)?);
        if cur.cur() != Some(':') {
            return Err(range_error());
        }
        cur.pos += 1;
        symbol.push(':');
        symbol.push_str(&toml_two_digits(cur, 0, 59)?);
        if cur.cur() == Some(':') {
            cur.pos += 1;
            symbol.push(':');
            symbol.push_str(&toml_two_digits(cur, 0, 60)?);
            if cur.cur() == Some('.') {
                cur.pos += 1;
                match cur.cur() {
                    Some(c) if toml_is_digit(c) => {
                        symbol.push('.');
                    }
                    _ => return Err(range_error()),
                }
                while let Some(c) = cur.cur() {
                    if toml_is_digit(c) {
                        symbol.push(c);
                        cur.pos += 1;
                    } else {
                        break;
                    }
                }
            }
        }
        match cur.cur() {
            Some('Z') | Some('z') => {
                symbol.push('Z');
                cur.pos += 1;
            }
            Some('+') | Some('-') => {
                symbol.push(cur.cur().unwrap());
                cur.pos += 1;
                symbol.push_str(&toml_two_digits(cur, 0, 23)?);
                if cur.cur() != Some(':') {
                    return Err(range_error());
                }
                cur.pos += 1;
                symbol.push(':');
                symbol.push_str(&toml_two_digits(cur, 0, 59)?);
            }
            _ => {}
        }
    } else if matches!(cur.cur(), Some(c) if toml_is_digit(c)) {
        return Err(range_error());
    }
    Ok(symbol)
}

fn toml_time(cur: &mut TomlCursor, hour_stri: &str) -> RtResult<String> {
    // Reference starts at pos=2, skipping the ':' after the hour.
    if cur.cur() == Some(':') {
        cur.pos += 1;
    }
    if hour_stri.chars().count() != 2 {
        return Err(range_error());
    }
    let hour: i64 = hour_stri.parse().map_err(|_| range_error())?;
    if !(0..=23).contains(&hour) {
        return Err(range_error());
    }
    let mut symbol = hour_stri.to_string();
    symbol.push(':');
    symbol.push_str(&toml_two_digits(cur, 0, 59)?);
    if cur.cur() == Some(':') {
        cur.pos += 1;
        symbol.push(':');
        symbol.push_str(&toml_two_digits(cur, 0, 60)?);
        if cur.cur() == Some('.') {
            cur.pos += 1;
            match cur.cur() {
                Some(c) if toml_is_digit(c) => {
                    symbol.push('.');
                }
                _ => return Err(range_error()),
            }
            while let Some(c) = cur.cur() {
                if toml_is_digit(c) {
                    symbol.push(c);
                    cur.pos += 1;
                } else {
                    break;
                }
            }
        }
    }
    Ok(symbol)
}

fn toml_is_digit_string(s: &str) -> bool {
    !s.is_empty() && s.chars().all(|c| toml_is_digit(c))
}

fn toml_number_or_date(cur: &mut TomlCursor) -> RtResult<String> {
    let mut symbol = toml_integer(cur)?;
    match cur.cur() {
        Some('.') | Some('e') | Some('E') if symbol == "0" || !symbol.starts_with('0') => {
            symbol = toml_float(cur, &symbol)?;
        }
        Some('-') if toml_is_digit_string(&symbol) => {
            // date: current char is '-'; toml_date expects cur after year digits.
            symbol = toml_date(cur, &symbol)?;
        }
        Some(':') if toml_is_digit_string(&symbol) => {
            symbol = toml_time(cur, &symbol)?;
        }
        _ => {
            let mut ch = symbol.chars();
            if symbol.chars().count() >= 2 && ch.next() == Some('0') {
                if let Some(second) = symbol.chars().nth(1) {
                    if toml_is_digit(second) {
                        return Err(range_error());
                    }
                }
            }
        }
    }
    Ok(symbol)
}

fn toml_symbol(cur: &mut TomlCursor) -> RtResult<String> {
    match cur.cur() {
        None => Ok(String::new()),
        Some('"') | Some('\'') => toml_string(cur),
        Some(c) if toml_is_digit(c) || c == '+' || c == '-' => toml_number_or_date(cur),
        Some(c) if toml_is_letter(c) => toml_name(cur),
        Some(c) if matches!(c, '[' | ']' | '{' | '}' | '=' | ',') => {
            cur.pos += 1;
            Ok(c.to_string())
        }
        Some(_) => Err(range_error()),
    }
}

fn toml_skip_space_tab_nl_comments(cur: &mut TomlCursor) {
    loop {
        while matches!(cur.cur(), Some(c) if toml_is_space_tab(c)) {
            cur.pos += 1;
        }
        match cur.cur() {
            Some('#') => {
                while let Some(c) = cur.cur() {
                    if c == '\n' {
                        break;
                    }
                    cur.pos += 1;
                }
                if cur.cur() == Some('\n') {
                    cur.pos += 1;
                }
            }
            Some('\n') => {
                cur.pos += 1;
            }
            Some('\r') if cur.at(cur.pos + 1) == Some('\n') => {
                cur.pos += 2;
            }
            _ => break,
        }
        match cur.cur() {
            None => break,
            Some(c) if !toml_is_ws(c) && c != '#' => break,
            _ => continue,
        }
    }
}

fn toml_key(cur: &mut TomlCursor) -> RtResult<String> {
    match cur.cur() {
        Some(c) if toml_is_alnum(c) || c == '_' || c == '-' => {
            let mut key = String::new();
            while let Some(c) = cur.cur() {
                if toml_is_alnum(c) || c == '_' || c == '-' {
                    key.push(c);
                    cur.pos += 1;
                } else {
                    break;
                }
            }
            Ok(key)
        }
        Some('"') => toml_basic_string(cur),
        Some('\'') => toml_literal_string(cur),
        _ => Ok(String::new()),
    }
}

fn builtin_toml(name: &str, args: &[Arg]) -> RtResult<Value> {
    need_args(name, args, 1)?;
    let (mut cur, sync) = toml_materialize(args)?;
    let result = match name {
        "getTomlSymbol" => toml_symbol(&mut cur),
        "getTomlKey" => toml_key(&mut cur),
        "getTomlBasicString" => toml_basic_string(&mut cur),
        "getTomlMultiLineBasicString" => toml_multiline_basic_string(&mut cur),
        "getTomlLiteralString" => toml_literal_string(&mut cur),
        "getTomlMultiLineLiteralString" => toml_multiline_literal_string(&mut cur),
        "getTomlString" => toml_string(&mut cur),
        "getTomlInteger" => toml_integer(&mut cur),
        "getTomlNumberOrDate" => toml_number_or_date(&mut cur),
        "getTomlName" => toml_name(&mut cur),
        "skipTomlSpaceTabNlAndComments" => {
            toml_skip_space_tab_nl_comments(&mut cur);
            Ok(String::new())
        }
        _ => Err(Signal::exn(&format!("UNKNOWN_BUILTIN:{}", name))),
    };
    match result {
        Ok(symbol) => {
            toml_sync_back(&cur, &sync)?;
            if name == "skipTomlSpaceTabNlAndComments" {
                Ok(Value::Void)
            } else {
                Ok(Value::Str(symbol))
            }
        }
        Err(e) => Err(e),
    }
}

// ------------------------------------------------------------ JSON scanner
// Port of lib/scanjson.s7i over the TOML materialized cursor. The cursor
// sits on the first character (stri[1] resp. bufferChar); on return it
// sits on the character after the token.

fn json_is_control(c: char) -> bool {
    let o = c as u32;
    o <= 31 || (127..=159).contains(&o)
}

fn json_string(cur: &mut TomlCursor) -> RtResult<String> {
    let mut symbol = String::from("\"");
    cur.pos += 1; // introducing quote
    loop {
        while let Some(c) = cur.cur() {
            if c == '"' || c == '\\' || json_is_control(c) {
                break;
            }
            symbol.push(c);
            cur.pos += 1;
        }
        match cur.cur() {
            None => return Err(range_error()),
            Some(c) if json_is_control(c) => return Err(range_error()),
            Some('\\') => {
                cur.pos += 1;
                match cur.cur() {
                    Some(e @ ('"' | '\\' | '/')) => {
                        symbol.push(e);
                        cur.pos += 1;
                    }
                    Some('b') => { symbol.push('\u{8}'); cur.pos += 1; }
                    Some('f') => { symbol.push('\u{c}'); cur.pos += 1; }
                    Some('n') => { symbol.push('\n'); cur.pos += 1; }
                    Some('r') => { symbol.push('\r'); cur.pos += 1; }
                    Some('t') => { symbol.push('\t'); cur.pos += 1; }
                    Some('u') => {
                        // Need 4 hex digits after the 'u'.
                        if cur.pos + 4 < cur.chars.len() {
                            let hex: String = cur.chars[cur.pos + 1..cur.pos + 5].iter().collect();
                            let v = i64::from_str_radix(&hex, 16).map_err(|_| range_error())?;
                            if v < 0 || v > 0x10FFFF {
                                return Err(range_error());
                            }
                            symbol.push(char::from_u32(v as u32).unwrap_or('\u{FFFE}'));
                            cur.pos += 5;
                        } else {
                            return Err(range_error());
                        }
                    }
                    _ => return Err(range_error()),
                }
            }
            Some('"') => break,
            Some(_) => unreachable!(),
        }
        if cur.cur() == Some('"') {
            break;
        }
    }
    symbol.push('"');
    cur.pos += 1;
    Ok(symbol)
}

fn json_number(cur: &mut TomlCursor) -> RtResult<String> {
    let start = cur.pos;
    if cur.cur() == Some('-') {
        cur.pos += 1;
    }
    match cur.cur() {
        Some(c) if c.is_ascii_digit() => {}
        _ => return Err(range_error()),
    }
    if cur.cur() == Some('0') {
        cur.pos += 1;
    } else {
        while matches!(cur.cur(), Some(c) if c.is_ascii_digit()) {
            cur.pos += 1;
        }
    }
    if cur.cur() == Some('.') {
        cur.pos += 1;
        if !matches!(cur.cur(), Some(c) if c.is_ascii_digit()) {
            return Err(range_error());
        }
        while matches!(cur.cur(), Some(c) if c.is_ascii_digit()) {
            cur.pos += 1;
        }
    }
    if matches!(cur.cur(), Some('E' | 'e')) {
        cur.pos += 1;
        if matches!(cur.cur(), Some('+' | '-')) {
            cur.pos += 1;
        }
        if !matches!(cur.cur(), Some(c) if c.is_ascii_digit()) {
            return Err(range_error());
        }
        while matches!(cur.cur(), Some(c) if c.is_ascii_digit()) {
            cur.pos += 1;
        }
    }
    Ok(cur.chars[start..cur.pos].iter().collect())
}

fn json_symbol(cur: &mut TomlCursor) -> RtResult<String> {
    while matches!(cur.cur(), Some(' ' | '\t' | '\n' | '\r')) {
        cur.pos += 1;
    }
    match cur.cur() {
        None => Ok(String::new()),
        Some(c) if c.is_ascii_alphabetic() => {
            let start = cur.pos;
            while matches!(cur.cur(), Some(ch) if ch.is_ascii_alphanumeric() || ch == '_') {
                cur.pos += 1;
            }
            Ok(cur.chars[start..cur.pos].iter().collect())
        }
        Some(c @ (',' | ':' | '(' | ')' | '[' | ']' | '{' | '}')) => {
            cur.pos += 1;
            Ok(c.to_string())
        }
        Some(c) if c.is_ascii_digit() || c == '-' => json_number(cur),
        Some('"') => json_string(cur),
        Some(_) => Err(range_error()),
    }
}

fn builtin_json(name: &str, args: &[Arg]) -> RtResult<Value> {
    need_args(name, args, 1)?;
    let (mut cur, sync) = toml_materialize(args)?;
    let result = match name {
        "getJsonString" => json_string(&mut cur),
        "getJsonNumber" => json_number(&mut cur),
        "getJsonSymbol" => json_symbol(&mut cur),
        _ => Err(Signal::exn(&format!("UNKNOWN_BUILTIN:{}", name))),
    };
    match result {
        Ok(symbol) => {
            toml_sync_back(&cur, &sync)?;
            Ok(Value::Str(symbol))
        }
        Err(e) => Err(e),
    }
}

// ------------------------------------------------------------ JSON DOM
// Port of lib/json.s7i (jsonValue interface and implementations) over
// struct values: jsonNull / jsonBoolean / jsonNumber / jsonString /
// jsonArray / jsonObject, mirroring the reference struct fields.

fn json_illegal() -> Signal {
    Signal::exn("ILLEGAL_ACTION")
}

fn json_make_null() -> Value {
    make_struct("jsonNull", vec![])
}

fn json_make_bool(b: bool) -> Value {
    make_struct("jsonBoolean", vec![("okay", cell_new(Value::Bool(b)))])
}

fn json_make_number(raw: String) -> Value {
    make_struct("jsonNumber", vec![("number", cell_new(Value::Str(raw)))])
}

fn json_make_string(s: String) -> Value {
    make_struct("jsonString", vec![("stri", cell_new(Value::Str(s)))])
}

fn json_make_array(elems: Vec<Value>) -> Value {
    let arr = new_array_val(1, elems, "jsonValue");
    make_struct("jsonArray", vec![("elements", cell_new(arr))])
}

fn json_make_object(names: Vec<String>, pairs: Vec<(String, Value)>) -> Value {
    let hash = make_hash("string", "jsonValue");
    if let Value::Hash(h) = &hash {
        let mut b = h.borrow_mut();
        for (k, v) in pairs {
            b.map.insert(
                HKey(Value::Str(k)),
                Rc::new(RefCell::new(deep_clone(&v))),
            );
        }
    }
    let name_arr = new_array_val(1, names.into_iter().map(Value::Str).collect(), "string");
    make_struct("jsonObject", vec![
        ("elementNames", cell_new(name_arr)),
        ("elements", cell_new(hash)),
    ])
}

fn json_number_type_name(raw: &str) -> RtResult<&'static str> {
    let digits = raw.strip_prefix('-').unwrap_or(raw);
    if !digits.is_empty() && digits.chars().all(|c| c.is_ascii_digit()) {
        if raw.parse::<i64>().is_ok() {
            return Ok("integer");
        }
        return Ok("bigInteger");
    }
    if parse_float_strict_pub(raw).is_ok() {
        return Ok("float");
    }
    Err(range_error())
}

fn json_field_str(v: &Value, name: &str) -> RtResult<String> {
    match field_get(v, name)? {
        Value::Str(s) => Ok(s),
        _ => Err(type_error()),
    }
}

struct JsonTok<'a> {
    cur: &'a mut TomlCursor,
    pending: Option<String>,
}

impl<'a> JsonTok<'a> {
    fn next_sym(&mut self) -> RtResult<String> {
        match self.pending.take() {
            Some(s) => Ok(s),
            None => json_symbol(self.cur),
        }
    }
}

fn json_stri_inner(token: &str) -> String {
    token
        .strip_prefix('"')
        .and_then(|t| t.strip_suffix('"'))
        .unwrap_or(token)
        .to_string()
}

/// Parses a value whose first token is `symbol`; returns the value and
/// the first symbol after it (mirrors readJson(inFile, symbol)).
fn json_parse_from(toks: &mut JsonTok, symbol: String) -> RtResult<(Value, String)> {
    if symbol == "{" {
        let mut names: Vec<String> = Vec::new();
        let mut pairs: Vec<(String, Value)> = Vec::new();
        let mut sym = toks.next_sym()?;
        if sym != "}" {
            loop {
                if !sym.starts_with('"') {
                    return Err(range_error());
                }
                let name = json_stri_inner(&sym);
                if toks.next_sym()? != ":" {
                    return Err(range_error());
                }
                let first = toks.next_sym()?;
                let (val, after) = json_parse_from(toks, first)?;
                names.push(name.clone());
                pairs.push((name, val));
                sym = after;
                if sym == "}" {
                    break;
                }
                if sym != "," {
                    return Err(range_error());
                }
                sym = toks.next_sym()?;
            }
        }
        let after = toks.next_sym()?;
        Ok((json_make_object(names, pairs), after))
    } else if symbol == "[" {
        let mut elems: Vec<Value> = Vec::new();
        let mut sym = toks.next_sym()?;
        if sym != "]" {
            loop {
                let (val, after) = json_parse_from(toks, sym)?;
                elems.push(val);
                sym = after;
                if sym == "]" {
                    break;
                }
                if sym != "," {
                    return Err(range_error());
                }
                sym = toks.next_sym()?;
            }
        }
        let after = toks.next_sym()?;
        Ok((json_make_array(elems), after))
    } else if symbol.starts_with('"') {
        let after = toks.next_sym()?;
        Ok((json_make_string(json_stri_inner(&symbol)), after))
    } else if symbol == "null" {
        let after = toks.next_sym()?;
        Ok((json_make_null(), after))
    } else if symbol == "true" || symbol == "false" {
        let after = toks.next_sym()?;
        Ok((json_make_bool(symbol == "true"), after))
    } else if !symbol.is_empty()
        && (symbol.as_bytes()[0].is_ascii_digit() || symbol.as_bytes()[0] == b'-')
    {
        let after = toks.next_sym()?;
        Ok((json_make_number(symbol), after))
    } else {
        Err(range_error())
    }
}

/// Port of process.s7i commandPath: search the PATH search path for an
/// executable regular file; "" if not found.
fn command_path(command: &str) -> String {
    fn is_executable_file(path: &std::path::Path) -> bool {
        let md = match std::fs::metadata(path) {
            Ok(m) => m,
            Err(_) => return false,
        };
        if !md.is_file() {
            return false;
        }
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            md.permissions().mode() & 0o111 != 0
        }
        #[cfg(not(unix))]
        {
            true
        }
    }
    if command.contains('/') {
        let candidate = if command.starts_with('/') {
            command.to_string()
        } else {
            let cwd = std::env::current_dir()
                .map(|p| p.to_string_lossy().into_owned())
                .unwrap_or_default();
            if cwd == "/" {
                format!("/{}", command)
            } else {
                format!("{}/{}", cwd, command)
            }
        };
        if is_executable_file(std::path::Path::new(&candidate)) {
            candidate
        } else {
            String::new()
        }
    } else {
        let path_var = std::env::var("PATH").unwrap_or_default();
        for dir in path_var.split(':') {
            if dir.is_empty() {
                continue;
            }
            let candidate = format!("{}/{}", dir, command);
            if is_executable_file(std::path::Path::new(&candidate)) {
                return candidate;
            }
        }
        String::new()
    }
}

/// Runs a command synchronously and captures its stdout into an
/// in-memory file held by the returned process struct (observable
/// behaviour of startPipe/startProcess for read-to-EOF callers).
fn process_run_capture(cmd: &str, params: &[String]) -> RtResult<Value> {
    if cmd.is_empty() {
        return Err(Signal::exn("FILE_ERROR"));
    }
    let out = std::process::Command::new(cmd)
        .args(params)
        .stdin(std::process::Stdio::null())
        .output()
        .map_err(|_| Signal::exn("FILE_ERROR"))?;
    let text = String::from_utf8_lossy(&out.stdout).into_owned();
    let file = io::open_stri_file(&text);
    let code = out.status.code().unwrap_or(-1) as i64;
    Ok(make_struct(
        "process",
        vec![
            ("stdout_file", cell_new(file)),
            ("exit_code", cell_new(Value::Int(code))),
        ],
    ))
}

fn builtin_read_json(args: &[Arg]) -> RtResult<Value> {
    need_args("readJson", args, 1)?;
    let first = val(args, 0)?;
    if args.len() < 2 {
        if let Value::Str(s) = &first {
            let mut cur = TomlCursor { chars: s.chars().collect(), pos: 0 };
            let mut toks = JsonTok { cur: &mut cur, pending: None };
            let sym = toks.next_sym()?;
            let (v, _) = json_parse_from(&mut toks, sym)?;
            return Ok(v);
        }
    }
    let (mut cur, sync) = toml_materialize(args)?;
    let pending = if args.len() >= 2 {
        Some(as_str(&val(args, 1)?)?)
    } else {
        None
    };
    let mut toks = JsonTok { cur: &mut cur, pending };
    let sym = toks.next_sym()?;
    let (v, after) = json_parse_from(&mut toks, sym)?;
    if args.len() >= 2 {
        let cell = cell_arg(args, 1)?;
        set(cell, Value::Str(after));
    }
    toml_sync_back(&cur, &sync)?;
    Ok(v)
}

fn builtin_json_value(args: &[Arg]) -> RtResult<Value> {
    need_args("jsonValue", args, 1)?;
    match val(args, 0)? {
        Value::Void => Ok(json_make_null()),
        Value::File(f) => {
            // NULL symbol parameter arrives as the null file constant.
            if matches!(f.borrow().kind, io::FileKind::Null) {
                Ok(json_make_null())
            } else {
                Err(type_error())
            }
        }
        Value::Bool(b) => Ok(json_make_bool(b)),
        Value::Int(n) => Ok(json_make_number(n.to_string())),
        Value::BigInt(b) => Ok(json_make_number(b.to_string())),
        Value::Float(f) => Ok(json_make_number(float_to_str(f))),
        Value::Str(s) => Ok(json_make_string(s)),
        Value::Array(a) => {
            let elems: Vec<Value> = a
                .borrow()
                .elems
                .iter()
                .map(|c| deep_clone(&c.borrow()))
                .collect();
            Ok(json_make_array(elems))
        }
        v if json_struct_kind(&v).is_some() => Ok(v),
        _ => Err(type_error()),
    }
}

fn json_category_of(v: &Value) -> RtResult<Value> {
    let ord = match json_struct_kind(v).as_deref() {
        Some("jsonNull") => 0,
        Some("jsonBoolean") => 1,
        Some("jsonNumber") => 2,
        Some("jsonString") => 3,
        Some("jsonArray") => 4,
        Some("jsonObject") => 5,
        _ => return Err(json_illegal()),
    };
    Ok(Value::Enum("jsonCategory".to_string(), ord))
}

fn builtin_type_of(args: &[Arg]) -> RtResult<Value> {
    need_args("type", args, 1)?;
    let v = val(args, 0)?;
    if let Some(kind) = json_struct_kind(&v) {
        let name = match kind.as_str() {
            "jsonNull" => "void".to_string(),
            "jsonBoolean" => "boolean".to_string(),
            "jsonNumber" => json_number_type_name(&json_field_str(&v, "number")?)?.to_string(),
            "jsonString" => "string".to_string(),
            "jsonArray" => "jsonValueArray".to_string(),
            "jsonObject" => "jsonValueMap".to_string(),
            _ => return Err(json_illegal()),
        };
        return Ok(make_type_value(&name));
    }
    let name: String = match &v {
        Value::Void => "void".into(),
        Value::Bool(_) => "boolean".into(),
        Value::Int(_) => "integer".into(),
        Value::BigInt(_) => "bigInteger".into(),
        Value::Float(_) => "float".into(),
        Value::Char(_) => "char".into(),
        Value::Str(_) => "string".into(),
        Value::Rational(_) => "rational".into(),
        Value::Complex { .. } => "complex".into(),
        Value::Bin64(_) => "bin64".into(),
        Value::Bin32(_) => "bin32".into(),
        Value::Array(a) => {
            let hint = a.borrow().hint.clone();
            if hint.is_empty() || hint == "?" {
                "array".into()
            } else {
                format!("array {}", hint)
            }
        }
        Value::Hash(h) => {
            let b = h.borrow();
            format!("hash [{}] {}", b.key_hint, b.val_hint)
        }
        Value::Set(s) => {
            if s.borrow().bit {
                "bitset".into()
            } else {
                "set of integer".into()
            }
        }
        Value::Struct(st) => {
            if type_value_name(&v).is_some() {
                "type".into()
            } else {
                st.borrow().type_name.clone()
            }
        }
        Value::Enum(t, _) => t.clone(),
        Value::File(_) => "file".into(),
    };
    Ok(make_type_value(&name))
}

// ------------------------------------------------------------ JSON serde
// Runtime port of lib/json_serde.s7i: typed parseJson/fromJson driven by
// a type descriptor string ("array string", "enum:directionType",
// "struct:Foo(name:string,...)", ...) and value-driven toJson.

#[derive(Clone, Debug)]
enum JsonDesc {
    Scalar(String),
    Array(Box<JsonDesc>),
    Hash(Box<JsonDesc>, Box<JsonDesc>),
    Set(Box<JsonDesc>),
    Enum(String),
    Struct(String, Vec<(String, JsonDesc)>),
}

fn json_desc_ident(chars: &[char], pos: &mut usize) -> String {
    let start = *pos;
    while *pos < chars.len() && (chars[*pos].is_alphanumeric() || chars[*pos] == '_') {
        *pos += 1;
    }
    chars[start..*pos].iter().collect()
}

fn json_desc_at(chars: &[char], pos: &mut usize) -> JsonDesc {
    let rest: String = chars[*pos..].iter().collect();
    if let Some(r) = rest.strip_prefix("array ") {
        *pos += 6;
        let _ = r;
        return JsonDesc::Array(Box::new(json_desc_at(chars, pos)));
    }
    if rest.starts_with("hash [") {
        let close = rest.find(']').unwrap_or(rest.len());
        let key_text = &rest[6..close];
        let key = parse_json_desc(key_text);
        *pos += close + 2; // skip "] "
        let val = json_desc_at(chars, pos);
        return JsonDesc::Hash(Box::new(key), Box::new(val));
    }
    if let Some(_) = rest.strip_prefix("set of ") {
        *pos += 7;
        return JsonDesc::Set(Box::new(json_desc_at(chars, pos)));
    }
    if rest.starts_with("enum:") {
        *pos += 5;
        let name = json_desc_ident(chars, pos);
        return JsonDesc::Enum(name);
    }
    if rest.starts_with("struct:") {
        *pos += 7;
        let name = json_desc_ident(chars, pos);
        let mut fields = Vec::new();
        if chars.get(*pos) == Some(&'(') {
            *pos += 1;
            if chars.get(*pos) != Some(&')') {
                loop {
                    let fname = json_desc_ident(chars, pos);
                    if chars.get(*pos) == Some(&':') {
                        *pos += 1;
                    }
                    let fdesc = json_desc_at(chars, pos);
                    fields.push((fname, fdesc));
                    if chars.get(*pos) == Some(&',') {
                        *pos += 1;
                        continue;
                    }
                    break;
                }
            }
            if chars.get(*pos) == Some(&')') {
                *pos += 1;
            }
        }
        return JsonDesc::Struct(name, fields);
    }
    JsonDesc::Scalar(json_desc_ident(chars, pos))
}

fn parse_json_desc(s: &str) -> JsonDesc {
    let chars: Vec<char> = s.chars().collect();
    let mut pos = 0usize;
    json_desc_at(&chars, &mut pos)
}

fn json_desc_hint(d: &JsonDesc) -> String {
    match d {
        JsonDesc::Scalar(n) => n.clone(),
        JsonDesc::Array(_) => "array".to_string(),
        JsonDesc::Hash(_, _) => "hash".to_string(),
        JsonDesc::Set(_) => "set".to_string(),
        JsonDesc::Enum(n) => n.clone(),
        JsonDesc::Struct(n, _) => n.clone(),
    }
}

fn json_default_for_desc(d: &JsonDesc) -> Value {
    match d {
        JsonDesc::Scalar(name) => match name.as_str() {
            "string" | "bstring" => Value::Str(String::new()),
            "char" => Value::Char(' '),
            "boolean" => Value::Bool(false),
            "float" | "flt" => Value::Float(0.0),
            "bigInteger" => Value::BigInt(BigInt::from(0)),
            "rational" => Value::Rational(BigRational::from_integer(BigInt::from(0))),
            "bigRational" => Value::Rational(BigRational::from_integer(BigInt::from(0))),
            "complex" => Value::Complex { re: 0.0, im: 0.0 },
            "bitset" => new_set_val(true),
            _ => Value::Int(0),
        },
        JsonDesc::Array(elem) => new_array_val(1, Vec::new(), &json_desc_hint(elem)),
        JsonDesc::Hash(k, v) => make_hash(&json_desc_hint(k), &json_desc_hint(v)),
        JsonDesc::Set(elem) => {
            let bit = matches!(elem.as_ref(), JsonDesc::Scalar(n) if n == "integer");
            new_set_val(bit)
        }
        JsonDesc::Enum(name) => Value::Enum(name.clone(), 0),
        JsonDesc::Struct(name, fields) => make_struct(
            name,
            fields
                .iter()
                .map(|(f, fd)| (f.as_str(), cell_new(json_default_for_desc(fd))))
                .collect(),
        ),
    }
}

fn json_scalar_text(symbol: &str) -> String {
    if symbol.len() >= 2 && symbol.starts_with('"') && symbol.ends_with('"') {
        json_stri_inner(symbol)
    } else {
        symbol.to_string()
    }
}

fn json_convert_scalar(text: &str, name: &str) -> RtResult<Value> {
    match name {
        "string" | "bstring" => Ok(Value::Str(text.to_string())),
        "char" => {
            let mut it = text.chars();
            match (it.next(), it.next()) {
                (Some(c), None) => Ok(Value::Char(c)),
                _ => Err(range_error()),
            }
        }
        "integer" => Ok(Value::Int(parse_i64_base(text, 10)?)),
        "bigInteger" => Ok(Value::BigInt(parse_bigint_base(text, 10)?)),
        "float" | "flt" => Ok(Value::Float(parse_float_strict_pub(text)?)),
        "boolean" => match text.to_uppercase().as_str() {
            "TRUE" => Ok(Value::Bool(true)),
            "FALSE" => Ok(Value::Bool(false)),
            _ => Err(range_error()),
        },
        _ => Ok(Value::Int(parse_i64_base(text, 10)?)),
    }
}

fn json_rational_from_parts(num: &Value, den: &Value, big: bool) -> RtResult<Value> {
    let n = match num {
        Value::Int(x) => BigInt::from(*x),
        Value::BigInt(x) => x.clone(),
        _ => return Err(range_error()),
    };
    let d = match den {
        Value::Int(x) => BigInt::from(*x),
        Value::BigInt(x) => x.clone(),
        _ => return Err(range_error()),
    };
    let _ = big;
    if d.is_zero() {
        Ok(Value::Rational(BigRational::new_raw(n, d)))
    } else {
        Ok(Value::Rational(BigRational::new(n, d)))
    }
}

/// Parses one typed JSON value; `symbol` is its first token. Returns the
/// value and the first symbol after it (reference symbol threading).
fn json_parse_typed(toks: &mut JsonTok, symbol: String, desc: &JsonDesc) -> RtResult<(Value, String)> {
    match desc {
        JsonDesc::Scalar(name) if name == "rational" || name == "bigRational" => {
            let big = name == "bigRational";
            let num_desc = JsonDesc::Scalar(if big { "bigInteger".into() } else { "integer".into() });
            let fields = vec![
                ("numerator".to_string(), num_desc.clone()),
                ("denominator".to_string(), num_desc),
            ];
            let (obj, after) = json_parse_struct_fields(toks, symbol, "rational", &fields)?;
            let num = field_get(&obj, "numerator").unwrap_or(Value::Int(0));
            let den = field_get(&obj, "denominator").unwrap_or(Value::Int(0));
            Ok((json_rational_from_parts(&num, &den, big)?, after))
        }
        JsonDesc::Scalar(name) if name == "complex" => {
            let fields = vec![
                ("re".to_string(), JsonDesc::Scalar("float".into())),
                ("im".to_string(), JsonDesc::Scalar("float".into())),
            ];
            let (obj, after) = json_parse_struct_fields(toks, symbol, "complex", &fields)?;
            let re = match field_get(&obj, "re") {
                Ok(Value::Float(f)) => f,
                _ => 0.0,
            };
            let im = match field_get(&obj, "im") {
                Ok(Value::Float(f)) => f,
                _ => 0.0,
            };
            Ok((Value::Complex { re, im }, after))
        }
        JsonDesc::Scalar(name) if name == "bitset" => {
            let set_desc = JsonDesc::Set(Box::new(JsonDesc::Scalar("integer".into())));
            let (v, after) = json_parse_typed(toks, symbol, &set_desc)?;
            Ok((v, after))
        }
        JsonDesc::Scalar(name) => {
            let text = json_scalar_text(&symbol);
            let v = json_convert_scalar(&text, name)?;
            let after = toks.next_sym()?;
            Ok((v, after))
        }
        JsonDesc::Enum(ename) => {
            let ord: i64 = if symbol.len() >= 2 && symbol.starts_with('"') && symbol.ends_with('"') {
                let inner = json_stri_inner(&symbol);
                enum_ord_of(ename, &inner).ok_or_else(range_error)?
            } else {
                let n = parse_i64_base(&symbol, 10)?;
                if let Some(count) = enum_len(ename) {
                    if n < 0 || n >= count {
                        return Err(range_error());
                    }
                } else if n < 0 {
                    return Err(range_error());
                }
                n
            };
            let after = toks.next_sym()?;
            Ok((Value::Enum(ename.clone(), ord), after))
        }
        JsonDesc::Array(elem) => {
            if symbol != "[" {
                return Err(range_error());
            }
            let mut vals: Vec<Value> = Vec::new();
            let mut sym = toks.next_sym()?;
            if sym != "]" {
                loop {
                    let (v, after) = json_parse_typed(toks, sym, elem)?;
                    vals.push(v);
                    sym = after;
                    if sym == "]" {
                        break;
                    }
                    if sym != "," {
                        return Err(range_error());
                    }
                    sym = toks.next_sym()?;
                }
            }
            let after = toks.next_sym()?;
            Ok((new_array_val(1, vals, &json_desc_hint(elem)), after))
        }
        JsonDesc::Set(elem) => {
            if symbol != "[" {
                return Err(range_error());
            }
            let bit = matches!(elem.as_ref(), JsonDesc::Scalar(n) if n == "integer");
            let set = new_set_val(bit);
            let mut sym = toks.next_sym()?;
            if sym != "]" {
                loop {
                    let (v, after) = json_parse_typed(toks, sym, elem)?;
                    if let Value::Set(s) = &set {
                        s.borrow_mut().items.insert(SKey(v));
                    }
                    sym = after;
                    if sym == "]" {
                        break;
                    }
                    if sym != "," {
                        return Err(range_error());
                    }
                    sym = toks.next_sym()?;
                }
            }
            let after = toks.next_sym()?;
            Ok((set, after))
        }
        JsonDesc::Hash(kdesc, vdesc) => {
            if symbol != "{" {
                return Err(range_error());
            }
            let hash = make_hash(&json_desc_hint(kdesc), &json_desc_hint(vdesc));
            let mut sym = toks.next_sym()?;
            if sym != "}" {
                loop {
                    if !(sym.len() >= 2 && sym.starts_with('"') && sym.ends_with('"')) {
                        return Err(range_error());
                    }
                    let key_text = json_stri_inner(&sym);
                    let key = match kdesc.as_ref() {
                        JsonDesc::Scalar(n) => json_convert_scalar(&key_text, n)?,
                        _ => Value::Str(key_text),
                    };
                    if toks.next_sym()? != ":" {
                        return Err(range_error());
                    }
                    let first = toks.next_sym()?;
                    let (v, after) = json_parse_typed(toks, first, vdesc)?;
                    if let Value::Hash(h) = &hash {
                        h.borrow_mut()
                            .map
                            .insert(HKey(key), Rc::new(RefCell::new(deep_clone(&v))));
                    }
                    sym = after;
                    if sym == "}" {
                        break;
                    }
                    if sym != "," {
                        return Err(range_error());
                    }
                    sym = toks.next_sym()?;
                }
            }
            let after = toks.next_sym()?;
            Ok((hash, after))
        }
        JsonDesc::Struct(name, fields) => json_parse_struct_fields(toks, symbol, name, fields),
    }
}

const JSON_KEYWORDS: &[&str] = &[
    "for", "while", "func", "proc", "var", "const", "if", "then", "else",
    "end", "do", "range", "to", "downto", "repeat", "until", "case", "of",
    "when", "otherwise", "return", "in", "is", "type", "struct", "enum",
];

fn json_parse_struct_fields(
    toks: &mut JsonTok,
    symbol: String,
    type_name: &str,
    fields: &[(String, JsonDesc)],
) -> RtResult<(Value, String)> {
    if symbol != "{" {
        return Err(range_error());
    }
    let obj = make_struct(
        type_name,
        fields
            .iter()
            .map(|(f, fd)| (f.as_str(), cell_new(json_default_for_desc(fd))))
            .collect::<Vec<_>>(),
    );
    let mut sym = toks.next_sym()?;
    if sym != "}" {
        loop {
            if !(sym.len() >= 2 && sym.starts_with('"') && sym.ends_with('"')) {
                return Err(range_error());
            }
            let key = json_stri_inner(&sym);
            if toks.next_sym()? != ":" {
                return Err(range_error());
            }
            let first = toks.next_sym()?;
            // Resolve the JSON name to a struct field.
            let mut field_desc: Option<&JsonDesc> = None;
            let mut field_name: Option<String> = None;
            if let Some(mapped) = json_field_for_name(type_name, &key) {
                for (fname, fdesc) in fields {
                    if *fname == mapped {
                        field_name = Some(fname.clone());
                        field_desc = Some(fdesc);
                        break;
                    }
                }
            }
            for (fname, fdesc) in fields {
                if *fname == key {
                    field_name = Some(fname.clone());
                    field_desc = Some(fdesc);
                    break;
                }
            }
            if field_name.is_none() && JSON_KEYWORDS.contains(&key.as_str()) {
                // Seed7 keywords cannot be field names; user mapping
                // functions rename them (conventionally to "name").
                for (fname, fdesc) in fields {
                    if fname == "name" {
                        field_name = Some(fname.clone());
                        field_desc = Some(fdesc);
                        break;
                    }
                }
            }
            let desc = field_desc.cloned().unwrap_or(JsonDesc::Scalar("string".into()));
            let (v, after) = json_parse_typed(toks, first, &desc)?;
            if let (Some(fname), Some(fdesc)) = (&field_name, &field_desc) {
                let _ = fdesc;
                if let Value::Struct(st) = &obj {
                    let mut b = st.borrow_mut();
                    for (n, c) in b.fields.iter_mut() {
                        if n == fname {
                            *c.borrow_mut() = deep_clone(&v);
                        }
                    }
                }
            }
            sym = after;
            if sym == "}" {
                break;
            }
            if sym != "," {
                return Err(range_error());
            }
            sym = toks.next_sym()?;
        }
    }
    let after = toks.next_sym()?;
    Ok((obj, after))
}

fn json_desc_of_arg(a: &Arg) -> RtResult<JsonDesc> {
    match a.read() {
        Value::Str(s) => Ok(parse_json_desc(&s)),
        v => match type_value_name(&v) {
            Some(name) => Ok(parse_json_desc(&name)),
            None => Err(type_error()),
        },
    }
}

fn builtin_parse_json(args: &[Arg]) -> RtResult<Value> {
    need_args("parseJson", args, 3)?;
    let desc = json_desc_of_arg(&args[2])?;
    let initial = as_str(&val(args, 0)?)?;
    let (mut cur, sync) = toml_materialize(&args[1..2])?;
    let mut toks = JsonTok { cur: &mut cur, pending: Some(initial) };
    let first = toks.next_sym()?;
    let (v, after) = json_parse_typed(&mut toks, first, &desc)?;
    let cell = cell_arg(args, 0)?;
    set(cell, Value::Str(after));
    toml_sync_back(&cur, &sync)?;
    // Struct results lose their type name in the field-helper above;
    // restore it for user structs.
    Ok(json_fix_struct_type(v, &desc))
}

fn json_fix_struct_type(v: Value, desc: &JsonDesc) -> Value {
    if let JsonDesc::Struct(name, _) = desc {
        if let Value::Struct(st) = &v {
            st.borrow_mut().type_name = name.clone();
        }
    }
    v
}

fn builtin_from_json(args: &[Arg]) -> RtResult<Value> {
    need_args("fromJson", args, 2)?;
    let desc = json_desc_of_arg(&args[1])?;
    let s = as_str(&val(args, 0)?)?;
    let mut cur = TomlCursor { chars: s.chars().collect(), pos: 0 };
    let mut toks = JsonTok { cur: &mut cur, pending: None };
    let first = toks.next_sym()?;
    let (v, after) = json_parse_typed(&mut toks, first, &desc)?;
    if !after.is_empty() {
        return Err(range_error());
    }
    Ok(json_fix_struct_type(v, &desc))
}

fn json_escape_string(s: &str) -> String {
    let mut out = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '/' => out.push_str("\\/"),
            '\u{8}' => out.push_str("\\b"),
            '\u{c}' => out.push_str("\\f"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if json_is_control(c) => {
                out.push_str(&format!("\\u{:04x}", c as u32));
            }
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

fn json_to_json_str(v: &Value) -> String {
    match v {
        Value::Void => "null".to_string(),
        Value::Bool(b) => if *b { "true" } else { "false" }.to_string(),
        Value::Int(n) => n.to_string(),
        Value::BigInt(b) => b.to_string(),
        Value::Float(f) => float_to_str(*f),
        Value::Char(c) => json_escape_string(&c.to_string()),
        Value::Str(s) => json_escape_string(s),
        Value::Enum(_, o) => o.to_string(),
        Value::Rational(r) => format!(
            "{{\"numerator\":{},\"denominator\":{}}}",
            r.numer(),
            r.denom()
        ),
        Value::Complex { re, im } => format!(
            "{{\"re\":{},\"im\":{}}}",
            float_to_str(*re),
            float_to_str(*im)
        ),
        Value::Array(a) => {
            let b = a.borrow();
            let mut out = String::from("[");
            for (i, e) in b.elems.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                out.push_str(&json_to_json_str(&e.borrow()));
            }
            out.push(']');
            out
        }
        Value::Hash(h) => {
            let b = h.borrow();
            let mut pairs: Vec<(String, Value)> = b
                .map
                .iter()
                .map(|(k, c)| (value_to_string(&k.0), deep_clone(&c.borrow())))
                .collect();
            pairs.sort_by(|x, y| x.0.cmp(&y.0));
            let mut out = String::from("{");
            for (i, (k, val)) in pairs.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                out.push_str(&json_escape_string(k));
                out.push(':');
                out.push_str(&json_to_json_str(val));
            }
            out.push('}');
            out
        }
        Value::Set(s) => {
            let b = s.borrow();
            let mut out = String::from("[");
            for (i, k) in b.items.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                out.push_str(&json_to_json_str(&k.0));
            }
            out.push(']');
            out
        }
        Value::Struct(st) => {
            if let Some(js) = json_value_str(v) {
                return js;
            }
            let b = st.borrow();
            let struct_type = b.type_name.clone();
            let mut out = String::from("{");
            for (i, (n, c)) in b.fields.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                let jname = json_name_for_field(&struct_type, n);
                out.push_str(&json_escape_string(&jname));
                out.push(':');
                out.push_str(&json_to_json_str(&c.borrow()));
            }
            out.push('}');
            out
        }
        _ => value_to_string(v),
    }
}

fn builtin_elements(args: &[Arg]) -> RtResult<Value> {
    need_args("elements", args, 1)?;
    let v = val(args, 0)?;
    let tname = type_value_name(&v)
        .or_else(|| match &v {
            Value::Str(s) => Some(s.clone()),
            _ => None,
        })
        .unwrap_or_default();
    let fields: Vec<(&str, &str)> = match tname.as_str() {
        "rational" => vec![("numerator", "integer"), ("denominator", "integer")],
        "bigRational" => vec![("numerator", "bigInteger"), ("denominator", "bigInteger")],
        "complex" => vec![("re", "float"), ("im", "float")],
        "duration" => vec![
            ("day", "integer"),
            ("hour", "integer"),
            ("minute", "integer"),
            ("second", "integer"),
            ("micro_second", "integer"),
        ],
        "null_file" => vec![("bufferChar", "char")],
        _ => return Err(json_illegal()),
    };
    let elems: Vec<Value> = fields
        .iter()
        .map(|(n, t)| make_struct_element(n, t))
        .collect();
    Ok(new_array_val(1, elems, "structElement"))
}

/// Encode a char as UTF-8 bytes, decoding the private-use
/// surrogate sentinels (U+E000..U+E7FF, emitted by the compiler for
/// lone surrogate code points) back to WTF-8 bytes.
fn push_utf8_sentinel(out: &mut Vec<u8>, c: char) {
    let cp = c as u32;
    if (0xE000..=0xE7FF).contains(&cp) {
        let s = cp - 0xE000 + 0xD800;
        out.push((0xE0 | (s >> 12)) as u8);
        out.push((0x80 | ((s >> 6) & 0x3F)) as u8);
        out.push((0x80 | (s & 0x3F)) as u8);
    } else {
        let mut buf = [0u8; 4];
        out.extend_from_slice(c.encode_utf8(&mut buf).as_bytes());
    }
}

/// Old-UTF-8 encode a code point (1-6 bytes by magnitude, as in
/// the reference stri_to_utf8).
fn push_old_utf8(out: &mut Vec<u8>, cp: u32) {
    if cp <= 0x7F {
        out.push(cp as u8);
    } else if cp <= 0x7FF {
        out.push((0xC0 | (cp >> 6)) as u8);
        out.push((0x80 | (cp & 0x3F)) as u8);
    } else if cp <= 0xFFFF {
        out.push((0xE0 | (cp >> 12)) as u8);
        out.push((0x80 | ((cp >> 6) & 0x3F)) as u8);
        out.push((0x80 | (cp & 0x3F)) as u8);
    } else if cp <= 0x1FFFFF {
        out.push((0xF0 | (cp >> 18)) as u8);
        out.push((0x80 | ((cp >> 12) & 0x3F)) as u8);
        out.push((0x80 | ((cp >> 6) & 0x3F)) as u8);
        out.push((0x80 | (cp & 0x3F)) as u8);
    } else if cp <= 0x3FFFFFF {
        out.push((0xF8 | (cp >> 24)) as u8);
        out.push((0x80 | ((cp >> 18) & 0x3F)) as u8);
        out.push((0x80 | ((cp >> 12) & 0x3F)) as u8);
        out.push((0x80 | ((cp >> 6) & 0x3F)) as u8);
        out.push((0x80 | (cp & 0x3F)) as u8);
    } else {
        out.push((0xFC | ((cp >> 30) & 0x3)) as u8);
        out.push((0x80 | ((cp >> 24) & 0x3F)) as u8);
        out.push((0x80 | ((cp >> 18) & 0x3F)) as u8);
        out.push((0x80 | ((cp >> 12) & 0x3F)) as u8);
        out.push((0x80 | ((cp >> 6) & 0x3F)) as u8);
        out.push((0x80 | (cp & 0x3F)) as u8);
    }
}

/// Encode a Seed7 string as old-UTF-8 bytes, decoding the
/// compiler's sentinel encodings: surrogate sentinels
/// (U+E000..U+E7FF) and >U+10FFFF triples (U+F0000-range groups).
fn push_str_utf8(out: &mut Vec<u8>, s: &str) {
    let chars: Vec<char> = s.chars().collect();
    let mut i = 0usize;
    while i < chars.len() {
        let cp = chars[i] as u32;
        if (0xF0000..=0xF07FF).contains(&cp)
            && i + 2 < chars.len()
            && (0xF0000..=0xF07FF).contains(&(chars[i + 1] as u32))
            && (0xF0000..=0xF07FF).contains(&(chars[i + 2] as u32))
        {
            let v = ((cp - 0xF0000) << 22)
                | (((chars[i + 1] as u32) - 0xF0000) << 11)
                | ((chars[i + 2] as u32) - 0xF0000);
            push_old_utf8(out, v);
            i += 3;
        } else {
            push_utf8_sentinel(out, chars[i]);
            i += 1;
        }
    }
}

fn utf8_from_bytes_permissive(bytes: &[u8]) -> RtResult<String> {
    // Mirrors Seed7 stri8_to_stri: accepts overlong encodings and
    // unpaired surrogate halves; invalid sequences raise RANGE_ERROR.
    let mut out = String::new();
    let mut i = 0usize;
    while i < bytes.len() {
        let b = bytes[i];
        let (cp, extra): (u32, usize) = if b < 0x80 {
            (b as u32, 0)
        } else if b & 0xE0 == 0xC0 {
            (b as u32 & 0x1F, 1)
        } else if b & 0xF0 == 0xE0 {
            (b as u32 & 0x0F, 2)
        } else if b & 0xF8 == 0xF0 {
            (b as u32 & 0x07, 3)
        } else {
            return Err(range_error());
        };
        let mut cp = cp;
        for k in 1..=extra {
            let cb = *bytes.get(i + k).ok_or_else(range_error)?;
            if cb & 0xC0 != 0x80 {
                return Err(range_error());
            }
            cp = (cp << 6) | (cb as u32 & 0x3F);
        }
        let ch = if (0xD800..=0xDFFF).contains(&cp) {
            char::from_u32(cp - 0xD800 + 0xE000).unwrap_or('\u{FFFD}')
        } else {
            char::from_u32(cp).unwrap_or('\u{FFFD}')
        };
        out.push(ch);
        i += 1 + extra;
    }
    Ok(out)
}

fn utf16_units_from_str(s: &str, be: bool) -> RtResult<Vec<u16>> {
    let _ = be;
    let mut units = Vec::new();
    for c in s.chars() {
        let cp = c as u32;
        if (0xD800..=0xDFFF).contains(&cp) {
            return Err(range_error());
        }
        if cp <= 0xFFFF {
            units.push(cp as u16);
        } else if cp <= 0x10FFFF {
            let v = cp - 0x10000;
            units.push((0xD800 + (v >> 10)) as u16);
            units.push((0xDC00 + (v & 0x3FF)) as u16);
        } else {
            return Err(range_error());
        }
    }
    Ok(units)
}

fn utf16_string_from_units(units: &[u16]) -> RtResult<String> {
    let mut out = String::new();
    let mut i = 0usize;
    while i < units.len() {
        let u = units[i] as u32;
        if (0xD800..=0xDBFF).contains(&u) {
            let u2 = *units.get(i + 1).ok_or_else(range_error)? as u32;
            if !(0xDC00..=0xDFFF).contains(&u2) {
                return Err(range_error());
            }
            let cp = (((u - 0xD800) << 10) + (u2 - 0xDC00)) + 0x10000;
            out.push(char::from_u32(cp).ok_or_else(range_error)?);
            i += 2;
        } else if (0xDC00..=0xDFFF).contains(&u) {
            return Err(range_error());
        } else {
            out.push(char::from_u32(u).ok_or_else(range_error)?);
            i += 1;
        }
    }
    Ok(out)
}

fn utf16_bytes_to_units(s: &str, be: bool) -> RtResult<Vec<u16>> {
    let chars: Vec<char> = s.chars().collect();
    if chars.len() % 2 != 0 {
        return Err(range_error());
    }
    let mut units = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        let b1 = chars[i] as u32;
        let b2 = chars[i + 1] as u32;
        if b1 > 255 || b2 > 255 {
            return Err(range_error());
        }
        units.push(if be { ((b1 << 8) | b2) as u16 } else { ((b2 << 8) | b1) as u16 });
        i += 2;
    }
    Ok(units)
}

fn utf16_units_to_bytes(units: &[u16], be: bool) -> String {
    let mut out = String::new();
    for u in units {
        let hi = char::from_u32((u >> 8) as u32).unwrap_or('\0');
        let lo = char::from_u32((u & 0xFF) as u32).unwrap_or('\0');
        if be {
            out.push(hi);
            out.push(lo);
        } else {
            out.push(lo);
            out.push(hi);
        }
    }
    out
}

fn utf16_get_nullterm_file(f: &Rc<RefCell<io::FileVal>>, be: bool) -> RtResult<Value> {
    let mut units: Vec<u16> = Vec::new();
    loop {
        let b1 = f.borrow_mut().getc().unwrap_or(io::EOF_CHAR);
        let b2 = f.borrow_mut().getc().unwrap_or(io::EOF_CHAR);
        let (n1, n2) = (b1 as u32, b2 as u32);
        if n1 > 255 || n2 > 255 {
            return Err(range_error());
        }
        let u = if be { ((n1 << 8) | n2) as u16 } else { ((n2 << 8) | n1) as u16 };
        if u == 0 {
            break;
        }
        units.push(u);
    }
    Ok(Value::Str(utf16_string_from_units(&units)?))
}

fn utf16_nullterm_slice(s: &str, start1: i64, be: bool, curr_pos_out: Option<&Cell>) -> RtResult<Value> {
    let chars: Vec<char> = s.chars().collect();
    let len = chars.len() as i64;
    let mut pos = start1;
    while pos < len {
        let c1 = chars[(pos - 1) as usize];
        let c2 = chars[pos as usize];
        if c1 == '\0' && c2 == '\0' {
            break;
        }
        pos += 2;
    }
    let (slice, new_pos): (Vec<char>, i64) = if pos >= len {
        (chars[(start1 - 1).max(0) as usize..].to_vec(), len + 1)
    } else {
        (chars[(start1 - 1).max(0) as usize..(pos - 1).max(0) as usize].to_vec(), pos + 2)
    };
    let slice_str: String = slice.iter().collect();
    let units = utf16_bytes_to_units(&slice_str, be)?;
    let text = utf16_string_from_units(&units)?;
    if let Some(cell) = curr_pos_out {
        set(cell, Value::Int(new_pos));
    }
    Ok(Value::Str(text))
}

fn flag_arg_is(v: &Value, name: &str) -> bool {
    match v {
        Value::Str(s) => s == name,
        Value::Enum(t, _) => t == name,
        _ => false,
    }
}

fn os_remove_file(path: &str) -> RtResult<()> {
    let md = std::fs::symlink_metadata(path).map_err(|_| Signal::exn("FILE_ERROR"))?;
    let r = if md.is_dir() {
        std::fs::remove_dir(path)
    } else {
        std::fs::remove_file(path)
    };
    r.map_err(|_| Signal::exn("FILE_ERROR"))
}

fn os_remove_tree(path: &str) -> RtResult<()> {
    let md = std::fs::symlink_metadata(path).map_err(|_| Signal::exn("FILE_ERROR"))?;
    let r = if md.is_dir() {
        std::fs::remove_dir_all(path)
    } else {
        std::fs::remove_file(path)
    };
    r.map_err(|_| Signal::exn("FILE_ERROR"))
}

fn os_copy_tree(src: &str, dst: &str, clone: bool) -> RtResult<()> {
    if std::fs::symlink_metadata(dst).is_ok() {
        return Err(Signal::exn("FILE_ERROR"));
    }
    let md = std::fs::symlink_metadata(src).map_err(|_| Signal::exn("FILE_ERROR"))?;
    let ft = md.file_type();
    if ft.is_symlink() {
        let target = std::fs::read_link(src).map_err(|_| Signal::exn("FILE_ERROR"))?;
        #[cfg(unix)]
        std::os::unix::fs::symlink(&target, dst).map_err(|_| Signal::exn("FILE_ERROR"))?;
        #[cfg(not(unix))]
        return Err(Signal::exn("FILE_ERROR"));
        return Ok(());
    }
    if ft.is_dir() {
        std::fs::create_dir(dst).map_err(|_| Signal::exn("FILE_ERROR"))?;
        for entry_name in os_read_dir(src)? {
            let s_path = format!("{}/{}", src.trim_end_matches('/'), entry_name);
            let d_path = format!("{}/{}", dst.trim_end_matches('/'), entry_name);
            os_copy_tree(&s_path, &d_path, clone)?;
        }
        if clone {
            os_clone_props(dst, &md);
        }
        return Ok(());
    }
    if ft.is_file() {
        {
            use std::io::Read;
            let mut input = io::open_read_noatime(src).map_err(|_| Signal::exn("FILE_ERROR"))?;
            let mut buf = Vec::new();
            input.read_to_end(&mut buf).map_err(|_| Signal::exn("FILE_ERROR"))?;
            std::fs::write(dst, &buf).map_err(|_| Signal::exn("FILE_ERROR"))?;
            #[cfg(unix)]
            {
                use std::os::unix::fs::{MetadataExt, PermissionsExt};
                let _ = std::fs::set_permissions(dst, std::fs::Permissions::from_mode(md.mode() & 0o7777));
            }
        }
        if clone {
            os_clone_props(dst, &md);
        }
        return Ok(());
    }
    Err(Signal::exn("FILE_ERROR"))
}

fn os_clone_props(dst: &str, src_md: &std::fs::Metadata) {
    #[cfg(unix)]
    {
        use std::os::unix::fs::{MetadataExt, PermissionsExt};
        let _ = std::fs::set_permissions(dst, std::fs::Permissions::from_mode(src_md.mode() & 0o7777));
        if let (Ok(at), Ok(mt)) = (src_md.accessed(), src_md.modified()) {
            let _ = os_set_times(dst, Some(at), Some(mt), false);
        }
        let _ = os_chown(dst, src_md.uid(), src_md.gid(), false);
    }
}

fn os_move(src: &str, dst: &str) -> RtResult<()> {
    if std::fs::symlink_metadata(dst).is_ok() {
        return Err(Signal::exn("FILE_ERROR"));
    }
    if std::fs::symlink_metadata(src).is_err() {
        return Err(Signal::exn("FILE_ERROR"));
    }
    match std::fs::rename(src, dst) {
        Ok(()) => Ok(()),
        Err(_) => {
            os_copy_tree(src, dst, true)?;
            os_remove_tree(src)
        }
    }
}

fn normalize_lexical(path: &str) -> String {
    let absolute = path.starts_with('/');
    let mut parts: Vec<&str> = Vec::new();
    for comp in path.split('/') {
        match comp {
            "" | "." => {}
            ".." => {
                if matches!(parts.last(), Some(&"..")) || (!absolute && parts.is_empty()) {
                    parts.push(comp);
                } else if !parts.is_empty() {
                    parts.pop();
                }
            }
            c => parts.push(c),
        }
    }
    let joined = parts.join("/");
    if absolute {
        format!("/{}", joined)
    } else if joined.is_empty() {
        ".".to_string()
    } else {
        joined
    }
}

fn absolutize(path: &str) -> String {
    if path.starts_with('/') {
        normalize_lexical(path)
    } else {
        let cwd = std::env::current_dir().map(|p| p.to_string_lossy().to_string()).unwrap_or_default();
        normalize_lexical(&format!("{}/{}", cwd.trim_end_matches('/'), path))
    }
}

fn os_read_link(path: &str, absolute: bool) -> RtResult<Value> {
    let target = std::fs::read_link(path).map_err(|_| Signal::exn("FILE_ERROR"))?;
    let t = target.to_string_lossy().to_string();
    if absolute && !t.starts_with('/') {
        let abs_link = absolutize(path);
        let dir = match abs_link.rfind('/') {
            Some(0) => "/".to_string(),
            Some(i) => abs_link[..i].to_string(),
            None => "/".to_string(),
        };
        return Ok(Value::Str(normalize_lexical(&format!("{}/{}", dir.trim_end_matches('/'), t))));
    }
    Ok(Value::Str(t))
}

fn os_final_path(path: &str) -> String {
    let mut cur = absolutize(path);
    for _ in 0..40 {
        match std::fs::symlink_metadata(&cur) {
            Ok(md) if md.file_type().is_symlink() => {
                let target = match std::fs::read_link(&cur) {
                    Ok(t) => t.to_string_lossy().to_string(),
                    Err(_) => break,
                };
                if target.starts_with('/') {
                    cur = normalize_lexical(&target);
                } else {
                    let dir = match cur.rfind('/') {
                        Some(0) => "/".to_string(),
                        Some(i) => cur[..i].to_string(),
                        None => "/".to_string(),
                    };
                    cur = normalize_lexical(&format!("{}/{}", dir.trim_end_matches('/'), target));
                }
            }
            _ => break,
        }
    }
    cur
}

fn os_get_file_mode(path: &str, sym_link: bool) -> RtResult<Value> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        let md = if sym_link {
            std::fs::symlink_metadata(path)
        } else {
            std::fs::metadata(path)
        }
        .map_err(|_| Signal::exn("FILE_ERROR"))?;
        let bits = md.mode() & 0o777;
        let mut items = std::collections::BTreeSet::new();
        for ord in 0..9u32 {
            if bits & (1u32 << ord) != 0 {
                items.insert(SKey(Value::Enum("filePermission".to_string(), ord as i64)));
            }
        }
        return Ok(Value::Set(Rc::new(RefCell::new(SetVal { items, bit: false }))));
    }
    #[cfg(not(unix))]
    {
        let _ = (path, sym_link);
        Err(Signal::exn("FILE_ERROR"))
    }
}

fn os_set_file_mode(path: &str, mode_val: &Value) -> RtResult<Value> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mut bits: u32 = 0;
        if let Value::Set(s) = mode_val {
            for k in s.borrow().items.iter() {
                if let Value::Enum(_, ord) = &k.0 {
                    if *ord >= 0 && *ord < 9 {
                        bits |= 1u32 << (*ord as u32);
                    }
                }
            }
        } else {
            return Err(type_error());
        }
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(bits))
            .map_err(|_| Signal::exn("FILE_ERROR"))?;
        return Ok(Value::Void);
    }
    #[cfg(not(unix))]
    {
        let _ = (path, mode_val);
        Err(Signal::exn("FILE_ERROR"))
    }
}

// ---- time conversion (proleptic Gregorian, UTC) ----

fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y_adj = if m <= 2 { y - 1 } else { y };
    let era = if y_adj >= 0 { y_adj } else { y_adj - 399 } / 400;
    let yoe = y_adj - era * 400;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146097 + doe - 719468
}

fn civil_from_days(z: i64) -> (i64, i64, i64) {
    let z = z + 719468;
    let era = if z >= 0 { z } else { z - 146096 } / 146097;
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (if m <= 2 { y + 1 } else { y }, m, d)
}

fn systime_to_epoch(t: std::time::SystemTime) -> (i64, i64) {
    match t.duration_since(std::time::UNIX_EPOCH) {
        Ok(d) => (d.as_secs() as i64, d.subsec_nanos() as i64),
        Err(e) => {
            let d = e.duration();
            let secs = d.as_secs() as i64;
            let nanos = d.subsec_nanos() as i64;
            if nanos == 0 {
                (-secs, 0)
            } else {
                (-secs - 1, 1_000_000_000 - nanos)
            }
        }
    }
}

fn epoch_to_time_value(secs: i64, nanos: i64) -> Value {
    let days = secs.div_euclid(86400);
    let tod = secs.rem_euclid(86400);
    let (y, mo, d) = civil_from_days(days);
    let t = default_time_value();
    if let Value::Struct(st) = &t {
        let fields: [(&str, i64); 7] = [
            ("year", y),
            ("month", mo),
            ("day", d),
            ("hour", tod / 3600),
            ("minute", (tod % 3600) / 60),
            ("second", tod % 60),
            ("micro_second", nanos / 1000),
        ];
        for (fname, fval) in fields {
            if let Some(f) = st.borrow().fields.iter().find(|(n, _)| n == fname) {
                *f.1.borrow_mut() = Value::Int(fval);
            }
        }
    }
    t
}

fn time_value_to_epoch(v: &Value) -> RtResult<(i64, i64)> {
    let get = |name: &str| -> i64 {
        if let Value::Struct(st) = v {
            for (n, c) in st.borrow().fields.iter() {
                if n == name {
                    if let Value::Int(x) = &*c.borrow() {
                        return *x;
                    }
                }
            }
        }
        0
    };
    let days = days_from_civil(get("year"), get("month"), get("day"));
    let secs = days * 86400 + get("hour") * 3600 + get("minute") * 60 + get("second");
    Ok((secs, get("micro_second") * 1000))
}

fn os_get_ctime(path: &str, sym_link: bool) -> RtResult<Value> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        let md = if sym_link {
            std::fs::symlink_metadata(path)
        } else {
            std::fs::metadata(path)
        }
        .map_err(|_| Signal::exn("FILE_ERROR"))?;
        return Ok(epoch_to_time_value(md.ctime(), md.ctime_nsec()));
    }
    #[cfg(not(unix))]
    {
        let _ = (path, sym_link);
        Err(Signal::exn("FILE_ERROR"))
    }
}

fn os_get_time(path: &str, atime: bool, sym_link: bool) -> RtResult<Value> {
    let md = if sym_link {
        std::fs::symlink_metadata(path)
    } else {
        std::fs::metadata(path)
    }
    .map_err(|_| Signal::exn("FILE_ERROR"))?;
    let t = if atime { md.accessed() } else { md.modified() }.map_err(|_| Signal::exn("FILE_ERROR"))?;
    let (secs, nanos) = systime_to_epoch(t);
    Ok(epoch_to_time_value(secs, nanos))
}

#[cfg(unix)]
#[repr(C)]
struct CTimespec {
    tv_sec: i64,
    tv_nsec: i64,
}
#[cfg(unix)]
extern "C" {
    fn utimensat(dirfd: i32, path: *const u8, times: *const CTimespec, flags: i32) -> i32;
    fn chown(path: *const u8, owner: u32, group: u32) -> i32;
    fn lchown(path: *const u8, owner: u32, group: u32) -> i32;
}

fn os_set_times(path: &str, atime: Option<std::time::SystemTime>, mtime: Option<std::time::SystemTime>, sym_link: bool) -> RtResult<()> {
    #[cfg(unix)]
    {
        let md = if sym_link {
            std::fs::symlink_metadata(path)
        } else {
            std::fs::metadata(path)
        }
        .map_err(|_| Signal::exn("FILE_ERROR"))?;
        let cur_a = md.accessed().map_err(|_| Signal::exn("FILE_ERROR"))?;
        let cur_m = md.modified().map_err(|_| Signal::exn("FILE_ERROR"))?;
        let (a_sec, a_nsec) = systime_to_epoch(atime.unwrap_or(cur_a));
        let (m_sec, m_nsec) = systime_to_epoch(mtime.unwrap_or(cur_m));
        let times = [
            CTimespec { tv_sec: a_sec, tv_nsec: a_nsec },
            CTimespec { tv_sec: m_sec, tv_nsec: m_nsec },
        ];
        let cpath = std::ffi::CString::new(path).map_err(|_| Signal::exn("FILE_ERROR"))?;
        let flags = if sym_link { 0x100 } else { 0 };
        let r = unsafe { utimensat(-100, cpath.as_ptr() as *const u8, times.as_ptr(), flags) };
        if r != 0 {
            return Err(Signal::exn("FILE_ERROR"));
        }
        return Ok(());
    }
    #[cfg(not(unix))]
    {
        let _ = (path, atime, mtime, sym_link);
        Err(Signal::exn("FILE_ERROR"))
    }
}

fn epoch_to_systime(secs: i64, nanos: i64) -> std::time::SystemTime {
    if secs >= 0 {
        std::time::UNIX_EPOCH + std::time::Duration::new(secs as u64, nanos as u32)
    } else {
        std::time::UNIX_EPOCH - std::time::Duration::new((-secs - 1) as u64, (1_000_000_000 - nanos) as u32)
    }
}

fn os_set_mtime(path: &str, tv: &Value, sym_link: bool) -> RtResult<Value> {
    let (secs, nanos) = time_value_to_epoch(tv)?;
    os_set_times(path, None, Some(epoch_to_systime(secs, nanos)), sym_link)?;
    Ok(Value::Void)
}

fn os_set_atime(path: &str, tv: &Value, sym_link: bool) -> RtResult<Value> {
    let (secs, nanos) = time_value_to_epoch(tv)?;
    os_set_times(path, Some(epoch_to_systime(secs, nanos)), None, sym_link)?;
    Ok(Value::Void)
}

fn lookup_name_to_id(file: &str, name: &str) -> Option<u32> {
    let content = std::fs::read_to_string(file).ok()?;
    for line in content.lines() {
        let mut it = line.split(':');
        let n = it.next()?;
        let id: u32 = it.next()?.parse().ok()?;
        if n == name {
            return Some(id);
        }
    }
    None
}

fn lookup_id_to_name(file: &str, id: u32) -> String {
    if let Ok(content) = std::fs::read_to_string(file) {
        for line in content.lines() {
            let mut it = line.split(':');
            let n = it.next().unwrap_or("");
            if let Ok(x) = it.next().unwrap_or("").parse::<u32>() {
                if x == id {
                    return n.to_string();
                }
            }
        }
    }
    id.to_string()
}

fn os_get_owner_group(path: &str, owner: bool, sym_link: bool) -> RtResult<Value> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        let md = if sym_link {
            std::fs::symlink_metadata(path)
        } else {
            std::fs::metadata(path)
        }
        .map_err(|_| Signal::exn("FILE_ERROR"))?;
        let name = if owner {
            lookup_id_to_name("/etc/passwd", md.uid())
        } else {
            lookup_id_to_name("/etc/group", md.gid())
        };
        return Ok(Value::Str(name));
    }
    #[cfg(not(unix))]
    {
        let _ = (path, owner, sym_link);
        Err(Signal::exn("FILE_ERROR"))
    }
}

fn os_chown(path: &str, uid: u32, gid: u32, sym_link: bool) -> RtResult<()> {
    #[cfg(unix)]
    {
        let cpath = std::ffi::CString::new(path).map_err(|_| Signal::exn("FILE_ERROR"))?;
        let r = if sym_link {
            unsafe { lchown(cpath.as_ptr() as *const u8, uid, gid) }
        } else {
            unsafe { chown(cpath.as_ptr() as *const u8, uid, gid) }
        };
        if r != 0 {
            return Err(Signal::exn("FILE_ERROR"));
        }
        return Ok(());
    }
    #[cfg(not(unix))]
    {
        let _ = (path, uid, gid, sym_link);
        Err(Signal::exn("FILE_ERROR"))
    }
}

fn os_set_owner_group(path: &str, name: &str, owner: bool, sym_link: bool) -> RtResult<Value> {
    #[cfg(unix)]
    {
        let md = if sym_link {
            std::fs::symlink_metadata(path)
        } else {
            std::fs::metadata(path)
        }
        .map_err(|_| Signal::exn("FILE_ERROR"))?;
        let _ = md;
        let (uid, gid) = if owner {
            let uid = lookup_name_to_id("/etc/passwd", name).ok_or_else(|| Signal::exn("FILE_ERROR"))?;
            (uid, u32::MAX)
        } else {
            let gid = lookup_name_to_id("/etc/group", name).ok_or_else(|| Signal::exn("FILE_ERROR"))?;
            (u32::MAX, gid)
        };
        os_chown(path, uid, gid, sym_link)?;
        return Ok(Value::Void);
    }
    #[cfg(not(unix))]
    {
        let _ = (path, name, owner, sym_link);
        Err(Signal::exn("FILE_ERROR"))
    }
}

fn file_type_ord_md(md: &std::fs::Metadata) -> i64 {
    let ft = md.file_type();
    if ft.is_file() {
        return 2;
    }
    if ft.is_dir() {
        return 3;
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::FileTypeExt;
        if ft.is_socket() {
            return 8;
        }
        if ft.is_fifo() {
            return 6;
        }
        if ft.is_block_device() {
            return 5;
        }
        if ft.is_char_device() {
            return 4;
        }
    }
    1
}

fn file_type_ord(path: &str) -> i64 {
    // Seed7 fileType follows symbolic links; a dangling symlink is FILE_SYMLINK.
    match std::fs::metadata(path) {
        Ok(md) => return file_type_ord_md(&md),
        Err(_) => {
            if let Ok(md) = std::fs::symlink_metadata(path) {
                if md.file_type().is_symlink() {
                    return 7;
                }
            }
            return 0;
        }
    }
}

fn file_type_sl_ord(path: &str) -> i64 {
    match std::fs::symlink_metadata(path) {
        Err(_) => 0, // FILE_ABSENT
        Ok(md) => {
            let ft = md.file_type();
            if ft.is_symlink() {
                7
            } else if ft.is_file() {
                2
            } else if ft.is_dir() {
                3
            } else {
                #[cfg(unix)]
                {
                    use std::os::unix::fs::FileTypeExt;
                    if ft.is_socket() {
                        return 8;
                    }
                    if ft.is_fifo() {
                        return 6;
                    }
                    if ft.is_block_device() {
                        return 5;
                    }
                    if ft.is_char_device() {
                        return 4;
                    }
                }
                1
            }
        }
    }
}

fn program_dir() -> String {
    // Interpreter-like run modes (rs7c run, corpus runner) set
    // RS7_PROGRAM_DIR to the source directory so DATA files located
    // via dir(PROGRAM) resolve as they would under the reference
    // interpreter.
    if let Ok(p) = std::env::var("RS7_PROGRAM_DIR") {
        if !p.is_empty() {
            return p.replace('\\', "/");
        }
    }
    if let Some(a0) = std::env::args().next() {
        let a0n = a0.replace('\\', "/");
        if let Some(i) = a0n.rfind('/') {
            if i == 0 {
                return "/".to_string();
            }
            return a0n[..i].to_string();
        }
    }
    if let Ok(p) = std::env::current_exe() {
        if let Some(parent) = p.parent() {
            return parent.to_string_lossy().replace('\\', "/");
        }
    }
    std::env::current_dir()
        .map(|p| p.to_string_lossy().replace('\\', "/"))
        .unwrap_or_else(|_| ".".to_string())
}

fn program_path() -> String {
    if let Some(a0) = std::env::args().next() {
        if !a0.is_empty() {
            return a0.replace('\\', "/");
        }
    }
    std::env::current_exe()
        .map(|p| p.to_string_lossy().replace('\\', "/"))
        .unwrap_or_default()
}

fn compare_two(a: &Value, b: &Value) -> i64 {
    if matches!(a, Value::Float(_)) || matches!(b, Value::Float(_)) {
        if let (Some(x), Some(y)) = (to_f64(a), to_f64(b)) {
            if x.is_nan() && y.is_nan() {
                return 0;
            }
            if x.is_nan() {
                return 1;
            }
            if y.is_nan() {
                return -1;
            }
            return match x.partial_cmp(&y) {
                Some(Ordering::Less) => -1,
                Some(Ordering::Greater) => 1,
                _ => 0,
            };
        }
    }
    match cmp_values(a, b) {
        Some(Ordering::Less) => -1,
        Some(Ordering::Greater) => 1,
        Some(Ordering::Equal) => 0,
        None => {
            if values_eq(a, b) {
                0
            } else {
                match total_cmp(a, b) {
                    Ordering::Less => -1,
                    Ordering::Greater => 1,
                    Ordering::Equal => 0,
                }
            }
        }
    }
}

fn value_like_cmp(a: &Value, b: &Value) -> Ordering {
    match compare_two(a, b) {
        -1 => Ordering::Less,
        1 => Ordering::Greater,
        _ => Ordering::Equal,
    }
}

fn is_sort_reverse(v: &Value) -> bool {
    match v {
        Value::Enum(t, o) => *o != 0 || t.to_lowercase().contains("reverse"),
        Value::Str(s) => s.eq_ignore_ascii_case("REVERSE"),
        Value::Bool(b) => *b,
        _ => false,
    }
}

fn set_items(v: &Value) -> RtResult<Vec<Value>> {
    match v {
        Value::Set(s) => Ok(s.borrow().items.iter().map(|k| deep_clone(&k.0)).collect()),
        _ => Err(type_error()),
    }
}

fn make_array_str(items: Vec<String>, hint: &str) -> Value {
    let elems: Vec<Value> = items.into_iter().map(Value::Str).collect();
    new_array_val(1, elems, hint)
}

// ------------------------------------------------------------ builtin dispatch

/// Convert read/readln input text to the target cell's current
/// type (Seed7 read(var) parses according to the variable type;
/// failures raise RANGE_ERROR).
fn convert_read_value(cell: &Cell, text: &str) -> RtResult<Value> {
    let cur = cell.borrow().clone();
    let t = text.trim();
    match cur {
        Value::Int(_) => {
            let cleaned: String = t.chars().filter(|c| *c != '_').collect();
            cleaned
                .parse::<i64>()
                .map(Value::Int)
                .map_err(|_| Signal::exn("RANGE_ERROR"))
        }
        Value::BigInt(_) => {
            let cleaned: String = t.chars().filter(|c| *c != '_').collect();
            cleaned
                .parse::<num_bigint::BigInt>()
                .map(Value::BigInt)
                .map_err(|_| Signal::exn("RANGE_ERROR"))
        }
        Value::Float(_) => {
            let cleaned: String = t.chars().filter(|c| *c != '_').collect();
            cleaned
                .parse::<f64>()
                .map(Value::Float)
                .map_err(|_| Signal::exn("RANGE_ERROR"))
        }
        Value::Bool(_) => {
            if t.eq_ignore_ascii_case("TRUE") {
                Ok(Value::Bool(true))
            } else if t.eq_ignore_ascii_case("FALSE") {
                Ok(Value::Bool(false))
            } else {
                Err(Signal::exn("RANGE_ERROR"))
            }
        }
        Value::Char(_) => match t.chars().next() {
            Some(c) => Ok(Value::Char(c)),
            None => Err(Signal::exn("RANGE_ERROR")),
        },
        _ => Ok(Value::Str(text.to_string())),
    }
}

pub fn call_builtin(vm: &mut Vm, name: &str, args: Vec<Arg>) -> RtResult<Value> {
    // vector3d.s7i entry points (skipped library).
    if name == "vector3d" {
        need_args(name, &args, 3)?;
        return Ok(crate::cells::make_vec3(
            as_f64(&val(&args, 0)?)?,
            as_f64(&val(&args, 1)?)?,
            as_f64(&val(&args, 2)?)?,
        ));
    }
    if matches!(name, "dot" | "cross" | "reflect" | "unitVector" | "abs" | "sqrAbs") {
        if let Ok(a0) = val(&args, 0) {
            if let Some((ax, ay, az)) = crate::cells::vec3_of(&a0) {
                let sqr = ax * ax + ay * ay + az * az;
                return Ok(match name {
                    "abs" => Value::Float(sqr.sqrt()),
                    "sqrAbs" => Value::Float(sqr),
                    "unitVector" => {
                        let len = sqr.sqrt();
                        crate::cells::make_vec3(ax / len, ay / len, az / len)
                    }
                    "dot" | "cross" | "reflect" => {
                        need_args(name, &args, 2)?;
                        let b0 = val(&args, 1)?;
                        let (bx, by, bz) = crate::cells::vec3_of(&b0).ok_or_else(type_error)?;
                        match name {
                            "dot" => Value::Float(ax * bx + ay * by + az * bz),
                            "cross" => crate::cells::make_vec3(
                                ay * bz - az * by,
                                az * bx - ax * bz,
                                ax * by - ay * bx,
                            ),
                            _ => {
                                let d = ax * bx + ay * by + az * bz;
                                crate::cells::make_vec3(
                                    ax - 2.0 * d * bx,
                                    ay - 2.0 * d * by,
                                    az - 2.0 * d * bz,
                                )
                            }
                        }
                    }
                    _ => unreachable!(),
                });
            }
        }
    }
    // unionfnd.s7i entry points (skipped library).
    if matches!(name, "init_unionfind" | "num_groups" | "rank" | "group" | "union" | "is_connected") {
        return builtin_unionfind(name, &args);
    }
    match name {
        // ------------------------------------------------------------ core
        "ignore" => {
            need_args(name, &args, 1)?;
            Ok(Value::Void)
        }
        "str" | "string" => {
            need_args(name, &args, 1)?;
            if args.len() < 2 {
                let v0 = val(&args, 0)?;
                if let Some(kind) = json_struct_kind(&v0) {
                    if name == "str" {
                        return Ok(Value::Str(json_value_str(&v0).unwrap_or_default()));
                    }
                    if kind == "jsonString" {
                        return Ok(Value::Str(json_field_str(&v0, "stri")?));
                    }
                    return Err(json_illegal());
                }
            }
            if args.len() >= 2 {
                let sel = val(&args, 0)?;
                if let Value::Enum(ref ename, _) = sel {
                    if ename == "ROMAN" || ename == "ENGLISH" || ename == "GERMAN" {
                        let n = as_int(&val(&args, 1)?)?;
                        let out = match ename.as_str() {
                            "ROMAN" => wrinum_roman(n),
                            "ENGLISH" => wrinum_english(n),
                            _ => wrinum_german(n),
                        };
                        return Ok(Value::Str(out));
                    }
                }
            }
            let v = val(&args, 0)?;
            Ok(Value::Str(value_to_string(&v)))
        }
        "literal" => {
            need_args(name, &args, 1)?;
            let v = val(&args, 0)?;
            if let Value::Char(c) = &v {
                if *c != io::EOF_CHAR {
                    return Ok(Value::Str(seed7_char_literal(*c)));
                }
            }
            if let Value::Enum(t, o) = &v {
                if let Some(nm) = crate::ops::enum_literal_name(t, *o) {
                    return Ok(Value::Str(nm));
                }
            }
            if let Value::File(f) = &v {
                let name = match f.borrow().kind {
                    io::FileKind::Stdin => "stdin".to_string(),
                    io::FileKind::Stdout => "stdout".to_string(),
                    io::FileKind::Stderr => "stderr".to_string(),
                    io::FileKind::Null => "null".to_string(),
                    _ => f.borrow().path.clone(),
                };
                return Ok(Value::Str(name));
            }
            Ok(Value::Str(literal_of(&v)?))
        }
        "c_literal" => {
            need_args(name, &args, 1)?;
            let v = val(&args, 0)?;
            if let Value::Str(s) = &v {
                return Ok(Value::Str(c_literal_string(s)?));
            }
            if let Value::Char(c) = &v {
                if *c != io::EOF_CHAR {
                    return Ok(Value::Str(c_literal_char(*c)));
                }
            }
            let n = match v {
                Value::Char(c) => if c == io::EOF_CHAR { -1 } else { c as i64 },
                Value::Int(n) => n,
                Value::BigInt(b) => num_traits::ToPrimitive::to_i64(&b).unwrap_or(0),
                _ => return Err(type_error()),
            };
            Ok(Value::Str(n.to_string()))
        }
        "length" => builtin_length(&args),
        "minIdx" | "low" => builtin_minmax_idx(&args, true),
        "maxIdx" | "high" => builtin_minmax_idx(&args, false),
        "bin64" => builtin_bin64(&args),
        "bin16" => builtin_bin16(&args),
        "dbCategory" => {
            need_args(name, &args, 1)?;
            let s = as_str(&val(&args, 0)?)?.to_uppercase();
            let ord = match s.as_str() {
                "MYSQL" | "MY" => 1,
                "SQLITE" | "LITE" => 2,
                "POSTGRESQL" | "POST" => 3,
                "ORACLE" | "OCI" => 4,
                "ODBC" => 5,
                "FIRE" | "FIREBIRD" | "INTERBASE" => 6,
                "DB2" => 7,
                "SQLSRV" | "SQL_SERVER" | "SQL SERVER" => 8,
                "TDS" => 9,
                "INFORMIX" => 10,
                _ => 0,
            };
            Ok(Value::Enum("dbCategory".to_string(), ord))
        }
        "float16b" => {
            need_args(name, &args, 1)?;
            let n = match val(&args, 0)? {
                Value::Bin64(x) => x & 0xffff,
                Value::Bin32(x) => ((x as u32) & 0xffff) as u64,
                Value::Int(x) => (x as u64) & 0xffff,
                _ => return Err(type_error()),
            };
            Ok(Value::Float(f16_bits_to_f64(n)))
        }
        "bstring" => {
            need_args(name, &args, 1)?;
            match val(&args, 0)? {
                Value::Str(s) => {
                    if s.chars().any(|c| (c as u32) > 255) {
                        return Err(range_error());
                    }
                    Ok(Value::Str(s))
                }
                v => Ok(v),
            }
        }
        "bin8" => {
            let v = val(&args, 0)?;
            let n = match v {
                Value::Bin64(x) => x & 0xff,
                Value::Bin32(x) => ((x as u32) & 0xff) as u64,
                Value::Int(x) => (x as u64) & 0xff,
                Value::BigInt(b) => (b.to_u64().unwrap_or(0)) & 0xff,
                Value::Char(c) => (c as u32 & 0xff) as u64,
                Value::Bool(b) => if b { 1 } else { 0 },
                _ => return Err(type_error()),
            };
            Ok(Value::Bin64(n))
        }
        "bin32" => builtin_bin32(&args),
        "gcd" | "lcm" => builtin_gcd_lcm(name, &args),
        "modPow" => builtin_modpow(&args),
        "pow" => {
            need_args(name, &args, 2)?;
            op_bin("**", val(&args, 0)?, val(&args, 1)?)
        }
        "boolean" => {
            need_args(name, &args, 1)?;
            let v = val(&args, 0)?;
            if let Some(kind) = json_struct_kind(&v) {
                if kind == "jsonBoolean" {
                    return Ok(Value::Bool(matches!(field_get(&v, "okay")?, Value::Bool(true))));
                }
                return Err(json_illegal());
            }
            match v {
                Value::Bool(b) => Ok(Value::Bool(b)),
                Value::Int(n) => match n {
                    0 => Ok(Value::Bool(false)),
                    1 => Ok(Value::Bool(true)),
                    _ => Err(range_error()),
                },
                Value::BigInt(b) => {
                    if b.is_zero() {
                        Ok(Value::Bool(false))
                    } else if b == num_bigint::BigInt::from(1) {
                        Ok(Value::Bool(true))
                    } else {
                        Err(range_error())
                    }
                }
                Value::Str(st) => {
                    let t = st.trim();
                    if t == "TRUE" || t == "true" || t == "1" {
                        Ok(Value::Bool(true))
                    } else if t == "FALSE" || t == "false" || t == "0" {
                        Ok(Value::Bool(false))
                    } else {
                        Err(range_error())
                    }
                }
                _ => Err(type_error()),
            }
        }
        "integer" => builtin_integer(&args),
        "bigInteger" | "big" => builtin_bigint(&args),
        "float" | "flt" => builtin_float(&args),
        "rational" | "bigRational" => builtin_rational(&args),
        "rat" => builtin_rat(&args),
        "numerator" => {
            need_args(name, &args, 1)?;
            match val(&args, 0)? {
                Value::Rational(r) => {
                    if let Some(n) = r.numer().to_i64() {
                        Ok(Value::Int(n))
                    } else {
                        Ok(Value::BigInt(r.numer().clone()))
                    }
                }
                _ => Err(type_error()),
            }
        }
        "denominator" => {
            need_args(name, &args, 1)?;
            match val(&args, 0)? {
                Value::Rational(r) => {
                    if let Some(n) = r.denom().to_i64() {
                        Ok(Value::Int(n))
                    } else {
                        Ok(Value::BigInt(r.denom().clone()))
                    }
                }
                _ => Err(type_error()),
            }
        }
        "fraction" => {
            need_args(name, &args, 1)?;
            match val(&args, 0)? {
                Value::Rational(r) => {
                    Ok(Value::Str(format!("{}/{}", r.numer(), r.denom())))
                }
                _ => Err(type_error()),
            }
        }
        "fract" => {
            need_args(name, &args, 1)?;
            let v = val(&args, 0)?;
            match v {
                Value::Float(f) => Ok(Value::Float(f - f.trunc())),
                Value::Rational(r) => {
                    let fl = r.numer().div_floor(r.denom());
                    Ok(Value::Rational(r - BigRational::from_integer(fl)))
                }
                _ => Err(type_error()),
            }
        }
        "now" => Ok(make_time_now()),
        "year" | "month" | "day" | "hour" | "minute" | "second" => {
            need_args(name, &args, 1)?;
            let v = val(&args, 0)?;
            match v {
                Value::Struct(s) => {
                    let b = s.borrow();
                    let fname = if name == "minute" {
                        "minute"
                    } else if name == "second" {
                        "second"
                    } else {
                        name
                    };
                    if let Some((_, c)) = b.fields.iter().find(|(n, _)| n == fname) {
                        Ok(c.borrow().clone())
                    } else {
                        Err(index_error())
                    }
                }
                _ => Err(type_error()),
            }
        }
        "substr" => {
            need_args(name, &args, 2)?;
            let s = as_str(&val(&args, 0)?)?;
            let chars: Vec<char> = s.chars().collect();
            let start = as_int(&val(&args, 1)?)?;
            if start < 1 {
                return Err(index_error());
            }
            let ln = if args.len() >= 3 {
                Some(as_int(&val(&args, 2)?)?)
            } else {
                None
            };
            if let Some(l) = ln {
                if l < 0 {
                    return Err(index_error());
                }
                let off = (start - 1) as usize;
                if off >= chars.len() {
                    return Ok(Value::Str(String::new()));
                }
                let end = (off + l as usize).min(chars.len());
                Ok(Value::Str(chars[off..end].iter().collect()))
            } else {
                let off = (start - 1) as usize;
                if off >= chars.len() {
                    Ok(Value::Str(String::new()))
                } else {
                    Ok(Value::Str(chars[off..].iter().collect()))
                }
            }
        }
        "swap" => {
            need_args(name, &args, 2)?;
            let a = cell_arg(&args, 0)?;
            let b = cell_arg(&args, 1)?;
            if !Rc::ptr_eq(a, b) {
                let av = a.borrow().clone();
                let bv = b.borrow().clone();
                *a.borrow_mut() = bv;
                *b.borrow_mut() = av;
            }
            Ok(Value::Void)
        }
        "complex" => builtin_complex(&args),
        "polar" => {
            need_args(name, &args, 2)?;
            let m = as_f64(&val(&args, 0)?)?;
            let a = as_f64(&val(&args, 1)?)?;
            Ok(Value::Complex { re: m * a.cos(), im: m * a.sin() })
        }
        "sqrAbs" => {
            need_args(name, &args, 1)?;
            let v = val(&args, 0)?;
            match v {
                Value::Complex { re, im } => Ok(Value::Float(re * re + im * im)),
                _ => {
                    let x = as_f64(&v)?;
                    Ok(Value::Float(x * x))
                }
            }
        }
        "arg" => {
            need_args(name, &args, 1)?;
            let v = val(&args, 0)?;
            match v {
                Value::Complex { re, im } => Ok(Value::Float(im.atan2(re))),
                _ => Ok(Value::Float(0.0)),
            }
        }
        "re" => {
            need_args(name, &args, 1)?;
            let v = val(&args, 0)?;
            match v {
                Value::Complex { re, .. } => Ok(Value::Float(re)),
                Value::Float(f) => Ok(Value::Float(f)),
                Value::Int(n) => Ok(Value::Float(n as f64)),
                _ => Err(type_error()),
            }
        }
        "im" => {
            need_args(name, &args, 1)?;
            let v = val(&args, 0)?;
            match v {
                Value::Complex { im, .. } => Ok(Value::Float(im)),
                _ => Ok(Value::Float(0.0)),
            }
        }
        "conj" => {
            need_args(name, &args, 1)?;
            let v = val(&args, 0)?;
            op_un("conj", v)
        }
        "chr" | "char" => builtin_char(&args),
        "ord" => builtin_ord(&args),
        "succ" => builtin_succ_pred(&args, true),
        "pred" => builtin_succ_pred(&args, false),
        "incr" | "decr" => builtin_incr_decr(&args, name == "incr"),
        "abs" => {
            need_args(name, &args, 1)?;
            let v = val(&args, 0)?;
            match v {
                Value::Int(n) => Ok(Value::Int(n.checked_abs().ok_or_else(overflow)?)),
                Value::BigInt(n) => Ok(Value::BigInt(n.abs())),
                Value::Rational(r) => Ok(Value::Rational(r.abs())),
                Value::Float(f) => Ok(Value::Float(f.abs())),
                Value::Complex { re, im } => Ok(Value::Float(complex_abs(re, im))),
                _ => Err(type_error()),
            }
        }
        "odd" => {
            need_args(name, &args, 1)?;
            match val(&args, 0)? {
                Value::Int(n) => Ok(Value::Bool(n % 2 != 0)),
                Value::BigInt(n) => Ok(Value::Bool(n.is_odd())),
                _ => Err(type_error()),
            }
        }
        "min" => builtin_minmax(&args, true),
        "max" => builtin_minmax(&args, false),
        "compare" => {
            need_args(name, &args, 2)?;
            let a = val(&args, 0)?;
            let b = val(&args, 1)?;
            Ok(Value::Int(compare_two(&a, &b)))
        }
        "hashCode" => {
            need_args(name, &args, 1)?;
            let a = val(&args, 0)?;
            let h = match &a {
                Value::Int(n) => *n,
                Value::Str(s) => s.bytes().fold(0i64, |acc, b| acc.wrapping_mul(31).wrapping_add(b as i64)),
                _ => compare_two(&a, &Value::Void) as i64,
            };
            Ok(Value::Int(h))
        }
        "bitLength" => builtin_bit_length(&args),
        "lowestSetBit" => builtin_lowest_set_bit(&args),
        "sqrt" => builtin_sqrt(&args),
        "sin" | "cos" | "tan" | "asin" | "acos" | "atan" | "sinh" | "cosh" | "tanh"
        | "exp" | "log" | "ln" | "log10" | "log2" | "expm1" | "log1p" => {
            if name == "exp" && args.len() >= 2 {
                need_args(name, &args, 2)?;
                return op_bin("exp", val(&args, 0)?, val(&args, 1)?);
            }
            builtin_math1(name, &args)
        }
        "digits" | "sci" | "radix" | "RADIX" | "mult" | "lpad" | "rpad" | "lpad0" => {
            need_args(name, &args, 2)?;
            op_bin(name, val(&args, 0)?, val(&args, 1)?)
        }
        "atan2" => {
            need_args(name, &args, 2)?;
            let y = as_f64(&val(&args, 0)?)?;
            let x = as_f64(&val(&args, 1)?)?;
            Ok(Value::Float(y.atan2(x)))
        }
        "round" | "trunc" | "floor" | "ceil" | "round10" => builtin_rounding(name, &args),
        "isNaN" => {
            need_args(name, &args, 1)?;
            let f = as_f64(&val(&args, 0)?)?;
            Ok(Value::Bool(f.is_nan()))
        }
        "isNegativeZero" => {
            need_args(name, &args, 1)?;
            let f = as_f64(&val(&args, 0)?)?;
            Ok(Value::Bool(f == 0.0 && f.is_sign_negative()))
        }
        "isPositiveZero" => {
            need_args(name, &args, 1)?;
            let f = as_f64(&val(&args, 0)?)?;
            Ok(Value::Bool(f == 0.0 && f.is_sign_positive()))
        }
        "isFinite" => {
            need_args(name, &args, 1)?;
            let f = as_f64(&val(&args, 0)?)?;
            Ok(Value::Bool(f.is_finite()))
        }
        "isInfinity" => {
            need_args(name, &args, 1)?;
            let f = as_f64(&val(&args, 0)?)?;
            Ok(Value::Bool(f.is_infinite()))
        }
        "rand" => builtin_rand(vm, &args),
        // ---------------------------------------------------------- strings
        "trim" | "ltrim" | "rtrim" => {
            need_args(name, &args, 1)?;
            let s = as_str(&val(&args, 0)?)?;
            let out = match name {
                "trim" => s.trim_matches(|c: char| c <= ' ').to_string(),
                "ltrim" => s.trim_start_matches(|c: char| c <= ' ').to_string(),
                _ => s.trim_end_matches(|c: char| c <= ' ').to_string(),
            };
            Ok(Value::Str(out))
        }
        "upper" | "lower" => {
            need_args(name, &args, 1)?;
            let v = val(&args, 0)?;
            match v {
                Value::Char(c) => {
                    let out = if name == "upper" {
                        c.to_uppercase().next().unwrap_or(c)
                    } else {
                        c.to_lowercase().next().unwrap_or(c)
                    };
                    Ok(Value::Char(out))
                }
                Value::Str(s) => {
                    let out: String = if name == "upper" {
                        s.chars().flat_map(|c| c.to_uppercase()).collect()
                    } else {
                        s.chars().map(|c| {
                            if c == '\u{130}' {
                                // Seed7 simple case mapping: İ -> i
                                "i".to_string()
                            } else {
                                c.to_lowercase().collect()
                            }
                        }).collect()
                    };
                    Ok(Value::Str(out))
                }
                _ => Err(type_error()),
            }
        }
        "startsWith" => {
            need_args(name, &args, 2)?;
            let s = as_str(&val(&args, 0)?)?;
            let p = as_str(&val(&args, 1)?)?;
            Ok(Value::Bool(s.starts_with(&p)))
        }
        "endsWith" => {
            need_args(name, &args, 2)?;
            let s = as_str(&val(&args, 0)?)?;
            let p = as_str(&val(&args, 1)?)?;
            Ok(Value::Bool(s.ends_with(&p)))
        }
        "equalAtIndex" => {
            need_args(name, &args, 3)?;
            let s = as_str(&val(&args, 0)?)?;
            let searched = as_str(&val(&args, 1)?)?;
            let idx = as_int(&val(&args, 2)?)?;
            if idx < 1 {
                return Err(range_error());
            }
            let chars: Vec<char> = s.chars().collect();
            let sub: String = chars.iter().skip((idx - 1) as usize).take(searched.chars().count()).collect();
            Ok(Value::Bool(sub == searched))
        }
        "pos" | "chPos" | "rpos" => builtin_pos(name, &args),
        "replace" => builtin_replace(&args),
        "replace1" | "replaceN" | "replace2" => builtin_replace_extra(name, &args),
        "split" => {
            need_args(name, &args, 2)?;
            let s = as_str(&val(&args, 0)?)?;
            let sep = val(&args, 1)?;
            let parts: Vec<String> = match sep {
                Value::Char(c) => s.split(c).map(|x| x.to_string()).collect(),
                Value::Str(p) => {
                    if p.is_empty() {
                        vec![s.clone()]
                    } else {
                        s.split(p.as_str()).map(|x| x.to_string()).collect()
                    }
                }
                _ => return Err(type_error()),
            };
            Ok(make_array_str(parts, "string"))
        }
        "join" => {
            need_args(name, &args, 2)?;
            let arr = val(&args, 0)?;
            let sep = as_str(&val(&args, 1)?)?;
            match arr {
                Value::Array(a) => {
                    let b = a.borrow();
                    let mut out = String::new();
                    for (i, c) in b.elems.iter().enumerate() {
                        if i > 0 {
                            out.push_str(&sep);
                        }
                        out.push_str(&value_to_string(&c.borrow()));
                    }
                    Ok(Value::Str(out))
                }
                _ => Err(type_error()),
            }
        }
        "noEmptyStrings" => {
            need_args(name, &args, 1)?;
            match val(&args, 0)? {
                Value::Array(a) => {
                    let parts: Vec<String> = a
                        .borrow()
                        .elems
                        .iter()
                        .filter_map(|c| match &*c.borrow() {
                            Value::Str(s) if !s.is_empty() => Some(s.clone()),
                            _ => None,
                        })
                        .collect();
                    Ok(make_array_str(parts, "string"))
                }
                _ => Err(type_error()),
            }
        }
        "reverse" => builtin_reverse(&args),
        "head" | "tail" => builtin_head_tail(name, &args),
        "isLetter" | "isDigit" | "isUpper" | "isLower" | "isWhiteSpace" | "isSpace"
        | "isAlphaNumeric" | "isNewline" => builtin_char_pred(name, &args),
        "width" => builtin_width(&args),
        "hex" => {
            need_args(name, &args, 1)?;
            let s = as_str(&val(&args, 0)?)?;
            Ok(Value::Str(crypto::hex_encode(&s)?))
        }
        "hex2Bytes" => {
            need_args(name, &args, 1)?;
            let s = as_str(&val(&args, 0)?)?;
            Ok(Value::Str(crypto::hex_decode(&s)?))
        }
        // ------------------------------------------------------ containers
        "makeSet" => {
            let elems = match args.first() {
                Some(a) => match a.read() {
                    Value::Array(a) => a.borrow().elems.iter().map(|c| c.borrow().clone()).collect(),
                    _ => Vec::new(),
                },
                None => Vec::new(),
            };
            make_set(elems)
        }
        "incl" => builtin_incl_excl(&args, true),
        "excl" => builtin_incl_excl(&args, false),
        "insert" => builtin_insert(&args),
        "remove" => builtin_remove(&args),
        "sort" => builtin_sort(&args),
        "keys" => builtin_keys_values(&args, true),
        "values" => builtin_keys_values(&args, false),
        "flip" => builtin_flip(&args),
        "contains" => {
            need_args(name, &args, 2)?;
            let c = val(&args, 0)?;
            let x = val(&args, 1)?;
            Ok(Value::Bool(contains_builtin(&c, &x)?))
        }
        "count" => {
            need_args(name, &args, 2)?;
            let c = val(&args, 0)?;
            let x = val(&args, 1)?;
            let n = match c {
                Value::Array(a) => {
                    let b = a.borrow();
                    b.elems.iter().filter(|cell| values_eq(&cell.borrow(), &x)).count() as i64
                }
                Value::Str(s) => {
                    let needle = as_str(&x)?;
                    if needle.is_empty() {
                        0
                    } else {
                        s.matches(needle.as_str()).count() as i64
                    }
                }
                _ => return Err(type_error()),
            };
            Ok(Value::Int(n))
        }
        "index" | "findIndex" => {
            need_args(name, &args, 2)?;
            let c = val(&args, 0)?;
            let x = val(&args, 1)?;
            match c {
                Value::Array(a) => {
                    let b = a.borrow();
                    let mut pos = 0;
                    for (i, cell) in b.elems.iter().enumerate() {
                        if values_eq(&cell.borrow(), &x) {
                            pos = match b.start_char {
                                Some(c) => c as i64 + i as i64,
                                None => b.start + i as i64,
                            };
                            break;
                        }
                    }
                    Ok(Value::Int(pos))
                }
                Value::Str(s) => {
                    let needle = as_str(&x)?;
                    let r = if needle.is_empty() {
                        0
                    } else {
                        s.find(needle.as_str())
                            .map(|i| s[..i].chars().count() as i64 + 1)
                            .unwrap_or(0)
                    };
                    Ok(Value::Int(r))
                }
                _ => Err(type_error()),
            }
        }
        "empty" => {
            if args.is_empty() {
                // Bare `empty` constant (void value).
                return Ok(Value::Void);
            }
            need_args(name, &args, 1)?;
            let v = val(&args, 0)?;
            let b = match &v {
                Value::Str(s) => s.is_empty(),
                Value::Array(a) => a.borrow().elems.is_empty(),
                Value::Hash(h) => h.borrow().map.is_empty(),
                Value::Set(s) => s.borrow().items.is_empty(),
                _ => return Err(type_error()),
            };
            Ok(Value::Bool(b))
        }
        "card" | "size" => {
            need_args(name, &args, 1)?;
            let v = val(&args, 0)?;
            match v {
                Value::Set(s) => Ok(Value::Int(s.borrow().items.len() as i64)),
                Value::Hash(h) => Ok(Value::Int(h.borrow().map.len() as i64)),
                Value::Array(a) => Ok(Value::Int(a.borrow().elems.len() as i64)),
                Value::Str(s) => Ok(Value::Int(s.chars().count() as i64)),
                _ => Err(type_error()),
            }
        }
        "next" => {
            need_args(name, &args, 2)?;
            let setv = val(&args, 0)?;
            let x = val(&args, 1)?;
            match setv {
                Value::Set(s) => {
                    let b = s.borrow();
                    for k in b.items.iter() {
                        if compare_two(&k.0, &x) > 0 {
                            return Ok(owned(k.0.clone()));
                        }
                    }
                    Err(range_error())
                }
                _ => Err(type_error()),
            }
        }
        "toArray" => {
            need_args(name, &args, 1)?;
            let v = val(&args, 0)?;
            match &v {
                Value::Set(_) => Ok(new_array_val(1, set_items(&v)?, "")),
                Value::Array(_) => Ok(deep_clone(&v)),
                Value::Str(s) => Ok(new_array_val(1, s.chars().map(Value::Char).collect(), "char")),
                _ => Err(type_error()),
            }
        }
        "bitset" => builtin_bitset(&args),
        "hashset" => builtin_hashset(&args),
        "update" => builtin_update(&args),
        "clear" => {
            need_args(name, &args, 1)?;
            // clear(color) draw form (draw.s7i): headless no-op.
            if matches!(args.get(0), Some(Arg::Val(_))) {
                return Ok(Value::Void);
            }
            let c = cell_arg(&args, 0)?;
            // clear(window, color) from draw.s7i: headless no-op.
            if matches!(&*c.borrow(), Value::Struct(_) | Value::File(_) | Value::Int(_)) {
                return Ok(Value::Void);
            }
            let mut b = c.borrow_mut();
            match &mut *b {
                Value::Hash(h) => h.borrow_mut().map.clear(),
                Value::Set(s) => s.borrow_mut().items.clear(),
                Value::Array(a) => a.borrow_mut().elems.clear(),
                Value::Str(s) => s.clear(),
                _ => return Err(type_error()),
            }
            Ok(Value::Void)
        }
        // -------------------------------------------------------------- I/O
        "openDirPath" => {
            need_args(name, &args, 1)?;
            let path = as_str(&val(&args, 0)?)?;
            match std::fs::read_dir(&path) {
                Ok(rd) => {
                    let mut names: Vec<String> = rd
                        .filter_map(|e| {
                            e.ok().map(|e| e.file_name().to_string_lossy().into_owned())
                        })
                        .collect();
                    names.sort();
                    let content = if names.is_empty() {
                        String::new()
                    } else {
                        names.join("\n") + "\n"
                    };
                    Ok(io::open_stri_file(&content))
                }
                Err(_) => Ok(io::std_null()),
            }
        }
        "openClibFile" => {
            need_args(name, &args, 2)?;
            let path = as_str(&val(&args, 0)?)?;
            let mode = as_str(&val(&args, 1)?)?;
            let flag = std::sync::atomic::AtomicBool::new(false);
            let _ = flag;
            return Ok(io::open_file(&path, &mode));
        }
        "getTomlSymbol" | "getTomlKey" | "getTomlBasicString" | "getTomlMultiLineBasicString"
        | "getTomlLiteralString" | "getTomlMultiLineLiteralString" | "getTomlString"
        | "getTomlInteger" | "getTomlNumberOrDate" | "getTomlName"
        | "skipTomlSpaceTabNlAndComments" => builtin_toml(name, &args),
        "getJsonString" | "getJsonNumber" | "getJsonSymbol" => builtin_json(name, &args),
        "jsonValue" => builtin_json_value(&args),
        "quotRem" => {
            need_args(name, &args, 2)?;
            Ok(make_struct(
                "quotRem",
                vec![
                    ("quotient", cell_new(val(&args, 0)?)),
                    ("remainder", cell_new(val(&args, 1)?)),
                ],
            ))
        }
        "jsonNumber" => {
            need_args(name, &args, 1)?;
            Ok(json_make_number(as_str(&val(&args, 0)?)?))
        }
        "readJson" => builtin_read_json(&args),
        "parseStri" | "parseStriBString" => {
            need_args(name, &args, 1)?;
            let src = as_str(&val(&args, 0)?)?;
            // COW programs (cowStart(...)): keep the cow fields the
            // execute() interpreter needs, grafting the standard
            // errors/empty fields for errorCount/getError.
            if let Some(cow_prog) = crate::cow::parse_stri_cow(&src) {
                let cnt = crate::cow::program_error_count(&cow_prog).unwrap_or(0);
                let mut errs: Vec<Value> = Vec::new();
                if cnt > 0 {
                    if let Some(e) = crate::cow::program_error(&cow_prog, 1) {
                        errs.push(e);
                    }
                }
                if let Value::Struct(s) = &cow_prog {
                    let mut b = s.borrow_mut();
                    b.fields.push((
                        "errors".to_string(),
                        cell_new(new_array_val(1, errs, "parseError")),
                    ));
                    b.fields.push((
                        "empty".to_string(),
                        cell_new(Value::Bool(false)),
                    ));
                }
                return Ok(cow_prog);
            }
            let raw_bytes = name == "parseStriBString";
            let mut bytes: Vec<u8> = Vec::with_capacity(src.len());
            if raw_bytes {
                for c in src.chars() {
                    let cp = c as u32;
                    if cp <= 0xFF {
                        bytes.push(cp as u8);
                    } else {
                        push_utf8_sentinel(&mut bytes, c);
                    }
                }
            } else {
                push_str_utf8(&mut bytes, &src);
            }
            let mut dirs: Vec<String> = Vec::new();
            if args.len() >= 3 {
                if let Value::Array(a) = val(&args, 2)? {
                    for cell in a.borrow().elems.iter() {
                        if let Ok(s) = as_str(&cell.borrow()) {
                            dirs.push(s);
                        }
                    }
                }
            }
            // Fallback include directories (RS7_LIB_DIR, ':'-separated),
            // set by the corpus runner so runtime-parsed headers that
            // include standard library files resolve headlessly.
            if let Ok(extra) = std::env::var("RS7_LIB_DIR") {
                for d in extra.split(':') {
                    if !d.is_empty() && !dirs.iter().any(|x| x == d) {
                        dirs.push(d.to_string());
                    }
                }
            }
            let records = crate::parse_diag::diagnose(&bytes, &dirs);
            let err_values: Vec<Value> = records
                .into_iter()
                .map(|r| {
                    make_struct(
                        "parseError",
                        vec![
                            (
                                "error",
                                cell_new(Value::Enum("errorType".to_string(), r.ord)),
                            ),
                            ("fileName", cell_new(Value::Str(r.file_name))),
                            ("lineNumber", cell_new(Value::Int(r.line))),
                            ("columnNumber", cell_new(Value::Int(r.col))),
                            ("message", cell_new(Value::Str(r.msg))),
                            ("errorLine", cell_new(Value::Str(r.error_line))),
                        ],
                    )
                })
                .collect();
            Ok(make_program(err_values))
        }
        "errorCount" => {
            need_args(name, &args, 1)?;
            let v = val(&args, 0)?;
            match field_get(&v, "errors") {
                Ok(Value::Array(a)) => Ok(Value::Int(a.borrow().elems.len() as i64)),
                _ => Err(type_error()),
            }
        }
        "getError" => {
            need_args(name, &args, 2)?;
            let v = val(&args, 0)?;
            let idx = as_int(&val(&args, 1)?)?;
            match field_get(&v, "errors") {
                Ok(Value::Array(a)) => {
                    let cell = {
                        let b = a.borrow();
                        if idx < 1 || idx as usize > b.elems.len() {
                            return Err(range_error());
                        }
                        b.elems[(idx - 1) as usize].clone()
                    };
                    let v = cell.borrow().clone();
                    Ok(deep_clone(&v))
                }
                _ => Err(type_error()),
            }
        }
        "parseJson" => builtin_parse_json(&args),
        "fromJson" => builtin_from_json(&args),
        "toJson" => {
            need_args(name, &args, 1)?;
            Ok(Value::Str(json_to_json_str(&val(&args, 0)?)))
        }
        "elements" => builtin_elements(&args),
        "getName" => {
            need_args(name, &args, 1)?;
            let v = val(&args, 0)?;
            let is_struct_elem = match &v {
                Value::Struct(st) => st.borrow().type_name == "structElement",
                _ => false,
            };
            if is_struct_elem {
                match field_get(&v, "name") {
                    Ok(Value::Str(s)) if !s.is_empty() => Ok(Value::Str(s)),
                    _ => Err(range_error()),
                }
            } else {
                builtin_scan(name, &args)
            }
        }
        "getType" => {
            need_args(name, &args, 1)?;
            let v = val(&args, 0)?;
            if let Value::Struct(st) = &v {
                if st.borrow().type_name == "structElement" {
                    return match field_get(&v, "type") {
                        Ok(tv) => Ok(tv),
                        Err(_) => Err(range_error()),
                    };
                }
            }
            Err(range_error())
        }
        "category" => {
            need_args(name, &args, 1)?;
            json_category_of(&val(&args, 0)?)
        }
        "type" => builtin_type_of(&args),
        "void" => {
            need_args(name, &args, 1)?;
            let v = val(&args, 0)?;
            match json_struct_kind(&v).as_deref() {
                Some("jsonNull") => Ok(Value::Void),
                Some(_) => Err(json_illegal()),
                None => Ok(Value::Void),
            }
        }
        "symb" => {
            need_args(name, &args, 1)?;
            match val(&args, 0)? {
                Value::Struct(st) => {
                    let b = st.borrow();
                    for (n, c) in b.fields.iter() {
                        if n == "name" {
                            if let Value::Str(s) = &*c.borrow() {
                                if !s.is_empty() {
                                    return Ok(Value::Str(s.clone()));
                                }
                            }
                        }
                    }
                    Err(range_error())
                }
                Value::Str(s) if !s.is_empty() => Ok(Value::Str(s)),
                _ => Err(range_error()),
            }
        }
        "openLsbInBitStream" => {
            need_args(name, &args, 1)?;
            bs_open_in(&val(&args, 0)?, false)
        }
        "openMsbInBitStream" => {
            need_args(name, &args, 1)?;
            bs_open_in(&val(&args, 0)?, true)
        }
        "getBit" => {
            need_args(name, &args, 1)?;
            let st = bs_stream(&val(&args, 0)?)?;
            Ok(Value::Int(bs_get_bit(&st)?))
        }
        "getBits" => {
            need_args(name, &args, 2)?;
            let st = bs_stream(&val(&args, 0)?)?;
            let w = as_int(&val(&args, 1)?)?;
            Ok(Value::Int(bs_get_bits(&st, w)?))
        }
        "peekBits" => {
            need_args(name, &args, 2)?;
            let st = bs_stream(&val(&args, 0)?)?;
            let w = as_int(&val(&args, 1)?)?;
            Ok(Value::Int(bs_peek_bits(&st, w)))
        }
        "skipBits" => {
            need_args(name, &args, 2)?;
            let st = bs_stream(&val(&args, 0)?)?;
            let w = as_int(&val(&args, 1)?)?;
            bs_skip_bits(&st, w)?;
            Ok(Value::Void)
        }
        "putBit" => {
            need_args(name, &args, 2)?;
            let st = bs_stream(&val(&args, 0)?)?;
            let b = as_int(&val(&args, 1)?)?;
            bs_put_bits(&st, b, 1);
            Ok(Value::Void)
        }
        "putBits" => {
            need_args(name, &args, 3)?;
            let st = bs_stream(&val(&args, 0)?)?;
            let bits = as_int(&val(&args, 1)?)?;
            let w = as_int(&val(&args, 2)?)?;
            bs_put_bits(&st, bits, w);
            Ok(Value::Void)
        }
        "toUtf8" => {
            need_args(name, &args, 1)?;
            let s = as_str(&val(&args, 0)?)?;
            let mut out = String::new();
            let mut tmp: Vec<u8> = Vec::new();
            push_str_utf8(&mut tmp, &s);
            for b in tmp {
                out.push(b as char);
            }
            Ok(Value::Str(out))
        }
        "fromUtf8" => {
            need_args(name, &args, 1)?;
            let s = as_str(&val(&args, 0)?)?;
            let mut bytes: Vec<u8> = Vec::new();
            for c in s.chars() {
                let n = c as u32;
                if n > 255 {
                    return Err(range_error());
                }
                bytes.push(n as u8);
            }
            Ok(Value::Str(utf8_from_bytes_permissive(&bytes)?))
        }
        "toUtf16Be" => {
            need_args(name, &args, 1)?;
            let s = as_str(&val(&args, 0)?)?;
            let units = utf16_units_from_str(&s, true)?;
            Ok(Value::Str(utf16_units_to_bytes(&units, true)))
        }
        "toUtf16Le" => {
            need_args(name, &args, 1)?;
            let s = as_str(&val(&args, 0)?)?;
            let units = utf16_units_from_str(&s, false)?;
            Ok(Value::Str(utf16_units_to_bytes(&units, false)))
        }
        "fromUtf16Be" => {
            need_args(name, &args, 1)?;
            let s = as_str(&val(&args, 0)?)?;
            let units = utf16_bytes_to_units(&s, true)?;
            Ok(Value::Str(utf16_string_from_units(&units)?))
        }
        "fromUtf16Le" => {
            need_args(name, &args, 1)?;
            let s = as_str(&val(&args, 0)?)?;
            let units = utf16_bytes_to_units(&s, false)?;
            Ok(Value::Str(utf16_string_from_units(&units)?))
        }
        "replaceUtf16SurrogatePairs" => {
            need_args(name, &args, 1)?;
            let s = as_str(&val(&args, 0)?)?;
            let chars: Vec<char> = s.chars().collect();
            let mut out = String::new();
            let mut i = 0usize;
            while i < chars.len() {
                let cp = chars[i] as u32;
                if (0xD800..=0xDFFF).contains(&cp) {
                    if cp <= 0xDBFF && i + 1 < chars.len() {
                        let cp2 = chars[i + 1] as u32;
                        if (0xDC00..=0xDFFF).contains(&cp2) {
                            let combined = (((cp - 0xD800) << 10) + (cp2 - 0xDC00)) + 0x10000;
                            out.push(char::from_u32(combined).ok_or_else(range_error)?);
                            i += 2;
                            continue;
                        }
                    }
                    return Err(range_error());
                }
                out.push(chars[i]);
                i += 1;
            }
            Ok(Value::Str(out))
        }
        "fromNullTerminatedUtf16Be" => {
            need_args(name, &args, 2)?;
            let s = as_str(&val(&args, 0)?)?;
            let start = as_int(&val(&args, 1)?)?;
            utf16_nullterm_slice(&s, start, true, None)
        }
        "fromNullTerminatedUtf16Le" => {
            need_args(name, &args, 2)?;
            let s = as_str(&val(&args, 0)?)?;
            let start = as_int(&val(&args, 1)?)?;
            utf16_nullterm_slice(&s, start, false, None)
        }
        "getNullTerminatedUtf16Be" => {
            if args.len() >= 2 {
                let s = as_str(&val(&args, 0)?)?;
                let cell = cell_arg(&args, 1)?;
                let start = as_int(&cell.borrow())?;
                return utf16_nullterm_slice(&s, start, true, Some(cell));
            }
            let f = get_file(&val(&args, 0)?)?;
            utf16_get_nullterm_file(&f, true)
        }
        "getNullTerminatedUtf16Le" => {
            if args.len() >= 2 {
                let s = as_str(&val(&args, 0)?)?;
                let cell = cell_arg(&args, 1)?;
                let start = as_int(&cell.borrow())?;
                return utf16_nullterm_slice(&s, start, false, Some(cell));
            }
            let f = get_file(&val(&args, 0)?)?;
            utf16_get_nullterm_file(&f, false)
        }
        "getBytes" => {
            need_args(name, &args, 1)?;
            let st = bs_stream(&val(&args, 0)?)?;
            let bytes = bs_get_str(&st, "byteString");
            bs_set_str(&st, "byteString", String::new());
            Ok(Value::Str(bytes))
        }
        "openStriFile" => {
            need_args(name, &args, 1)?;
            let s = as_str(&val(&args, 0)?)?;
            Ok(io::open_stri_file(&s))
        }
        "getDigits" | "getHexDigits" | "getInteger" | "getNumber" | "getNonDigits"
        | "getQuotedText" | "getSimpleStringLiteral" | "getLetters" | "getName"
        | "getWhiteSpace" | "getWord" | "getLine" | "getXmlTagHeadOrContent"
        | "getXmlTagOrContent" | "skipSpace" | "skipSpaceOrTab" | "skipWhiteSpace"
        | "skipLine" => builtin_scan(name, &args),
        "getCommandLineWord" => builtin_get_command_line_word(&args),
        "open" | "openUtf8" => {
            need_args(name, &args, 1)?;
            if args.len() < 2 {
                // open(CONSOLE) and similar one-argument console handles
                return Ok(io::std_out());
            }
            // open(window, priority) from graph_file.s7i: headless
            // graphic file backed by stdout.
            if matches!(val(&args, 0)?, Value::Struct(_)) {
                return Ok(io::std_out());
            }
            let path = as_str(&val(&args, 0)?)?;
            let mode = as_str(&val(&args, 1)?)?;
            if path.chars().any(|c| c == '\0' || c == '\u{FFFE}') {
                return Err(range_error());
            }
            {
                let mut mc = mode.chars();
                let valid_mode = matches!(mc.next(), Some('r') | Some('w') | Some('a'))
                    && mc.all(|c| matches!(c, 'b' | 't' | '+' | '8'));
                if !valid_mode {
                    return Err(range_error());
                }
            }
            let v = if name == "openUtf8" {
                io::open_utf8(&path, &mode)
            } else {
                io::open_file(&path, &mode)
            };
            Ok(v)
        }
        "close" => {
            need_args(name, &args, 1)?;
            match val(&args, 0)? {
                Value::File(f) => {
                    if f.borrow().is_null() && f.borrow().path == io::CLIB_NULL_PATH {
                        return Err(Signal::exn("FILE_ERROR"));
                    }
                    f.borrow_mut().close()?;
                    Ok(Value::Void)
                }
                Value::Struct(st) => {
                    let ty = st.borrow().type_name.clone();
                    if ty.ends_with("InBitStream") {
                        bs_close_in(&st)?;
                        Ok(Value::Void)
                    } else if ty.ends_with("OutBitStream") {
                        bs_flush_out(&st);
                        Ok(Value::Void)
                    } else {
                        Err(type_error())
                    }
                }
                _ => Err(type_error()),
            }
        }
        "flush" => {
            if let Some(a) = args.first() {
                if let Value::Struct(st) = a.read() {
                    if st.borrow().type_name.ends_with("OutBitStream") {
                        bs_flush_out(&st);
                        return Ok(Value::Void);
                    }
                }
                if let Value::File(f) = a.read() {
                    if f.borrow().is_closed() {
                        return Err(Signal::exn("FILE_ERROR"));
                    }
                    f.borrow_mut().flush()?;
                } else {
                    io::flush_std();
                }
            } else {
                io::flush_std();
            }
            Ok(Value::Void)
        }
        "write" => builtin_write(&args, false),
        "writeln" => builtin_write(&args, true),
        "popen" | "popen8" => {
            need_args(name, &args, 2)?;
            let cmd = as_str(&val(&args, 0)?)?;
            let mode = as_str(&val(&args, 1)?)?;
            Ok(io::open_pipe(&cmd, &mode))
        }
        "commandPath" => {
            need_args(name, &args, 1)?;
            let command = as_str(&val(&args, 0)?)?;
            Ok(Value::Str(command_path(&command)))
        }
        "startPipe" | "startProcess" => {
            need_args(name, &args, 1)?;
            let (cmd, params) = if args.len() >= 2 {
                let cmd = as_str(&val(&args, 0)?)?;
                let parr = val(&args, 1)?;
                let mut params: Vec<String> = Vec::new();
                if let Value::Array(a) = parr {
                    for c in a.borrow().elems.iter() {
                        params.push(as_str(&c.borrow())?);
                    }
                }
                (cmd, params)
            } else {
                let line = as_str(&val(&args, 0)?)?;
                let mut it = line.split_whitespace();
                let cmd = it.next().unwrap_or("").to_string();
                (cmd, it.map(|s| s.to_string()).collect())
            };
            process_run_capture(&cmd, &params)
        }
        "childStdOut" => {
            need_args(name, &args, 1)?;
            let v = val(&args, 0)?;
            match field_get(&v, "stdout_file") {
                Ok(f) => Ok(f),
                Err(_) => Err(Signal::exn("FILE_ERROR")),
            }
        }
        "waitFor" => {
            need_args(name, &args, 1)?;
            Ok(Value::Void)
        }
        "getc" => {
            need_args(name, &args, 1)?;
            let f = get_file(&val(&args, 0)?)?;
            if !f.borrow().can_read { return Err(Signal::exn("FILE_ERROR")); }
            let ch = f.borrow_mut().getc();
            let ch = match ch {
                Some(c) => c,
                None => {
                    // Headless simulated keypress on the graph
                    // keyboard (RS7_QUIT_KEY, set by the corpus
                    // runner): event loops see a quit key at EOF.
                    if matches!(f.borrow().path.as_str(), "GRAPH_KEYBOARD" | "KEYBOARD") {
                        io::quit_key_char().unwrap_or(io::EOF_CHAR)
                    } else {
                        io::EOF_CHAR
                    }
                }
            };
            Ok(Value::Char(ch))
        }
        "getln" => {
            need_args(name, &args, 1)?;
            let f = get_file(&val(&args, 0)?)?;
            if !f.borrow().can_read { return Err(Signal::exn("FILE_ERROR")); }
            let s = f.borrow_mut().getln();
            Ok(Value::Str(s))
        }
        "getTerminatedString" => {
            need_args(name, &args, 2)?;
            let f = get_file(&val(&args, 0)?)?;
            if !f.borrow().can_read { return Err(Signal::exn("FILE_ERROR")); }
            let term = match val(&args, 1)? {
                Value::Char(c) => c,
                Value::Str(s) => s.chars().next().unwrap_or('\0'),
                _ => return Err(type_error()),
            };
            let mut out = String::new();
            loop {
                match f.borrow_mut().getc() {
                    None => break,
                    Some(ch) if ch == term => break,
                    Some(ch) => out.push(ch),
                }
            }
            Ok(Value::Str(out))
        }
        "gets" => {
            need_args(name, &args, 2)?;
            if let Value::Struct(st) = val(&args, 0)? {
                let n = as_int(&val(&args, 1)?)?;
                return bs_gets(&st, n);
            }
            let f = get_file(&val(&args, 0)?)?;
            let n = as_int(&val(&args, 1)?)?;
            if n < 0 {
                return Err(range_error());
            }
            if n == 0 {
                return Ok(Value::Str(String::new()));
            }
            if !f.borrow().can_read { return Err(Signal::exn("FILE_ERROR")); }
            let s = f.borrow_mut().gets(n as usize);
            Ok(Value::Str(s))
        }
        "read" => {
            if args.len() >= 2 {
                if let Value::File(f) = val(&args, 0)? {
                    let word = f.borrow_mut().getwd();
                    let c = cell_arg(&args, 1)?;
                    let final_v = if word.is_empty() && args.len() >= 3 {
                        as_str(&val(&args, 2)?)?
                    } else {
                        word
                    };
                    let cv = convert_read_value(&c, &final_v)?;
                    set(c, cv);
                    return Ok(Value::Void);
                }
            }
            if args.len() == 1 {
                if let Arg::Cell(c) = &args[0] {
                    let word = match io::std_in() {
                        Value::File(f) => f.borrow_mut().getwd(),
                        _ => String::new(),
                    };
                    let cv = convert_read_value(&c, &word)?;
                    set(c, cv);
                } else if args.len() >= 2 {
                    if let (Some(Arg::Cell(c)), Some(dv)) = (args.get(1), args.get(2)) {
                        set(c, v_string(&as_str(&dv.read())?));
                    }
                }
            }
            Ok(Value::Void)
        }
        "readln" => {
            // readln() or readln(file) or readln(var) or readln(file, var[, default])
            if args.is_empty() {
                return Ok(io::std_in());
            }
            let mut did = false;
            if let Value::File(f) = val(&args, 0)? {
                if args.len() >= 2 {
                    if let Arg::Cell(c) = &args[1] {
                        let mut line = f.borrow_mut().getln_consuming();
                        if line.is_empty() && f.borrow().path == "STD_IN"
                            && f.borrow_mut().at_eof() {
                            if let Some(q) = io::quit_line_text() {
                                line = q;
                            }
                        }
                        if line.is_empty() && args.len() >= 3 {
                            line = as_str(&val(&args, 2)?)?;
                        }
                        let cv = convert_read_value(&c, &line)?;
                        set(c, cv);
                        did = true;
                    }
                } else {
                    let _ = f.borrow_mut().getln_consuming();
                    did = true;
                }
            }
            if !did {
                if let Arg::Cell(c) = &args[0] {
                    let mut line = match io::std_in() {
                        Value::File(f) => {
                            let l = f.borrow_mut().getln_consuming();
                            if l.is_empty() && f.borrow_mut().at_eof() {
                                io::quit_line_text().unwrap_or(l)
                            } else {
                                l
                            }
                        }
                        _ => String::new(),
                    };
                    if line.is_empty() && args.len() >= 2 {
                        line = as_str(&val(&args, 1)?)?;
                    }
                    let cv = convert_read_value(&c, &line)?;
                    set(c, cv);
                }
            }
            Ok(Value::Void)
        }
        "eof" => {
            need_args(name, &args, 1)?;
            if let Value::Struct(st) = val(&args, 0)? {
                return Ok(Value::Bool(bs_eof(&st)));
            }
            let f = get_file(&val(&args, 0)?)?;
            let r = f.borrow_mut().at_eof();
            Ok(Value::Bool(r))
        }
        "hasNext" => {
            need_args(name, &args, 1)?;
            let f = get_file(&val(&args, 0)?)?;
            let r = f.borrow_mut().has_next();
            Ok(Value::Bool(r))
        }
        "getwd" => {
            need_args(name, &args, 1)?;
            let f = get_file(&val(&args, 0)?)?;
            if !f.borrow().can_read { return Err(Signal::exn("FILE_ERROR")); }
            let s = f.borrow_mut().getwd();
            Ok(Value::Str(s))
        }
        "eoln" => {
            need_args(name, &args, 1)?;
            let f = get_file(&val(&args, 0)?)?;
            let r = match f.borrow_mut().peek() {
                None => true,
                Some(c) => c == '\n',
            };
            Ok(Value::Bool(r))
        }
        "seekable" => {
            need_args(name, &args, 1)?;
            let f = get_file(&val(&args, 0)?)?;
            let r = matches!(f.borrow().kind, io::FileKind::Disk(_));
            Ok(Value::Bool(r))
        }
        "truncate" => {
            need_args(name, &args, 2)?;
            if let Value::Struct(st) = val(&args, 0)? {
                let len = as_int(&val(&args, 1)?)?;
                bs_truncate_out(&st, len)?;
                return Ok(Value::Void);
            }
            let f = get_file(&val(&args, 0)?)?;
            let len = as_int(&val(&args, 1)?)?;
            if len < 0 {
                return Err(range_error());
            }
            let mut b = f.borrow_mut();
            match &mut b.kind {
                io::FileKind::Disk(file) => {
                    file.set_len(len as u64).map_err(|_| Signal::exn("FILE_ERROR"))?;
                    Ok(Value::Void)
                }
                _ => Err(Signal::exn("FILE_ERROR")),
            }
        }
        "readDir" => {
            need_args(name, &args, 1)?;
            let path = as_str(&val(&args, 0)?)?;
            let mut names = os_read_dir(&path)?;
            names.sort();
            Ok(make_array_str(names, "string"))
        }
        "bigFileSize" => {
            need_args(name, &args, 1)?;
            let path = as_str(&val(&args, 0)?)?;
            match std::fs::metadata(&path) {
                Ok(md) => Ok(Value::BigInt(BigInt::from(md.len()))),
                Err(_) => Err(Signal::exn("FILE_ERROR")),
            }
        }
        "getcwd" => {
            let p = std::env::current_dir()
                .map(|p| p.to_string_lossy().replace('\\', "/"))
                .unwrap_or_default();
            Ok(Value::Str(p))
        }
        "homeDir" => Ok(Value::Str(std::env::var("HOME").unwrap_or_default())),
        "toBase64" => {
            need_args(name, &args, 1)?;
            let s = as_str(&val(&args, 0)?)?;
            let bytes = crypto::string_to_bytes(&s)?;
            Ok(Value::Str(base64_encode(&bytes)))
        }
        "fromBase64" => {
            need_args(name, &args, 1)?;
            let s = as_str(&val(&args, 0)?)?;
            let bytes = base64_decode(&s)?;
            Ok(Value::Str(crypto::bytes_to_latin1_impl(&bytes)))
        }
        "bigLength" => {
            need_args(name, &args, 1)?;
            let f = get_file(&val(&args, 0)?)?;
            let n = f.borrow_mut().length()?;
            Ok(Value::BigInt(BigInt::from(n)))
        }
        "bigTell" => {
            need_args(name, &args, 1)?;
            let f = get_file(&val(&args, 0)?)?;
            let n = f.borrow_mut().tell()?;
            Ok(Value::BigInt(BigInt::from(n)))
        }
        "seek" => {
            need_args(name, &args, 2)?;
            let f = get_file(&val(&args, 0)?)?;
            let pv = val(&args, 1)?;
            let pos = match pv {
                Value::Int(n) => n,
                Value::BigInt(b) => num_traits::ToPrimitive::to_i64(&b).ok_or_else(range_error)?,
                _ => return Err(type_error()),
            };
            if pos < 1 {
                return Err(range_error());
            }
            if !matches!(f.borrow().kind, io::FileKind::Disk(_)) {
                return Err(Signal::exn("FILE_ERROR"));
            }
            f.borrow_mut().seek(pos)?;
            Ok(Value::Void)
        }
        "tell" => {
            need_args(name, &args, 1)?;
            let f = get_file(&val(&args, 0)?)?;
            let p = f.borrow_mut().tell()?;
            Ok(Value::Int(p))
        }
        "getf" | "getFile" => {
            need_args(name, &args, 1)?;
            let path = as_str(&val(&args, 0)?)?;
            Ok(Value::Str(io::get_f(&path)))
        }
        "putf" | "putFile" => {
            need_args(name, &args, 2)?;
            let path = as_str(&val(&args, 0)?)?;
            let content = as_str(&val(&args, 1)?)?;
            if content.is_empty() {
                return Ok(Value::Void);
            }
            io::put_f(&path, &content)?;
            Ok(Value::Void)
        }
        "removeFile" => {
            need_args(name, &args, 1)?;
            let path = as_str(&val(&args, 0)?)?;
            os_remove_file(&path)?;
            Ok(Value::Void)
        }
        "removeTree" => {
            need_args(name, &args, 1)?;
            let path = as_str(&val(&args, 0)?)?;
            os_remove_tree(&path)?;
            Ok(Value::Void)
        }
        "copyFile" => {
            need_args(name, &args, 2)?;
            let src = as_str(&val(&args, 0)?)?;
            let dst = as_str(&val(&args, 1)?)?;
            os_copy_tree(&src, &dst, false)?;
            Ok(Value::Void)
        }
        "cloneFile" => {
            need_args(name, &args, 2)?;
            let src = as_str(&val(&args, 0)?)?;
            let dst = as_str(&val(&args, 1)?)?;
            os_copy_tree(&src, &dst, true)?;
            Ok(Value::Void)
        }
        "moveFile" => {
            need_args(name, &args, 2)?;
            let src = as_str(&val(&args, 0)?)?;
            let dst = as_str(&val(&args, 1)?)?;
            os_move(&src, &dst)?;
            Ok(Value::Void)
        }
        "makeLink" => {
            need_args(name, &args, 2)?;
            let link = as_str(&val(&args, 0)?)?;
            let target = as_str(&val(&args, 1)?)?;
            if link.is_empty() || target.is_empty() {
                return Err(Signal::exn("FILE_ERROR"));
            }
            #[cfg(unix)]
            std::os::unix::fs::symlink(&target, &link).map_err(|_| Signal::exn("FILE_ERROR"))?;
            #[cfg(not(unix))]
            return Err(Signal::exn("FILE_ERROR"));
            Ok(Value::Void)
        }
        "readLink" => {
            need_args(name, &args, 1)?;
            let path = as_str(&val(&args, 0)?)?;
            let absolute = args.len() >= 2 && flag_arg_is(&val(&args, 1)?, "ABSOLUTE");
            os_read_link(&path, absolute)
        }
        "toAbsPath" => {
            need_args(name, &args, 2)?;
            let base = as_str(&val(&args, 0)?)?;
            let path = as_str(&val(&args, 1)?)?;
            if path.starts_with('/') {
                return Ok(Value::Str(normalize_lexical(&path)));
            }
            let abs_base = absolutize(&base);
            Ok(Value::Str(normalize_lexical(&format!("{}/{}", abs_base.trim_end_matches('/'), path))))
        }
        "finalPath" => {
            need_args(name, &args, 1)?;
            let path = as_str(&val(&args, 0)?)?;
            Ok(Value::Str(os_final_path(&path)))
        }
        "fileTypeSL" => {
            need_args(name, &args, 1)?;
            let path = as_str(&val(&args, 0)?)?;
            Ok(Value::Enum("fileType".to_string(), file_type_sl_ord(&path)))
        }
        "getFileMode" => {
            need_args(name, &args, 1)?;
            let path = as_str(&val(&args, 0)?)?;
            let sl = args.len() >= 2 && flag_arg_is(&val(&args, 1)?, "SYMLINK");
            os_get_file_mode(&path, sl)
        }
        "setFileMode" => {
            need_args(name, &args, 2)?;
            let path = as_str(&val(&args, 0)?)?;
            os_set_file_mode(&path, &val(&args, 1)?)
        }
        "getATime" => {
            need_args(name, &args, 1)?;
            let path = as_str(&val(&args, 0)?)?;
            let sl = args.len() >= 2 && flag_arg_is(&val(&args, 1)?, "SYMLINK");
            os_get_time(&path, true, sl)
        }
        "getCTime" => {
            need_args(name, &args, 1)?;
            let path = as_str(&val(&args, 0)?)?;
            let sl = args.len() >= 2 && flag_arg_is(&val(&args, 1)?, "SYMLINK");
            os_get_ctime(&path, sl)
        }
        "getMTime" => {
            need_args(name, &args, 1)?;
            let path = as_str(&val(&args, 0)?)?;
            let sl = args.len() >= 2 && flag_arg_is(&val(&args, 1)?, "SYMLINK");
            os_get_time(&path, false, sl)
        }
        "setMTime" => {
            need_args(name, &args, 2)?;
            let path = as_str(&val(&args, 0)?)?;
            let tv = val(&args, 1)?;
            let sl = args.len() >= 3 && flag_arg_is(&val(&args, 2)?, "SYMLINK");
            os_set_mtime(&path, &tv, sl)
        }
        "setATime" => {
            need_args(name, &args, 2)?;
            let path = as_str(&val(&args, 0)?)?;
            let tv = val(&args, 1)?;
            let sl = args.len() >= 3 && flag_arg_is(&val(&args, 2)?, "SYMLINK");
            os_set_atime(&path, &tv, sl)
        }
        "getOwner" => {
            need_args(name, &args, 1)?;
            let path = as_str(&val(&args, 0)?)?;
            let sl = args.len() >= 2 && flag_arg_is(&val(&args, 1)?, "SYMLINK");
            os_get_owner_group(&path, true, sl)
        }
        "getGroup" => {
            need_args(name, &args, 1)?;
            let path = as_str(&val(&args, 0)?)?;
            let sl = args.len() >= 2 && flag_arg_is(&val(&args, 1)?, "SYMLINK");
            os_get_owner_group(&path, false, sl)
        }
        "setOwner" => {
            need_args(name, &args, 2)?;
            let path = as_str(&val(&args, 0)?)?;
            let owner = as_str(&val(&args, 1)?)?;
            let sl = args.len() >= 3 && flag_arg_is(&val(&args, 2)?, "SYMLINK");
            os_set_owner_group(&path, &owner, true, sl)
        }
        "setGroup" => {
            need_args(name, &args, 2)?;
            let path = as_str(&val(&args, 0)?)?;
            let group = as_str(&val(&args, 1)?)?;
            let sl = args.len() >= 3 && flag_arg_is(&val(&args, 2)?, "SYMLINK");
            os_set_owner_group(&path, &group, false, sl)
        }
        "setenv" => {
            need_args(name, &args, 2)?;
            let k = as_str(&val(&args, 0)?)?;
            let v = as_str(&val(&args, 1)?)?;
            std::env::set_var(&k, &v);
            Ok(Value::Void)
        }
        "unsetenv" => {
            need_args(name, &args, 1)?;
            let k = as_str(&val(&args, 0)?)?;
            std::env::remove_var(&k);
            Ok(Value::Void)
        }
        "chdir" => {
            need_args(name, &args, 1)?;
            let path = as_str(&val(&args, 0)?)?;
            std::env::set_current_dir(&path).map_err(|_| Signal::exn("FILE_ERROR"))?;
            Ok(Value::Void)
        }
        "fileType" => {
            need_args(name, &args, 1)?;
            let path = if args.len() >= 2 {
                as_str(&val(&args, 1)?)?
            } else {
                as_str(&val(&args, 0)?)?
            };
            Ok(Value::Enum("fileType".to_string(), file_type_ord(&path)))
        }
        "fileSize" => {
            need_args(name, &args, 1)?;
            let path = as_str(&val(&args, 0)?)?;
            match std::fs::metadata(&path) {
                Ok(md) => Ok(Value::Int(md.len() as i64)),
                Err(_) => Err(Signal::exn("FILE_ERROR")),
            }
        }
        "dir" => {
            need_args(name, &args, 1)?;
            let v = val(&args, 0)?;
            match v {
                Value::Enum(t, _) if t == "PROGRAM" => Ok(Value::Str(program_dir())),
                Value::Str(p) => {
                    let path = std::path::Path::new(&p);
                    let parent = path.parent().map(|x| x.to_string_lossy().replace('\\', "/")).unwrap_or_default();
                    Ok(Value::Str(parent))
                }
                _ => Ok(Value::Str(program_dir())),
            }
        }
        "name" => {
            let p = program_path();
            let stem = std::path::Path::new(&p)
                .file_stem()
                .map(|x| x.to_string_lossy().to_string())
                .unwrap_or_default();
            Ok(Value::Str(stem))
        }
        "path" => Ok(Value::Str(program_path())),
        "file" => {
            let p = program_path();
            let f = std::path::Path::new(&p)
                .file_name()
                .map(|x| x.to_string_lossy().to_string())
                .unwrap_or_default();
            Ok(Value::Str(f))
        }
        "sourceLine" => Ok(Value::Int(0)),
        "argv" => Ok(make_array_str(vm.args.clone(), "string")),
        "getenv" => {
            need_args(name, &args, 1)?;
            let n = as_str(&val(&args, 0)?)?;
            Ok(Value::Str(std::env::var(&n).unwrap_or_default()))
        }
        // CMD_CONFIG_VALUE action (cc_conf.s7i configValue): compile-time
        // configuration of the reference Linux/gcc build, mirroring
        // cmd_rtl.c's table over config.h/vers_linux.h values.
        "configValue" => {
            need_args(name, &args, 1)?;
            let n = as_str(&val(&args, 0)?)?;
            let v: &str = match n.as_str() {
                "INTTYPE_SIZE" | "POINTER_SIZE" | "LONG_SIZE"
                | "FLOATTYPE_SIZE" | "POINT_LIST_INT_SIZE" => {
                    if n == "POINT_LIST_INT_SIZE" { "16" } else { "64" }
                }
                "INT_SIZE" => "32",
                "FLOATTYPE_MANTISSA_BITS" => "52",
                "FLOATTYPE_EXPONENT_OFFSET" => "1023",
                "INT_RANGE_IN_FLOATTYPE_MAX" => "9007199254740992",
                "MINIMUM_TRUNC_ARGUMENT" => "-9223372036854775808",
                "MAXIMUM_TRUNC_ARGUMENT" => "9223372036854774784",
                "DEFAULT_STACK_SIZE" => "16777216",
                "VERSION_REVISION_LEVEL" => "12",
                "CC_ERROR_FILEDES" => "2",
                "CC_VERSION_INFO_FILEDES" => "1",
                "INT_DIV_OVERFLOW" | "INT_REM_OVERFLOW" => "5",
                "RAND_MULTIPLIER" => "6364136223846793005",
                "RAND_INCREMENT" => "1442695040888963407",
                "PIXEL_ALPHA_MASK" | "PIXEL_RED_MASK" | "PIXEL_GREEN_MASK"
                | "PIXEL_BLUE_MASK" => "0",
                "WITH_RTL_ARRAY_CAPACITY" | "WITH_ARRAY_CAPACITY"
                | "USE_WMAIN" | "USE_WINMAIN" | "USE_START_MAIN"
                | "USE_DO_EXIT" | "HAS_VECTORED_EXCEPTION_HANDLER" => "FALSE",
                // Boolean capability keys (boolean(configValue(...)) in
                // cc_conf.s7i getBuiltInConfig).
                "ALLOW_BSTRITYPE_SLICES" | "ALLOW_RTL_ARRAY_SLICES"
                | "ALLOW_STRITYPE_SLICES" | "CALL_C_COMPILER_FROM_SHELL"
                | "CASTING_GETS_A_UNION_ELEMENT" | "CC_SOURCE_UTF8"
                | "CHECK_FLOAT_DIV_BY_ZERO" | "CHECK_INT_DIV_BY_ZERO"
                | "CHECK_INT_DIV_ZERO_BY_ZERO" | "CHECK_INT_REM_BY_ZERO"
                | "CHECK_INT_REM_ZERO_BY_ZERO" | "EXP_FUNCTION_OKAY"
                | "FLOATTYPE_DOUBLE" | "FLOAT_COMPARISON_OKAY"
                | "FLOAT_ZERO_DIV_ERROR" | "FMOD_FUNCTION_OKAY"
                | "FREXP_FUNCTION_OKAY" | "HAS_CBRT" | "HAS_EXP10"
                | "HAS_EXP2" | "HAS_EXPM1" | "HAS_PRCTL" | "HAS_SIGSETJMP"
                | "LDEXP_FUNCTION_OKAY" | "LIMITED_CSTRI_LITERAL_LEN"
                | "LINKER_OPT_LTO_MANDATORY" | "LITTLE_ENDIAN_INTTYPE"
                | "LOG10_FUNCTION_OKAY" | "LOG1P_FUNCTION_OKAY"
                | "LOG2_FUNCTION_OKAY" | "LOG_FUNCTION_OKAY"
                | "POINT_LIST_ABSOLUTE" | "POW_FUNCTION_OKAY"
                | "RSHIFT_DOES_SIGN_EXTEND" | "SQRT_FUNCTION_OKAY"
                | "STMT_BLOCK_IN_PARENTHESES_OK"
                | "SWITCH_WORKS_FOR_INT64TYPE" | "TWOS_COMPLEMENT_INTTYPE"
                | "UNIONS_CAN_CONVERT_TO_GENERIC" | "WITH_STRI_CAPACITY" => {
                    "TRUE"
                }
                // String-valued keys (paths, compiler names, flags).
                _ => "",
            };
            Ok(Value::Str(v.to_string()))
        }
        // osfiles.s7i convDosPath: normalize DOS/Windows paths.
        "convDosPath" => {
            need_args(name, &args, 1)?;
            let p = as_str(&val(&args, 0)?)?.replace('\\', "/");
            let b = p.as_bytes();
            let mut s = if b.len() >= 2 && b[1] == b':' && b[0].is_ascii_alphabetic() {
                let rest = p[2..].trim_start_matches('/');
                format!("/{}/{}", (b[0] as char).to_ascii_lowercase(), rest)
            } else {
                p.clone()
            };
            while s.contains("//") {
                s = s.replace("//", "/");
            }
            if s.len() > 1 && s.ends_with('/') {
                s.pop();
            }
            Ok(Value::Str(s))
        }
        "exit" => {
            need_args(name, &args, 0)?;
            let code = if args.is_empty() {
                0
            } else {
                match val(&args, 0)? {
                    Value::Int(n) => n as i32,
                    Value::Enum(_, _) => 0,
                    _ => 0,
                }
            };
            Err(Signal::Exit(code))
        }
        // --------------------------------------------------------- network
        "openInetSocket" => {
            need_args(name, &args, 1)?;
            let (host, port) = if args.len() >= 2 {
                let h = match val(&args, 0)? {
                    Value::Int(_) => "localhost".to_string(),
                    v => as_str(&v)?,
                };
                (h, as_int(&val(&args, 1)?)?)
            } else {
                ("127.0.0.1".to_string(), as_int(&val(&args, 0)?)?)
            };
            Ok(io::open_inet_socket(&host, port))
        }
        "set_gtk_logging" | "gtk_start" | "gtk_stop" | "gtk_exec" | "gtk_quit" => Ok(Value::Void),
        "color" | "pixelColor" | "lightColor" | "darkColor" => Ok(Value::Int(0)),
        "succeeds" => Ok(Value::Bool(true)),
        "getBinary" => {
            need_args(name, &args, 2)?;
            let sv = val(&args, 0)?;
            let low = match val(&args, 1)? {
                Value::Int(n) => n,
                _ => return Err(type_error()),
            };
            let items = match sv {
                Value::Set(s) => s.borrow().items.clone(),
                _ => return Err(type_error()),
            };
            let mut bits: u64 = 0;
            for i in 0..64i64 {
                let key = low + i;
                if items.contains(&SKey(Value::Int(key))) {
                    bits |= 1u64 << i;
                }
            }
            Ok(Value::Bin64(bits))
        }
        "toInterface" => {
            need_args(name, &args, 1)?;
            Ok(val(&args, 0)?)
        }
        "EXCEPTION" => {
            need_args(name, &args, 1)?;
            let v = val(&args, 0)?;
            match v {
                Value::Int(n) => Ok(Value::Enum("EXCEPTION".to_string(), n)),
                Value::Enum(t, o) if t == "EXCEPTION" => Ok(Value::Enum(t, o)),
                Value::Str(st) => {
                    let up = st.trim().to_uppercase();
                    let nm = if up.ends_with("_ERROR") || up == "ILLEGAL_ACTION" { up } else { format!("{}_ERROR", up) };
                    let o = crate::ops::exception_ord(&nm).unwrap_or(0);
                    Ok(Value::Enum("EXCEPTION".to_string(), o))
                }
                _ => Err(type_error()),
            }
        }
        "httpResponseData" => Ok(make_struct("httpResponseData", vec![
            ("backendSys", cell_new(v_string("."))),
            ("htdocs", cell_new(v_string("__missing_htdocs__"))),
            ("cgiDir", cell_new(v_string("__missing_cgidir__"))),
            ("cgiName", cell_new(v_string(""))),
        ])),
        "openEditLine" | "openEcho" | "openLine" | "openUpper" | "openLower" | "openMore" => {
            if let Some(a) = args.first() {
                match a.read() {
                    Value::File(_) => return Ok(io::std_in()),
                    _ => return Ok(io::std_in()),
                }
            }
            Ok(io::std_in())
        }
        "encodeHtmlEntities" | "encodeHtmlContent" | "encodeHtml" => {
            need_args(name, &args, 1)?;
            let s = as_str(&val(&args, 0)?)?;
            let mut out = String::new();
            for c in s.chars() {
                match c {
                    '&' => out.push_str("&amp;"),
                    '<' => out.push_str("&lt;"),
                    '>' => out.push_str("&gt;"),
                    '"' => out.push_str("&quot;"),
                    '\'' => out.push_str("&#39;"),
                    _ => out.push(c),
                }
            }
            Ok(Value::Str(out))
        }
        "decodeHtmlEntities" | "decodeHtmlContent" => {
            need_args(name, &args, 1)?;
            let s = as_str(&val(&args, 0)?)?;
            let chars: Vec<char> = s.chars().collect();
            let mut out = String::new();
            let mut i = 0usize;
            while i < chars.len() {
                if chars[i] == '&' {
                    if let Some(semi) = (i + 1..chars.len().min(i + 16)).find(|&j| chars[j] == ';') {
                        let ent: String = chars[i + 1..semi].iter().collect();
                        let decoded: Option<char> = match ent.as_str() {
                            "amp" => Some('&'), "lt" => Some('<'), "gt" => Some('>'),
                            "quot" => Some('"'), "apos" => Some('\''),
                            _ if ent.starts_with("#x") || ent.starts_with("#X") => u32::from_str_radix(&ent[2..], 16).ok().and_then(char::from_u32),
                            _ if ent.starts_with('#') => ent[1..].parse::<u32>().ok().and_then(char::from_u32),
                            _ => None,
                        };
                        if let Some(c) = decoded {
                            out.push(c);
                            i = semi + 1;
                            continue;
                        }
                    }
                }
                out.push(chars[i]);
                i += 1;
            }
            Ok(Value::Str(out))
        }
        "gtk" | "gtk_interpret" => Ok(Value::Str("0".to_string())),
        "makeDir" => {
            need_args(name, &args, 1)?;
            let path = as_str(&val(&args, 0)?)?;
            std::fs::create_dir(&path).map_err(|_| Signal::exn("FILE_ERROR"))?;
            Ok(Value::Void)
        }
        "openInetListener" => {
            need_args(name, &args, 1)?;
            let port = as_int(&val(&args, 0)?)?;
            io::open_inet_listener(port)
        }
        "listen" => {
            need_args(name, &args, 0)?;
            Ok(Value::Void)
        }
        "accept" => {
            need_args(name, &args, 1)?;
            let f = get_file(&val(&args, 0)?)?;
            io::accept_conn(&f)
        }
        "getHttp" => {
            need_args(name, &args, 1)?;
            let loc = as_str(&val(&args, 0)?)?;
            io::get_http(&loc).map(Value::Str)
        }
        "getHttps" => {
            need_args(name, &args, 1)?;
            let loc = as_str(&val(&args, 0)?)?;
            io::get_https(&loc).map(Value::Str)
        }
        // ---------------------------------------------------------- crypto
        "sha256" => {
            need_args(name, &args, 1)?;
            Ok(Value::Str(crypto::sha256_raw(&as_str(&val(&args, 0)?)?)?))
        }
        "sha1" => {
            need_args(name, &args, 1)?;
            Ok(Value::Str(crypto::sha1_raw(&as_str(&val(&args, 0)?)?)?))
        }
        "sha224" => {
            need_args(name, &args, 1)?;
            Ok(Value::Str(crypto::sha224_raw(&as_str(&val(&args, 0)?)?)?))
        }
        "sha384" => {
            need_args(name, &args, 1)?;
            Ok(Value::Str(crypto::sha384_raw(&as_str(&val(&args, 0)?)?)?))
        }
        "sha512" => {
            need_args(name, &args, 1)?;
            Ok(Value::Str(crypto::sha512_raw(&as_str(&val(&args, 0)?)?)?))
        }
        "md5" => {
            need_args(name, &args, 1)?;
            Ok(Value::Str(crypto::md5_raw(&as_str(&val(&args, 0)?)?)?))
        }
        "msgDigest" => {
            need_args(name, &args, 2)?;
            let alg = val(&args, 0)?;
            let msg = as_str(&val(&args, 1)?)?;
            let ord = match alg {
                Value::Enum(_, o) => o,
                _ => 0,
            };
            let out = match ord {
                1 => crypto::md5_raw(&msg)?,
                2 => crypto::md5_raw(&msg)?,
                4 => crypto::sha1_raw(&msg)?,
                5 => crypto::sha224_raw(&msg)?,
                6 => crypto::sha256_raw(&msg)?,
                7 => crypto::sha384_raw(&msg)?,
                8 => crypto::sha512_raw(&msg)?,
                _ => String::new(),
            };
            Ok(Value::Str(out))
        }
        "setDesKey" => {
            need_args(name, &args, 1)?;
            let key = as_str(&val(&args, 0)?)?;
            let bytes = crypto::string_to_bytes(&key)?;
            let sk = crypto::des_key_schedule(&bytes)?;
            Ok(crypto::key_schedule_to_value(&sk))
        }
        "reverseKeyScheduleOrder" => {
            need_args(name, &args, 1)?;
            let v = val(&args, 0)?;
            let sk = crypto::value_to_key_schedule(&v)?;
            let rev = crypto::reverse_subkeys(&sk);
            Ok(crypto::key_schedule_to_value(&rev))
        }
        "processDesBlock" => {
            need_args(name, &args, 2)?;
            let sk = crypto::value_to_key_schedule(&val(&args, 0)?)?;
            let block = as_str(&val(&args, 1)?)?;
            let bytes = crypto::string_to_bytes(&block)?;
            let out = crypto::des_process_block(&sk, &bytes)?;
            Ok(Value::Str(crypto::bytes_to_latin1_impl(&out)))
        }
        // ------------------------------------------------------------ time
        "dayOfWeek" | "daysInMonth" | "daysInYear" | "julianDayNumber"
        | "timestamp1601" | "timestamp1970" | "weekDateWeek" | "weekDateYear"
        | "weekOfYear" => Ok(Value::Int(0)),
        "isLeapYear" => Ok(Value::Bool(false)),
        "julianDayNumToTime" | "timestamp1601ToTime" | "timestamp1970ToTime" | "await"
        | "truncToDay" | "truncToHour" | "truncToMinute" | "truncToMonth" | "truncToYear" => {
            if let Some(a) = args.first() { Ok(a.read()) } else { Ok(default_time_value()) }
        }
        "str_d_m_yy" | "str_d_m_yyyy" | "str_dd_mm_yy" | "str_dd_mm_yyyy" | "str_hh_mm"
        | "str_hh_mm_ss" | "str_mm_dd_yy" | "str_mm_dd_yyyy" | "str_yy_mm_dd"
        | "str_yyyy_mm_dd" => Ok(Value::Str(String::new())),
        "float2MbfBits" => {
            need_args(name, &args, 2)?;
            let xv = val(&args, 0)?;
            let x = match xv { Value::Float(f) => f, _ => return Err(type_error()) };
            let flag = val(&args, 1)?;
            let single = match &flag {
                Value::Str(s) => s != "DOUBLE",
                Value::Enum(_, o) => *o == 0,
                _ => true,
            };
            if x.is_nan() || x.is_infinite() {
                return Err(range_error());
            }
            if x == 0.0 {
                return Ok(if single { Value::Bin32(0) } else { Value::Bin64(0) });
            }
            let (frac, mut exp) = float_decompose(x);
            if single {
                let mantissa_bits = 23i64;
                let fraction_bits = (frac as f32).to_bits() as u64;
                if f32::from_bits(fraction_bits as u32).abs() == 1.0 {
                    exp += 1;
                }
                let mbf_exp = exp - 1 + 129;
                if mbf_exp > 255 {
                    return Err(range_error());
                }
                if mbf_exp <= 0 {
                    return Ok(Value::Bin32(0));
                }
                let sign_mask = 1u64 << (8 + mantissa_bits);
                let mantissa_mask = (1u64 << mantissa_bits) - 1;
                let bits = ((mbf_exp as u32) << (mantissa_bits + 1))
                    | (((fraction_bits & sign_mask) >> 8) as u32)
                    | ((fraction_bits & mantissa_mask) as u32);
                Ok(Value::Bin32(bits as i64))
            } else {
                let mantissa_bits = 55i64;
                let fraction_bits = frac.to_bits();
                if frac.abs() == 1.0 {
                    exp += 1;
                }
                let mbf_exp = exp - 1 + 129;
                if mbf_exp > 255 {
                    return Err(range_error());
                }
                if mbf_exp <= 0 {
                    return Ok(Value::Bin64(0));
                }
                let sign_mask = 1u64 << (8 + mantissa_bits);
                // IEEE double mantissa (52 bits) shifted into MBF 55-bit field.
                let ieee_mantissa_mask = (1u64 << 52) - 1;
                let bits = ((mbf_exp as u64) << (mantissa_bits + 1))
                    | ((fraction_bits & sign_mask) >> 8)
                    | ((fraction_bits & ieee_mantissa_mask) << (mantissa_bits - 52));
                let _ = mantissa_bits;
                Ok(Value::Bin64(bits))
            }
        }
        "mbfBits2Float" => {
            need_args(name, &args, 1)?;
            let bv = val(&args, 0)?;
            let (bits, mantissa_bits): (u64, i64) = match bv {
                Value::Bin32(b) => ((b as u32) as u64, 55 - 32),
                Value::Bin64(b) => (b, 55),
                _ => return Err(type_error()),
            };
            let exponent = (bits >> (mantissa_bits + 1)) as i64;
            if exponent == 0 {
                return Ok(Value::Float(0.0));
            }
            let mantissa_mask = (1u64 << mantissa_bits) - 1;
            let mantissa_sign = 1u64 << mantissa_bits;
            let mut a = ((mantissa_sign | (bits & mantissa_mask)) as f64)
                * 2f64.powi((exponent - 129 - mantissa_bits) as i32);
            if bits & mantissa_sign != 0 {
                a = -a;
            }
            Ok(Value::Float(a))
        }
        "decompose" => {
            need_args(name, &args, 1)?;
            let xv = val(&args, 0)?;
            let x = match xv { Value::Float(f) => f, _ => return Err(type_error()) };
            let (frac, exp) = float_decompose(x);
            if args.len() == 1 {
                return Ok(make_float_elements(x));
            }
            if args.len() >= 3 {
                let fc = cell_arg(&args, 1)?;
                let ec = cell_arg(&args, 2)?;
                *fc.borrow_mut() = Value::Float(frac);
                *ec.borrow_mut() = Value::Int(exp);
                return Ok(Value::Void);
            }
            Err(wrong_args("decompose"))
        }
        "date" => {
            need_args(name, &args, 3)?;
            let y = as_int(&val(&args, 0)?)?;
            let m = as_int(&val(&args, 1)?)?;
            let d = as_int(&val(&args, 2)?)?;
            let t = default_time_value();
            if let Value::Struct(st) = &t {
                for (fname, fval) in [("year", y), ("month", m), ("day", d), ("hour", 0), ("minute", 0), ("second", 0), ("micro_second", 0)] {
                    if let Some(f) = st.borrow().fields.iter().find(|(n, _)| n == fname) {
                        *f.1.borrow_mut() = Value::Int(fval);
                    }
                }
            }
            Ok(t)
        }
        "setLocalTZ" => Ok(Value::Void),
        "toLocalTZ" => {
            need_args(name, &args, 1)?;
            Ok(val(&args, 0)?)
        }
        "strDate" | "strTime" | "strDateTime" => {
            need_args(name, &args, 1)?;
            let tv = val(&args, 0)?;
            let geti = |nm: &str| -> i64 {
                if let Value::Struct(st) = &tv {
                    for (n, c) in st.borrow().fields.iter() {
                        if n == nm {
                            if let Value::Int(v) = &*c.borrow() { return *v; }
                        }
                    }
                }
                0
            };
            let date = format!("{:04}-{:02}-{:02}", geti("year"), geti("month"), geti("day"));
            let tm = format!("{:02}:{:02}:{:02}", geti("hour"), geti("minute"), geti("second"));
            let out = match name {
                "strDate" => date,
                "strTime" => tm,
                _ => format!("{} {}", date, tm),
            };
            Ok(Value::Str(out))
        }
        "inputReady" => {
            if let Some(a) = args.first() {
                if let Value::File(f) = a.read() {
                    if f.borrow().is_closed() {
                        return Err(Signal::exn("FILE_ERROR"));
                    }
                }
            }
            Ok(Value::Bool(true))
        }
        "truncToSecond" => {
            need_args(name, &args, 1)?;
            let a = val(&args, 0)?;
            if let Value::Struct(_) = &a {
                let t = deep_clone(&a);
                if let Value::Struct(ds) = &t {
                    if let Some(f) = ds.borrow_mut().fields.iter_mut().find(|(n, _)| n == "micro_second") {
                        f.1 = Rc::new(RefCell::new(Value::Int(0)));
                    }
                }
                return Ok(t);
            }
            Ok(a)
        }
        "time" => {
            if args.is_empty() {
                return Ok(make_time_now());
            }
            if args.len() >= 3 {
                let y = as_int(&val(&args, 0)?)?;
                let m = as_int(&val(&args, 1)?)?;
                let d = as_int(&val(&args, 2)?)?;
                let h = if args.len() >= 4 { as_int(&val(&args, 3)?)? } else { 0 };
                let mi = if args.len() >= 5 { as_int(&val(&args, 4)?)? } else { 0 };
                let se = if args.len() >= 6 { as_int(&val(&args, 5)?)? } else { 0 };
                let t = default_time_value();
                if let Value::Struct(st) = &t {
                    for (fname, fval) in [("year", y), ("month", m), ("day", d), ("hour", h), ("minute", mi), ("second", se)] {
                        if let Some(f) = st.borrow().fields.iter().find(|(n, _)| n == fname) {
                            *f.1.borrow_mut() = Value::Int(fval);
                        }
                    }
                }
                return Ok(t);
            }
            let a = val(&args, 0)?;
            match a {
                Value::Enum(t, _) if t == "NOW" => Ok(make_time_now()),
                Value::Struct(_) => Ok(deep_clone(&a)),
                Value::Str(s) => {
                    // time("YYYY-MM-DD") - return a simple parsed time struct
                    let mut t = default_time_value();
                    if let Value::Struct(st) = &mut t {
                        let b = st.borrow();
                        let parts: Vec<&str> = s.split(|c| c == '-' || c == ' ' || c == ':').collect();
                        if parts.len() >= 3 {
                            if let Ok(y) = parts[0].parse::<i64>() {
                                if let Some(f) = b.fields.iter().find(|(n, _)| n == "year") {
                                    *f.1.borrow_mut() = Value::Int(y);
                                }
                            }
                            if let Ok(m) = parts[1].parse::<i64>() {
                                if let Some(f) = b.fields.iter().find(|(n, _)| n == "month") {
                                    *f.1.borrow_mut() = Value::Int(m);
                                }
                            }
                            if let Ok(d) = parts[2].parse::<i64>() {
                                if let Some(f) = b.fields.iter().find(|(n, _)| n == "day") {
                                    *f.1.borrow_mut() = Value::Int(d);
                                }
                            }
                        }
                    }
                    Ok(t)
                }
                _ => Ok(make_time_now()),
            }
        }
        "toUTC" => {
            need_args(name, &args, 1)?;
            let t = val(&args, 0)?;
            Ok(owned(t))
        }
        // -------------------------------------------------- misc/stubs
        "bytes" => builtin_bytes(&args),
        "bytes2Int" => builtin_bytes2int(&args),
        "leb128ToInt" => builtin_leb128_to_int(&args, false),
        "uLeb128ToInt" => builtin_leb128_to_int(&args, true),
        "leb128" => builtin_leb128_encode(&args, false),
        "uLeb128" => builtin_leb128_encode(&args, true),
        "bytes2BigInt" => builtin_bytes2bigint(&args),
        "parseStri" => {
            need_args(name, &args, 1)?;
            let text = as_str(&val(&args, 0)?)?;
            Ok(crate::cow::parse_stri_cow(&text).unwrap_or_else(crate::cow::parse_program_stub))
        }
        "errorCount" => {
            need_args(name, &args, 1)?;
            let prog = val(&args, 0)?;
            Ok(Value::Int(crate::cow::program_error_count(&prog).unwrap_or(1)))
        }
        "execute" => {
            need_args(name, &args, 1)?;
            let prog = val(&args, 0)?;
            crate::cow::execute_program(&prog);
            Ok(Value::Void)
        }
        "getError" => {
            need_args(name, &args, 1)?;
            let prog = val(&args, 0)?;
            let idx = if args.len() >= 2 { as_int(&val(&args, 1)?)? } else { 1 };
            if let Some(err) = crate::cow::program_error(&prog, idx) {
                return Ok(err);
            }
            let fields = vec![
                ("message".to_string(), Rc::new(RefCell::new(Value::Str("no parse error".to_string())))),
                ("lineNumber".to_string(), Rc::new(RefCell::new(Value::Int(1)))),
                ("columnNumber".to_string(), Rc::new(RefCell::new(Value::Int(1)))),
            ];
            Ok(Value::Struct(Rc::new(RefCell::new(StructVal {
                type_name: "parseError".to_string(),
                fields,
            }))))
        }
        "parse" => {
            if args.len() >= 2 {
                op_bin("parse", val(&args, 0)?, val(&args, 1)?)
            } else {
                need_args(name, &args, 1)?;
                let v = val(&args, 0)?;
                match v {
                    Value::Str(s) => Ok(Value::Str(s)),
                    _ => Ok(v),
                }
            }
        }
        _ => match headless_draw_builtin(name, &args) {
            Some(v) => v,
            None => Err(Signal::exn(&format!("UNKNOWN_BUILTIN:{}", name))),
        },
    }
}

/// Headless fallbacks for draw.s7i/window.s7i entry points (the
/// libraries are skipped; in a headless environment drawing calls
/// are no-ops and a dummy window is returned). Only reached from
/// the dispatch default arm, so existing builtin arms win.
fn headless_draw_builtin(name: &str, args: &[Arg]) -> Option<RtResult<Value>> {
    // color(r, g, b) is a func returning a color; color(col) and
    // color(col1, col2) are draw procs.
    if name == "color" {
        return Some(Ok(if args.len() >= 3 {
            Value::Int(0)
        } else {
            Value::Void
        }));
    }
    const DRAW_PROCS: &[&str] = &[
        "screen", "point", "lineTo", "lineToAngle", "hline",
        "vline", "rect", "rectTo", "box", "boxTo", "circle", "fcircle",
        "arc", "chord", "pieslice", "fellipse", "clear", "polyLine",
        "fpolyLine", "paint", "put", "setTransparentColor", "palette",
        "sound", "cursor", "cursorOn", "cursorOff", "setPos", "setLine",
        "wait",
        "setColumn", "moveLeft", "erase", "backSpace", "v_scroll",
        "h_scroll", "clear_box", "flushGraphic", "setWindowName",
        "selectInput", "setFont", "setPosXY", "drawPattern", "label",
        "setCursorVisible", "copyArea", "setContent", "DRAW_PPOINT",
        "DRAW_PLINE", "DRAW_PRECT", "DRAW_CIRCLE", "DRAW_CLEAR",
        "FILL_CIRCLE", "DRAW_ARC", "FILL_ARCCHORD", "FILL_ARCPIESLICE",
        "FILL_ELLIPSE", "SET_TRANSPARENTCOLOR",
    ];
    if DRAW_PROCS.contains(&name) {
        return Some(Ok(Value::Void));
    }
    Some(match name {
        // Dialog elements without a payload element argument.
        "header" | "space" | "vspace" => Ok(make_struct("dialogElement", Vec::new())),
        // Dialog element constructors (dialog.s7i, skipped): keep the
        // first element argument headlessly.
        "dialogColumn" | "dialogRow" | "dialogSequence" | "dialogTable"
        | "submitButton" | "resetButton" | "radioButton" | "passwordField"
        | "textField" | "script" | "webPage" | "webForm" | "display" => match val(args, 0) {
            Ok(v) => Ok(v),
            Err(e) => Err(e),
        },
        "line" => Ok(Value::Int(0)),
        "width" => Ok(Value::Int(800)),
        "height" => Ok(Value::Int(600)),
        "column" => Ok(Value::Int(0)),
        "pixel" | "colorPixel" | "pixelToColor" | "getPixelColor" | "gray"
        | "colorScale" | "capHeight" => Ok(Value::Int(0)),
        "isOkay" | "inputReady" => Ok(Value::Bool(true)),
        "buttonPressed" => Ok(Value::Bool(false)),
        "pointerXPos" | "pointerYPos" => Ok(Value::Int(0)),
        "hasImageExtension" => Ok(Value::Bool(false)),
        "keyDescription" => Ok(Value::Str(String::new())),
        "newPixmap" | "getPixmap" | "openSubWindow" | "capturePixmap"
        | "createPixmap" | "image" | "cardBackside" | "cardPixmap"
        | "readBmp" | "window" => {
            Ok(make_struct("PRIMITIVE_WINDOW", Vec::new()))
        }
        "getPixel" | "hashCode" | "compare" => Ok(Value::Int(0)),
        "getPixelData" => Ok(Value::Str(String::new())),
        "getPixelArray" | "genPointList" => Ok(new_array_val(1, Vec::new(), "point")),
        "runServer" => Ok(Value::Void),
        "openWindow" | "openPixmapFontFile" | "openTee" | "textArea" => {
            Ok(crate::io::std_out())
        }
        _ => return None,
    })
}

// ----------------------------------------------------------- helper builtins

// ----------------------------------------------------------- scanner functions
// Ports of lib/scanfile.s7i and lib/scanstri.s7i over a file or a string.

enum ScanSrc<'a> {
    File(&'a Rc<RefCell<io::FileVal>>),
    Stri(Vec<char>, usize),
}

impl<'a> ScanSrc<'a> {
    fn cur(&mut self) -> char {
        match self {
            ScanSrc::File(f) => f.borrow_mut().cur_char(),
            ScanSrc::Stri(chars, pos) => chars.get(*pos).copied().unwrap_or(io::EOF_CHAR),
        }
    }
    fn adv(&mut self) -> char {
        match self {
            ScanSrc::File(f) => f.borrow_mut().advance_char(),
            ScanSrc::Stri(chars, pos) => {
                *pos += 1;
                chars.get(*pos).copied().unwrap_or(io::EOF_CHAR)
            }
        }
    }
    fn set_cur(&mut self, c: char) {
        if let ScanSrc::File(f) = self {
            f.borrow_mut().set_buf_char(c);
        }
    }
    fn remainder(&self) -> String {
        match self {
            ScanSrc::Stri(chars, pos) => chars[*pos.min(&chars.len())..].iter().collect(),
            ScanSrc::File(_) => String::new(),
        }
    }
}

fn is_digit(c: char) -> bool {
    c.is_ascii_digit()
}
fn is_hexdigit(c: char) -> bool {
    c.is_ascii_hexdigit()
}
fn is_letter(c: char) -> bool {
    c.is_ascii_alphabetic()
}
fn is_alnum(c: char) -> bool {
    c.is_ascii_alphanumeric()
}
fn is_ws(c: char) -> bool {
    matches!(c, ' ' | '\t' | '\n' | '\r')
}
fn in_set(v: &Value, c: char) -> bool {
    match v {
        Value::Set(s) => s.borrow().items.contains(&SKey(Value::Char(c))),
        _ => false,
    }
}

fn scan_get_digits(src: &mut ScanSrc, pred: fn(char) -> bool) -> String {
    let mut symbol = String::new();
    let first = src.cur();
    if pred(first) {
        symbol.push(first);
        let mut c = src.adv();
        while pred(c) {
            symbol.push(c);
            c = src.adv();
        }
        src.set_cur(c);
    }
    symbol
}

fn scan_get_number(src: &mut ScanSrc) -> String {
    let mut symbol = String::new();
    symbol.push(src.cur());
    let mut c = src.adv();
    while is_digit(c) {
        symbol.push(c);
        c = src.adv();
    }
    if c == '.' {
        symbol.push(c);
        c = src.adv();
        while is_digit(c) {
            symbol.push(c);
            c = src.adv();
        }
        if c == 'E' || c == 'e' {
            symbol.push(c);
            c = src.adv();
            if c == '+' || c == '-' {
                symbol.push(c);
                c = src.adv();
            }
            while is_digit(c) {
                symbol.push(c);
                c = src.adv();
            }
        }
    } else if c == '#' {
        symbol.push(c);
        c = src.adv();
        while is_alnum(c) {
            symbol.push(c);
            c = src.adv();
        }
    } else if c == 'E' || c == 'e' {
        symbol.push(c);
        c = src.adv();
        if c == '+' || c == '-' {
            symbol.push(c);
            c = src.adv();
        }
        while is_digit(c) {
            symbol.push(c);
            c = src.adv();
        }
    } else if c == '_' {
        symbol.push(c);
        c = src.adv();
    }
    src.set_cur(c);
    symbol
}

fn scan_skip_xml_comment(src: &mut ScanSrc) {
    let mut c = src.adv();
    let mut done = false;
    while !done {
        while c != '-' && c != io::EOF_CHAR {
            c = src.adv();
        }
        if c == '-' {
            c = src.adv();
            if c == '-' {
                loop {
                    c = src.adv();
                    if c != '-' {
                        break;
                    }
                }
                if c == '>' {
                    c = src.adv();
                    done = true;
                }
            }
        }
        if c == io::EOF_CHAR {
            done = true;
        }
    }
    src.set_cur(c);
}

fn scan_get_xml_cdata(src: &mut ScanSrc) -> String {
    let mut cdata = String::new();
    let mut c = src.cur();
    loop {
        loop {
            while c != ']' && c != io::EOF_CHAR {
                if c == '<' {
                    cdata.push_str("&lt;");
                } else if c == '&' {
                    cdata.push_str("&amp;");
                } else {
                    cdata.push(c);
                }
                c = src.adv();
            }
            if c == ']' {
                c = src.adv();
                if c != ']' {
                    cdata.push(']');
                }
            }
            if c == ']' || c == io::EOF_CHAR {
                break;
            }
        }
        if c == ']' {
            c = src.adv();
            if c != '>' {
                cdata.push_str("]]");
            }
        }
        if c == '>' || c == io::EOF_CHAR {
            break;
        }
    }
    if c == '>' {
        let n = src.adv();
        src.set_cur(n);
    } else {
        src.set_cur(io::EOF_CHAR);
    }
    cdata
}

fn scan_get_xml_tag_head(src: &mut ScanSrc) -> String {
    let mut symbol = String::new();
    let mut finished = false;
    while is_ws(src.cur()) {
        { let n = src.adv(); src.set_cur(n); }
    }
    let bc = src.cur();
    if bc == '<' {
        { let n = src.adv(); src.set_cur(n); }
        if src.cur() == '!' {
            { let n = src.adv(); src.set_cur(n); }
            if src.cur() == '-' {
                { let n = src.adv(); src.set_cur(n); }
                if src.cur() == '-' {
                    scan_skip_xml_comment(src);
                    return scan_get_xml_tag_head(src);
                }
                symbol = "<!-".to_string();
            } else if src.cur() == '[' {
                symbol = "<![".to_string();
                { let n = src.adv(); src.set_cur(n); }
                while is_letter(src.cur()) {
                    symbol.push(src.cur());
                    { let n = src.adv(); src.set_cur(n); }
                }
                if symbol == "<![CDATA" && src.cur() == '[' {
                    { let n = src.adv(); src.set_cur(n); }
                    let mut s = scan_get_xml_cdata(src);
                    if s.is_empty() {
                        s = scan_get_xml_tag_head(src);
                    }
                    return s;
                }
            } else {
                symbol = "<!".to_string();
            }
        } else if src.cur() == '?' {
            symbol = "<?".to_string();
            { let n = src.adv(); src.set_cur(n); }
            finished = true;
        } else if src.cur() == '/' {
            symbol = "</".to_string();
            { let n = src.adv(); src.set_cur(n); }
        } else {
            symbol = "<".to_string();
        }
        if !finished {
            let c = src.cur();
            if is_letter(c) || c == '_' {
                loop {
                    symbol.push(src.cur());
                    { let n = src.adv(); src.set_cur(n); }
                    let n = src.cur();
                    if is_ws(n) || n == '>' || n == '/' || n == io::EOF_CHAR {
                        break;
                    }
                }
            } else {
                let rest: String = symbol.chars().skip(1).collect();
                symbol = format!("&lt;{}", rest);
                while src.cur() != '<' && src.cur() != io::EOF_CHAR {
                    symbol.push(src.cur());
                    { let n = src.adv(); src.set_cur(n); }
                }
            }
        }
    } else if bc != io::EOF_CHAR {
        loop {
            symbol.push(src.cur());
            { let n = src.adv(); src.set_cur(n); }
            let n = src.cur();
            if n == '<' || n == io::EOF_CHAR {
                break;
            }
        }
    }
    symbol
}

fn builtin_scan(name: &str, args: &[Arg]) -> RtResult<Value> {
    need_args(name, args, 1)?;
    let first = val(args, 0)?;
    // Optional char-set argument (getWord/skipWhiteSpace overloads).
    let set_arg: Option<Value> = if args.len() >= 2 {
        match val(args, 1) {
            Ok(v @ Value::Set(_)) => Some(v),
            _ => None,
        }
    } else {
        None
    };
    let mut run = |src: &mut ScanSrc| -> RtResult<Value> {
        match name {
            "getDigits" => Ok(Value::Str(scan_get_digits(src, is_digit))),
            "getHexDigits" => Ok(Value::Str(scan_get_digits(src, is_hexdigit))),
            "getLetters" => Ok(Value::Str(scan_get_digits(src, is_letter))),
            "getInteger" => {
                let mut symbol = String::new();
                let c0 = src.cur();
                if is_digit(c0) || c0 == '-' || c0 == '+' {
                    symbol.push(c0);
                    let mut c = src.adv();
                    while is_digit(c) {
                        symbol.push(c);
                        c = src.adv();
                    }
                    src.set_cur(c);
                }
                Ok(Value::Str(symbol))
            }
            "getNumber" => Ok(Value::Str(scan_get_number(src))),
            "getNonDigits" => {
                let mut symbol = String::new();
                if !is_digit(src.cur()) && src.cur() != io::EOF_CHAR {
                    symbol.push(src.cur());
                    let mut c = src.adv();
                    while !is_digit(c) && c != io::EOF_CHAR {
                        symbol.push(c);
                        c = src.adv();
                    }
                    src.set_cur(c);
                }
                Ok(Value::Str(symbol))
            }
            "getName" => {
                let mut symbol = String::new();
                let c0 = src.cur();
                if is_letter(c0) || c0 == '_' {
                    symbol.push(c0);
                    let mut c = src.adv();
                    while is_letter(c) || is_digit(c) || c == '_' {
                        symbol.push(c);
                        c = src.adv();
                    }
                    src.set_cur(c);
                }
                Ok(Value::Str(symbol))
            }
            "getQuotedText" => {
                let quote = src.cur();
                let mut symbol = String::new();
                let mut c = src.adv();
                while c != quote && c != io::EOF_CHAR {
                    symbol.push(c);
                    c = src.adv();
                }
                { let n = src.adv(); src.set_cur(n); }
                Ok(Value::Str(symbol))
            }
            "getSimpleStringLiteral" => {
                let delim = src.cur();
                let mut symbol = String::new();
                symbol.push(delim);
                let mut c: char;
                loop {
                    c = src.adv();
                    while c != delim && c != io::EOF_CHAR {
                        symbol.push(c);
                        c = src.adv();
                    }
                    if c == delim {
                        c = src.adv();
                        if c == delim {
                            symbol.push(c);
                        }
                    }
                    if c != delim {
                        break;
                    }
                }
                symbol.push(delim);
                src.set_cur(c);
                Ok(Value::Str(symbol))
            }
            "getWhiteSpace" => {
                let mut symbol = String::new();
                while is_ws(src.cur()) {
                    symbol.push(src.cur());
                    { let n = src.adv(); src.set_cur(n); }
                }
                Ok(Value::Str(symbol))
            }
            "getWord" => {
                let mut word = String::new();
                let mut c = src.cur();
                if let Some(setv) = &set_arg {
                    while !in_set(setv, c) && c != io::EOF_CHAR {
                        c = src.adv();
                    }
                    if c != io::EOF_CHAR {
                        loop {
                            word.push(c);
                            c = src.adv();
                            if !in_set(setv, c) || c == io::EOF_CHAR {
                                break;
                            }
                        }
                    }
                } else {
                    while is_ws(c) {
                        c = src.adv();
                    }
                    if c != io::EOF_CHAR {
                        loop {
                            word.push(c);
                            c = src.adv();
                            if is_ws(c) || c == io::EOF_CHAR {
                                break;
                            }
                        }
                    }
                }
                src.set_cur(c);
                Ok(Value::Str(word))
            }
            "getLine" => {
                let mut symbol = String::new();
                let mut c = src.cur();
                while c != '\n' && c != io::EOF_CHAR {
                    if c == '\r' {
                        c = src.adv();
                        if c != '\n' {
                            symbol.push('\r');
                        }
                    } else {
                        symbol.push(c);
                        c = src.adv();
                    }
                }
                src.set_cur(c);
                Ok(Value::Str(symbol))
            }
            "getXmlTagHeadOrContent" => Ok(Value::Str(scan_get_xml_tag_head(src))),
            "getXmlTagOrContent" => {
                let mut symbol = String::new();
                if src.cur() == '<' {
                    loop {
                        symbol.push(src.cur());
                        { let n = src.adv(); src.set_cur(n); }
                        if src.cur() == '>' || src.cur() == io::EOF_CHAR {
                            break;
                        }
                    }
                    if src.cur() == '>' {
                        symbol.push('>');
                        { let n = src.adv(); src.set_cur(n); }
                    }
                } else if src.cur() != io::EOF_CHAR {
                    loop {
                        symbol.push(src.cur());
                        { let n = src.adv(); src.set_cur(n); }
                        if src.cur() == '<' || src.cur() == io::EOF_CHAR {
                            break;
                        }
                    }
                }
                Ok(Value::Str(symbol))
            }
            "skipSpace" => {
                let mut c = src.cur();
                while c == ' ' {
                    c = src.adv();
                }
                src.set_cur(c);
                Ok(Value::Void)
            }
            "skipSpaceOrTab" => {
                while matches!(src.cur(), ' ' | '\t') {
                    { let n = src.adv(); src.set_cur(n); }
                }
                Ok(Value::Void)
            }
            "skipWhiteSpace" => {
                if let Some(setv) = &set_arg {
                    while in_set(setv, src.cur()) {
                        { let n = src.adv(); src.set_cur(n); }
                    }
                } else {
                    while is_ws(src.cur()) {
                        { let n = src.adv(); src.set_cur(n); }
                    }
                }
                Ok(Value::Void)
            }
            "skipLine" => {
                let mut c = src.cur();
                while c != '\n' && c != io::EOF_CHAR {
                    c = src.adv();
                }
                src.set_cur(c);
                Ok(Value::Void)
            }
            _ => Err(Signal::exn(&format!("UNKNOWN_BUILTIN:{}", name))),
        }
    };
    match first {
        Value::File(f) => {
            let mut src = ScanSrc::File(&f);
            run(&mut src)
        }
        Value::Str(s) => {
            let cell = cell_arg(args, 0)?;
            let mut src = ScanSrc::Stri(s.chars().collect(), 0);
            let r = run(&mut src)?;
            set(cell, Value::Str(src.remainder()));
            Ok(r)
        }
        _ => Err(type_error()),
    }
}

fn builtin_get_command_line_word(args: &[Arg]) -> RtResult<Value> {
    need_args("getCommandLineWord", args, 1)?;
    let cell = cell_arg(args, 0)?;
    let s: Vec<char> = match &*cell.borrow() {
        Value::Str(s) => s.chars().collect(),
        _ => return Err(type_error()),
    };
    let len = s.len();
    let mut i = 0usize;
    while i < len && s[i] == ' ' {
        i += 1;
    }
    let mut symbol = String::new();
    while i < len && s[i] != ' ' {
        if s[i] == '"' {
            i += 1;
            while i < len && s[i] != '"' {
                if s[i] == '\\' && i + 1 < len {
                    i += 1;
                }
                symbol.push(s[i]);
                i += 1;
            }
            i += 1;
            if i > len {
                i = len;
            }
        } else {
            while i < len && s[i] != ' ' && s[i] != '"' {
                if s[i] == '\\' && i + 1 < len {
                    i += 1;
                }
                symbol.push(s[i]);
                i += 1;
            }
        }
    }
    // stri := stri[succ(pos) ..] with 1-based pos == i (0-based past-word index-1):
    // new string starts after the terminating space.
    let rest_start = if i < len { i + 1 } else { i };
    let rest: String = if rest_start <= len {
        s[rest_start..].iter().collect()
    } else {
        String::new()
    };
    set(cell, Value::Str(rest));
    Ok(Value::Str(symbol))
}

fn builtin_length(args: &[Arg]) -> RtResult<Value> {
    need_args("length", args, 1)?;
    let v = val(args, 0)?;
    let jkind = json_struct_kind(&v);
    let n = match v {
        Value::Str(s) => s.chars().count() as i64,
        Value::Array(a) => a.borrow().elems.len() as i64,
        Value::Hash(h) => h.borrow().map.len() as i64,
        Value::Set(s) => s.borrow().items.len() as i64,
        Value::File(f) => {
            if f.borrow().is_closed() {
                return Err(Signal::exn("FILE_ERROR"));
            }
            f.borrow_mut().length()?
        }
        Value::Struct(st) => {
            if let Some(kind) = &jkind {
                if kind == "jsonArray" {
                    let vv = Value::Struct(st.clone());
                    if let Value::Array(a) = field_get(&vv, "elements")? {
                        return Ok(Value::Int(a.borrow().elems.len() as i64));
                    }
                    return Err(type_error());
                }
                return Err(json_illegal());
            }
            let ty = st.borrow().type_name.clone();
            if ty.ends_with("OutBitStream") {
                bs_get_str(&st, "byteString").chars().count() as i64 * 8 + bs_get_i64(&st, "bitPos")
            } else {
                return Err(type_error());
            }
        }
        _ => return Err(type_error()),
    };
    Ok(Value::Int(n))
}

fn builtin_bin64(args: &[Arg]) -> RtResult<Value> {
    need_args("bin64", args, 1)?;
    let v = val(args, 0)?;
    if let Value::Str(s) = &v {
        // bin64(byteString, BE|LE): bytes are chars with ordinal <= 255.
        let be = if args.len() >= 2 {
            is_flag(&val(args, 1)?, "endianness", 1)
                || as_str(&val(args, 1)?).map(|x| x == "BE").unwrap_or(false)
        } else {
            true
        };
        if s.is_empty() {
            return Err(range_error());
        }
        let chars: Vec<char> = s.chars().collect();
        let len = chars.len();
        let mut n: u64 = 0;
        for (i, c) in chars.iter().enumerate() {
            let b = *c as u32;
            if b > 255 {
                return Err(range_error());
            }
            // Significance of this byte: leading zero bytes in BE (or
            // trailing zero bytes in LE) beyond 8 bytes are allowed.
            let sig = if be { len - 1 - i } else { i };
            if sig >= 8 {
                if b != 0 {
                    return Err(range_error());
                }
            } else {
                n |= (b as u64) << (sig * 8);
            }
        }
        return Ok(Value::Bin64(n));
    }
    let n: u64 = match v {
        Value::Bin64(x) => x,
        Value::Int(x) => x as u64,
        Value::BigInt(b) => {
            if b.is_negative() || b > BigInt::from(u64::MAX) {
                return Err(range_error());
            }
            b.to_u64().ok_or_else(range_error)?
        }
        Value::Bin32(x) => x as u64,
        Value::Char(c) => {
            if c == io::EOF_CHAR {
                u64::MAX
            } else {
                c as u32 as u64
            }
        }
        Value::Float(f) => f.to_bits(),
        Value::Bool(b) => if b { 1 } else { 0 },
        _ => return Err(type_error()),
    };
    Ok(Value::Bin64(n))
}

fn f16_bits_to_f64(h: u64) -> f64 {
    let sign = (h >> 15) & 1;
    let exp = ((h >> 10) & 0x1f) as i64;
    let mant = h & 0x3ff;
    let bits: u64 = if exp == 31 {
        (sign << 63) | (0x7ffu64 << 52) | (mant << 42)
    } else if exp == 0 {
        if mant == 0 {
            sign << 63
        } else {
            // Subnormal half: normalize.
            let mut m = mant;
            let mut e: i64 = -14;
            while m & 0x400 == 0 {
                m <<= 1;
                e -= 1;
            }
            (sign << 63) | (((e + 1023) as u64) << 52) | ((m & 0x3ff) << 42)
        }
    } else {
        (sign << 63) | (((exp - 15 + 1023) as u64) << 52) | (mant << 42)
    };
    f64::from_bits(bits)
}

fn f64_to_f16_bits(f: f64) -> u64 {
    let bits = f.to_bits();
    let sign = ((bits >> 48) & 0x8000) as u64;
    let exp = ((bits >> 52) & 0x7ff) as i64;
    let mant = bits & ((1u64 << 52) - 1);
    if exp == 0x7ff {
        if mant == 0 {
            return sign | 0x7c00;
        }
        let m = mant >> 42;
        return sign | 0x7c00 | m | if m == 0 { 1 } else { 0 };
    }
    if exp == 0 {
        return sign;
    }
    let e = exp - 1023 + 15;
    if e >= 31 {
        return sign | 0x7c00;
    }
    if e <= 0 {
        if e < -10 {
            return sign;
        }
        let m = mant | (1u64 << 52);
        let shift = (43 - e) as u32; // mantissaShift = 42 + 1 - e
        let one_bits = (1u64 << (shift - 1)) - 1;
        let lowest = (m >> shift) & 1;
        let rounded = m + one_bits + lowest;
        return sign | (rounded >> shift);
    }
    if e >= 31 {
        return sign | 0x7c00;
    }
    // Normalized: round mantissa to nearest 10-bit value, ties to even.
    let one_bits = (1u64 << 41) - 1;
    let lowest = (mant >> 42) & 1;
    let rounded = mant + one_bits + lowest;
    let (mut e2, m2) = if rounded & (1u64 << 52) != 0 {
        (e + 1, 0u64)
    } else {
        (e, rounded)
    };
    if e2 >= 31 {
        return sign | 0x7c00;
    }
    e2 = e2; // silence
    sign | ((e2 as u64) << 10) | (m2 >> 42)
}

fn builtin_bin16(args: &[Arg]) -> RtResult<Value> {
    need_args("bin16", args, 1)?;
    let v = val(args, 0)?;
    if let Value::Str(s) = &v {
        let be = if args.len() >= 2 {
            is_flag(&val(args, 1)?, "endianness", 1)
                || as_str(&val(args, 1)?).map(|x| x == "BE").unwrap_or(false)
        } else {
            true
        };
        let chars: Vec<char> = s.chars().collect();
        if chars.is_empty() {
            return Err(range_error());
        }
        let len = chars.len();
        let mut n: u64 = 0;
        for (i, c) in chars.iter().enumerate() {
            let b = *c as u32;
            if b > 255 {
                return Err(range_error());
            }
            let sig = if be { len - 1 - i } else { i };
            if sig >= 2 {
                if b != 0 {
                    return Err(range_error());
                }
            } else {
                n |= (b as u64) << (sig * 8);
            }
        }
        return Ok(Value::Bin64(n));
    }
    let n: u64 = match v {
        Value::Float(f) => f64_to_f16_bits(f),
        Value::Bin64(x) => x & 0xffff,
        Value::Bin32(x) => (x & 0xffff) as u64,
        Value::Int(x) => (x as u64) & 0xffff,
        Value::BigInt(b) => {
            if b.sign() == num_bigint::Sign::Minus {
                (b.to_u64().unwrap_or(0)) & 0xffff
            } else {
                b.to_u64().ok_or_else(range_error)? & 0xffff
            }
        }
        Value::Char(c) => {
            if c == io::EOF_CHAR {
                0xffff
            } else {
                (c as u32 & 0xffff) as u64
            }
        }
        Value::Bool(b) => if b { 1 } else { 0 },
        _ => return Err(type_error()),
    };
    Ok(Value::Bin64(n))
}

fn builtin_bin32(args: &[Arg]) -> RtResult<Value> {
    need_args("bin32", args, 1)?;
    let v = val(args, 0)?;
    let n: i64 = match v {
        Value::Bin32(x) => x,
        Value::Bin64(x) => x as i64,
        Value::Int(x) => x,
        Value::BigInt(b) => {
            if b.is_negative() || b > BigInt::from(u32::MAX) {
                return Err(range_error());
            }
            (b.to_u32().ok_or_else(range_error)?) as i64
        }
        Value::Char(c) => {
            if c == io::EOF_CHAR {
                -1
            } else {
                c as i64
            }
        }
        Value::Float(f) => (f as f32).to_bits() as i64,
        Value::Bool(b) => if b { 1 } else { 0 },
        _ => return Err(type_error()),
    };
    Ok(Value::Bin32(n))
}

fn builtin_gcd_lcm(name: &str, args: &[Arg]) -> RtResult<Value> {
    need_args(name, args, 2)?;
    let a = val(args, 0)?;
    let b = val(args, 1)?;
    match (&a, &b) {
        (Value::Int(x), Value::Int(y)) => {
            let g = x.gcd(y);
            let r = if name == "gcd" {
                g
            } else if *x == 0 || *y == 0 {
                0
            } else {
                ((*x as i128 / g as i128) * (*y as i128)).abs() as i64
            };
            Ok(Value::Int(r))
        }
        _ => {
            let x = to_bigint(&a).ok_or_else(|| type_error())?;
            let y = to_bigint(&b).ok_or_else(|| type_error())?;
            if name == "gcd" {
                Ok(Value::BigInt(x.gcd(&y)))
            } else if x.is_zero() || y.is_zero() {
                Ok(Value::BigInt(BigInt::from(0)))
            } else {
                Ok(Value::BigInt((&x / x.gcd(&y) * &y).abs()))
            }
        }
    }
}

fn builtin_modpow(args: &[Arg]) -> RtResult<Value> {
    need_args("modPow", args, 3)?;
    let a = val(args, 0)?;
    let e = val(args, 1)?;
    let m = val(args, 2)?;
    if let (Value::Int(b0), Value::Int(e0), Value::Int(m0)) = (&a, &e, &m) {
        if *e0 < 0 || *m0 < 0 {
            return Err(range_error());
        }
        if *m0 == 0 {
            return Err(numeric_error());
        }
        let mut base = ((*b0 as i128) % (*m0 as i128) + *m0 as i128) % (*m0 as i128);
        let mut exp = *e0 as u64;
        let mut result: i128 = 1 % (*m0 as i128);
        let md = *m0 as i128;
        while exp > 0 {
            if exp & 1 == 1 {
                result = (result * base) % md;
            }
            base = (base * base) % md;
            exp >>= 1;
        }
        return Ok(Value::Int(result as i64));
    }
    let base = to_bigint(&a).ok_or_else(|| type_error())?;
    let exp = to_bigint(&e).ok_or_else(|| type_error())?;
    let md = to_bigint(&m).ok_or_else(|| type_error())?;
    if exp.is_negative() || md.is_negative() {
        return Err(range_error());
    }
    if md.is_zero() {
        return Err(numeric_error());
    }
    let mmod = |x: BigInt| -> BigInt {
        let r = x.mod_floor(&md);
        r
    };
    let mut b = mmod(base);
    let mut ex = exp;
    let mut res = BigInt::from(1).mod_floor(&md);
    while ex > BigInt::from(0) {
        if ex.is_odd() {
            res = mmod(res * &b);
        }
        b = mmod(&b * &b);
        ex >>= 1;
    }
    Ok(Value::BigInt(res))
}

fn builtin_minmax_idx(args: &[Arg], min: bool) -> RtResult<Value> {
    let name = if min { "minIdx" } else { "maxIdx" };
    need_args(name, args, 1)?;
    let v = val(args, 0)?;
    match v {
        Value::Array(a) => {
            let b = a.borrow();
            Ok(if min { b.min_idx_value() } else { b.max_idx_value() })
        }
        Value::Str(s) => {
            let n = s.chars().count() as i64;
            if min {
                Ok(Value::Int(1))
            } else {
                Ok(Value::Int(n))
            }
        }
        Value::Set(s) => {
            let b = s.borrow();
            if b.items.is_empty() {
                return Err(range_error());
            }
            if min {
                Ok(b.items.iter().next().unwrap().0.clone())
            } else {
                Ok(b.items.iter().next_back().unwrap().0.clone())
            }
        }
        Value::Struct(_) => {
            match json_struct_kind(&v).as_deref() {
                Some("jsonArray") => {
                    if let Value::Array(a) = field_get(&v, "elements")? {
                        let n = a.borrow().elems.len() as i64;
                        Ok(Value::Int(if min { 1 } else { n }))
                    } else {
                        Err(type_error())
                    }
                }
                Some(_) => Err(json_illegal()),
                None => Err(type_error()),
            }
        }
        _ => Err(type_error()),
    }
}

fn builtin_integer(args: &[Arg]) -> RtResult<Value> {
    need_args("integer", args, 1)?;
    let v = val(args, 0)?;
    if let Some(kind) = json_struct_kind(&v) {
        if kind == "jsonNumber" {
            return Ok(Value::Int(parse_i64_base(&json_field_str(&v, "number")?, 10)?));
        }
        return Err(json_illegal());
    }
    let n = match v {
        Value::Int(n) => n,
        Value::BigInt(b) => b.to_i64().ok_or_else(range_error)?,
        Value::Float(f) => {
            if !f.is_finite() || f >= 9223372036854775808.0 || f < -9223372036854775808.0 {
                return Err(range_error());
            }
            f.trunc() as i64
        }
        Value::Bool(b) => if b { 1 } else { 0 },
        Value::Char(c) => {
            if c == io::EOF_CHAR {
                -1
            } else {
                c as i64
            }
        }
        Value::Str(s) => {
            if args.len() >= 2 {
                let base = as_int(&val(args, 1)?)?;
                if !(2..=36).contains(&base) || s.is_empty() {
                    return Err(range_error());
                }
                parse_i64_base(&s, base)?
            } else {
                parse_i64_base(&s, 10)?
            }
        }
        Value::Bin64(n) => n as i64,
        Value::Bin32(n) => (n as i32) as i64,
        Value::Set(_) => {
            let items = set_items(&v)?;
            let mut acc = BigInt::from(0);
            for it in items {
                let bit = match it {
                    Value::Int(n) => n,
                    _ => return Err(range_error()),
                };
                if bit < 0 || bit >= 63 {
                    return Err(range_error());
                }
                acc += BigInt::from(1) << (bit as usize);
            }
            acc.to_i64().ok_or_else(range_error)?
        }
        Value::Enum(_, o) => o,
        _ => return Err(type_error()),
    };
    Ok(Value::Int(n))
}

fn builtin_bigint(args: &[Arg]) -> RtResult<Value> {
    need_args("bigInteger", args, 1)?;
    let v = val(args, 0)?;
    if let Some(kind) = json_struct_kind(&v) {
        if kind == "jsonNumber" {
            return Ok(Value::BigInt(parse_bigint_base(&json_field_str(&v, "number")?, 10)?));
        }
        return Err(json_illegal());
    }
    let b = match v {
        Value::BigInt(b) => b,
        Value::Int(n) => BigInt::from(n),
        Value::Bool(b) => BigInt::from(if b { 1 } else { 0 }),
        Value::Char(c) => BigInt::from(if c == io::EOF_CHAR { -1 } else { c as i64 }),
        Value::Bin64(n) => BigInt::from(n),
        Value::Bin32(n) => BigInt::from(n),
        Value::Str(s) => {
            if args.len() >= 2 {
                let base = as_int(&val(args, 1)?)?;
                parse_bigint_base(&s, base)?
            } else {
                parse_bigint_base(&s, 10)?
            }
        }
        Value::Float(f) => {
            if !f.is_finite() {
                return Err(range_error());
            }
            BigInt::from(f.trunc() as i64)
        }
        _ => return Err(type_error()),
    };
    Ok(Value::BigInt(b))
}

fn builtin_float(args: &[Arg]) -> RtResult<Value> {
    need_args("float", args, 1)?;
    let v = val(args, 0)?;
    if let Some(kind) = json_struct_kind(&v) {
        if kind == "jsonNumber" {
            return Ok(Value::Float(parse_float_strict_pub(&json_field_str(&v, "number")?)?));
        }
        return Err(json_illegal());
    }
    let f = match v {
        Value::Float(f) => f,
        Value::Int(n) => n as f64,
        Value::BigInt(b) => float_of_big(&b),
        Value::Rational(r) => rat_to_f64(&r).ok_or_else(overflow)?,
        Value::Bin64(n) => f64::from_bits(n),
        Value::Bin32(n) => {
            if n < 0 || n > u32::MAX as i64 {
                return Err(range_error());
            }
            f32::from_bits(n as u32) as f64
        }
        Value::Str(s) => parse_float_strict(&s)?,
        Value::Char(c) => c as u32 as f64,
        _ => return Err(type_error()),
    };
    Ok(Value::Float(f))
}

pub fn parse_rational_public(s: &str) -> RtResult<BigRational> {
    parse_rational_str(s)
}

fn parse_rational_str(s: &str) -> RtResult<BigRational> {
    if let Some((a, b)) = s.split_once('/') {
        let n = parse_bigint_base(a, 10)?;
        let d = parse_bigint_base(b, 10)?;
        if d.is_zero() {
            return Err(numeric_error());
        }
        return Ok(BigRational::new(n, d));
    }
    // decimal representation, optionally periodic (a.b(c))
    let (neg, rest) = if let Some(r) = s.strip_prefix('-') {
        (true, r)
    } else if let Some(r) = s.strip_prefix('+') {
        (false, r)
    } else {
        (false, s)
    };
    let (int_part, frac_part) = match rest.split_once('.') {
        Some((i, f)) => (i, f),
        None => (rest, ""),
    };
    if int_part.is_empty() && frac_part.is_empty() {
        return Err(range_error());
    }
    let mut num = parse_bigint_base(if int_part.is_empty() { "0" } else { int_part }, 10)?;
    let mut den = BigInt::from(1);
    let mut frac = frac_part.to_string();
    let mut period = String::new();
    if let Some(pstart) = frac.find('(') {
        if frac.ends_with(')') {
            period = frac[pstart + 1..frac.len() - 1].to_string();
            frac.truncate(pstart);
        } else {
            return Err(range_error());
        }
    }
    for ch in frac.chars() {
        if !ch.is_ascii_digit() {
            return Err(range_error());
        }
        num = num * 10 + BigInt::from(ch as u32 - '0' as u32);
        den *= 10;
    }
    if !period.is_empty() {
        let plen = period.len();
        let mut pval = BigInt::from(0);
        for ch in period.chars() {
            if !ch.is_ascii_digit() {
                return Err(range_error());
            }
            pval = pval * 10 + BigInt::from(ch as u32 - '0' as u32);
        }
        let pow10 = BigInt::from(10u32).pow(plen as u32);
        // num/den + pval/(den*(pow10-1))
        let extra_den = &den * (&pow10 - 1);
        num = num * (&pow10 - 1) + pval * &den;
        den = extra_den;
    }
    if neg {
        num = -num;
    }
    if den.is_zero() {
        return Err(numeric_error());
    }
    Ok(BigRational::new(num, den))
}

fn builtin_rational(args: &[Arg]) -> RtResult<Value> {
    need_args("rational", args, 1)?;
    let v = val(args, 0)?;
    if args.len() >= 2 {
        let n = to_bigint(&v).ok_or_else(|| type_error())?;
        let d = to_bigint(&val(args, 1)?).ok_or_else(|| type_error())?;
        if d.is_zero() {
            return Err(numeric_error());
        }
        return Ok(Value::Rational(BigRational::new(n, d)));
    }
    let r = match v {
        Value::Int(n) => BigRational::from_integer(BigInt::from(n)),
        Value::BigInt(b) => BigRational::from_integer(b),
        Value::Rational(r) => r,
        Value::Float(f) => {
            if !f.is_finite() {
                return Err(range_error());
            }
            let s = format!("{}", f);
            parse_rational_str(&s)?
        }
        Value::Str(s) => parse_rational_str(&s)?,
        _ => return Err(type_error()),
    };
    Ok(Value::Rational(r))
}

fn builtin_rat(args: &[Arg]) -> RtResult<Value> {
    need_args("rat", args, 1)?;
    let v = val(args, 0)?;
    match v {
        Value::BigInt(b) => Ok(Value::Rational(BigRational::from_integer(b))),
        Value::Int(n) => Ok(Value::Rational(BigRational::from_integer(BigInt::from(n)))),
        Value::Rational(r) => Ok(Value::Rational(r)),
        _ => Err(type_error()),
    }
}

pub fn parse_complex_str(s: &str) -> RtResult<Value> {
    let t = s.trim();
    if !t.ends_with('i') {
        return Err(range_error());
    }
    let body = &t[..t.len() - 1];
    let mut split: Option<usize> = None;
    let chars: Vec<char> = body.chars().collect();
    for i in (1..chars.len()).rev() {
        if (chars[i] == '+' || chars[i] == '-')
            && chars[i - 1] != 'e'
            && chars[i - 1] != 'E'
        {
            split = Some(i);
            break;
        }
    }
    let (re, im) = if let Some(pos) = split {
        let byte_pos: usize = chars[..pos].iter().map(|c| c.len_utf8()).sum();
        let re = parse_float_strict_pub(&body[..byte_pos])?;
        let im = parse_float_strict_pub(&body[byte_pos..])?;
        (re, im)
    } else {
        let im = parse_float_strict_pub(body)?;
        (0.0, im)
    };
    Ok(Value::Complex { re, im })
}

pub fn parse_complex_public(s: &str) -> RtResult<Value> {
    parse_complex_str(s)
}

pub fn builtin_complex(args: &[Arg]) -> RtResult<Value> {
    need_args("complex", args, 1)?;
    let a = val(args, 0)?;
    if args.len() >= 2 {
        let re = as_f64(&a)?;
        let im = as_f64(&val(args, 1)?)?;
        return Ok(Value::Complex { re, im });
    }
    match a {
        Value::Complex { .. } => Ok(a),
        Value::Int(n) => Ok(Value::Complex { re: n as f64, im: 0.0 }),
        Value::BigInt(b) => Ok(Value::Complex { re: float_of_big(&b), im: 0.0 }),
        Value::Rational(r) => Ok(Value::Complex { re: rat_to_f64(&r).ok_or_else(overflow)?, im: 0.0 }),
        Value::Float(f) => Ok(Value::Complex { re: f, im: 0.0 }),
        Value::Str(s) => parse_complex_str(&s),
        _ => Err(type_error()),
    }
}

fn builtin_char(args: &[Arg]) -> RtResult<Value> {
    need_args("char", args, 1)?;
    let v = val(args, 0)?;
    match v {
        Value::Char(c) => Ok(Value::Char(c)),
        Value::Int(n) => int_to_char(n),
        Value::BigInt(b) => int_to_char(b.to_i64().ok_or_else(range_error)?),
        Value::Bin64(n) => int_to_char(n as i64),
        Value::Bin32(n) => int_to_char((n as i32) as i64),
        Value::Str(s) => {
            let mut it = s.chars();
            match (it.next(), it.next()) {
                (Some(c), None) => Ok(Value::Char(c)),
                _ => Err(range_error()),
            }
        }
        Value::Enum(_, ord) => int_to_char(ord),
        _ => Err(type_error()),
    }
}

fn int_to_char(n: i64) -> RtResult<Value> {
    if n == -1 {
        return Ok(Value::Char(io::EOF_CHAR));
    }
    if n < -2_147_483_648 || n > 2_147_483_647 {
        return Err(range_error());
    }
    if n < 0 || n > 0x10FFFF {
        // Seed7 chars are signed 32-bit values. Code points outside the Rust `char`
        // range are carried as integer sentinels; `ord()` is the identity on them.
        return Ok(Value::Int(n));
    }
    match char::from_u32(n as u32) {
        Some(c) => Ok(Value::Char(c)),
        None => Ok(Value::Int(n)),
    }
}

fn builtin_ord(args: &[Arg]) -> RtResult<Value> {
    need_args("ord", args, 1)?;
    let v = val(args, 0)?;
    let n = match v {
        Value::Char(c) => {
            if c == io::EOF_CHAR {
                -1
            } else {
                c as i64
            }
        }
        Value::Int(n) => n,
        Value::BigInt(b) => b.to_i64().ok_or_else(range_error)?,
        Value::Bool(b) => if b { 1 } else { 0 },
        Value::Bin64(n) => n as i64,
        Value::Bin32(n) => (n as i32) as i64,
        Value::Enum(_, o) => o,
        _ => return Err(type_error()),
    };
    Ok(Value::Int(n))
}

fn builtin_succ_pred(args: &[Arg], succ: bool) -> RtResult<Value> {
    need_args(if succ { "succ" } else { "pred" }, args, 1)?;
    let v = val(args, 0)?;
    let step = if succ { 1 } else { -1 };
    match v {
        Value::Int(n) => Ok(Value::Int(
            n.checked_add(step).ok_or_else(overflow)?,
        )),
        Value::BigInt(b) => Ok(Value::BigInt(b + BigInt::from(step))),
        Value::Char(c) => {
            if c == io::EOF_CHAR {
                return Ok(Value::Char(if succ { '\0' } else { io::EOF_CHAR }));
            }
            let n = c as i64 + step;
            if n < 0 || n > 0x10FFFF {
                return Err(range_error());
            }
            Ok(Value::Char(char::from_u32(n as u32).ok_or_else(range_error)?))
        }
        Value::Bool(b) => match (succ, b) {
            (true, false) => Ok(Value::Bool(true)),
            (false, true) => Ok(Value::Bool(false)),
            _ => Err(range_error()),
        },
        Value::Enum(t, o) => {
            let no = o + step;
            if let Some(n) = crate::ops::enum_len(&t) {
                if no < 0 || no >= n { return Err(range_error()); }
            }
            Ok(Value::Enum(t, no))
        }
        Value::Float(f) => Ok(Value::Float(f + step as f64)),
        _ => Err(type_error()),
    }
}

fn builtin_incr_decr(args: &[Arg], incr: bool) -> RtResult<Value> {
    need_args(if incr { "incr" } else { "decr" }, args, 1)?;
    let c = cell_arg(args, 0)?;
    let cur = c.borrow().clone();
    let step = if incr { 1 } else { -1 };
    let newv = match cur {
        Value::Int(n) => Value::Int(n.checked_add(step).ok_or_else(overflow)?),
        Value::BigInt(b) => Value::BigInt(b + BigInt::from(step)),
        Value::Char(ch) => {
            if ch == io::EOF_CHAR {
                if incr {
                    Value::Char('\0')
                } else {
                    return Err(range_error());
                }
            } else {
                let n = ch as i64 + step;
                if n < 0 || n > 0x10FFFF {
                    return Err(range_error());
                }
                Value::Char(char::from_u32(n as u32).ok_or_else(range_error)?)
            }
        }
        Value::Bool(b) => match (incr, b) {
            (true, false) => Value::Bool(true),
            (false, true) => Value::Bool(false),
            (true, true) => return Err(range_error()),
            (false, false) => return Err(range_error()),
        },
        Value::Float(f) => Value::Float(f + step as f64),
        Value::Enum(t, o) => {
            let no = o + step;
            if let Some(n) = crate::ops::enum_len(&t) {
                if no < 0 || no >= n { return Err(range_error()); }
            }
            Value::Enum(t, no)
        }
        _ => return Err(type_error()),
    };
    *c.borrow_mut() = newv;
    Ok(Value::Void)
}

fn builtin_minmax(args: &[Arg], min: bool) -> RtResult<Value> {
    let name = if min { "min" } else { "max" };
    need_args(name, args, 1)?;
    if args.len() == 1 {
        let v = val(args, 0)?;
        match v {
            Value::Set(s) => {
                let b = s.borrow();
                let item = if min {
                    b.items.iter().next().map(|k| k.0.clone())
                } else {
                    b.items.iter().next_back().map(|k| k.0.clone())
                };
                match item {
                    Some(x) => Ok(owned(x)),
                    None => Err(range_error()),
                }
            }
            Value::Array(a) => {
                let b = a.borrow();
                if b.elems.is_empty() {
                    return Err(range_error());
                }
                let mut best = deep_clone(&b.elems[0].borrow());
                for c in b.elems.iter().skip(1) {
                    let x = c.borrow();
                    let cmp = compare_two(&x, &best);
                    if (min && cmp < 0) || (!min && cmp > 0) {
                        best = deep_clone(&x);
                    }
                }
                Ok(best)
            }
            _ => Err(type_error()),
        }
    } else {
        let a = val(args, 0)?;
        let b = val(args, 1)?;
        let (a_lt_b, a_gt_b) = if matches!(&a, Value::Float(_)) || matches!(&b, Value::Float(_)) {
            if let (Some(x), Some(y)) = (to_f64(&a), to_f64(&b)) {
                (x < y, x > y)
            } else {
                (false, false)
            }
        } else {
            let o = cmp_values(&a, &b);
            (o == Some(Ordering::Less), o == Some(Ordering::Greater))
        };
        if min {
            if a_lt_b { Ok(owned(a)) } else { Ok(owned(b)) }
        } else if a_gt_b { Ok(owned(a)) } else { Ok(owned(b)) }
    }
}

fn builtin_bit_length(args: &[Arg]) -> RtResult<Value> {
    need_args("bitLength", args, 1)?;
    let n = match val(args, 0)? {
        Value::Int(n) => bit_length_i64(n),
        Value::BigInt(b) => bit_length_big(&b),
        Value::Bin64(n) => (64 - n.leading_zeros()) as i64,
        Value::Bin32(n) => (32 - n.leading_zeros()).min(32) as i64,
        _ => return Err(type_error()),
    };
    Ok(Value::Int(n))
}

fn builtin_lowest_set_bit(args: &[Arg]) -> RtResult<Value> {
    need_args("lowestSetBit", args, 1)?;
    let n = match val(args, 0)? {
        Value::Int(n) => lowest_set_bit_i64(n),
        Value::BigInt(b) => lowest_set_bit_big(&b),
        Value::Bin64(n) => if n == 0 { -1 } else { n.trailing_zeros() as i64 },
        Value::Bin32(n) => if n == 0 { -1 } else { n.trailing_zeros() as i64 },
        _ => return Err(type_error()),
    };
    Ok(Value::Int(n))
}

fn builtin_sqrt(args: &[Arg]) -> RtResult<Value> {
    need_args("sqrt", args, 1)?;
    match val(args, 0)? {
        Value::Int(n) => {
            if n < 0 {
                return Err(numeric_error());
            }
            Ok(Value::Int(isqrt_u64(n as u64) as i64))
        }
        Value::BigInt(b) => Ok(Value::BigInt(sqrt_big(&b)?)),
        Value::Float(f) => Ok(Value::Float(f.sqrt())),
        Value::Rational(r) => {
            let f = rat_to_f64(&r).ok_or_else(overflow)?;
            Ok(Value::Float(f.sqrt()))
        }
        Value::Complex { re, im } => {
            let r = complex_abs(re, im).sqrt();
            let phi = im.atan2(re) / 2.0;
            Ok(Value::Complex { re: r * phi.cos(), im: r * phi.sin() })
        }
        _ => Err(type_error()),
    }
}

fn builtin_math1(name: &str, args: &[Arg]) -> RtResult<Value> {
    need_args(name, args, 1)?;
    let v = val(args, 0)?;
    // Integer-specific log10/log2 overloads.
    if name == "log10" || name == "log2" {
        match &v {
            Value::Int(n) => {
                if *n < 0 {
                    return Err(numeric_error());
                }
                if *n == 0 {
                    return Ok(Value::Int(-1));
                }
                let base: u32 = if name == "log10" { 10 } else { 2 };
                let mut x = *n as u64;
                let mut r = 0i64;
                while x >= base as u64 {
                    x /= base as u64;
                    r += 1;
                }
                return Ok(Value::Int(r));
            }
            Value::BigInt(b) => {
                if b.is_negative() {
                    return Err(numeric_error());
                }
                if b.is_zero() {
                    return Ok(Value::Int(-1));
                }
                if name == "log2" {
                    // floor(log2(b)) is the bit length minus one.
                    return Ok(Value::Int(b.bits() as i64 - 1));
                }
                // log10 via a bit-length estimate plus local correction
                // (repeated division by 10 is quadratic for huge inputs).
                let bits = b.bits() as f64;
                let mut e = (bits * std::f64::consts::LOG10_2).floor() as i64;
                if e < 0 {
                    e = 0;
                }
                let pow10 = |exp: i64| -> BigInt {
                    crate::ops::bigint_pow(&BigInt::from(10), exp).unwrap_or_else(|_| BigInt::from(0))
                };
                while pow10(e + 1) <= *b {
                    e += 1;
                }
                while e > 0 && pow10(e) > *b {
                    e -= 1;
                }
                return Ok(Value::Int(e));
            }
            _ => {}
        }
    }
    let f = as_f64(&v)?;
    let r = match name {
        "sin" => f.sin(),
        "cos" => f.cos(),
        "tan" => f.tan(),
        "asin" => f.asin(),
        "acos" => f.acos(),
        "atan" => f.atan(),
        "sinh" => f.sinh(),
        "cosh" => f.cosh(),
        "tanh" => f.tanh(),
        "exp" => f.exp(),
        "log" | "ln" => f.ln(),
        "log10" => f.log10(),
        "log2" => f.log2(),
        "expm1" => f.exp_m1(),
        "log1p" => f.ln_1p(),
        _ => return Err(Signal::exn("UNKNOWN_BUILTIN")),
    };
    Ok(Value::Float(r))
}

fn round_float_i64(x: f64, mode: &str) -> RtResult<i64> {
    let r = match mode {
        "trunc" => x.trunc(),
        "round" => {
            if x >= 0.0 {
                (x + 0.5).floor()
            } else {
                (x - 0.5).ceil()
            }
        }
        _ => return Err(type_error()),
    };
    if !r.is_finite() || r >= 9223372036854775808.0 || r < -9223372036854775808.0 {
        return Err(range_error());
    }
    Ok(r as i64)
}

fn rational_round_big(r: &BigRational, mode: &str) -> BigInt {
    let n = r.numer();
    let d = r.denom();
    match mode {
        "trunc" => n / d,
        "floor" => n.div_floor(d),
        "ceil" => -((-n).div_floor(d)),
        "round" => {
            if !n.is_negative() {
                (n * 2 + d) / (d * 2)
            } else {
                (n * 2 - d) / (d * 2)
            }
        }
        _ => n / d,
    }
}

fn builtin_rounding(name: &str, args: &[Arg]) -> RtResult<Value> {
    need_args(name, args, 1)?;
    let v = val(args, 0)?;
    if name == "round10" {
        need_args(name, args, 2)?;
        let prec = as_int(&val(args, 1)?)?;
        return match v {
            Value::Float(f) => {
                let rounded = if prec > 0 {
                    let factor = 10f64.powi(prec as i32);
                    if f >= 0.0 {
                        (f * factor + 0.5).floor() / factor
                    } else {
                        (f * factor - 0.5).ceil() / factor
                    }
                } else if prec == 0 {
                    if f >= 0.0 {
                        (f + 0.5).floor()
                    } else {
                        (f - 0.5).ceil()
                    }
                } else {
                    let factor = 10f64.powi((-prec) as i32);
                    if f >= 0.0 {
                        (f / factor + 0.5).floor() * factor
                    } else {
                        (f / factor - 0.5).ceil() * factor
                    }
                };
                Ok(Value::Float(rounded))
            }
            Value::Rational(r) => {
                let ten = BigInt::from(10u32);
                let p = prec;
                let (num, den): (BigInt, BigInt) = if p < 0 {
                    let pow = ten.pow((-p - 1).max(0) as u32);
                    let n = (r.numer().abs() / &pow + r.denom() * 5) / (r.denom() * 10)
                        * ten.pow((-p) as u32);
                    (n, BigInt::from(1))
                } else {
                    let pow = ten.pow(p as u32);
                    (
                        (r.numer().abs() * &pow * 10 + r.denom() * 5) / (r.denom() * 10),
                        pow,
                    )
                };
                let signed = if r.numer().is_negative() { -num } else { num };
                if den.is_zero() {
                    return Err(numeric_error());
                }
                Ok(Value::Rational(BigRational::new(signed, den)))
            }
            Value::Int(n) => {
                if prec >= 0 {
                    Ok(Value::Rational(BigRational::from_integer(BigInt::from(n))))
                } else {
                    let pow = BigInt::from(10u32).pow((-prec) as u32);
                    let x = BigInt::from(n);
                    let rounded = if x >= BigInt::from(0) {
                        ((&x / &pow + BigInt::from(5)) / BigInt::from(10)) * 10 * &pow / 10
                    } else {
                        -(((-&x) / &pow + BigInt::from(5)) / BigInt::from(10)) * 10 * &pow / 10
                    };
                    Ok(Value::BigInt(rounded))
                }
            }
            _ => Err(type_error()),
        };
    }
    match v {
        Value::Float(f) => match name {
            "floor" => Ok(Value::Float(f.floor())),
            "ceil" => Ok(Value::Float(f.ceil())),
            "trunc" => Ok(Value::Int(round_float_i64(f, "trunc")?)),
            "round" => Ok(Value::Int(round_float_i64(f, "round")?)),
            _ => Err(type_error()),
        },
        Value::Rational(r) => {
            let is_big = r.numer().bits() > 62 || r.denom().bits() > 62;
            let res = rational_round_big(&r, name);
            if is_big || res.bits() > 62 {
                Ok(Value::BigInt(res))
            } else {
                Ok(Value::Int(res.to_i64().unwrap_or(0)))
            }
        }
        Value::Int(n) => match name {
            "trunc" | "round" | "floor" | "ceil" => Ok(Value::Int(n)),
            _ => Err(type_error()),
        },
        _ => Err(type_error()),
    }
}

fn builtin_rand(vm: &mut Vm, args: &[Arg]) -> RtResult<Value> {
    if args.is_empty() {
        return Err(wrong_args("rand"));
    }
    if args.len() == 1 {
        let v = val(args, 0)?;
        return match v {
            Value::Array(a) => {
                let b = a.borrow();
                if b.elems.is_empty() {
                    return Err(range_error());
                }
                let i = (vm.next_u64() as usize) % b.elems.len();
                let out = owned(b.elems[i].borrow().clone());
                Ok(out)
            }
            Value::Set(s) => {
                let b = s.borrow();
                if b.items.is_empty() {
                    return Err(range_error());
                }
                let i = (vm.next_u64() as usize) % b.items.len();
                Ok(owned(b.items.iter().nth(i).unwrap().0.clone()))
            }
            Value::Str(s) => {
                let chars: Vec<char> = s.chars().collect();
                if chars.is_empty() {
                    return Err(range_error());
                }
                Ok(Value::Char(chars[(vm.next_u64() as usize) % chars.len()]))
            }
            _ => Err(type_error()),
        };
    }
    let a = val(args, 0)?;
    let b = val(args, 1)?;
    match (&a, &b) {
        (Value::Int(lo), Value::Int(hi)) => Ok(Value::Int(vm.rand_range(*lo, *hi)?)),
        (Value::Float(_), _) | (_, Value::Float(_)) => {
            let lo = as_f64(&a)?;
            let hi = as_f64(&b)?;
            if lo >= hi {
                return Err(range_error());
            }
            Ok(Value::Float(lo + vm.rand_f64() * (hi - lo)))
        }
        (Value::Char(lo), Value::Char(hi)) => {
            let r = vm.rand_range(*lo as i64, *hi as i64)?;
            int_to_char(r)
        }
        (Value::BigInt(_), _) | (_, Value::BigInt(_)) => {
            let lo = to_bigint(&a).ok_or_else(|| type_error())?;
            let hi = to_bigint(&b).ok_or_else(|| type_error())?;
            if lo > hi {
                return Err(range_error());
            }
            let span: BigInt = &hi - &lo + 1;
            let span_u = span.to_u64().unwrap_or(u64::MAX);
            let r = if span_u == 0 { 0 } else { vm.next_u64() % span_u };
            Ok(Value::BigInt(lo + BigInt::from(r)))
        }
        (Value::Bool(lo), Value::Bool(hi)) => {
            let l = if *lo { 1 } else { 0 };
            let h = if *hi { 1 } else { 0 };
            Ok(Value::Bool(vm.rand_range(l, h)? != 0))
        }
        (Value::Enum(ty, lo), Value::Enum(ty2, hi)) if ty == ty2 => {
            let r = vm.rand_range(*lo, *hi)?;
            Ok(Value::Enum(ty.clone(), r))
        }
        _ => Err(type_error()),
    }
}

fn builtin_pos(name: &str, args: &[Arg]) -> RtResult<Value> {
    need_args(name, args, 2)?;
    let hay = as_str(&val(args, 0)?)?;
    let needle = val(args, 1)?;
    let right = name == "rpos";
    let from_idx: Option<i64> = if args.len() >= 3 {
        Some(as_int(&val(args, 2)?)?)
    } else {
        None
    };
    let chars: Vec<char> = hay.chars().collect();
    let len = chars.len() as i64;
    if let Some(fi) = from_idx {
        if right {
            if fi > len {
                return Err(range_error());
            }
        } else if fi <= 0 {
            return Err(range_error());
        }
    }
    if right {
        let bound = from_idx.unwrap_or(len);
        if bound <= 0 {
            return Ok(Value::Int(0));
        }
        match needle {
            Value::Char(c) => {
                let lim = bound.min(len);
                for i in (0..lim as usize).rev() {
                    if chars[i] == c {
                        return Ok(Value::Int(i as i64 + 1));
                    }
                }
                Ok(Value::Int(0))
            }
            Value::Str(sub) => {
                if sub.is_empty() {
                    return Ok(Value::Int(0));
                }
                let sc: Vec<char> = sub.chars().collect();
                let lim = bound.min(len);
                let mut found = 0;
                if sc.len() <= chars.len() {
                    for start in 0..=(chars.len() - sc.len()) {
                        if (start as i64 + 1) > lim {
                            break;
                        }
                        if chars[start..start + sc.len()] == sc[..] && (start as i64 + 1) <= lim {
                            found = start as i64 + 1;
                        }
                    }
                }
                Ok(Value::Int(found))
            }
            _ => Err(type_error()),
        }
    } else {
        let start_pos = from_idx.unwrap_or(1).max(1);
        let off = (start_pos - 1) as usize;
        if off >= chars.len() {
            return Ok(Value::Int(0));
        }
        match needle {
            Value::Char(c) => {
                for i in off..chars.len() {
                    if chars[i] == c {
                        return Ok(Value::Int(i as i64 + 1));
                    }
                }
                Ok(Value::Int(0))
            }
            Value::Str(sub) => {
                if sub.is_empty() {
                    return Ok(Value::Int(0));
                }
                let sc: Vec<char> = sub.chars().collect();
                if sc.len() <= chars.len() {
                    for start in off..=(chars.len() - sc.len()) {
                        if chars[start..start + sc.len()] == sc[..] {
                            return Ok(Value::Int(start as i64 + 1));
                        }
                    }
                }
                Ok(Value::Int(0))
            }
            _ => Err(type_error()),
        }
    }
}

fn builtin_replace(args: &[Arg]) -> RtResult<Value> {
    need_args("replace", args, 3)?;
    let main = as_str(&val(args, 0)?)?;
    let searched = as_str(&val(args, 1)?)?;
    let repl = as_str(&val(args, 2)?)?;
    if searched.is_empty() {
        return Ok(Value::Str(main));
    }
    Ok(Value::Str(main.replace(searched.as_str(), repl.as_str())))
}

fn replace1_impl(main: &str, searched: &str, repl: &str) -> String {
    if searched.is_empty() {
        return main.to_string();
    }
    match main.find(searched) {
        Some(pos) => format!("{}{}{}", &main[..pos], repl, &main[pos + searched.len()..]),
        None => main.to_string(),
    }
}

fn replace_n_impl(main: &str, searched: &str, repl: &str) -> RtResult<String> {
    if searched.is_empty() {
        return Ok(main.to_string());
    }
    if searched == repl {
        return Ok(main.to_string());
    }
    if repl.contains(searched) && repl.len() > searched.len() {
        if main.contains(searched) {
            return Err(Signal::exn("MEMORY_ERROR"));
        }
        return Ok(main.to_string());
    }
    let mut cur = main.to_string();
    loop {
        let next = cur.replace(searched, repl);
        if next == cur {
            return Ok(cur);
        }
        cur = next;
        if searched.len() >= repl.len() {
            // Replacement shrinks or stays same size; iterate until fixed point.
            if cur.len() > main.len() + 1_000_000 {
                return Ok(cur);
            }
        } else if !cur.contains(searched) {
            return Ok(cur);
        } else if cur.len() > 10_000_000 {
            return Err(Signal::exn("MEMORY_ERROR"));
        }
    }
}

fn builtin_replace_extra(name: &str, args: &[Arg]) -> RtResult<Value> {
    match name {
        "replace1" => {
            need_args(name, args, 3)?;
            let main = as_str(&val(args, 0)?)?;
            let searched = as_str(&val(args, 1)?)?;
            let repl = as_str(&val(args, 2)?)?;
            Ok(Value::Str(replace1_impl(&main, &searched, &repl)))
        }
        "replaceN" => {
            need_args(name, args, 3)?;
            let main = as_str(&val(args, 0)?)?;
            let searched = as_str(&val(args, 1)?)?;
            let repl = as_str(&val(args, 2)?)?;
            Ok(Value::Str(replace_n_impl(&main, &searched, &repl)?))
        }
        "replace2" => {
            need_args(name, args, 4)?;
            let main = as_str(&val(args, 0)?)?;
            let s1 = as_str(&val(args, 1)?)?;
            let s2 = as_str(&val(args, 2)?)?;
            let repl = as_str(&val(args, 3)?)?;
            if s1.is_empty() || s2.is_empty() {
                return Ok(Value::Str(main));
            }
            let mut out = String::new();
            let mut pos = 0usize;
            while let Some(rel) = main[pos..].find(&s1) {
                let start = pos + rel;
                let search_from = start + s1.len();
                if let Some(rel2) = main[search_from..].find(&s2) {
                    let end = search_from + rel2 + s2.len();
                    out.push_str(&main[pos..start]);
                    out.push_str(&repl);
                    pos = end;
                } else {
                    break;
                }
            }
            out.push_str(&main[pos..]);
            Ok(Value::Str(out))
        }
        _ => Err(Signal::exn("UNKNOWN_BUILTIN")),
    }
}

fn builtin_reverse(args: &[Arg]) -> RtResult<Value> {
    need_args("reverse", args, 1)?;
    let v = val(args, 0)?;
    match v {
        Value::Str(s) => Ok(Value::Str(s.chars().rev().collect())),
        Value::Array(a) => {
            let b = a.borrow();
            let mut elems: Vec<Value> = Vec::with_capacity(b.elems.len());
            for c in b.elems.iter().rev() {
                elems.push(deep_clone(&c.borrow()));
            }
            Ok(Value::Array(Rc::new(RefCell::new(ArrayVal {
                start: b.start,
                start_char: b.start_char,
                elems: elems.into_iter().map(|v| Rc::new(RefCell::new(v))).collect(),
                hint: b.hint.clone(),
            }))))
        }
        _ => Err(type_error()),
    }
}

fn builtin_head_tail(name: &str, args: &[Arg]) -> RtResult<Value> {
    need_args(name, args, 2)?;
    let v = val(args, 0)?;
    let n = as_int(&val(args, 1)?)?;
    if n < 0 {
        return Err(range_error());
    }
    match v {
        Value::Str(s) => {
            let chars: Vec<char> = s.chars().collect();
            let len = chars.len();
            let take = (n as usize).min(len);
            let out: String = if name == "head" {
                chars[..take].iter().collect()
            } else {
                chars[len - take..].iter().collect()
            };
            Ok(Value::Str(out))
        }
        Value::Array(a) => {
            let b = a.borrow();
            let len = b.elems.len();
            let take = (n as usize).min(len);
            let range = if name == "head" {
                0..take
            } else {
                len - take..len
            };
            let elems: Vec<Value> = b.elems[range]
                .iter()
                .map(|c| deep_clone(&c.borrow()))
                .collect();
            Ok(Value::Array(Rc::new(RefCell::new(ArrayVal {
                start: b.start,
                start_char: b.start_char,
                elems: elems.into_iter().map(|v| Rc::new(RefCell::new(v))).collect(),
                hint: b.hint.clone(),
            }))))
        }
        _ => Err(type_error()),
    }
}

fn builtin_char_pred(name: &str, args: &[Arg]) -> RtResult<Value> {
    need_args(name, args, 1)?;
    let c = match val(args, 0)? {
        Value::Char(c) => c,
        Value::Str(s) => match s.chars().next() {
            Some(c) => c,
            None => return Err(range_error()),
        },
        _ => return Err(type_error()),
    };
    let b = match name {
        "isLetter" => c.is_alphabetic(),
        "isDigit" => c.is_ascii_digit(),
        "isUpper" => c.is_uppercase(),
        "isLower" => c.is_lowercase(),
        "isWhiteSpace" | "isSpace" => c.is_whitespace() || c == ' ',
        "isAlphaNumeric" => c.is_alphanumeric(),
        "isNewline" => c == '\n' || c == '\r',
        _ => false,
    };
    Ok(Value::Bool(b))
}

fn char_width(c: char) -> i64 {
    let u = c as u32;
    if u == 0 || u < 32 || (0x7f..0xA0).contains(&u) {
        0
    } else if (0x1100..=0x115F).contains(&u)
        || (0x2E80..=0xA4CF).contains(&u)
        || (0xAC00..=0xD7A3).contains(&u)
        || (0xF900..=0xFAFF).contains(&u)
        || (0xFE30..=0xFE6F).contains(&u)
        || (0xFF00..=0xFF60).contains(&u)
        || (0xFFE0..=0xFFE6).contains(&u)
        || (0x1F300..=0x1FAFF).contains(&u)
        || (0x20000..=0x3FFFD).contains(&u)
    {
        2
    } else {
        1
    }
}

fn builtin_width(args: &[Arg]) -> RtResult<Value> {
    need_args("width", args, 1)?;
    match val(args, 0)? {
        Value::Char(c) => Ok(Value::Int(char_width(c))),
        Value::Str(s) => Ok(Value::Int(s.chars().map(char_width).sum())),
        // width(window) from window.s7i: headless nominal width.
        Value::Struct(_) => Ok(Value::Int(800)),
        _ => Err(type_error()),
    }
}

pub fn literal_escape_str(s: &str) -> String {
    let mut out = String::from("\"");
    for c in s.chars() {
        out.push_str(&literal_escape_char(c));
    }
    out.push('"');
    out
}

pub fn literal_escape_char(c: char) -> String {
    // Seed7 strLiteral rules (lib/str_rtl.c).
    let n = c as u32;
    match c {
        '\\' => "\\\\".to_string(),
        '"' => "\\\"".to_string(),
        '\x07' => "\\a".to_string(),
        '\x08' => "\\b".to_string(),
        '\t' => "\\t".to_string(),
        '\n' => "\\n".to_string(),
        '\x0b' => "\\v".to_string(),
        '\x0c' => "\\f".to_string(),
        '\r' => "\\r".to_string(),
        '\x1b' => "\\e".to_string(),
        _ if n < 32 => format!("\\{};", n),
        _ if (127..=160).contains(&n) => format!("\\{};", n),
        _ if n >= 256 => format!("\\{};", n),
        c => c.to_string(),
    }
}

fn c_literal_string(s: &str) -> RtResult<String> {
    // Seed7 strCLiteral rules (lib/str_rtl.c).
    let chars: Vec<char> = s.chars().collect();
    let mut out = String::from("\"");
    for (i, c) in chars.iter().enumerate() {
        let n = *c as u32;
        if n < 127 {
            if n < 32 {
                match c {
                    '\x08' => out.push_str("\\b"),
                    '\t' => out.push_str("\\t"),
                    '\n' => out.push_str("\\n"),
                    '\x0c' => out.push_str("\\f"),
                    '\r' => out.push_str("\\r"),
                    _ => {
                        let next_is_digit = chars.get(i + 1).map(|nc| nc.is_ascii_digit()).unwrap_or(false);
                        if next_is_digit {
                            out.push_str(&format!("\\{:03o}", n));
                        } else {
                            out.push_str(&format!("\\{:o}", n));
                        }
                    }
                }
            } else if *c == '\\' || *c == '"' {
                out.push('\\');
                out.push(*c);
            } else {
                out.push(*c);
            }
        } else if n < 256 {
            out.push_str(&format!("\\{:03o}", n));
        } else {
            return Err(range_error());
        }
    }
    out.push('"');
    Ok(out)
}

fn literal_of(v: &Value) -> RtResult<String> {
    match v {
        Value::Str(s) => {
            let mut out = String::from("\"");
            for c in s.chars() {
                out.push_str(&literal_escape_char(c));
            }
            out.push('"');
            Ok(out)
        }
        Value::Char(c) => {
            let mut out = String::from("'");
            if *c == '\'' {
                out.push_str("\\'");
            } else {
                out.push_str(&literal_escape_char(*c));
            }
            out.push('\'');
            Ok(out)
        }
        Value::Int(n) => Ok(n.to_string()),
        Value::BigInt(b) => Ok(format!("{}_", b)),
        Value::Bool(b) => Ok(if *b { "TRUE" } else { "FALSE" }.to_string()),
        Value::Float(f) => {
            let a = float_to_str(*f);
            let b = float_scientific_str(*f);
            if b.len() < a.len() { Ok(b) } else { Ok(a) }
        }
        Value::Void => Ok("empty".to_string()),
        Value::Bin64(n) => Ok(format!("bin64({})", n)),
        Value::Bin32(n) => Ok(format!("bin32({})", n)),
        Value::Complex { re, im } => Ok(value_to_string(&Value::Complex { re: *re, im: *im })),
        _ => Ok(value_to_string(v)),
    }
}

fn builtin_incl_excl(args: &[Arg], incl: bool) -> RtResult<Value> {
    let name = if incl { "incl" } else { "excl" };
    need_args(name, args, 2)?;
    let c = cell_arg(args, 0)?;
    let v = c.borrow().clone();
    match v {
        Value::Set(s) => {
            let elem = val(args, 1)?;
            let mut b = s.borrow_mut();
            if incl {
                b.items.insert(SKey(deep_clone(&elem)));
            } else {
                b.items.remove(&SKey(elem));
            }
            Ok(Value::Void)
        }
        Value::Hash(h) => {
            if incl {
                // 2-argument form (hashset represented as Hash):
                // insert the key with itself as value.
                if args.len() == 2 {
                    let key = val(args, 1)?;
                    let mut b = h.borrow_mut();
                    b.map.entry(HKey(deep_clone(&key))).or_insert_with(|| {
                        Rc::new(RefCell::new(deep_clone(&key)))
                    });
                    return Ok(Value::Void);
                }
                need_args(name, args, 3)?;
                let key = val(args, 1)?;
                let value = val(args, 2)?;
                let mut b = h.borrow_mut();
                if let Some(existing) = b.map.get(&HKey(key.clone())) {
                    set(existing, deep_clone(&value));
                } else {
                    b.map.insert(
                        HKey(deep_clone(&key)),
                        Rc::new(RefCell::new(deep_clone(&value))),
                    );
                }
            } else {
                let key = val(args, 1)?;
                h.borrow_mut().map.shift_remove(&HKey(key));
            }
            Ok(Value::Void)
        }
        _ => Err(type_error()),
    }
}

fn builtin_insert(args: &[Arg]) -> RtResult<Value> {
    need_args("insert", args, 2)?;
    if args.len() == 2 {
        // insert sorted element into array
        let c = cell_arg(args, 0)?;
        let elem = val(args, 1)?;
        let arr = match &*c.borrow() {
            Value::Array(a) => a.clone(),
            _ => return Err(type_error()),
        };
        let (start, hint, vals): (i64, String, Vec<Value>) = {
            let b = arr.borrow();
            (
                b.start,
                b.hint.clone(),
                b.elems.iter().map(|x| deep_clone(&x.borrow())).collect(),
            )
        };
        let mut pos = 0usize;
        while pos < vals.len() && compare_two(&vals[pos], &elem) < 0 {
            pos += 1;
        }
        if pos >= vals.len() {
            arr.borrow_mut().elems.push(Rc::new(RefCell::new(deep_clone(&elem))));
        } else if compare_two(&vals[pos], &elem) > 0 {
            arr.borrow_mut().elems.insert(pos, Rc::new(RefCell::new(deep_clone(&elem))));
        }
        let _ = (start, hint, &arr);
        return Ok(Value::Void);
    }
    need_args("insert", args, 3)?;
    let c = cell_arg(args, 0)?;
    let idx = as_int(&val(args, 1)?)?;
    let elem = val(args, 2)?;
    let arr = match &*c.borrow() {
        Value::Array(a) => a.clone(),
        _ => return Err(type_error()),
    };
    let (min, max, hint, char_mode) = {
        let b = arr.borrow();
        (
            b.start,
            b.start + b.elems.len() as i64 - 1,
            b.hint.clone(),
            b.start_char.is_some(),
        )
    };
    let k = if char_mode {
        match &val(args, 1)? {
            Value::Char(ch) => *ch as i64,
            Value::Int(n) => *n,
            _ => idx,
        }
    } else {
        idx
    };
    if k < min || k > max + 1 {
        return Err(index_error());
    }
    let off = (k - min) as usize;
    let hint_is_array = hint.trim_start().to_lowercase().starts_with("array");
    if let Value::Array(ins) = &elem {
        if !hint_is_array {
            let vals: Vec<Value> = ins.borrow().elems.iter().map(|x| deep_clone(&x.borrow())).collect();
            let cells: Vec<Cell> = vals.into_iter().map(|v| Rc::new(RefCell::new(v))).collect();
            arr.borrow_mut().elems.splice(off..off, cells);
            return Ok(Value::Void);
        }
    }
    let v = deep_clone(&elem);
    arr.borrow_mut().elems.insert(off, Rc::new(RefCell::new(v)));
    Ok(Value::Void)
}

fn builtin_remove(args: &[Arg]) -> RtResult<Value> {
    need_args("remove", args, 2)?;
    let c = cell_arg(args, 0)?;
    let arr = match &*c.borrow() {
        Value::Array(a) => a.clone(),
        _ => return Err(type_error()),
    };
    let (min, max, len, hint, start_char) = {
        let b = arr.borrow();
        (
            b.start,
            b.start + b.elems.len() as i64 - 1,
            b.elems.len() as i64,
            b.hint.clone(),
            b.start_char,
        )
    };
    let keyv = val(args, 1)?;
    let k = match (&keyv, start_char) {
        (Value::Char(c), Some(_)) => *c as i64,
        (Value::Int(n), _) => *n,
        _ => return Err(type_error()),
    };
    if k < min || k > max {
        return Err(index_error());
    }
    let off = (k - min) as usize;
    if args.len() >= 3 {
        let count = as_int(&val(args, 2)?)?;
        if count < 0 {
            return Err(range_error());
        }
        let count = count.min(len - off as i64) as usize;
        let mut b = arr.borrow_mut();
        let removed: Vec<Cell> = b.elems.splice(off..off + count, Vec::new()).collect();
        let vals: Vec<Value> = removed.iter().map(|x| deep_clone(&x.borrow())).collect();
        Ok(Value::Array(Rc::new(RefCell::new(ArrayVal {
            start: min,
            start_char,
            elems: vals.into_iter().map(|v| Rc::new(RefCell::new(v))).collect(),
            hint,
        }))))
    } else {
        let mut b = arr.borrow_mut();
        let removed = b.elems.remove(off);
        let val = deep_clone(&removed.borrow());
        Ok(val)
    }
}

fn builtin_sort(args: &[Arg]) -> RtResult<Value> {
    need_args("sort", args, 1)?;
    let v = val(args, 0)?;
    let rev = args.get(1).map(|a| is_sort_reverse(&a.read())).unwrap_or(false);
    match v {
        Value::Array(a) => {
            let b = a.borrow();
            let mut vals: Vec<Value> = b.elems.iter().map(|c| deep_clone(&c.borrow())).collect();
            vals.sort_by(|x, y| {
                let o = value_like_cmp(x, y);
                if rev { o.reverse() } else { o }
            });
            Ok(Value::Array(Rc::new(RefCell::new(ArrayVal {
                start: b.start,
                start_char: b.start_char,
                elems: vals.into_iter().map(|v| Rc::new(RefCell::new(v))).collect(),
                hint: b.hint.clone(),
            }))))
        }
        _ => Err(type_error()),
    }
}

fn builtin_keys_values(args: &[Arg], keys: bool) -> RtResult<Value> {
    need_args(if keys { "keys" } else { "values" }, args, 1)?;
    let v = val(args, 0)?;
    match v {
        Value::Hash(h) => {
            let b = h.borrow();
            let hint = if keys { b.key_hint.clone() } else { b.val_hint.clone() };
            let elems: Vec<Value> = if keys {
                b.map.keys().map(|k| deep_clone(&k.0)).collect()
            } else {
                b.map.values().map(|c| deep_clone(&c.borrow())).collect()
            };
            Ok(new_array_val(1, elems, &hint))
        }
        Value::Set(_) => {
            let items = set_items(&v)?;
            Ok(new_array_val(1, items, ""))
        }
        Value::Array(a) => {
            let b = a.borrow();
            if keys {
                let mut elems = Vec::new();
                for i in 0..b.elems.len() {
                    elems.push(match b.start_char {
                        Some(c) => Value::Char(char::from_u32(c as u32 + i as u32).unwrap_or(c)),
                        None => Value::Int(b.start + i as i64),
                    });
                }
                Ok(new_array_val(1, elems, "integer"))
            } else {
                let elems: Vec<Value> = b.elems.iter().map(|c| deep_clone(&c.borrow())).collect();
                Ok(new_array_val(1, elems, &b.hint))
            }
        }
        Value::Struct(_) => {
            match (json_struct_kind(&v).as_deref(), keys) {
                (Some("jsonObject"), true) => {
                    match field_get(&v, "elementNames")? {
                        Value::Array(a) => {
                            let elems: Vec<Value> =
                                a.borrow().elems.iter().map(|c| deep_clone(&c.borrow())).collect();
                            Ok(new_array_val(1, elems, "string"))
                        }
                        _ => Err(type_error()),
                    }
                }
                (Some("jsonArray"), false) => {
                    match field_get(&v, "elements")? {
                        Value::Array(a) => {
                            let elems: Vec<Value> =
                                a.borrow().elems.iter().map(|c| deep_clone(&c.borrow())).collect();
                            Ok(new_array_val(1, elems, "jsonValue"))
                        }
                        _ => Err(type_error()),
                    }
                }
                (Some(_), _) => Err(json_illegal()),
                _ => Err(type_error()),
            }
        }
        _ => Err(type_error()),
    }
}

fn builtin_flip(args: &[Arg]) -> RtResult<Value> {
    need_args("flip", args, 1)?;
    let v = val(args, 0)?;
    match v {
        Value::Hash(h) => {
            let b = h.borrow();
            let out_hash = new_hash_val(&b.val_hint, &format!("array {}", b.key_hint));
            if let Value::Hash(oh) = &out_hash {
                let mut ob = oh.borrow_mut();
                for (k, c) in b.map.iter() {
                    let val = c.borrow().clone();
                    if let Some(existing) = ob.map.get(&HKey(val.clone())) {
                        if let Value::Array(arr) = &*existing.borrow() {
                            arr.borrow_mut().elems.push(Rc::new(RefCell::new(deep_clone(&k.0))));
                        }
                    } else {
                        let arr = new_array_val(1, vec![deep_clone(&k.0)], &b.key_hint);
                        ob.map.insert(
                            HKey(deep_clone(&val)),
                            Rc::new(RefCell::new(arr)),
                        );
                    }
                }
            }
            Ok(out_hash)
        }
        _ => Err(type_error()),
    }
}

fn contains_builtin(c: &Value, x: &Value) -> RtResult<bool> {
    match c {
        Value::Array(a) => Ok(a.borrow().elems.iter().any(|cell| values_eq(&cell.borrow(), x))),
        Value::Str(s) => match x {
            Value::Char(ch) => Ok(s.contains(*ch)),
            Value::Str(sub) => Ok(s.contains(sub.as_str())),
            _ => Ok(false),
        },
        Value::Set(set) => Ok(set.borrow().items.contains(&SKey(x.clone()))),
        Value::Hash(h) => Ok(h.borrow().map.contains_key(&HKey(x.clone()))),
        _ => Err(type_error()),
    }
}

fn builtin_bitset(args: &[Arg]) -> RtResult<Value> {
    if args.is_empty() {
        return Ok(new_set_val(true));
    }
    let v = val(args, 0)?;
    match v {
        Value::Set(s) => {
            let b = s.borrow();
            Ok(Value::Set(Rc::new(RefCell::new(SetVal {
                items: b.items.iter().map(|k| SKey(deep_clone(&k.0))).collect(),
                bit: true,
            }))))
        }
        Value::Int(n) => {
            if n < 0 {
                return Err(range_error());
            }
            let mut items = BTreeSet::new();
            let u = n as u64;
            for i in 0..63 {
                if (u >> i) & 1 == 1 {
                    items.insert(SKey(Value::Int(i)));
                }
            }
            Ok(Value::Set(Rc::new(RefCell::new(SetVal { items, bit: true }))))
        }
        Value::BigInt(b) => {
            if b.is_negative() {
                return Err(range_error());
            }
            let mut items = BTreeSet::new();
            let mut x = b.clone();
            let mut i = 0i64;
            let zero = BigInt::from(0);
            let one = BigInt::from(1);
            while x > zero {
                if !(&x & &one).is_zero() {
                    items.insert(SKey(Value::Int(i)));
                }
                x >>= 1;
                i += 1;
            }
            Ok(Value::Set(Rc::new(RefCell::new(SetVal { items, bit: true }))))
        }
        Value::Str(s) => {
            // Parse "{1, 2, 3}"
            if !s.starts_with('{') || !s.ends_with('}') {
                return Err(range_error());
            }
            let inner = &s[1..s.len() - 1];
            let mut items = BTreeSet::new();
            if !inner.trim().is_empty() {
                for part in inner.split(',') {
                    let t = part.trim();
                    let n = parse_i64_base(t, 10)?;
                    items.insert(SKey(Value::Int(n)));
                }
            }
            Ok(Value::Set(Rc::new(RefCell::new(SetVal { items, bit: true }))))
        }
        _ => Ok(new_set_val(true)),
    }
}

fn builtin_hashset(args: &[Arg]) -> RtResult<Value> {
    if args.is_empty() {
        return Ok(new_set_val(false));
    }
    let v = val(args, 0)?;
    match v {
        Value::Set(s) => {
            let b = s.borrow();
            Ok(Value::Set(Rc::new(RefCell::new(SetVal {
                items: b.items.iter().map(|k| SKey(deep_clone(&k.0))).collect(),
                bit: false,
            }))))
        }
        _ => Ok(new_set_val(false)),
    }
}

fn builtin_update(args: &[Arg]) -> RtResult<Value> {
    need_args("update", args, 3)?;
    let c = cell_arg(args, 0)?;
    let key = val(args, 1)?;
    let value = val(args, 2)?;
    let h = match &*c.borrow() {
        Value::Hash(h) => h.clone(),
        _ => return Err(type_error()),
    };
    let key_copy = deep_clone(&key);
    let value_copy = deep_clone(&value);
    let old = {
        let mut b = h.borrow_mut();
        if let Some(existing) = b.map.get(&HKey(key.clone())) {
            let old = owned(existing.borrow().clone());
            *existing.borrow_mut() = value_copy;
            old
        } else {
            let v = value_copy.clone();
            b.map
                .insert(HKey(key_copy), Rc::new(RefCell::new(value_copy)));
            v
        }
    };
    Ok(old)
}

fn builtin_write(args: &[Arg], newline: bool) -> RtResult<Value> {
    if let Some(a) = args.first() {
        if let Value::Struct(st) = a.read() {
            let ty = st.borrow().type_name.clone();
            if ty.ends_with("OutBitStream") {
                // write(outStream, stri): flush pending byte, append string.
                bs_flush_out(&st);
                let mut text = String::new();
                for a2 in args.iter().skip(1) {
                    text.push_str(&display_str(&a2.read())?);
                }
                if newline {
                    text.push('\n');
                }
                let mut cur = bs_get_str(&st, "byteString");
                cur.push_str(&text);
                bs_set_str(&st, "byteString", cur);
                return Ok(Value::Void);
            }
        }
    }
    let mut start = 0usize;
    let target: Rc<RefCell<io::FileVal>> = if let Some(a) = args.first() {
        match a.read() {
            Value::File(f) => {
                start = 1;
                f
            }
            _ => std_out_rc(),
        }
    } else {
        std_out_rc()
    };
    let mut buf = String::new();
    for a in args.iter().skip(start) {
        let v = a.read();
        buf.push_str(&display_str(&v)?);
    }
    if newline {
        buf.push('\n');
    }
    if !buf.is_empty() {
        if !target.borrow().can_write {
            return Err(Signal::exn("FILE_ERROR"));
        }
        write_to_file(&target, &buf)?;
        if target.borrow().path == "STD_OUT" {
            let _ = std::io::Write::flush(&mut std::io::stdout());
        }
    }
    Ok(Value::Void)
}

fn is_flag(v: &Value, type_name: &str, ord: i64) -> bool {
    match v {
        Value::Enum(t, o) => t == type_name && *o == ord,
        Value::Int(n) => *n == ord,
        _ => false,
    }
}

fn builtin_bytes(args: &[Arg]) -> RtResult<Value> {
    // bytes(number, signedness, endian[, length]) and bytes(bits, endian, length)
    need_args("bytes", args, 2)?;
    let first = val(args, 0)?;
    match first {
        Value::Bin64(n) => {
            let be = is_flag(&val(args, 1)?, "endianness", 1)
                || as_str(&val(args, 1)?).map(|x| x == "BE").unwrap_or(false);
            let len = if args.len() >= 3 { as_int(&val(args, 2)?)? } else { 8 };
            if len < 0 {
                return Err(range_error());
            }
            let len = len as usize;
            if len < 8 && (len == 0 || (n >> (len * 8)) != 0) {
                return Err(range_error());
            }
            let byte_at = |i: usize| -> char {
                if i >= 8 {
                    '\0'
                } else {
                    char::from_u32(((n >> (i * 8)) & 0xff) as u32).unwrap()
                }
            };
            let mut out = String::new();
            if be {
                for i in (0..len).rev() {
                    out.push(byte_at(i));
                }
            } else {
                for i in 0..len {
                    out.push(byte_at(i));
                }
            }
            Ok(Value::Str(out))
        }
        Value::Int(n) => {
            let signed = is_flag(&val(args, 1)?, "signedness", 1)
                || as_str(&val(args, 1)?).map(|x| x == "SIGNED").unwrap_or(false);
            let be = args
                .get(2)
                .map(|a| {
                    is_flag(&a.read(), "endianness", 1)
                        || as_str(&a.read()).map(|x| x == "BE").unwrap_or(false)
                })
                .unwrap_or(false);
            if !signed && n < 0 {
                return Err(range_error());
            }
            let len = if args.len() >= 4 {
                as_int(&val(args, 3)?)?
            } else if signed {
                // Minimal signed length that fits the value.
                let mut l: i64 = 1;
                while l < 8 {
                    let bits = 8 * l;
                    if n >= -(1i64 << (bits - 1)) && n < (1i64 << (bits - 1)) {
                        break;
                    }
                    l += 1;
                }
                l
            } else if n < 0 {
                return Err(range_error());
            } else if n == 0 {
                1
            } else {
                ((64 - (n as u64).leading_zeros() as i64) + 7) / 8
            };
            if len <= 0 {
                return Err(range_error());
            }
            let len = len as usize;
            let u = n as u64;
            if signed {
                if len < 8 {
                    let bits = 8 * len as i64;
                    let min = -(1i128 << (bits - 1));
                    let max = (1i128 << (bits - 1)) - 1;
                    if (n as i128) < min || (n as i128) > max {
                        return Err(range_error());
                    }
                }
            } else if len < 8 && (u >> (len * 8)) != 0 {
                return Err(range_error());
            }
            let byte_at = |i: usize| -> char {
                if i >= 8 {
                    if signed && n < 0 {
                        '\u{ff}'
                    } else {
                        '\0'
                    }
                } else {
                    char::from_u32(((u >> (i * 8)) & 0xff) as u32).unwrap()
                }
            };
            let mut out = String::new();
            if be {
                for i in (0..len).rev() {
                    out.push(byte_at(i));
                }
            } else {
                for i in 0..len {
                    out.push(byte_at(i));
                }
            }
            Ok(Value::Str(out))
        }
        Value::BigInt(n) => {
            // bytes(bigInteger, signedness, endian[, length]) and
            // bytes(bigInteger, endian, length).
            let a1 = val(args, 1)?;
            let a1_str = as_str(&a1).unwrap_or_default();
            let a1_is_endian = matches!(&a1, Value::Enum(t, _) if t == "endianness")
                || a1_str == "BE"
                || a1_str == "LE";
            let (signed, be, len_arg): (bool, bool, Option<i64>) = if a1_is_endian {
                let be = is_flag(&a1, "endianness", 1) || a1_str == "BE";
                let len = if args.len() >= 3 {
                    Some(as_int(&val(args, 2)?)?)
                } else {
                    None
                };
                (false, be, len)
            } else {
                let signed = is_flag(&a1, "signedness", 1) || a1_str == "SIGNED";
                let be = if args.len() >= 3 {
                    let a2 = val(args, 2)?;
                    is_flag(&a2, "endianness", 1)
                        || as_str(&a2).map(|x| x == "BE").unwrap_or(false)
                } else {
                    true
                };
                let len = if args.len() >= 4 {
                    Some(as_int(&val(args, 3)?)?)
                } else {
                    None
                };
                (signed, be, len)
            };
            let fits_signed = |n: &BigInt, len: usize| -> bool {
                if len == 0 {
                    return n.is_zero();
                }
                let bound = BigInt::from(1) << (8 * len - 1);
                *n >= -&bound && *n < bound
            };
            let fits_unsigned = |n: &BigInt, len: usize| -> bool {
                if len == 0 {
                    return n.is_zero();
                }
                !n.is_negative() && *n < (BigInt::from(1) << (8 * len))
            };
            let len: usize = match len_arg {
                Some(l) => {
                    if l < 0 {
                        return Err(range_error());
                    }
                    let l = l as usize;
                    let ok = if signed {
                        fits_signed(&n, l)
                    } else {
                        fits_unsigned(&n, l)
                    };
                    if !ok {
                        return Err(range_error());
                    }
                    l
                }
                None => {
                    if !signed && n.is_negative() {
                        return Err(range_error());
                    }
                    let mut l: usize = 1;
                    loop {
                        let ok = if signed {
                            fits_signed(&n, l)
                        } else {
                            fits_unsigned(&n, l)
                        };
                        if ok {
                            break;
                        }
                        l += 1;
                    }
                    l
                }
            };
            if len == 0 {
                return Ok(Value::Str(String::new()));
            }
            let mask = (BigInt::from(1) << (8 * len)) - BigInt::from(1);
            let m = &n & &mask;
            let magnitude = m.to_signed_bytes_le();
            let mut bytes_le: Vec<u8> = vec![0u8; len];
            let take = magnitude.len().min(len);
            bytes_le[..take].copy_from_slice(&magnitude[..take]);
            let mut out = String::new();
            if be {
                for b in bytes_le.iter().rev() {
                    out.push(char::from_u32(*b as u32).unwrap());
                }
            } else {
                for b in bytes_le.iter() {
                    out.push(char::from_u32(*b as u32).unwrap());
                }
            }
            Ok(Value::Str(out))
        }
        _ => Err(range_error()),
    }
}

fn base64_encode(data: &[u8]) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::new();
    let mut i = 0;
    while i < data.len() {
        let b0 = data[i] as u32;
        let b1 = if i + 1 < data.len() { data[i + 1] as u32 } else { 0 };
        let b2 = if i + 2 < data.len() { data[i + 2] as u32 } else { 0 };
        let n = (b0 << 16) | (b1 << 8) | b2;
        out.push(T[((n >> 18) & 63) as usize] as char);
        out.push(T[((n >> 12) & 63) as usize] as char);
        if i + 1 < data.len() {
            out.push(T[((n >> 6) & 63) as usize] as char);
        } else {
            out.push('=');
        }
        if i + 2 < data.len() {
            out.push(T[(n & 63) as usize] as char);
        } else {
            out.push('=');
        }
        i += 3;
    }
    out
}

fn base64_decode(s: &str) -> RtResult<Vec<u8>> {
    let mut vals = Vec::new();
    for c in s.chars() {
        if c.is_whitespace() {
            continue;
        }
        if c == '=' {
            vals.push(64u8);
        } else if c.is_ascii_uppercase() {
            vals.push(c as u8 - b'A');
        } else if c.is_ascii_lowercase() {
            vals.push(c as u8 - b'a' + 26);
        } else if c.is_ascii_digit() {
            vals.push(c as u8 - b'0' + 52);
        } else if c == '+' {
            vals.push(62);
        } else if c == '/' {
            vals.push(63);
        } else {
            return Err(range_error());
        }
    }
    if vals.len() % 4 != 0 {
        return Err(range_error());
    }
    let mut out = Vec::new();
    let mut i = 0;
    while i < vals.len() {
        let a = vals[i];
        let b = vals[i + 1];
        if a == 64 || b == 64 {
            return Err(range_error());
        }
        let c = vals[i + 2];
        let d = vals[i + 3];
        let n = ((a as u32) << 18)
            | ((b as u32) << 12)
            | ((c & 63) as u32) << 6
            | ((d & 63) as u32);
        out.push(((n >> 16) & 0xff) as u8);
        if c != 64 {
            out.push(((n >> 8) & 0xff) as u8);
        }
        if d != 64 {
            out.push((n & 0xff) as u8);
        }
        i += 4;
    }
    Ok(out)
}

fn builtin_bytes2bigint(args: &[Arg]) -> RtResult<Value> {
    need_args("bytes2BigInt", args, 1)?;
    let s = as_str(&val(args, 0)?)?;
    let a1 = if args.len() >= 2 {
        Some(val(args, 1)?)
    } else {
        None
    };
    let a1_is_endian = match &a1 {
        Some(Value::Enum(t, _)) => t == "endianness",
        Some(v) => matches!(as_str(v).as_deref(), Ok("BE") | Ok("LE")),
        None => false,
    };
    let signed = if a1_is_endian {
        false
    } else {
        match &a1 {
            Some(v) => {
                is_flag(v, "signedness", 1)
                    || as_str(v).map(|x| x == "SIGNED").unwrap_or(false)
            }
            None => false,
        }
    };
    let be = if a1_is_endian {
        match &a1 {
            Some(v) => {
                is_flag(v, "endianness", 1)
                    || as_str(v).map(|x| x == "BE").unwrap_or(false)
            }
            None => false,
        }
    } else if args.len() >= 3 {
        let a2 = val(args, 2)?;
        is_flag(&a2, "endianness", 1)
            || as_str(&a2).map(|x| x == "BE").unwrap_or(false)
    } else {
        false
    };
    let mut bytes: Vec<u8> = Vec::new();
    for c in s.chars() {
        let code = c as u32;
        if code > 255 {
            return Err(range_error());
        }
        bytes.push(code as u8);
    }
    if bytes.is_empty() {
        return Err(range_error());
    }
    let mut value = BigInt::from(0);
    if be {
        for b in &bytes {
            value = (value << 8) + BigInt::from(*b as u32);
        }
    } else {
        for (i, b) in bytes.iter().enumerate() {
            value += BigInt::from(*b as u32) << (8 * i);
        }
    }
    if signed && !bytes.is_empty() {
        let top = if be { bytes[0] } else { bytes[bytes.len() - 1] };
        if top & 0x80 != 0 {
            value -= BigInt::from(1) << (8 * bytes.len());
        }
    }
    Ok(Value::BigInt(value))
}

/// LEB128 decode (leb128.s7i): leb128ToInt / uLeb128ToInt with an
/// optional inout pos argument (1-based, updated in place).
fn builtin_leb128_to_int(args: &[Arg], unsigned: bool) -> RtResult<Value> {
    need_args("leb128ToInt", args, 1)?;
    let s = as_str(&val(args, 0)?)?;
    let chars: Vec<char> = s.chars().collect();
    let pos_cell = match args.get(1) {
        Some(Arg::Cell(c)) => Some(c.clone()),
        _ => None,
    };
    let mut pos: i64 = if args.len() >= 2 {
        as_int(&val(args, 1)?)?
    } else {
        1
    };
    let set_pos = |p: i64, cell: &Option<Cell>| {
        if let Some(c) = cell {
            *c.borrow_mut() = Value::Int(p);
        }
    };
    let mut result: i128 = 0;
    let mut lshift: i64 = 0;
    let byte_at = |pos: i64, chars: &Vec<char>| -> RtResult<i64> {
        if pos < 1 || pos as usize > chars.len() {
            return Err(index_error());
        }
        Ok(chars[(pos - 1) as usize] as i64)
    };
    let mut ch = byte_at(pos, &chars)?;
    while (128..=255).contains(&ch) {
        result += ((ch - 128) as i128) << lshift;
        lshift += 7;
        pos += 1;
        set_pos(pos, &pos_cell);
        ch = byte_at(pos, &chars)?;
    }
    if unsigned {
        if (0..=127).contains(&ch) {
            result += (ch as i128) << lshift;
        } else {
            set_pos(pos, &pos_cell);
            return Err(range_error());
        }
    } else if (0..=63).contains(&ch) {
        result += (ch as i128) << lshift;
    } else if (64..=127).contains(&ch) {
        if lshift == 0 {
            result = ch as i128 - 128;
        } else {
            result += (-2i128) << (lshift - 1);
            result += ((ch - 127) as i128) << lshift;
        }
    } else {
        set_pos(pos, &pos_cell);
        return Err(range_error());
    }
    pos += 1;
    set_pos(pos, &pos_cell);
    if result < i64::MIN as i128 || result > i64::MAX as i128 {
        return Err(Signal::exn("OVERFLOW_ERROR"));
    }
    Ok(Value::Int(result as i64))
}

/// LEB128 encode (leb128.s7i): leb128 / uLeb128.
fn builtin_leb128_encode(args: &[Arg], unsigned: bool) -> RtResult<Value> {
    need_args("leb128", args, 1)?;
    let mut number = as_int(&val(args, 0)?)?;
    let mut out = String::new();
    if unsigned {
        if number < 0 {
            return Err(range_error());
        }
        loop {
            let mut a_byte = number.rem_euclid(128);
            number >>= 7;
            if number != 0 {
                a_byte += 128;
            }
            out.push(char::from_u32(a_byte as u32).unwrap_or('\0'));
            if number == 0 {
                break;
            }
        }
    } else {
        let mut more = true;
        while more {
            let mut a_byte = number.rem_euclid(128);
            number >>= 7;
            if (number == 0 && a_byte < 0x40) || (number == -1 && a_byte >= 0x40) {
                more = false;
            } else {
                a_byte += 128;
            }
            out.push(char::from_u32(a_byte as u32).unwrap_or('\0'));
        }
    }
    Ok(Value::Str(out))
}

/// unionfnd.s7i disjoint-set operations on a unionfind struct
/// (items/ranks 1-based integer arrays plus ngroups), following
/// the reference algorithms including rank path compression.
fn builtin_unionfind(name: &str, args: &[Arg]) -> RtResult<Value> {
    need_args(name, args, 1)?;
    let uf_val = val(args, 0)?;
    let st = match &uf_val {
        Value::Struct(s) if s.borrow().type_name == "unionfind" => s.clone(),
        _ => return Err(type_error()),
    };
    let get_arr = |field: &str| -> RtResult<std::rc::Rc<std::cell::RefCell<crate::value::ArrayVal>>> {
        match field_get(&uf_val, field)? {
            Value::Array(a) => Ok(a),
            _ => Err(type_error()),
        }
    };
    let to_vec = |a: &crate::value::ArrayVal| -> Vec<i64> {
        a.elems
            .iter()
            .map(|c| as_int(&c.borrow()).unwrap_or(0))
            .collect()
    };
    let set_field = |field: &str, v: Value| {
        let mut b = st.borrow_mut();
        if let Some((_, c)) = b.fields.iter_mut().find(|(n, _)| n == field) {
            *c.borrow_mut() = v;
        } else {
            b.fields
                .push((field.to_string(), std::rc::Rc::new(std::cell::RefCell::new(v))));
        }
    };
    fn uf_rank(items: &[i64], ranks: &mut [i64], u: usize) -> RtResult<i64> {
        if u < 1 || u > items.len() {
            return Err(index_error());
        }
        if items[u - 1] as usize == u {
            Ok(ranks[u - 1])
        } else {
            let rp = uf_rank(items, ranks, items[u - 1] as usize)?;
            if ranks[u - 1] != rp {
                ranks[u - 1] = rp;
            }
            Ok(rp)
        }
    }
    fn uf_group(items: &[i64], u: i64) -> RtResult<i64> {
        if u < 1 || u as usize > items.len() {
            return Err(range_error());
        }
        let mut cur = u as usize;
        loop {
            let parent = items[cur - 1] as usize;
            if parent == cur {
                return Ok(cur as i64);
            }
            if parent < 1 || parent > items.len() {
                return Err(range_error());
            }
            cur = parent;
        }
    }
    match name {
        "init_unionfind" => {
            need_args(name, args, 2)?;
            let n = as_int(&val(args, 1)?)?;
            if n < 0 {
                return Err(range_error());
            }
            let items: Vec<Value> = (1..=n).map(Value::Int).collect();
            let ranks: Vec<Value> = vec![Value::Int(0); n as usize];
            set_field("items", new_array_val(1, items, "integer"));
            set_field("ranks", new_array_val(1, ranks, "integer"));
            set_field("ngroups", Value::Int(n));
            Ok(Value::Void)
        }
        "num_groups" => match field_get(&uf_val, "ngroups")? {
            Value::Int(n) => Ok(Value::Int(n)),
            _ => Err(type_error()),
        },
        "rank" => {
            need_args(name, args, 2)?;
            let u = as_int(&val(args, 1)?)?;
            let items_arr = get_arr("items")?;
            let ranks_arr = get_arr("ranks")?;
            let items = to_vec(&items_arr.borrow());
            let mut ranks = to_vec(&ranks_arr.borrow());
            if u < 1 || u as usize > items.len() {
                return Err(index_error());
            }
            let r = uf_rank(&items, &mut ranks, u as usize)?;
            for (i, v) in ranks.iter().enumerate() {
                *ranks_arr.borrow().elems[i].borrow_mut() = Value::Int(*v);
            }
            Ok(Value::Int(r))
        }
        "group" => {
            need_args(name, args, 2)?;
            let u = as_int(&val(args, 1)?)?;
            let items_arr = get_arr("items")?;
            let items = to_vec(&items_arr.borrow());
            Ok(Value::Int(uf_group(&items, u)?))
        }
        "is_connected" => {
            need_args(name, args, 3)?;
            let u = as_int(&val(args, 1)?)?;
            let v = as_int(&val(args, 2)?)?;
            let items_arr = get_arr("items")?;
            let items = to_vec(&items_arr.borrow());
            Ok(Value::Bool(uf_group(&items, u)? == uf_group(&items, v)?))
        }
        "union" => {
            need_args(name, args, 3)?;
            let u = as_int(&val(args, 1)?)?;
            let v = as_int(&val(args, 2)?)?;
            let items_arr = get_arr("items")?;
            let ranks_arr = get_arr("ranks")?;
            let mut items = to_vec(&items_arr.borrow());
            let mut ranks = to_vec(&ranks_arr.borrow());
            let u_lead = uf_group(&items, u)? as usize;
            let v_lead = uf_group(&items, v)? as usize;
            if u_lead != v_lead {
                let ru = uf_rank(&items, &mut ranks, u_lead)?;
                let rv = uf_rank(&items, &mut ranks, v_lead)?;
                if ru < rv {
                    items[u_lead - 1] = v_lead as i64;
                } else if rv < ru {
                    items[v_lead - 1] = u_lead as i64;
                } else {
                    ranks[u_lead - 1] += 1;
                    items[v_lead - 1] = u_lead as i64;
                }
                let ng = match field_get(&uf_val, "ngroups")? {
                    Value::Int(n) => n - 1,
                    _ => 0,
                };
                set_field("ngroups", Value::Int(ng));
            }
            for (i, v) in items.iter().enumerate() {
                *items_arr.borrow().elems[i].borrow_mut() = Value::Int(*v);
            }
            for (i, v) in ranks.iter().enumerate() {
                *ranks_arr.borrow().elems[i].borrow_mut() = Value::Int(*v);
            }
            Ok(Value::Void)
        }
        _ => Err(type_error()),
    }
}

fn builtin_bytes2int(args: &[Arg]) -> RtResult<Value> {
    need_args("bytes2Int", args, 1)?;
    let s = as_str(&val(args, 0)?)?;
    let signed = args
        .get(1)
        .map(|a| {
            is_flag(&a.read(), "signedness", 1)
                || as_str(&a.read()).map(|x| x == "SIGNED").unwrap_or(false)
        })
        .unwrap_or(false);
    let be = args
        .get(2)
        .map(|a| {
            is_flag(&a.read(), "endianness", 1)
                || as_str(&a.read()).map(|x| x == "BE").unwrap_or(false)
        })
        .unwrap_or(false);
    let mut bytes = Vec::new();
    for c in s.chars() {
        let code = c as u32;
        if code > 255 {
            return Err(range_error());
        }
        bytes.push(code as u8);
    }
    if bytes.is_empty() {
        return Err(range_error());
    }
    // Value-based conversion: leading sign/zero extension bytes are
    // fine as long as the value fits an integer; otherwise
    // RANGE_ERROR (matching the reference bytes2Int semantics).
    let mut value = BigInt::from(0);
    if be {
        for b in &bytes {
            value = (value << 8) + BigInt::from(*b as u32);
        }
    } else {
        for (i, b) in bytes.iter().enumerate() {
            value += BigInt::from(*b as u32) << (8 * i);
        }
    }
    if signed {
        let top = if be { bytes[0] } else { bytes[bytes.len() - 1] };
        if top & 0x80 != 0 {
            value -= BigInt::from(1) << (8 * bytes.len());
        }
    }
    match value.to_i64() {
        Some(v) => Ok(Value::Int(v)),
        None => Err(range_error()),
    }
}


// ---------------------------------------------------------------- wrinum.s7i equivalents
fn wrinum_0_to_9(number: i64, one: &str, five: &str, ten: &str) -> String {
    if number <= 3 {
        one.repeat(number.max(0) as usize)
    } else if number == 4 {
        format!("{}{}", one, five)
    } else if number <= 8 {
        format!("{}{}", five, one.repeat((number - 5).max(0) as usize))
    } else {
        format!("{}{}", one, ten)
    }
}

pub fn wrinum_roman(number: i64) -> String {
    let mut out = String::new();
    out.push_str(&wrinum_0_to_9(number / 1000, "M", "?", "?"));
    out.push_str(&wrinum_0_to_9((number / 100) % 10, "C", "D", "M"));
    out.push_str(&wrinum_0_to_9((number / 10) % 10, "X", "L", "C"));
    out.push_str(&wrinum_0_to_9(number % 10, "I", "V", "X"));
    out
}

const EN_0_19: [&str; 20] = [
    "zero", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine",
    "ten", "eleven", "twelve", "thirteen", "fourteen", "fifteen", "sixteen", "seventeen",
    "eighteen", "nineteen",
];
const EN_20_90: [&str; 8] = ["twenty", "thirty", "forty", "fifty", "sixty", "seventy", "eighty", "ninety"];
const DE_0_19: [&str; 20] = [
    "null", "eins", "zwei", "drei", "vier", "fuenf", "sechs", "sieben", "acht", "neun",
    "zehn", "elf", "zwoelf", "dreizehn", "vierzehn", "fuenfzehn", "sechzehn", "siebzehn",
    "achtzehn", "neunzehn",
];
const DE_0_9: [&str; 10] = ["", "ein", "zwei", "drei", "vier", "fuenf", "sechs", "sieben", "acht", "neun"];
const DE_20_90: [&str; 8] = ["zwanzig", "dreissig", "vierzig", "fuenfzig", "sechzig", "siebzig", "achzig", "neunzig"];

fn en_99(number: i64) -> String {
    if number < 20 {
        EN_0_19[number.max(0) as usize].to_string()
    } else {
        let mut s = EN_20_90[(number / 10 - 2).clamp(0, 7) as usize].to_string();
        if number % 10 != 0 {
            s.push_str(EN_0_19[(number % 10) as usize]);
        }
        s
    }
}
fn en_1e3(number: i64) -> String {
    let mut s = String::new();
    if number >= 100 {
        if number >= 200 {
            s.push_str(EN_0_19[(number / 100) as usize]);
        }
        s.push_str("hundred");
    }
    if number % 100 != 0 || number == 0 {
        if number >= 100 {
            s.push_str("and");
        }
        s.push_str(&en_99(number % 100));
    }
    s
}
fn en_1e6(number: i64) -> String {
    let mut s = String::new();
    if number >= 1000 {
        if number >= 2000 {
            s.push_str(&en_1e3(number / 1000));
        }
        s.push_str("thousand");
    }
    if number % 1000 != 0 || number == 0 {
        if number >= 1000 {
            s.push_str("and");
        }
        s.push_str(&en_1e3(number % 1000));
    }
    s
}
pub fn wrinum_english(number: i64) -> String {
    let mut s = String::new();
    if number >= 1_000_000 {
        if number < 2_000_000 {
            s.push_str("onemillion");
        } else {
            s.push_str(&en_1e3(number / 1_000_000));
            s.push_str("millions");
        }
    }
    if number % 1_000_000 != 0 || number == 0 {
        s.push_str(&en_1e6(number % 1_000_000));
    }
    s
}

fn de_99(number: i64) -> String {
    if number < 20 {
        DE_0_19[number.max(0) as usize].to_string()
    } else {
        let mut s = String::new();
        if number % 10 != 0 {
            s.push_str(DE_0_9[(number % 10) as usize]);
            s.push_str("und");
        }
        s.push_str(DE_20_90[(number / 10 - 2).clamp(0, 7) as usize]);
        s
    }
}
fn de_1e3(number: i64) -> String {
    let mut s = String::new();
    if number >= 100 {
        if number >= 200 {
            s.push_str(DE_0_9[(number / 100) as usize]);
        }
        s.push_str("hundert");
    }
    if number % 100 != 0 || number == 0 {
        if number >= 100 {
            s.push_str("und");
        }
        s.push_str(&de_99(number % 100));
    }
    s
}
fn de_1e6(number: i64) -> String {
    let mut s = String::new();
    if number >= 1000 {
        if number >= 2000 {
            s.push_str(&de_1e3(number / 1000));
        }
        s.push_str("tausend");
    }
    if number % 1000 != 0 || number == 0 {
        if number >= 1000 {
            s.push_str("und");
        }
        s.push_str(&de_1e3(number % 1000));
    }
    s
}
pub fn wrinum_german(number: i64) -> String {
    let mut s = String::new();
    if number >= 1_000_000 {
        if number < 2_000_000 {
            s.push_str("einemillion");
        } else {
            s.push_str(&de_1e3(number / 1_000_000));
            s.push_str("millionen");
        }
    }
    if number % 1_000_000 != 0 || number == 0 {
        s.push_str(&de_1e6(number % 1_000_000));
    }
    s
}

// Seed7 character literal formatting (literal(ch) / c_literal(ch)).
fn seed7_char_literal(c: char) -> String {
    let n = c as u32;
    match c {
        '\x07' => "'\\a'".to_string(),
        '\x08' => "'\\b'".to_string(),
        '\t' => "'\\t'".to_string(),
        '\n' => "'\\n'".to_string(),
        '\x0b' => "'\\v'".to_string(),
        '\x0c' => "'\\f'".to_string(),
        '\r' => "'\\r'".to_string(),
        '\x1b' => "'\\e'".to_string(),
        '"' => "'\\\"'".to_string(),
        '\\' => "'\\\\'".to_string(),
        '\'' => format!("'{}{}{}", '\'', '\\', '\''),
        _ if n >= 32 && n <= 126 => format!("'{}'", c),
        _ => format!("'\\{};'", n),
    }
}

fn c_literal_char(c: char) -> String {
    let n = c as u32;
    match c {
        '\x08' => "'\\b'".to_string(),
        '\t' => "'\\t'".to_string(),
        '\n' => "'\\n'".to_string(),
        '\x0c' => "'\\f'".to_string(),
        '\r' => "'\\r'".to_string(),
        '"' => "'\"'".to_string(),
        '\\' => "'\\\\'".to_string(),
        '\'' => format!("'{}{}{}", '\'', '\\', '\''),
        _ if n < 32 => format!("'\\{:03o}'", n),
        _ if n < 127 => format!("'{}'", c),
        _ => n.to_string(),
    }
}


fn float_decompose(x: f64) -> (f64, i64) {
    if x == 0.0 || !x.is_finite() {
        return (x, 0);
    }
    let neg = x < 0.0;
    let ax = x.abs();
    let bits = ax.to_bits();
    let exp_field = ((bits >> 52) & 0x7ff) as i64;
    let mant = bits & ((1u64 << 52) - 1);
    let (mut frac, exp);
    if exp_field == 0 {
        // subnormal
        let h = 63 - mant.leading_zeros() as i64; // 0..51
        frac = (mant as f64) / ((1u64 << (h as u32 + 1)) as f64);
        exp = h - 1073;
    } else {
        let raw_exp = exp_field - 1023;
        let m = mant | (1u64 << 52);
        frac = (m as f64) / 9007199254740992.0; // 2^53
        exp = raw_exp + 1;
    }
    if neg { frac = -frac; }
    (frac, exp)
}

pub fn make_float_elements(x: f64) -> Value {
    let (frac, exp) = float_decompose(x);
    let fields = vec![
        ("fraction".to_string(), Rc::new(RefCell::new(Value::Float(frac)))),
        ("exponent".to_string(), Rc::new(RefCell::new(Value::Int(exp)))),
    ];
    Value::Struct(Rc::new(RefCell::new(StructVal { type_name: "floatElements".to_string(), fields })))
}
