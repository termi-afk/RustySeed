//! Message digests and DES support.

use crate::value::*;
use md5::Md5;
use sha1::Sha1;
use sha2::{Digest, Sha224, Sha256, Sha384, Sha512};

pub fn bytes_to_latin1_string(bytes: &[u8]) -> String {
    bytes.iter().map(|&b| b as char).collect()
}

pub fn bytes_to_latin1_impl(bytes: &[u8]) -> String {
    bytes_to_latin1_string(bytes)
}

pub fn string_to_bytes(s: &str) -> RtResult<Vec<u8>> {
    let mut out = Vec::with_capacity(s.len());
    for c in s.chars() {
        let code = c as u32;
        if code > 255 {
            return Err(Signal::exn("RANGE_ERROR"));
        }
        out.push(code as u8);
    }
    Ok(out)
}

pub fn md5_raw(s: &str) -> RtResult<String> {
    let data = string_to_bytes(s)?;
    let mut h = Md5::new();
    h.update(&data);
    let out = h.finalize();
    Ok(bytes_to_latin1_string(&out))
}

pub fn sha1_raw(s: &str) -> RtResult<String> {
    let data = string_to_bytes(s)?;
    let mut h = Sha1::new();
    h.update(&data);
    let out = h.finalize();
    Ok(bytes_to_latin1_string(&out))
}

pub fn sha224_raw(s: &str) -> RtResult<String> {
    let data = string_to_bytes(s)?;
    let mut h = Sha224::new();
    h.update(&data);
    let out = h.finalize();
    Ok(bytes_to_latin1_string(&out))
}

pub fn sha256_raw(s: &str) -> RtResult<String> {
    let data = string_to_bytes(s)?;
    let mut h = Sha256::new();
    h.update(&data);
    let out = h.finalize();
    Ok(bytes_to_latin1_string(&out))
}

pub fn sha384_raw(s: &str) -> RtResult<String> {
    let data = string_to_bytes(s)?;
    let mut h = Sha384::new();
    h.update(&data);
    let out = h.finalize();
    Ok(bytes_to_latin1_string(&out))
}

pub fn sha512_raw(s: &str) -> RtResult<String> {
    let data = string_to_bytes(s)?;
    let mut h = Sha512::new();
    h.update(&data);
    let out = h.finalize();
    Ok(bytes_to_latin1_string(&out))
}

pub fn hex_encode(s: &str) -> RtResult<String> {
    let mut out = String::with_capacity(s.len() * 2);
    for c in s.chars() {
        let code = c as u32;
        if code > 255 {
            return Err(Signal::exn("RANGE_ERROR"));
        }
        out.push_str(&format!("{:02x}", code as u8));
    }
    Ok(out)
}

pub fn hex_decode(s: &str) -> RtResult<String> {
    let chars: Vec<char> = s.chars().collect();
    if chars.len() % 2 != 0 {
        return Err(Signal::exn("RANGE_ERROR"));
    }
    let mut out = String::new();
    let mut i = 0;
    while i < chars.len() {
        let hi = chars[i].to_digit(16).ok_or_else(|| Signal::exn("RANGE_ERROR"))?;
        let lo = chars[i + 1].to_digit(16).ok_or_else(|| Signal::exn("RANGE_ERROR"))?;
        out.push(char::from_u32(hi * 16 + lo).unwrap());
        i += 2;
    }
    Ok(out)
}

// ---------------------------------------------------------------------- DES

const PC1: [u8; 56] = [
    57, 49, 41, 33, 25, 17, 9, 1, 58, 50, 42, 34, 26, 18, 10, 2, 59, 51, 43, 35, 27, 19, 11, 3,
    60, 52, 44, 36, 63, 55, 47, 39, 31, 23, 15, 7, 62, 54, 46, 38, 30, 22, 14, 6, 61, 53, 45, 37,
    29, 21, 13, 5, 28, 20, 12, 4,
];
const PC2: [u8; 48] = [
    14, 17, 11, 24, 1, 5, 3, 28, 15, 6, 21, 10, 23, 19, 12, 4, 26, 8, 16, 7, 27, 20, 13, 2, 41, 52,
    31, 37, 47, 55, 30, 40, 51, 45, 33, 48, 44, 49, 39, 56, 34, 53, 46, 42, 50, 36, 29, 32,
];
const TOTROT: [u32; 16] = [1, 2, 4, 6, 8, 10, 12, 14, 15, 17, 19, 21, 23, 25, 27, 28];
const IP: [u8; 64] = [
    58, 50, 42, 34, 26, 18, 10, 2, 60, 52, 44, 36, 28, 20, 12, 4, 62, 54, 46, 38, 30, 22, 14, 6,
    64, 56, 48, 40, 32, 24, 16, 8, 57, 49, 41, 33, 25, 17, 9, 1, 59, 51, 43, 35, 27, 19, 11, 3,
    61, 53, 45, 37, 29, 21, 13, 5, 63, 55, 47, 39, 31, 23, 15, 7,
];
const FP: [u8; 64] = [
    40, 8, 48, 16, 56, 24, 64, 32, 39, 7, 47, 15, 55, 23, 63, 31, 38, 6, 46, 14, 54, 22, 62, 30,
    37, 5, 45, 13, 53, 21, 61, 29, 36, 4, 44, 12, 52, 20, 60, 28, 35, 3, 43, 11, 51, 19, 59, 27,
    34, 2, 42, 10, 50, 18, 58, 26, 33, 1, 41, 9, 49, 17, 57, 25,
];
const E_TABLE: [u8; 48] = [
    32, 1, 2, 3, 4, 5, 4, 5, 6, 7, 8, 9, 8, 9, 10, 11, 12, 13, 12, 13, 14, 15, 16, 17, 16, 17, 18,
    19, 20, 21, 20, 21, 22, 23, 24, 25, 24, 25, 26, 27, 28, 29, 28, 29, 30, 31, 32, 1,
];
const P_TABLE: [u8; 32] = [
    16, 7, 20, 21, 29, 12, 28, 17, 1, 15, 23, 26, 5, 18, 31, 10, 2, 8, 24, 14, 32, 27, 3, 9, 19,
    13, 30, 6, 22, 11, 4, 25,
];
const SBOX: [[u8; 64]; 8] = [
    [
        14, 4, 13, 1, 2, 15, 11, 8, 3, 10, 6, 12, 5, 9, 0, 7, 0, 15, 7, 4, 14, 2, 13, 1, 10, 6, 12,
        11, 9, 5, 3, 8, 4, 1, 14, 8, 13, 6, 2, 11, 15, 12, 9, 7, 3, 10, 5, 0, 15, 12, 8, 2, 4, 9,
        1, 7, 5, 11, 3, 14, 10, 0, 6, 13,
    ],
    [
        15, 1, 8, 14, 6, 11, 3, 4, 9, 7, 2, 13, 12, 0, 5, 10, 3, 13, 4, 7, 15, 2, 8, 14, 12, 0, 1,
        10, 6, 9, 11, 5, 0, 14, 7, 11, 10, 4, 13, 1, 5, 8, 12, 6, 9, 3, 2, 15, 13, 8, 10, 1, 3,
        15, 4, 2, 11, 6, 7, 12, 0, 5, 14, 9,
    ],
    [
        10, 0, 9, 14, 6, 3, 15, 5, 1, 13, 12, 7, 11, 4, 2, 8, 13, 7, 0, 9, 3, 4, 6, 10, 2, 8, 5,
        14, 12, 11, 15, 1, 13, 6, 4, 9, 8, 15, 3, 0, 11, 1, 2, 12, 5, 10, 14, 7, 1, 10, 13, 0, 6,
        9, 8, 7, 4, 15, 14, 3, 11, 5, 2, 12,
    ],
    [
        7, 13, 14, 3, 0, 6, 9, 10, 1, 2, 8, 5, 11, 12, 4, 15, 13, 8, 11, 5, 6, 15, 0, 3, 4, 7, 2,
        12, 1, 10, 14, 9, 10, 6, 9, 0, 12, 11, 7, 13, 15, 1, 3, 14, 5, 2, 8, 4, 3, 15, 0, 6, 10,
        1, 13, 8, 9, 4, 5, 11, 12, 7, 2, 14,
    ],
    [
        2, 12, 4, 1, 7, 10, 11, 6, 8, 5, 3, 15, 13, 0, 14, 9, 14, 11, 2, 12, 4, 7, 13, 1, 5, 0, 15,
        10, 3, 9, 8, 6, 4, 2, 1, 11, 10, 13, 7, 8, 15, 9, 12, 5, 6, 3, 0, 14, 11, 8, 12, 7, 1, 14,
        2, 13, 6, 15, 0, 9, 10, 4, 5, 3,
    ],
    [
        12, 1, 10, 15, 9, 2, 6, 8, 0, 13, 3, 4, 14, 7, 5, 11, 10, 15, 4, 2, 7, 12, 9, 5, 6, 1, 13,
        14, 0, 11, 3, 8, 9, 14, 15, 5, 2, 8, 12, 3, 7, 0, 4, 10, 1, 13, 11, 6, 4, 3, 2, 12, 9, 5,
        15, 10, 11, 14, 1, 7, 6, 0, 8, 13,
    ],
    [
        4, 11, 2, 14, 15, 0, 8, 13, 3, 12, 9, 7, 5, 10, 6, 1, 13, 0, 11, 7, 4, 9, 1, 10, 14, 3, 5,
        12, 2, 15, 8, 6, 1, 4, 11, 13, 12, 3, 7, 14, 10, 15, 6, 8, 0, 5, 9, 2, 6, 11, 13, 8, 1, 4,
        10, 7, 9, 5, 0, 15, 14, 2, 3, 12,
    ],
    [
        13, 2, 8, 4, 6, 15, 11, 1, 10, 9, 3, 14, 5, 0, 12, 7, 1, 15, 13, 8, 10, 3, 7, 4, 12, 5, 6,
        11, 0, 14, 9, 2, 7, 11, 4, 1, 9, 12, 14, 2, 0, 6, 10, 13, 15, 3, 5, 8, 2, 1, 14, 7, 4, 10,
        8, 13, 15, 12, 9, 0, 3, 5, 6, 11,
    ],
];

fn permute(input: u64, table: &[u8], in_bits: u32) -> u64 {
    let mut out = 0u64;
    for &pos in table {
        let bit = (input >> (in_bits - pos as u32)) & 1;
        out = (out << 1) | bit;
    }
    out
}

pub fn des_key_schedule(key: &[u8]) -> RtResult<Vec<u64>> {
    if key.len() != 8 {
        return Err(Signal::exn("RANGE_ERROR"));
    }
    let raw = u64::from_be_bytes([key[0], key[1], key[2], key[3], key[4], key[5], key[6], key[7]]);
    let pc1 = permute(raw, &PC1, 64);
    let mut c = ((pc1 >> 28) & 0x0fff_ffff) as u32;
    let mut d = (pc1 & 0x0fff_ffff) as u32;
    let mut subkeys = Vec::with_capacity(16);
    // Standard DES cumulative rotation amounts per round.
    const ROTATIONS: [u32; 16] = [1, 1, 2, 2, 2, 2, 2, 2, 1, 2, 2, 2, 2, 2, 2, 1];
    for rot in ROTATIONS.iter() {
        let r = *rot % 28;
        c = ((c << r) | (c >> (28 - r))) & 0x0fff_ffff;
        d = ((d << r) | (d >> (28 - r))) & 0x0fff_ffff;
        let cd = ((c as u64) << 28) | d as u64;
        let sk = permute(cd, &PC2, 56);
        subkeys.push(sk);
    }
    let _ = TOTROT;
    Ok(subkeys)
}

pub fn reverse_subkeys(sk: &[u64]) -> Vec<u64> {
    let mut v = sk.to_vec();
    v.reverse();
    v
}

pub fn des_process_block(subkeys: &[u64], block: &[u8]) -> RtResult<Vec<u8>> {
    if block.len() < 8 || subkeys.len() != 16 {
        return Err(Signal::exn("RANGE_ERROR"));
    }
    let data = u64::from_be_bytes([block[0], block[1], block[2], block[3], block[4], block[5], block[6], block[7]]);
    let ip = permute(data, &IP, 64);
    let mut left = ((ip >> 32) & 0xffff_ffff) as u32;
    let mut right = (ip & 0xffff_ffff) as u32;
    for sk in subkeys.iter() {
        let expanded = permute(right as u64, &E_TABLE, 32) ^ *sk;
        let mut s_out: u64 = 0;
        for i in 0..8 {
            let chunk = ((expanded >> (42 - 6 * i)) & 0x3f) as usize;
            let row = ((chunk & 0x20) >> 4) | (chunk & 0x01);
            let col = (chunk >> 1) & 0x0f;
            let val = SBOX[i][row * 16 + col] as u64;
            s_out = (s_out << 4) | val;
        }
        let f = permute(s_out, &P_TABLE, 32) as u32;
        let new_right = left ^ f;
        left = right;
        right = new_right;
    }
    let pre = ((right as u64) << 32) | left as u64;
    let out = permute(pre, &FP, 64);
    Ok(out.to_be_bytes().to_vec())
}

pub fn key_schedule_to_value(sk: &[u64]) -> Value {
    let elems: Vec<Value> = sk.iter().map(|&x| Value::Int(x as i64)).collect();
    new_array_val(1, elems, "desSubKey")
}

pub fn value_to_key_schedule(v: &Value) -> RtResult<Vec<u64>> {
    match v {
        Value::Array(a) => {
            let b = a.borrow();
            let mut out = Vec::with_capacity(b.elems.len());
            for c in b.elems.iter() {
                match &*c.borrow() {
                    Value::Int(n) => out.push(*n as u64),
                    Value::Bin64(n) => out.push(*n),
                    Value::Bin32(n) => out.push((*n as u32) as u64),
                    _ => return Err(Signal::exn("RANGE_ERROR")),
                }
            }
            Ok(out)
        }
        _ => Err(Signal::exn("RANGE_ERROR")),
    }
}
