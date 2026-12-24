//! Lexical diagnostics for parseStri: a port of the reference Seed7
//! scanner (scanner.c), literal scanner (literal.c) and number
//! literal scanner (numlit.c) error production, sufficient to fill
//! parseError records (errorType ordinal, file, line, column,
//! message, error line) the way the reference parser does for
//! lexical error categories. Parser-level (grammar) diagnostics are
//! not produced here.

include!("action_names.rs");

/// Names declared via `$ system "..."` in the reference libraries.
static KNOWN_SYSTEM_NAMES: &str = "assertion_error assign bigInteger char create database_error destroy dot empty expr f_param false file_error float flush graphic_error illegal_action in index_error integer main memory_error numeric_error ord overflow_error proc prot_outfile range_error string true value write writeln";

#[derive(Clone, Debug)]
pub struct DiagError {
    pub ord: i64,
    pub file_name: String,
    pub line: i64,
    pub col: i64,
    pub msg: String,
    pub error_line: String,
}

// errorType ordinals (progs.s7i declaration order)
pub const E_OUT_OF_HEAP_SPACE: i64 = 0;
pub const E_EOF_ENCOUNTERED: i64 = 1;
pub const E_CHAR_ILLEGAL: i64 = 2;
pub const E_UNCLOSED_COMMENT: i64 = 3;
pub const E_INCLUDE_FILE_NOT_FOUND: i64 = 4;
pub const E_WRONG_PATH_DELIMITER: i64 = 5;
pub const E_ESSENTIAL_INCLUDE_FAILED: i64 = 6;
pub const E_ILLEGALPRAGMA: i64 = 7;
pub const E_UNDEFINED_ACTION: i64 = 8;
pub const E_WRONGSYSTEM: i64 = 9;
pub const E_DOLLAR_VALUE_WRONG: i64 = 10;
pub const E_DOLLAR_TYPE_WRONG: i64 = 11;
pub const E_SYSTEM_MAIN_MISSING: i64 = 12;
pub const E_INTEGER_TOO_BIG: i64 = 13;
pub const E_NEGATIVE_EXPONENT: i64 = 14;
pub const E_DIGIT_EXPECTED: i64 = 15;
pub const E_INTEGER_WITH_EXPONENT_TOO_BIG: i64 = 16;
pub const E_BASE2TO36ALLOWED: i64 = 17;
pub const E_EXTENDED_DIGIT_EXPECTED: i64 = 18;
pub const E_ILLEGAL_BASED_DIGIT: i64 = 19;
pub const E_BASED_INTEGER_TOO_BIG: i64 = 20;
pub const E_APOSTROPHE_EXPECTED: i64 = 21;
pub const E_CHAR_EXCEEDS: i64 = 22;
pub const E_WRONG_QUOTATION_REPRESENTATION: i64 = 23;
pub const E_ILLEGAL_STRING_ESCAPE: i64 = 24;
pub const E_WRONG_NUMERICAL_ESCAPE: i64 = 25;
pub const E_NUMERICAL_ESCAPE_TOO_BIG: i64 = 26;
pub const E_WRONG_STRING_CONTINUATION: i64 = 27;
pub const E_STRING_EXCEEDS: i64 = 28;
pub const E_INTEGER_EXPECTED: i64 = 30;
pub const E_STRING_EXPECTED: i64 = 31;
pub const E_NAME_EXPECTED: i64 = 29;
pub const E_IDENT_EXPECTED: i64 = 32;
pub const E_OVERLONG_UTF8_ENCODING: i64 = 58;
pub const E_UTF16_SURROGATE_CHAR_FOUND: i64 = 59;
pub const E_CHAR_NOT_UNICODE: i64 = 60;
pub const E_UTF8_CONTINUATION_BYTE_EXPECTED: i64 = 61;
pub const E_UNEXPECTED_UTF8_CONTINUATION_BYTE: i64 = 62;
pub const E_SOLITARY_UTF8_START_BYTE: i64 = 63;
pub const E_UTF16_BYTE_ORDER_MARK_FOUND: i64 = 64;

#[derive(Clone, Copy, PartialEq)]
enum Class {
    Illegal,
    Letter,
    Digit,
    Special,
    Space,
    Underline,
    Sharp,
    Apostrophe,
    Quotation,
    LeftParen,
    Paren,
    Newline,
    Eof,
}

fn class_of(b: i32) -> Class {
    match b {
        -1 => Class::Eof,
        0x09 | 0x0D | 0x20 => Class::Space,
        0x0A => Class::Newline,
        0x5F => Class::Underline,
        0x23 => Class::Sharp,
        0x27 => Class::Apostrophe,
        0x22 => Class::Quotation,
        0x28 => Class::LeftParen,
        0x29 | 0x5B | 0x5D | 0x7B | 0x7D => Class::Paren,
        0x21..=0x2F | 0x3A..=0x40 | 0x5B..=0x60 | 0x7B..=0x7E => Class::Special,
        0x30..=0x39 => Class::Digit,
        0x41..=0x5A | 0x61..=0x7A => Class::Letter,
        _ => Class::Illegal,
    }
}

fn is_name_char(b: i32) -> bool {
    matches!(class_of(b), Class::Letter | Class::Digit | Class::Underline)
}

fn is_op_char(b: i32) -> bool {
    class_of(b) == Class::Special
}

fn no_escape_char(b: i32) -> bool {
    (0x20..=0x7E).contains(&b) && b != 0x5C && b != 0x22
}

fn std_comment_char(b: i32) -> bool {
    !matches!(b, 0x28 | 0x2A | 0x0A | -1)
}

struct Scanner {
    bytes: Vec<u8>,
    next: usize, // index of next unread byte (IN_FILE_TELL)
    ch: i32,     // current byte or -1 (EOF)
    line: i64,
    file_name: String,
    errors: Vec<DiagError>,
    stopped: bool,
    tokens_seen: usize,
    saw_main_system: bool,
}

#[derive(Clone, Debug, PartialEq)]
enum Tok {
    Name(String),
    Str(String),
    Num(NumKind, String),
    Chr(String),
    Other(String),
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum NumKind {
    Int(i64),
    BigInt,
    Float,
}

impl Scanner {
    fn new(bytes: Vec<u8>, file_name: String) -> Scanner {
        let mut sc = Scanner {
            bytes,
            next: 0,
            ch: -1,
            line: 1,
            file_name,
            errors: Vec::new(),
            stopped: false,
            tokens_seen: 0,
            saw_main_system: false,
        };
        sc.advance();
        sc
    }

    fn advance(&mut self) -> i32 {
        if self.next < self.bytes.len() {
            self.ch = self.bytes[self.next] as i32;
            self.next += 1;
        } else {
            self.ch = -1;
        }
        self.ch
    }

    fn tell(&self) -> i64 {
        self.next as i64
    }

    fn slice_text(&self, start: usize) -> String {
        let end = (self.next - 1).min(self.bytes.len());
        if end <= start {
            return String::new();
        }
        self.bytes[start..end].iter().map(|b| *b as char).collect()
    }

    fn line_start(&self, mut pos: i64) -> i64 {
        if pos > self.bytes.len() as i64 {
            pos = self.bytes.len() as i64;
        }
        // storeErrorLine searches the bytes before the current
        // character (tell-1), so a just-read '\n' does not count as
        // the line boundary.
        let mut i = pos - 2;
        while i >= 0 {
            if self.bytes[i as usize] == b'\n' {
                return i + 1;
            }
            i -= 1;
        }
        0
    }

    fn error_line_from(&self, start: i64) -> String {
        let s = start as usize;
        let mut end = s;
        while end < self.bytes.len() && self.bytes[end] != b'\n' {
            end += 1;
        }
        let mut slice = &self.bytes[s..end];
        if end < self.bytes.len() && !slice.is_empty() && slice[slice.len() - 1] == b'\r' {
            slice = &slice[..slice.len() - 1];
        }
        slice.iter().map(|b| *b as char).collect()
    }

    fn push_error(&mut self, ord: i64, msg: String) {
        let tell = self.tell();
        let ls = self.line_start(tell);
        let col = if ls < tell {
            tell - ls
        } else if ls == tell {
            1
        } else {
            0
        };
        let error_line = self.error_line_from(ls);
        self.errors.push(DiagError {
            ord,
            file_name: self.file_name.clone(),
            line: self.line,
            col,
            msg,
            error_line,
        });
    }

    fn err_warning(&mut self, ord: i64, msg: &str) {
        self.push_error(ord, msg.to_string());
    }

    fn push_error_obj(&mut self, ord: i64, msg: String) {
        // err_object style: line from the object, column 0.
        let tell = self.tell();
        let ls = self.line_start(tell);
        let error_line = self.error_line_from(ls);
        self.errors.push(DiagError {
            ord,
            file_name: self.file_name.clone(),
            line: self.line,
            col: 0,
            msg,
            error_line,
        });
    }

    fn priority_error(
        &mut self,
        tok: &Tok,
        dollar_syntax: bool,
        bracket_int: Option<&str>,
    ) {
        if dollar_syntax {
            self.push_error(
                E_INTEGER_EXPECTED,
                format!(
                    "Integer literal expected found {}",
                    symbol_display(tok)
                ),
            );
        } else {
            let disp = match bracket_int {
                Some(it) => {
                    let inner = match tok {
                        Tok::Name(n) => n.clone(),
                        _ => symbol_display(tok),
                    };
                    format!("\"({{{} [ {} ] }})\"", it, inner)
                }
                None => object_display(tok),
            };
            self.push_error_obj(
                E_INTEGER_EXPECTED,
                format!("Integer literal expected found {}", disp),
            );
        }
    }

    fn err_cchar(&mut self, ord: i64, character: i32) {
        let prefix = match ord {
            E_CHAR_ILLEGAL => "Illegal character in text \"",
            E_DIGIT_EXPECTED => "Digit expected found \"",
            E_EXTENDED_DIGIT_EXPECTED => "Extended digit expected found \"",
            E_APOSTROPHE_EXPECTED => "\"'\" expected found \"",
            E_WRONG_STRING_CONTINUATION => {
                "String continuations should end with \"\\\" not \""
            }
            E_WRONG_NUMERICAL_ESCAPE => {
                "Numerical escape sequences should end with \";\" not \""
            }
            E_ILLEGAL_STRING_ESCAPE => "Illegal string escape \"\\",
            E_UTF8_CONTINUATION_BYTE_EXPECTED => {
                "UTF-8 continuation byte expected found \""
            }
            E_UNEXPECTED_UTF8_CONTINUATION_BYTE => {
                "Unexpected UTF-8 continuation byte found \""
            }
            _ => "Undefined error",
        };
        let descr = if (0x20..=0x7E).contains(&character) {
            format!("{}\"", character as u8 as char)
        } else {
            format!("\\{};\" (U+{:04x})", character, character)
        };
        self.push_error(ord, format!("{}{}", prefix, descr));
    }

    fn err_char(&mut self, ord: i64, character: u32) {
        let prefix = match ord {
            E_CHAR_ILLEGAL => "Illegal character in text",
            E_OVERLONG_UTF8_ENCODING => "Overlong UTF-8 encoding used for character",
            E_UTF16_SURROGATE_CHAR_FOUND => {
                "UTF-16 surrogate character found in UTF-8 encoding"
            }
            E_CHAR_NOT_UNICODE => "Non Unicode character found",
            E_SOLITARY_UTF8_START_BYTE => "Solitary UTF-8 start byte found",
            E_UTF16_BYTE_ORDER_MARK_FOUND => "UTF-16 byte order mark found",
            _ => "Undefined error",
        };
        let descr = if (0x20..=0x7E).contains(&character) {
            format!(" \"{}\"", char::from_u32(character).unwrap_or('?'))
        } else {
            format!(" \"\\{};\" (U+{:04x})", character, character)
        };
        self.push_error(ord, format!("{}{}", prefix, descr));
    }

    fn err_at_line(&mut self, ord: i64, line_number: i64, msg: &str) {
        // storePositionedErrorLine: column 0, error line of that line.
        let mut start: i64 = 0;
        let mut l: i64 = 1;
        let mut i = 0usize;
        while l < line_number && i < self.bytes.len() {
            if self.bytes[i] == b'\n' {
                l += 1;
                start = i as i64 + 1;
            }
            i += 1;
        }
        let error_line = if l == line_number {
            self.error_line_from(start)
        } else {
            String::new()
        };
        self.errors.push(DiagError {
            ord,
            file_name: self.file_name.clone(),
            line: line_number,
            col: 0,
            msg: msg.to_string(),
            error_line,
        });
    }

    // ---- helpers mirroring infile macros ----
    fn skip_space(&mut self) {
        // SKIP_SPACE: advance while space/tab (ch is space/tab on entry
        // in C usage via do-while; callers use loop form here).
        while self.ch == 0x20 || self.ch == 0x09 {
            self.advance();
        }
    }

    fn skip_cr_sp(&mut self) -> i32 {
        // do-while: advance at least once, then while space/tab/CR.
        self.advance();
        while self.ch == 0x20 || self.ch == 0x09 || self.ch == 0x0D {
            self.advance();
        }
        self.ch
    }

    fn skip_to_nl(&mut self) -> i32 {
        loop {
            self.advance();
            if self.ch == 0x0A || self.ch == -1 {
                break;
            }
        }
        self.ch
    }

    // ---- utf8_char (literal.c) ----
    // ch holds the start byte on entry; on return ch is the first
    // byte after the sequence (or the offending byte).
    fn utf8_char(&mut self, character: i32) -> (u32, bool) {
        let mut result: u32;
        let mut valid = false;
        if character <= 0xDF {
            result = ((character & 0x1F) as u32) << 6;
            let c = self.advance();
            if (0x80..=0xBF).contains(&c) {
                result |= (c & 0x3F) as u32;
                self.advance();
                if result <= 0x9F {
                    if result <= 0x7F {
                        self.err_char(E_OVERLONG_UTF8_ENCODING, result);
                    } else {
                        self.err_char(E_CHAR_ILLEGAL, result);
                    }
                } else {
                    valid = true;
                }
            } else {
                result = 0xC0 | (result >> 6);
                self.err_char(E_SOLITARY_UTF8_START_BYTE, result);
            }
        } else if character <= 0xEF {
            result = ((character & 0x0F) as u32) << 12;
            let c = self.advance();
            if (0x80..=0xBF).contains(&c) {
                result |= ((c & 0x3F) as u32) << 6;
                let c2 = self.advance();
                if (0x80..=0xBF).contains(&c2) {
                    result |= (c2 & 0x3F) as u32;
                    self.advance();
                    if result <= 0x7FF {
                        self.err_char(E_OVERLONG_UTF8_ENCODING, result);
                    } else if (0xD800..=0xDFFF).contains(&result) {
                        self.err_char(E_UTF16_SURROGATE_CHAR_FOUND, result);
                    } else {
                        valid = true;
                    }
                } else {
                    self.err_cchar(E_UTF8_CONTINUATION_BYTE_EXPECTED, c2);
                    result = b'?' as u32;
                }
            } else {
                result = 0xE0 | (result >> 12);
                self.err_char(E_SOLITARY_UTF8_START_BYTE, result);
            }
        } else if character <= 0xF7 {
            result = ((character & 0x07) as u32) << 18;
            let c = self.advance();
            let mut ok = (0x80..=0xBF).contains(&c);
            if ok {
                result |= ((c & 0x3F) as u32) << 12;
                let c2 = self.advance();
                ok = (0x80..=0xBF).contains(&c2);
                if ok {
                    result |= ((c2 & 0x3F) as u32) << 6;
                    let c3 = self.advance();
                    ok = (0x80..=0xBF).contains(&c3);
                    if ok {
                        result |= (c3 & 0x3F) as u32;
                        self.advance();
                        if result <= 0xFFFF {
                            self.err_char(E_OVERLONG_UTF8_ENCODING, result);
                        } else if result > 0x10FFFF {
                            self.err_char(E_CHAR_NOT_UNICODE, result);
                        } else {
                            valid = true;
                        }
                    }
                }
            }
            if !ok {
                if (0x80..=0xBF).contains(&c) && self.ch >= 0 {
                    self.err_cchar(E_UTF8_CONTINUATION_BYTE_EXPECTED, self.ch);
                } else if (0x80..=0xBF).contains(&c) {
                    self.err_cchar(E_UTF8_CONTINUATION_BYTE_EXPECTED, self.ch);
                } else {
                    result = 0xF0 | (result >> 18);
                    self.err_char(E_SOLITARY_UTF8_START_BYTE, result);
                    return (result, false);
                }
                result = b'?' as u32;
            }
        } else if character <= 0xFB {
            result = ((character & 0x03) as u32) << 24;
            let mut bad: Option<i32> = None;
            let mut solitary = false;
            let c = self.advance();
            if !(0x80..=0xBF).contains(&c) {
                solitary = true;
            } else {
                result |= ((c & 0x3F) as u32) << 18;
                let c2 = self.advance();
                if !(0x80..=0xBF).contains(&c2) {
                    bad = Some(c2);
                } else {
                    result |= ((c2 & 0x3F) as u32) << 12;
                    let c3 = self.advance();
                    if !(0x80..=0xBF).contains(&c3) {
                        bad = Some(c3);
                    } else {
                        result |= ((c3 & 0x3F) as u32) << 6;
                        let c4 = self.advance();
                        if !(0x80..=0xBF).contains(&c4) {
                            bad = Some(c4);
                        } else {
                            result |= (c4 & 0x3F) as u32;
                            self.advance();
                            if result <= 0x1FFFFF {
                                self.err_char(E_OVERLONG_UTF8_ENCODING, result);
                            } else {
                                self.err_char(E_CHAR_NOT_UNICODE, result);
                            }
                        }
                    }
                }
            }
            if solitary {
                result = 0xF8 | (result >> 24);
                self.err_char(E_SOLITARY_UTF8_START_BYTE, result);
            } else if let Some(bc) = bad {
                self.err_cchar(E_UTF8_CONTINUATION_BYTE_EXPECTED, bc);
                result = b'?' as u32;
            }
        } else {
            result = ((character & 0x03) as u32) << 30;
            let mut bad: Option<i32> = None;
            let mut solitary = false;
            let c = self.advance();
            if !(0x80..=0xBF).contains(&c) {
                solitary = true;
            } else {
                result |= ((c & 0x3F) as u32) << 24;
                let c2 = self.advance();
                if !(0x80..=0xBF).contains(&c2) {
                    bad = Some(c2);
                } else {
                    result |= ((c2 & 0x3F) as u32) << 12;
                    let c3 = self.advance();
                    if !(0x80..=0xBF).contains(&c3) {
                        bad = Some(c3);
                    } else {
                        result |= ((c3 & 0x3F) as u32) << 6;
                        let c4 = self.advance();
                        if !(0x80..=0xBF).contains(&c4) {
                            bad = Some(c4);
                        } else {
                            result |= (c4 & 0x3F) as u32;
                            self.advance();
                            let c5 = self.advance();
                            if !(0x80..=0xBF).contains(&c5) {
                                bad = Some(c5);
                            } else {
                                result |= (c5 & 0x3F) as u32;
                                self.advance();
                                if result <= 0x3FFFFFF {
                                    self.err_char(E_OVERLONG_UTF8_ENCODING, result);
                                } else {
                                    self.err_char(E_CHAR_NOT_UNICODE, result);
                                }
                            }
                        }
                    }
                }
            }
            if solitary {
                result = 0xFC | (result >> 30);
                self.err_char(E_SOLITARY_UTF8_START_BYTE, result);
            } else if let Some(bc) = bad {
                self.err_cchar(E_UTF8_CONTINUATION_BYTE_EXPECTED, bc);
                result = b'?' as u32;
            }
        }
        (result, valid)
    }

    fn scan_byte_order_mark(&mut self) {
        if self.ch == 0xEF {
            let (cp, _) = self.utf8_char(self.ch);
            if cp != 0xFEFF {
                self.err_char(E_CHAR_ILLEGAL, cp);
                while class_of(self.ch) == Class::Illegal {
                    self.advance();
                }
            }
        } else if self.ch == 0xFE || self.ch == 0xFF {
            let first = self.ch as u32;
            self.advance();
            let second = if self.ch < 0 { 0 } else { self.ch as u32 };
            let cp = (first << 8) | second;
            if cp == 0xFEFF || cp == 0xFFFE {
                self.err_char(E_UTF16_BYTE_ORDER_MARK_FOUND, cp);
                self.stopped = true;
            } else {
                self.err_char(E_CHAR_ILLEGAL, cp >> 8);
                while class_of(self.ch) == Class::Illegal {
                    self.advance();
                }
            }
        }
    }

    fn scan_comment(&mut self) {
        let start_line = self.line;
        let mut counter: i32 = 1;
        self.advance();
        loop {
            while std_comment_char(self.ch) {
                self.advance();
            }
            if self.ch == 0x2A {
                self.advance();
                if self.ch == 0x29 {
                    counter -= 1;
                    self.advance();
                }
            } else if self.ch == 0x28 {
                self.advance();
                if self.ch == 0x2A {
                    counter += 1;
                    self.advance();
                }
            } else if self.ch == 0x0A {
                self.skip_cr_sp();
                self.line += 1;
            }
            if counter == 0 || self.ch == -1 {
                break;
            }
        }
        if counter != 0 {
            self.err_at_line(E_UNCLOSED_COMMENT, start_line, "Unclosed comment");
        }
    }

    fn scan_illegal(&mut self) {
        if (0xC0..=0xFF).contains(&self.ch) {
            let (cp, _) = self.utf8_char(self.ch);
            self.err_char(E_CHAR_ILLEGAL, cp);
            while class_of(self.ch) == Class::Illegal {
                self.advance();
            }
        } else {
            self.err_cchar(E_CHAR_ILLEGAL, self.ch);
            loop {
                self.advance();
                if !(class_of(self.ch) == Class::Illegal && self.ch < 0xC0) {
                    break;
                }
            }
        }
    }

    fn digit_value(b: i32) -> u32 {
        match b {
            0x30..=0x39 => (b - 0x30) as u32,
            0x41..=0x5A => (b - 0x41 + 10) as u32,
            0x61..=0x7A => (b - 0x61 + 10) as u32,
            _ => 0,
        }
    }

    fn read_decimal(&mut self, name: &mut String) {
        // ch currently holds the first digit on entry (C readDecimal
        // appends in_file.character first, then reads more digits).
        name.push(self.ch as u8 as char);
        loop {
            let c = self.advance();
            if class_of(c) == Class::Digit {
                name.push(c as u8 as char);
            } else {
                break;
            }
        }
    }

    fn decimal_value(&mut self, digits: &str) -> i64 {
        const MAX_DIV_10: u64 = (i64::MAX as u64) / 10;
        let mut too_big = false;
        let mut value: u64 = 0;
        for dc in digits.chars() {
            let digitval = dc as u64 - '0' as u64;
            if value > MAX_DIV_10 {
                too_big = true;
            } else {
                value = 10 * value + digitval;
            }
        }
        if too_big || value > i64::MAX as u64 {
            self.push_error(
                E_INTEGER_TOO_BIG,
                format!("Integer \"{}\" too big", digits),
            );
            0
        } else {
            value as i64
        }
    }

    fn based_value(&mut self, base: u32, digits: &str) -> i64 {
        let mut illegal = false;
        let mut too_big = false;
        let max_div_base = (i64::MAX as u64) / base as u64;
        let mut value: u64 = 0;
        for dc in digits.chars() {
            let digitval = Self::digit_value(dc as i32);
            if digitval >= base {
                if !illegal {
                    self.push_error(
                        E_ILLEGAL_BASED_DIGIT,
                        format!(
                            "Illegal digit \"{}\" in based integer \"{}#{}\"",
                            dc, base, digits
                        ),
                    );
                    illegal = true;
                }
            } else if value > max_div_base {
                too_big = true;
            } else {
                value = base as u64 * value + digitval as u64;
            }
        }
        if illegal {
            0
        } else if too_big || value > i64::MAX as u64 {
            self.push_error(
                E_BASED_INTEGER_TOO_BIG,
                format!("Based integer \"{}#{}\" too big", base, digits),
            );
            0
        } else {
            value as i64
        }
    }

    fn lit_number(&mut self) -> NumKind {
        let mut name = String::new();
        self.read_decimal(&mut name);
        if self.ch == 0x2E {
            // readFloat
            name.push('.');
            self.advance();
            if class_of(self.ch) == Class::Digit {
                self.read_decimal(&mut name);
                if self.ch == 0x45 || self.ch == 0x65 {
                    name.push(self.ch as u8 as char);
                    self.advance();
                    if self.ch == 0x2B || self.ch == 0x2D {
                        name.push(self.ch as u8 as char);
                        self.advance();
                    }
                    if class_of(self.ch) == Class::Digit {
                        let mut dummy = String::new();
                        self.read_decimal(&mut dummy);
                    } else {
                        self.err_cchar(E_DIGIT_EXPECTED, self.ch);
                    }
                }
            } else {
                self.err_cchar(E_DIGIT_EXPECTED, self.ch);
            }
            NumKind::Float
        } else if self.ch == 0x5F {
            // bigInteger suffix: consume '_', ch moves past it.
            self.advance();
            NumKind::BigInt
        } else {
            let mut number: i64 = self.decimal_value(&name);
            if self.ch == 0x23 {
                // '#': based integer
                let base0 = number as u32;
                let mut base = base0;
                if !(2..=36).contains(&base) {
                    self.push_error(
                        E_BASE2TO36ALLOWED,
                        format!("Integer base \"{}\" not between 2 and 36", base),
                    );
                    base = 36;
                }
                // readBased
                self.advance();
                let mut digits = String::new();
                let mut okay = true;
                if matches!(class_of(self.ch), Class::Digit | Class::Letter) {
                    while matches!(class_of(self.ch), Class::Digit | Class::Letter) {
                        digits.push(self.ch as u8 as char);
                        self.advance();
                    }
                } else {
                    self.err_cchar(E_EXTENDED_DIGIT_EXPECTED, self.ch);
                    okay = false;
                }
                if okay {
                    if self.ch == 0x5F {
                        // readBigBased: illegal digit check on digits,
                        // then consume the '_' (C advances past it first).
                        self.advance();
                        let mut illegal = false;
                        for dc in digits.chars() {
                            if Self::digit_value(dc as i32) >= base && !illegal {
                                self.push_error(
                                    E_ILLEGAL_BASED_DIGIT,
                                    format!(
                                        "Illegal digit \"{}\" in based integer \"{}#{}\"",
                                        dc, base, digits
                                    ),
                                );
                                illegal = true;
                            }
                        }
                        NumKind::BigInt
                    } else {
                        let v = self.based_value(base, &digits);
                        NumKind::Int(v)
                    }
                } else {
                    NumKind::Int(0)
                }
            } else if self.ch == 0x45 || self.ch == 0x65 {
                // intExponent
                let orig = number;
                self.advance();
                if self.ch == 0x2B {
                    self.advance();
                } else if self.ch == 0x2D {
                    self.err_warning(
                        E_NEGATIVE_EXPONENT,
                        "Negative exponent in integer literal",
                    );
                    number = 0;
                    self.advance();
                }
                if class_of(self.ch) == Class::Digit {
                    let mut exp_name = String::new();
                    self.read_decimal(&mut exp_name);
                    if number != 0 {
                        let mut exponent = self.decimal_value(&exp_name);
                        while exponent > 0 {
                            exponent -= 1;
                            if number as u64 <= (i64::MAX as u64) / 10 {
                                number *= 10;
                            } else {
                                self.push_error(
                                    E_INTEGER_WITH_EXPONENT_TOO_BIG,
                                    format!(
                                        "Integer \"{}E{}\" too big",
                                        orig, exp_name
                                    ),
                                );
                                exponent = 0;
                                number = 0;
                            }
                        }
                    }
                } else {
                    self.err_cchar(E_DIGIT_EXPECTED, self.ch);
                    number = 0;
                }
                NumKind::Int(number)
            } else {
                NumKind::Int(number)
            }
        }
    }

    fn skip_lines(&mut self) -> i32 {
        loop {
            let c = self.skip_cr_sp();
            if c == 0x23 {
                self.skip_to_nl();
            }
            self.line += 1;
            if self.ch != 0x0A {
                break;
            }
        }
        if self.ch == 0x5C {
            self.advance()
        } else if self.ch == -1 {
            self.err_warning(
                E_WRONG_STRING_CONTINUATION,
                "String continuations should end with \"\\\" not EOF",
            );
            self.ch
        } else {
            let c = self.ch;
            self.err_cchar(E_WRONG_STRING_CONTINUATION, c);
            if c == 0x22 {
                self.advance();
            }
            self.ch
        }
    }

    // Returns (appended_char, new_position). Mirrors escape_sequence:
    // on entry ch is the char after the backslash? C: escape_sequence
    // calls next_character() first -- here ch is '\\' on entry.
    fn escape_sequence(&mut self, position: usize) -> (Option<char>, usize) {
        let mut character = self.advance();
        if character == 0x0A {
            self.skip_lines();
            return (None, position);
        }
        if character == 0x20 || character == 0x09 || character == 0x0D {
            self.skip_cr_sp();
            if self.ch == 0x23 {
                self.skip_to_nl();
            }
            if self.ch == 0x0A {
                self.skip_lines();
            } else if self.ch == 0x5C {
                self.advance();
            } else if self.ch == -1 {
                self.err_warning(
                    E_WRONG_STRING_CONTINUATION,
                    "String continuations should end with \"\\\" not EOF",
                );
            } else {
                let c = self.ch;
                self.err_cchar(E_WRONG_STRING_CONTINUATION, c);
            }
            return (None, position);
        }
        if class_of(character) == Class::Digit {
            // ch already holds the digit (advance moved to it).
            let tok_start = self.next - 1;
            let kind = self.lit_number();
            let tok_text = self.slice_text(tok_start);
            let (mut char_value, mut newpos) = (0u32, position);
            match kind {
                NumKind::Int(v) => {
                    if v > 2147483647 {
                        self.push_error(
                            E_NUMERICAL_ESCAPE_TOO_BIG,
                            format!(
                                "The numerical escape sequence \"\\{};\" is too big",
                                v
                            ),
                        );
                        char_value = 0x20;
                    } else {
                        char_value = v as u32;
                    }
                }
                _ => {
                    self.push_error(
                        E_INTEGER_EXPECTED,
                        format!(
                            "Integer literal expected found \"{}\"",
                            tok_text
                        ),
                    );
                    char_value = 0x20;
                }
            }
            let _ = &mut newpos;
            if self.ch != 0x3B {
                if self.ch == 0x5C {
                    self.err_cchar(E_WRONG_NUMERICAL_ESCAPE, 0x5C);
                    character = self.advance();
                } else if self.ch == -1 {
                    self.err_warning(
                        E_WRONG_NUMERICAL_ESCAPE,
                        "Numerical escape sequences should end with \";\" not EOF",
                    );
                    character = -1;
                } else {
                    let c = self.ch;
                    self.err_cchar(E_WRONG_NUMERICAL_ESCAPE, c);
                    character = c;
                }
            } else {
                character = self.advance();
            }
            let c = char::from_u32(char_value).unwrap_or(' ');
            (Some(c), position + 1)
        } else if character != -1 {
            let char_value: u32 = if (0x22..=0x76).contains(&character) {
                let v = esc_tab_value(character);
                if v == 0x20 {
                    self.err_cchar(E_ILLEGAL_STRING_ESCAPE, character);
                }
                v
            } else {
                self.err_cchar(E_ILLEGAL_STRING_ESCAPE, character);
                0x20
            };
            let c = char::from_u32(char_value).unwrap_or(' ');
            self.advance();
            (Some(c), position + 1)
        } else {
            self.err_warning(
                E_WRONG_STRING_CONTINUATION,
                "String continuations should end with \"\\\" not EOF",
            );
            (None, position)
        }
    }

    fn lit_char(&mut self) -> Tok {
        // ch is '\'' on entry.
        self.advance();
        if self.ch == 0x0A || self.ch == 0x0D || self.ch == -1 {
            self.err_warning(
                E_CHAR_EXCEEDS,
                "Character literal exceeds source line",
            );
            return Tok::Other(String::new());
        }
        let mut position = 0usize;
        let mut char_value: i32 = 0x20;
        if self.ch == 0x5C {
            loop {
                let (c, np) = self.escape_sequence(position);
                if let Some(c) = c {
                    char_value = c as i32;
                }
                position = np;
                if !(position == 0 && self.ch == 0x5C) {
                    break;
                }
            }
        }
        if position == 0 {
            if (0x20..=0x7E).contains(&self.ch) {
                char_value = self.ch;
                self.advance();
            } else if (0xC0..=0xFF).contains(&self.ch) {
                let (cp, _) = self.utf8_char(self.ch);
                char_value = cp as i32;
            } else {
                if (0x80..=0xBF).contains(&self.ch) {
                    self.err_cchar(E_UNEXPECTED_UTF8_CONTINUATION_BYTE, self.ch);
                } else {
                    self.err_cchar(E_CHAR_ILLEGAL, self.ch);
                }
                char_value = 0x20;
                self.advance();
            }
        }
        if self.ch != 0x27 {
            if self.ch == 0x0A || self.ch == 0x0D || self.ch == -1 {
                self.err_warning(
                    E_CHAR_EXCEEDS,
                    "Character literal exceeds source line",
                );
            } else {
                self.err_cchar(E_APOSTROPHE_EXPECTED, self.ch);
                // C recovery skips to next apostrophe unless the char
                // itself was a plain apostrophe (position == 0).
                let skip = char_value != 0x27 || position != 0;
                if skip {
                    loop {
                        self.advance();
                        if self.ch == 0x27 || self.ch == 0x0A || self.ch == 0x0D || self.ch == -1 {
                            break;
                        }
                    }
                    if self.ch == 0x27 {
                        self.advance();
                    }
                }
            }
        } else {
            self.advance();
        }
        Tok::Other(String::new())
    }

    fn lit_string(&mut self) -> Tok {
        // ch is '"' on entry.
        let mut value = String::new();
        let mut character = self.advance();
        let mut reading = true;
        while reading {
            while no_escape_char(character) {
                value.push(character as u8 as char);
                character = self.advance();
            }
            if character == 0x22 {
                character = self.advance();
                if character == 0x22 {
                    self.err_warning(
                        E_WRONG_QUOTATION_REPRESENTATION,
                        "Use \\\" instead of \"\" to represent \" in a string",
                    );
                    value.push('"');
                    character = self.advance();
                } else {
                    reading = false;
                }
            } else if character == 0x5C {
                let (c, _) = self.escape_sequence(0);
                if let Some(c) = c {
                    value.push(c);
                }
                character = self.ch;
            } else if (0xC0..=0xFF).contains(&character) {
                let (cp, _) = self.utf8_char(character);
                value.push(char::from_u32(cp).unwrap_or(' '));
                character = self.ch;
            } else if character == 0x0A || character == 0x0D || character == -1 {
                self.err_warning(E_STRING_EXCEEDS, "String literal exceeds source line");
                reading = false;
            } else {
                if (0x80..=0xBF).contains(&character) {
                    self.err_cchar(E_UNEXPECTED_UTF8_CONTINUATION_BYTE, character);
                } else {
                    self.err_cchar(E_CHAR_ILLEGAL, character);
                }
                loop {
                    value.push(character as u8 as char);
                    character = self.advance();
                    if class_of(character) != Class::Illegal {
                        break;
                    }
                }
            }
        }
        Tok::Str(value)
    }

    fn chr_is_letter(cp: u32) -> bool {
        char::from_u32(cp).map(|c| c.is_alphabetic()).unwrap_or(false)
    }

    // Scan a name starting at ch (letter, '_' or UTF-8 start byte).
    fn scan_name(&mut self) -> Tok {
        let mut name = String::new();
        let mut saw = false;
        loop {
            if (0xC0..=0xFF).contains(&self.ch) {
                let start_next = self.next - 1;
                let (cp, valid) = self.utf8_char(self.ch);
                if valid && Self::chr_is_letter(cp) {
                    name.push(char::from_u32(cp).unwrap_or(' '));
                    saw = true;
                    continue;
                }
                if !saw {
                    // scan_symbol_utf8 with position == 0: illegal char
                    // error (already recorded by utf8_char for invalid
                    // encodings; for valid-but-non-letter codepoints
                    // record CHAR_ILLEGAL here).
                    if valid {
                        self.err_char(E_CHAR_ILLEGAL, cp);
                    }
                    return Tok::Other(String::new());
                }
                // Name ends before this sequence; rewind so the outer
                // loop rescans it as its own symbol.
                self.next = start_next + 1;
                self.ch = self.bytes[start_next] as i32;
                break;
            } else if is_name_char(self.ch) {
                name.push(self.ch as u8 as char);
                saw = true;
                self.advance();
            } else {
                break;
            }
        }
        if saw {
            Tok::Name(name)
        } else {
            Tok::Other(String::new())
        }
    }

    fn run(&mut self, include_dirs: &[String], depth: usize) {
        self.scan_byte_order_mark();
        if self.stopped {
            return;
        }
        let mut prev: Vec<Tok> = Vec::new();
        let mut pending_pragma: Option<String> = None;
        let mut pending_ident_error: Option<String> = None;
        let mut in_syntax_decl = false;
        let mut dollar_syntax = false;
        let mut pending_arrow: Option<bool> = None;
        let mut after_left_int: Option<String> = None;
        let mut pending_bracket: Option<String> = None;
        loop {
            // scan_symbol prologue: skip space/tab; newline handling.
            loop {
                if self.ch == 0x20 || self.ch == 0x09 {
                    self.skip_space();
                    continue;
                }
                if self.ch == 0x0D {
                    self.advance();
                    continue;
                }
                if self.ch == 0x0A {
                    self.skip_cr_sp();
                    self.line += 1;
                    continue;
                }
                break;
            }
            let tok_start = self.next - 1;
            let tok = match class_of(self.ch) {
                Class::Eof => break,
                Class::Letter | Class::Underline => self.scan_name(),
                Class::Digit => {
                    let kind = self.lit_number();
                    Tok::Num(kind, self.slice_text(tok_start))
                }
                Class::Apostrophe => {
                    self.lit_char();
                    Tok::Chr(self.slice_text(tok_start))
                }
                Class::Quotation => self.lit_string(),
                Class::Sharp => {
                    self.skip_to_nl();
                    continue;
                }
                Class::LeftParen => {
                    self.advance();
                    if self.ch == 0x2A {
                        self.scan_comment();
                        continue;
                    }
                    Tok::Other("(".to_string())
                }
                Class::Paren => {
                    let pc = self.ch as u8 as char;
                    self.advance();
                    Tok::Other(pc.to_string())
                }
                Class::Special => {
                    let mut s = String::new();
                    while is_op_char(self.ch) {
                        s.push(self.ch as u8 as char);
                        self.advance();
                    }
                    Tok::Name(format!("\0{}", s))
                }
                Class::Illegal => {
                    if (0xC0..=0xFF).contains(&self.ch) {
                        // scan_symbol_utf8 at position 0 (scan_name
                        // handles both letter and illegal cases).
                        self.scan_name()
                    } else {
                        self.scan_illegal();
                        Tok::Other(String::new())
                    }
                }
                Class::Space | Class::Newline => continue,
            };
            if self.stopped {
                break;
            }
            self.tokens_seen += 1;
            // $system "name" validation (WRONGSYSTEM), reported right
            // after the string literal token is scanned.
            if let Tok::Str(sname) = &tok {
                if sname == "main"
                    && prev.len() >= 2
                    && prev[prev.len() - 1] == Tok::Name("system".to_string())
                    && prev[prev.len() - 2] == Tok::Name("\0$".to_string())
                {
                    self.saw_main_system = true;
                }
                if prev.len() >= 2
                    && prev[prev.len() - 1] == Tok::Name("system".to_string())
                    && prev[prev.len() - 2] == Tok::Name("\0$".to_string())
                    && !KNOWN_SYSTEM_NAMES.split_whitespace().any(|x| x == sname.as_str())
                {
                    self.push_error(
                        E_WRONGSYSTEM,
                        format!(
                            "Illegal system declaration {}",
                            crate::builtins::literal_escape_str(sname)
                        ),
                    );
                }
            }
            // Inside a $ syntax declaration, '$' tokens are syntax
            // placeholders, not pragma starts. A bare `syntax` statement
            // (without $) also opens a syntax declaration.
            if tok == Tok::Name("\0;".to_string()) {
                in_syntax_decl = false;
                dollar_syntax = false;
                pending_arrow = None;
                after_left_int = None;
                pending_bracket = None;
            } else if !prev.is_empty()
                && prev[prev.len() - 1] == Tok::Name("\0$".to_string())
                && tok == Tok::Name("syntax".to_string())
            {
                in_syntax_decl = true;
                dollar_syntax = true;
            } else if (prev.is_empty()
                || prev[prev.len() - 1] == Tok::Name("\0;".to_string()))
                && tok == Tok::Name("syntax".to_string())
            {
                in_syntax_decl = true;
                dollar_syntax = false;
            }
            // $syntax priority checks: `-> TOKEN` and `<- INT[TOKEN]`
            // expect integer literals.
            if in_syntax_decl {
                let after_is = !prev.is_empty()
                    && prev[prev.len() - 1] == Tok::Name("is".to_string());
                if after_is && tok == Tok::Name("\0->".to_string()) {
                    pending_arrow = Some(true);
                } else if after_is && tok == Tok::Name("\0<-".to_string()) {
                    pending_arrow = Some(false);
                } else if pending_arrow == Some(true) {
                    pending_arrow = None;
                    if !matches!(tok, Tok::Num(NumKind::Int(_), _)) {
                        self.priority_error(&tok, dollar_syntax, None);
                    }
                } else if pending_arrow == Some(false) {
                    pending_arrow = None;
                    match &tok {
                        Tok::Num(NumKind::Int(_), t) => {
                            after_left_int = Some(t.clone());
                        }
                        _ => self.priority_error(&tok, dollar_syntax, None),
                    }
                } else if after_left_int.is_some() {
                    if tok == Tok::Other("[".to_string()) {
                        pending_bracket = after_left_int.take();
                    } else {
                        after_left_int = None;
                    }
                } else if pending_bracket.is_some() {
                    let int_text = pending_bracket.take().unwrap();
                    if !matches!(tok, Tok::Num(NumKind::Int(_), _)) {
                        self.priority_error(&tok, dollar_syntax, Some(&int_text));
                    }
                }
            }
            // Pragma handling ($ name ...), mirroring processPragma.
            if let Some(pname) = pending_pragma.take() {
                let allowed: &[&str] = match pname.as_str() {
                    "info" => &["on", "off"],
                    "names" => &["unicode", "ascii"],
                    _ => &[],
                };
                if pname == "trace" {
                    if !matches!(tok, Tok::Str(_)) {
                        self.push_error(
                            E_STRING_EXPECTED,
                            format!(
                                "String literal expected found {}",
                                symbol_display(&tok)
                            ),
                        );
                    }
                } else {
                    let ok = matches!(&tok, Tok::Name(n) if allowed.contains(&n.as_str()));
                    if !ok {
                        self.push_error(
                            E_ILLEGALPRAGMA,
                            format!(
                                "Illegal parameter {} in pragma \"{}\"",
                                symbol_display(&tok),
                                pname
                            ),
                        );
                    }
                }
            } else if !in_syntax_decl
                && prev.len() >= 2
                && matches!(&prev[prev.len() - 1], Tok::Name(n) if ["system", "include", "library", "message", "trace", "action"].contains(&n.as_str()))
                && (prev[prev.len() - 2] == Tok::Name("\0$".to_string())
                    || prev[prev.len() - 1] == Tok::Name("include".to_string()))
                && !matches!(tok, Tok::Str(_))
                && !(matches!(&prev[prev.len() - 1], Tok::Name(n) if n == "action" || n == "include")
                    && tok == Tok::Other("(".to_string()))
            {
                self.push_error(
                    E_STRING_EXPECTED,
                    format!(
                        "String literal expected found {}",
                        symbol_display(&tok)
                    ),
                );
            } else if !in_syntax_decl
                && !prev.is_empty()
                && prev[prev.len() - 1] == Tok::Name("\0$".to_string())
            {
                let before_dollar = if prev.len() >= 2 {
                    prev[prev.len() - 2].clone()
                } else {
                    Tok::Other(String::new())
                };
                if before_dollar == Tok::Name("is".to_string()) {
                    let ok = matches!(&tok, Tok::Name(n) if ["newtype", "subtype", "func", "enumlit", "action"].contains(&n.as_str()));
                    if !ok {
                        self.push_error(
                            E_DOLLAR_VALUE_WRONG,
                            format!(
                                "\"newtype\", \"subtype\", \"func\", \"enumlit\" or \"action\" expected found {}",
                                symbol_display(&tok)
                            ),
                        );
                    }
                } else if before_dollar == Tok::Name("const".to_string()) {
                    let ok =
                        matches!(&tok, Tok::Name(n) if n == "func" || n == "type");
                    if !ok {
                        self.push_error(
                            E_DOLLAR_TYPE_WRONG,
                            format!(
                                "\"func\" or \"type\" expected found {}",
                                symbol_display(&tok)
                            ),
                        );
                    }
                } else {
                match &tok {
                    Tok::Name(n) if !n.starts_with('\0') => match n.as_str() {
                        "info" | "names" | "trace" => {
                            pending_pragma = Some(n.clone());
                        }
                        "include" | "library" | "message" | "decls" | "syntax"
                        | "system" | "const" | "type" | "func" | "proc" | "var"
                        | "newtype" | "subtype" | "enumlit" | "action" | "ref"
                        | "varfunc" => {}
                        _ => {
                            self.push_error(
                                E_ILLEGALPRAGMA,
                                format!("Illegal pragma \"{}\"", n),
                            );
                        }
                    },
                    _ => {
                        // NAME_EXPECTED is only reported for a '$' at
                        // statement start; mid-declaration '$' symbols
                        // (system declarations) are not pragmas.
                        let at_stmt_start = prev.len() < 2
                            || prev[prev.len() - 2] == Tok::Name("\0;".to_string());
                        if at_stmt_start {
                            self.push_error(
                                E_NAME_EXPECTED,
                                format!(
                                    "Name expected found {}",
                                    symbol_display(&tok)
                                ),
                            );
                        }
                    }
                }
                }
            }
            // IDENT_EXPECTED: literal where a declaration name or a
            // $syntax dot-expression identifier is required. Reported
            // when the terminating ';' is scanned.
            if pending_ident_error.is_none() {
                let is_literal =
                    matches!(tok, Tok::Num(_, _) | Tok::Chr(_) | Tok::Str(_));
                if is_literal
                    && prev.last() == Some(&Tok::Name("\0:".to_string()))
                {
                    let mut stmt_start = 0usize;
                    for (i, t) in prev.iter().enumerate() {
                        if *t == Tok::Name("\0;".to_string()) {
                            stmt_start = i + 1;
                        }
                    }
                    let first = prev.get(stmt_start);
                    let decl_kw = matches!(first, Some(Tok::Name(n)) if n == "const" || n == "var");
                    let dollar_const = matches!(first, Some(Tok::Name(n)) if n == "\0$")
                        && matches!(prev.get(stmt_start + 1), Some(Tok::Name(n)) if n == "const");
                    if decl_kw || dollar_const {
                        pending_ident_error = Some(format!(
                            "Identifier expected found {}",
                            ident_expected_display(&tok)
                        ));
                    }
                }
                if pending_ident_error.is_none()
                    && in_syntax_decl
                    && prev.last() == Some(&Tok::Name("\0:".to_string()))
                    && matches!(tok, Tok::Num(_, _))
                {
                    pending_ident_error = Some(format!(
                        "Identifier expected found {}",
                        ident_expected_display(&tok)
                    ));
                }
                if pending_ident_error.is_none()
                    && in_syntax_decl
                    && prev.last() == Some(&Tok::Name("\0.".to_string()))
                {
                    if let Tok::Num(_, t) = &tok {
                        pending_ident_error = Some(format!(
                            "Identifier expected found \"{}\"",
                            t
                        ));
                    }
                }
            }
            if tok == Tok::Name("\0;".to_string()) {
                if let Some(msg) = pending_ident_error.take() {
                    self.push_error(E_IDENT_EXPECTED, msg);
                }
            }
            // Include directive detection on the token stream:
            //   $ include "name" ;   or   include "name" ;
            // Fires when the terminating ';' has been scanned (the
            // reference reports include errors at that position).
            let mut include_name: Option<(String, bool)> = None;
            let mut library_name: Option<String> = None;
            if tok == Tok::Name("\0;".to_string()) && prev.len() >= 2 {
                let last_two = &prev[prev.len() - 2..];
                match (&last_two[0], &last_two[1]) {
                    (Tok::Name(n), Tok::Str(s)) if n == "include" => {
                        let essential = prev.len() >= 3
                            && prev[prev.len() - 3] == Tok::Name("\0$".to_string());
                        include_name = Some((s.clone(), essential));
                    }
                    (Tok::Name(n), Tok::Str(s))
                        if n == "library"
                            && prev.len() >= 3
                            && prev[prev.len() - 3] == Tok::Name("\0$".to_string()) =>
                    {
                        library_name = Some(s.clone());
                    }
                    (Tok::Name(n), Tok::Str(s))
                        if n == "action"
                            && prev.len() >= 3
                            && prev[prev.len() - 3] == Tok::Name("\0$".to_string()) =>
                    {
                        if !KNOWN_ACTIONS.split_whitespace().any(|a| a == s.as_str()) {
                            self.push_error(
                                E_UNDEFINED_ACTION,
                                format!(
                                    "Undefined action {}",
                                    crate::builtins::literal_escape_str(s)
                                ),
                            );
                        }
                    }
                    _ => {}
                }
            }
            prev.push(tok.clone());
            if prev.len() > 10 {
                prev.remove(0);
            }
            if let Some((fname, essential)) = include_name {
                self.handle_include(fname, essential, include_dirs, depth);
                prev.clear();
            } else if let Some(fname) = library_name {
                if fname.contains('\\') {
                    self.push_error(
                        E_WRONG_PATH_DELIMITER,
                        "Use / instead of \\ as path delimiter".to_string(),
                    );
                }
                prev.clear();
            }
        }
        if depth == 0 && self.tokens_seen == 0 && !self.stopped {
            self.err_warning(
                E_EOF_ENCOUNTERED,
                "\"END OF FILE\" encountered",
            );
        } else if depth == 0
            && self.tokens_seen > 0
            && !self.saw_main_system
            && !self.stopped
        {
            self.err_warning(
                E_SYSTEM_MAIN_MISSING,
                "System declaration for main missing",
            );
        }
    }

    fn handle_include(
        &mut self,
        fname: String,
        essential: bool,
        include_dirs: &[String],
        depth: usize,
    ) {
        if fname.contains('\\') {
            self.push_error(
                E_WRONG_PATH_DELIMITER,
                format!(
                    "Use / instead of \\ as path delimiter in {}",
                    crate::builtins::literal_escape_str(&fname)
                ),
            );
            return;
        }
        let mut found: Option<(String, Vec<u8>)> = None;
        let mut candidates: Vec<String> = Vec::new();
        for d in include_dirs {
            candidates.push(format!("{}/{}", d, fname));
        }
        candidates.push(fname.clone());
        for cand in &candidates {
            if let Ok(content) = std::fs::read(cand) {
                found = Some((cand.clone(), content));
                break;
            }
        }
        match found {
            None => {
                self.push_error(
                    E_INCLUDE_FILE_NOT_FOUND,
                    format!(
                        "Include file {} not found",
                        crate::builtins::literal_escape_str(&fname)
                    ),
                );
                if essential {
                    self.push_error(
                        E_ESSENTIAL_INCLUDE_FAILED,
                        "Failed to include essential file. Parsing terminated."
                            .to_string(),
                    );
                    self.stopped = true;
                }
            }
            Some((path, content)) => {
                if depth < 32 {
                    let mut sub = Scanner::new(content, path);
                    sub.run(include_dirs, depth + 1);
                    self.saw_main_system |= sub.saw_main_system;
                    self.errors.extend(sub.errors);
                }
            }
        }
    }
}

fn ident_expected_display(tok: &Tok) -> String {
    match tok {
        Tok::Num(NumKind::BigInt, t) => {
            format!("constant bigInteger: {}", t.trim_end_matches('_'))
        }
        Tok::Num(_, t) => format!("\"{}\"", t),
        Tok::Chr(t) => t.clone(),
        Tok::Str(s) => crate::builtins::literal_escape_str(s),
        _ => symbol_display(tok),
    }
}

fn object_display(tok: &Tok) -> String {
    match tok {
        Tok::Name(n) => format!("\"{}\"", n),
        Tok::Num(NumKind::BigInt, t) => {
            format!("\"constant bigInteger: {}\"", t.trim_end_matches('_'))
        }
        Tok::Num(NumKind::Float, t) => format!("\"constant float: {}\"", t),
        Tok::Num(NumKind::Int(_), t) => format!("\"{}\"", t),
        Tok::Chr(t) => format!("\"constant char: {}\"", t),
        Tok::Str(s) => format!(
            "constant string: {}",
            crate::builtins::literal_escape_str(s)
        ),
        Tok::Other(s) => format!("\"{}\"", s),
    }
}

fn symbol_display(tok: &Tok) -> String {
    match tok {
        Tok::Name(n) => {
            if let Some(op) = n.strip_prefix('\0') {
                op.to_string()
            } else {
                format!("\"{}\"", n)
            }
        }
        Tok::Str(s) => crate::builtins::literal_escape_str(s),
        Tok::Num(_, t) => format!("\"{}\"", t),
        Tok::Chr(t) => t.clone(),
        Tok::Other(s) => {
            if s.starts_with('\'') {
                s.clone()
            } else {
                format!("\"{}\"", s)
            }
        }
    }
}

fn esc_tab_value(character: i32) -> u32 {
    match character {
        0x22 => 0x22,
        0x27 => 0x27,
        0x41..=0x5A => (character - 0x41 + 1) as u32,
        0x5C => 0x5C,
        0x61 => 7,
        0x62 => 8,
        0x65 => 27,
        0x66 => 12,
        0x6E => 10,
        0x72 => 13,
        0x74 => 9,
        0x76 => 11,
        _ => 0x20,
    }
}

/// Diagnose a Seed7 source text (as bytes) for lexical errors.
/// `include_dirs` are searched for `$ include` / `include` directives.
pub fn diagnose(bytes: &[u8], include_dirs: &[String]) -> Vec<DiagError> {
    let mut sc = Scanner::new(bytes.to_vec(), String::new());
    sc.run(include_dirs, 0);
    sc.errors
}
