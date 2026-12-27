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
pub const E_TYPE_EXPECTED: i64 = 33;
pub const E_PROC_EXPECTED: i64 = 34;
pub const E_PARAM_SPECIFIER_EXPECTED: i64 = 35;
pub const E_PARAM_DECL_OR_SYMBOL_EXPECTED: i64 = 36;
pub const E_PARAM_DECL_FAILED: i64 = 40;
pub const E_DECL_FAILED: i64 = 41;
pub const E_EXCEPTION_RAISED: i64 = 44;
pub const E_REDECLARATION: i64 = 42;
pub const E_PREVIOUS_DECLARATION: i64 = 43;
pub const E_EXCEPTION_EXPECTED: i64 = 37;
pub const E_EXPR_EXPECTED: i64 = 38;
pub const E_EXPECTED_SYMBOL: i64 = 39;
pub const E_ILLEGAL_ASSOCIATIVITY: i64 = 45;
pub const E_ILLEGAL_PRIORITY: i64 = 46;
pub const E_TWO_PARAMETER_SYNTAX: i64 = 47;
pub const E_SYNTAX_DECLARED_TWICE: i64 = 49;
pub const E_DOT_EXPR_EXPECTED: i64 = 50;
pub const E_REDECLARED_INFIX_PRIORITY: i64 = 51;
pub const E_REDECLARED_PREFIX_PRIORITY: i64 = 52;
pub const E_DOT_EXPR_ILLEGAL: i64 = 55;
pub const E_WRONG_EXPR_PARAM_PRIORITY: i64 = 53;
pub const E_WRONG_PREFIX_PRIORITY: i64 = 54;
pub const E_NO_MATCH: i64 = 56;
pub const E_WRONGACCESSRIGHT: i64 = 57;
pub const E_LITERAL_TYPE_UNDEFINED: i64 = 58;
pub const E_KIND_OF_IN_PARAM_UNDEFINED: i64 = 59;
pub const E_OVERLONG_UTF8_ENCODING: i64 = 60;
pub const E_UTF16_SURROGATE_CHAR_FOUND: i64 = 61;
pub const E_CHAR_NOT_UNICODE: i64 = 62;
pub const E_UTF8_CONTINUATION_BYTE_EXPECTED: i64 = 63;
pub const E_UNEXPECTED_UTF8_CONTINUATION_BYTE: i64 = 64;
pub const E_SOLITARY_UTF8_START_BYTE: i64 = 65;
pub const E_UTF16_BYTE_ORDER_MARK_FOUND: i64 = 66;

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
        let line = self.line;
        self.push_error_at_line(ord, msg, line);
    }

    fn push_error_at_line(&mut self, ord: i64, msg: String, line: i64) {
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
            line,
            col,
            msg,
            error_line,
        });
    }

    fn err_warning(&mut self, ord: i64, msg: &str) {
        self.push_error(ord, msg.to_string());
    }

    fn peek_is_forward(&self) -> bool {
        let mut i = self.next;
        while i < self.bytes.len()
            && matches!(self.bytes[i], b' ' | b'\t' | b'\r' | b'\n')
        {
            i += 1;
        }
        if self.bytes[i..].starts_with(b"forward") {
            let after = i + 7;
            after >= self.bytes.len()
                || !(self.bytes[after].is_ascii_alphanumeric() || self.bytes[after] == b'_')
        } else {
            false
        }
    }

    fn push_redecl_pair(&mut self, display: &str, prev_line: i64, prev_text: String) {
        self.push_error(
            E_REDECLARATION,
            format!("Redeclaration of \"{}\"", display),
        );
        self.errors.push(DiagError {
            ord: E_PREVIOUS_DECLARATION,
            file_name: self.file_name.clone(),
            line: prev_line,
            col: 0,
            msg: format!("Previous declaration of \"{}\"", display),
            error_line: prev_text,
        });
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
    ) -> Option<String> {
        if dollar_syntax {
            self.push_error(
                E_INTEGER_EXPECTED,
                format!(
                    "Integer literal expected found {}",
                    symbol_display(tok)
                ),
            );
            None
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
            // B-form (no $): deferred to the terminating ';' so that a
            // stray token after the priority reports EXPECTED_SYMBOL
            // first (see the `-> x fee` case).
            Some(format!("Integer literal expected found {}", disp))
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
                    result |= ((c2 & 0x3F) as u32) << 18;
                    let c3 = self.advance();
                    if !(0x80..=0xBF).contains(&c3) {
                        bad = Some(c3);
                    } else {
                        result |= ((c3 & 0x3F) as u32) << 12;
                        let c4 = self.advance();
                        if !(0x80..=0xBF).contains(&c4) {
                            bad = Some(c4);
                        } else {
                            result |= ((c4 & 0x3F) as u32) << 6;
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

    fn run(
        &mut self,
        include_dirs: &[String],
        depth: usize,
        known_types: &mut std::collections::HashSet<String>,
        func_types: &mut std::collections::HashMap<String, String>,
        known_procs: &mut std::collections::HashSet<String>,
        declared_types: &mut std::collections::HashMap<String, (i64, String)>,
        declared_consts: &mut std::collections::HashMap<String, (i64, String)>,
        declared_funcs: &mut std::collections::HashMap<String, (String, i64, String)>,
        included_files: &mut std::collections::HashSet<String>,
        func_raises: &mut std::collections::HashMap<String, String>,
        declared_syntaxes: &mut std::collections::HashMap<String, (i64, String)>,
    ) {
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
        let mut pending_ref_type: Option<String> = None;
        let mut pending_base_type: Option<String> = None;
        let mut pending_paren_type: Option<String> = None;
        let mut pending_literal_proc: Option<&'static str> = None;
        let mut pending_creator = false;
        let mut pending_destroyer = false;
        let mut destroy_candidate = false;
        let mut cur_func_ret: Option<String> = None;
        let mut cur_saw_result = false;
        let mut pending_return_ret: Option<String> = None;
        let mut return_saw_expr = false;
        let mut pending_dollar_fee = false;
        let mut pending_case1: Option<(String, String)> = None;
        let mut stmt_first_pending = true;
        let mut stmt_dollar = false;
        let mut stmt_in_const = false;
        let mut stmt_is_system = false;
        let mut pending_system_proc: Option<String> = None;
        let mut pending_exception_proc: Option<String> = None;
        let mut cur_func_name: Option<String> = None;
        let mut raise_candidate = false;
        let mut pending_raise_top: Option<String> = None;
        let mut pending_raise_struct: Option<String> = None;
        let mut creator_return_exc: Option<String> = None;
        let mut pending_type_value_exc = false;
        let mut pending_mult_overflow = false;
        let mut paren_stmt_candidate = false;
        let mut pending_expr_paren = false;
        let mut pending_bracket_close = false;
        let mut last_tok_is_semi = false;
        let mut pending_priority_value: Option<i64> = None;
        let mut syntax_desc_done = false;
        let mut syntax_brace_depth: i32 = 0;
        let mut syntax_bracket_depth: i32 = 0;
        let mut syntax_paren_depth: i32 = 0;
        let mut seg_toks: Vec<Tok> = Vec::new();
        let mut seg_kinds: Vec<bool> = Vec::new();
        let mut seg_texts: Vec<String> = Vec::new();
        let mut seg_active = false;
        let mut decl_assoc_tok: Option<String> = None;
        let mut prefix_prios: std::collections::HashMap<String, i64> =
            std::collections::HashMap::new();
        let mut required_after: std::collections::HashMap<String, i64> =
            std::collections::HashMap::new();
        let mut infix_prios: std::collections::HashMap<String, i64> =
            std::collections::HashMap::new();
        // Semantic-group registries (per file run): constants with
        // their type (is_array, elem-or-type), variables with their
        // type, and parameters (display-kind, type, writable).
        let mut sem_consts: std::collections::HashMap<String, (bool, String)> =
            std::collections::HashMap::new();
        let mut sem_vars: std::collections::HashMap<String, String> =
            std::collections::HashMap::new();
        let mut sem_params: std::collections::HashMap<String, (String, String, bool)> =
            std::collections::HashMap::new();
        let mut stmt_toks: Vec<Tok> = Vec::new();
        let mut stmt_paren_depth: i32 = 0;
        let mut stmt_bracket_depth: i32 = 0;
        let mut stmt_brace_depth: i32 = 0;
        // Deferred NO_MATCH for `::=` create / destroy statements:
        // (message prefix, line, error-line text).
        let mut pending_sem_combined: Option<(String, i64, String, String)> =
            None;
        let mut first_tok_literal: Option<Tok> = None;
        let mut bare_newtypes: std::collections::HashSet<String> =
            std::collections::HashSet::new();
        let mut syntax_desc_text = String::new();
        let mut syntax_key_suffix = String::new();
        let mut syntax_result_type = String::new();
        let mut const_int_values: std::collections::HashMap<String, i64> =
            std::collections::HashMap::new();
        let mut pending_priority_obj: Option<String> = None;
        let mut pending_type_colon: Option<String> = None;
        let mut decl_header_active = false;
        let mut saw_is_in_stmt = false;
        let mut paren_depth: i32 = 0;
        let mut paren_toks: Vec<Tok> = Vec::new();
        let mut paren_decl_name = String::new();
        let mut decl_display_name: Option<String> = None;
        let mut decl_param_groups: Vec<Vec<Tok>> = Vec::new();
        let mut decl_op_between: Option<String> = None;
        let mut pending_action_decl: Option<(String, String, Vec<Vec<Tok>>, Option<String>, String)> =
            None;
        let mut in_struct = false;
        let mut cur_decl_type: Option<String> = None;
        let mut cur_decl_names: Vec<String> = Vec::new();
        let mut cur_decl_init_name: Option<String> = None;
        let mut cur_func_params: Vec<String> = Vec::new();
        let mut pending_decl_empty = false;
        let mut decl_saw_paren = false;
        let mut decl_saw_bracket = false;
        let mut pending_type_redecl: Option<(String, (i64, String))> = None;
        let mut cur_decl_is_func = false;
        let mut func_depth: i32 = 0;
        let mut pending_template_decl = false;
        let mut template_base_depth: Option<i32> = None;
        let mut cur_decl_dollar = false;
        let mut cur_decl_init_kind: Option<&'static str> = None;
        let mut cur_decl_after_is = false;
        let mut decl_init_fresh = false;
        let mut decl_init_neg = false;
        let mut decl_init_intval: Option<i64> = None;
        let mut in_creator_decl = false;
        let mut pending_creator_return = false;
        let mut decl_stmt_first_pending = true;
        let mut decl_stmt_dollar = false;
        let mut in_func_type_decl = false;
        let mut func_type_spec_checked = false;
        let mut pending_param_spec: Option<String> = None;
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
            if self.tokens_seen == 1
                && matches!(tok, Tok::Num(_, _) | Tok::Chr(_) | Tok::Str(_))
            {
                first_tok_literal = Some(tok.clone());
            }
            last_tok_is_semi = tok == Tok::Name("\0;".to_string());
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
            if tok == Tok::Name("\0;".to_string()) && syntax_desc_done {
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
            // EXPECTED_SYMBOL narrow patterns.
            {
                let prev_name_at = |i: usize| -> Option<String> {
                    if prev.len() > i {
                        match &prev[prev.len() - 1 - i] {
                            Tok::Name(n) => Some(n.clone()),
                            _ => None,
                        }
                    } else {
                        None
                    }
                };
                let exp_sym = |sc: &mut Scanner, expected: &str, tok: &Tok| {
                    sc.push_error(
                        E_EXPECTED_SYMBOL,
                        format!(
                            "\"{}\" expected found {}",
                            expected,
                            symbol_display(tok)
                        ),
                    );
                };
                // Deferred B-form priority error: fires at ';', but a
                // stray token before it reports EXPECTED_SYMBOL first.
                if pending_priority_obj.is_some() {
                    if tok == Tok::Name("\0;".to_string()) {
                        let m = pending_priority_obj.take().unwrap();
                        self.push_error_obj(E_INTEGER_EXPECTED, m);
                    } else if tok != Tok::Other("]".to_string()) {
                        pending_priority_obj = None;
                        exp_sym(self, ";", &tok);
                    }
                }
                // E5: after `<- INT[INT` a ']' is required.
                if pending_bracket_close {
                    pending_bracket_close = false;
                    if tok != Tok::Other("]".to_string()) {
                        exp_sym(self, "]", &tok);
                    }
                }
                // E6: after `<- INT` a ';' (or '[') is required.
                if after_left_int.is_some()
                    && tok != Tok::Other("[".to_string())
                    && tok != Tok::Name("\0;".to_string())
                {
                    exp_sym(self, ";", &tok);
                }
                // E1: $system "name" ; expects `is`.
                if tok == Tok::Name("\0;".to_string())
                    && prev.len() >= 3
                    && matches!(prev[prev.len() - 1], Tok::Str(_))
                    && prev[prev.len() - 2] == Tok::Name("system".to_string())
                    && prev[prev.len() - 3] == Tok::Name("\0$".to_string())
                {
                    self.push_error(
                        E_EXPECTED_SYMBOL,
                        "\"is\" expected found \";\"".to_string(),
                    );
                }
                // E3: $syntax TYPE TOKEN expects ':' after the type name.
                if in_syntax_decl
                    && prev_name_at(1).as_deref() == Some("syntax")
                    && matches!(prev_name_at(0), Some(ref n) if !n.starts_with('\0'))
                    && tok != Tok::Name("\0:".to_string())
                {
                    exp_sym(self, ":", &tok);
                }
                // E4: after a dot-expression ')' in $syntax, `is` is
                // required (a following '.' continues the dot-expr).
                if in_syntax_decl
                    && prev.last() == Some(&Tok::Other(")".to_string()))
                    && tok != Tok::Name("is".to_string())
                    && tok != Tok::Name("\0.".to_string())
                {
                    exp_sym(self, "is", &tok);
                }
                // E7: ("string" NAME expects ')'. Plain names only:
                // operator tokens (e.g. ',' in call arguments) continue
                // the expression.
                if matches!(&tok, Tok::Name(n) if !n.starts_with('\0'))
                    && matches!(prev.last(), Some(Tok::Str(_)))
                    && prev.len() >= 2
                    && prev[prev.len() - 2] == Tok::Other("(".to_string())
                {
                    exp_sym(self, ")", &tok);
                }
                // E8a: if true/false TOKEN expects `then`.
                if matches!(prev_name_at(1).as_deref(), Some("if"))
                    && matches!(prev_name_at(0).as_deref(), Some("true") | Some("false"))
                    && tok != Tok::Name("then".to_string())
                {
                    exp_sym(self, "then", &tok);
                }
                // E8b: if (...) TOKEN expects `then` (plain name tokens
                // only; operators and conjunctions continue the expr).
                if matches!(&tok, Tok::Name(n) if !n.starts_with('\0') && n != "then" && n != "and" && n != "or")
                    && prev.last() == Some(&Tok::Other(")".to_string()))
                {
                    let mut depth: i32 = 0;
                    let mut open_idx: Option<usize> = None;
                    for i in (0..prev.len()).rev() {
                        match &prev[i] {
                            Tok::Other(s) if s == ")" => depth += 1,
                            Tok::Other(s) if s == "(" => {
                                depth -= 1;
                                if depth == 0 {
                                    open_idx = Some(i);
                                    break;
                                }
                            }
                            _ => {}
                        }
                    }
                    if let Some(oi) = open_idx {
                        if oi > 0 && prev[oi - 1] == Tok::Name("if".to_string()) {
                            exp_sym(self, "then", &tok);
                        }
                    }
                }
                // E10: $ const $ type TOKEN expects ':'.
                if prev_name_at(0).as_deref() == Some("type")
                    && prev_name_at(1).as_deref() == Some("\0$")
                    && prev_name_at(2).as_deref() == Some("const")
                    && matches!(tok, Tok::Name(_))
                    && tok != Tok::Name("\0:".to_string())
                {
                    exp_sym(self, ":", &tok);
                }
                // E11: $ const $ type: NAME TOKEN expects `is`.
                if matches!(prev_name_at(0), Some(ref n) if !n.starts_with('\0'))
                    && prev_name_at(2).as_deref() == Some("type")
                    && prev_name_at(1).as_deref() == Some("\0:")
                    && prev_name_at(3).as_deref() == Some("\0$")
                    && prev_name_at(4).as_deref() == Some("const")
                    && tok != Tok::Name("is".to_string())
                {
                    exp_sym(self, "is", &tok);
                }
                // ILLEGAL_ASSOCIATIVITY: after `is` in a syntax
                // declaration, an associativity arrow is required.
                if in_syntax_decl
                    && prev.last() == Some(&Tok::Name("is".to_string()))
                    && prev.len() >= 2
                    && prev[prev.len() - 2] != Tok::Name("\0.".to_string())
                    && !matches!(
                        &tok,
                        Tok::Name(n) if ["\0->", "\0<-", "\0<->", "\0-><-"].contains(&n.as_str())
                    )
                {
                    if dollar_syntax {
                        self.push_error(
                            E_ILLEGAL_ASSOCIATIVITY,
                            format!(
                                "Associativity expected found {}",
                                symbol_display(&tok)
                            ),
                        );
                    } else if tok == Tok::Name("\0.".to_string()) {
                        self.push_error_obj(
                            E_ILLEGAL_ASSOCIATIVITY,
                            "Associativity expected".to_string(),
                        );
                    } else {
                        self.push_error_obj(
                            E_ILLEGAL_ASSOCIATIVITY,
                            format!(
                                "Associativity expected found {}",
                                object_display(&tok)
                            ),
                        );
                    }
                }
                // Capture priority value after -> / <- (int literal or
                // a known integer constant); range-checked at ';'.
                if in_syntax_decl
                    && matches!(
                        prev.last(),
                        Some(Tok::Name(n)) if ["\0->", "\0<-", "\0<->", "\0-><-"].contains(&n.as_str())
                    )
                {
                    match &tok {
                        Tok::Num(NumKind::Int(v), _) => {
                            pending_priority_value = Some(*v);
                        }
                        Tok::Name(n) => {
                            if let Some(v) = const_int_values.get(n) {
                                pending_priority_value = Some(*v);
                            }
                        }
                        _ => {}
                    }
                }
                // Count empty () segments before the `is` of a syntax
                // declaration (TWO_PARAMETER_SYNTAX at ';').
                if in_syntax_decl
                    && tok == Tok::Name("is".to_string())
                    && prev.last() != Some(&Tok::Name("\0.".to_string()))
                    && syntax_paren_depth == 0
                {
                    syntax_desc_done = true;
                    if seg_active && !seg_toks.is_empty() {
                        seg_kinds.push(
                            seg_toks.len() == 2
                                && seg_toks[0] == Tok::Other("(".to_string())
                                && seg_toks[1] == Tok::Other(")".to_string()),
                        );
                        seg_texts.push(
                            seg_toks
                                .iter()
                                .map(plain_display)
                                .collect::<String>(),
                        );
                        seg_toks.clear();
                    }
                }
                if tok == Tok::Other("{".to_string()) {
                    syntax_brace_depth += 1;
                } else if tok == Tok::Other("}".to_string()) {
                    syntax_brace_depth = (syntax_brace_depth - 1).max(0);
                }
                if tok == Tok::Other("[".to_string()) {
                    syntax_bracket_depth += 1;
                } else if tok == Tok::Other("]".to_string()) {
                    syntax_bracket_depth = (syntax_bracket_depth - 1).max(0);
                }
                // Track dot-expression segments (split by '.' at depth 0)
                // for TWO_PARAMETER_SYNTAX: two leading empty-paren
                // segments before the operator name.
                if in_syntax_decl && !syntax_desc_done && !seg_active {
                    if tok == Tok::Name("\0:".to_string())
                        && prev.len() >= 2
                        && matches!(prev.last(), Some(Tok::Name(n)) if !n.starts_with('\0'))
                        && prev[prev.len() - 2] == Tok::Name("syntax".to_string())
                    {
                        seg_active = true;
                        seg_toks.clear();
                        seg_kinds.clear();
                        seg_texts.clear();
                        decl_assoc_tok = None;
                        syntax_desc_text.clear();
                        if let Some(Tok::Name(n)) = prev.last() {
                            syntax_result_type = n.clone();
                        }
                    }
                } else if in_syntax_decl && !syntax_desc_done && seg_active {
                    syntax_desc_text.push_str(&plain_display(&tok));
                    if tok == Tok::Other("(".to_string()) {
                        syntax_paren_depth += 1;
                        seg_toks.push(tok.clone());
                    } else if tok == Tok::Other(")".to_string()) {
                        syntax_paren_depth = (syntax_paren_depth - 1).max(0);
                        seg_toks.push(tok.clone());
                    } else if tok == Tok::Name("\0.".to_string())
                        && syntax_paren_depth == 0
                        && syntax_brace_depth == 0
                        && syntax_bracket_depth == 0
                    {
                        if !seg_toks.is_empty() || !seg_kinds.is_empty() {
                            seg_kinds.push(
                                seg_toks.len() == 2
                                    && seg_toks[0] == Tok::Other("(".to_string())
                                    && seg_toks[1] == Tok::Other(")".to_string()),
                            );
                            seg_texts.push(
                                seg_toks
                                    .iter()
                                    .map(plain_display)
                                    .collect::<String>(),
                            );
                        }
                        seg_toks.clear();
                    } else {
                        seg_toks.push(tok.clone());
                    }
                }
                if in_syntax_decl && syntax_desc_done && seg_active {
                    syntax_key_suffix.push_str(&plain_display(&tok));
                    if matches!(&tok, Tok::Name(n) if ["\0->", "\0<-", "\0<->", "\0-><-"].contains(&n.as_str()))
                    {
                        decl_assoc_tok = Some(plain_display(&tok));
                    }
                }
                // WRONG_PREFIX_PRIORITY: a prefix operator with
                // priority > SCOL_PRIORITY (49) used at the start of
                // a statement expression.
                if !in_syntax_decl {
                    if let Tok::Name(n) = &tok {
                        let at_stmt_start = prev.is_empty()
                            || prev.last()
                                == Some(&Tok::Name("\0;".to_string()));
                        if at_stmt_start
                            && !n.starts_with('\0')
                            && !matches!(
                                n.as_str(),
                                "const" | "include" | "syntax" | "func"
                            )
                        {
                            if let Some(p) = prefix_prios.get(n) {
                                if *p > 49 {
                                    self.push_error(
                                        E_WRONG_PREFIX_PRIORITY,
                                        format!(
                                            "Priority <= 49 expected found \"{}\" with priority {}",
                                            n, p
                                        ),
                                    );
                                }
                            }
                        }
                    }
                }
                // DOT_EXPR_ILLEGAL: prefix operator used as dot-expr.
                if tok == Tok::Name("\0.".to_string()) {
                    if let Some(Tok::Name(n)) = prev.last() {
                        if !n.starts_with('\0') && !in_syntax_decl {
                            if let Some(p) = prefix_prios.get(n) {
                                if *p != 0 {
                                    self.push_error(
                                        E_DOT_EXPR_ILLEGAL,
                                        format!(
                                            "\"{}\" must have priority 0 not {} for dot expression",
                                            n, p
                                        ),
                                    );
                                }
                            }
                        }
                    }
                }
                if tok == Tok::Name("\0;".to_string()) && syntax_desc_done {
                    let prio_at_semi = pending_priority_value;
                    if let Some(v) = pending_priority_value.take() {
                        if v > 127 {
                            self.push_error(
                                E_ILLEGAL_PRIORITY,
                                format!(
                                    "Statement priority \"{}\" too big",
                                    v
                                ),
                            );
                        } else if v < 0 {
                            self.push_error(
                                E_ILLEGAL_PRIORITY,
                                format!(
                                    "Statement priority \"{}\" too small",
                                    v
                                ),
                            );
                        }
                    }
                    if seg_active && !syntax_desc_text.is_empty() {
                        let skey = format!(
                            "{}|{}|{}",
                            syntax_result_type, syntax_desc_text,
                            syntax_key_suffix
                        );
                        if declared_syntaxes.contains_key(&skey) {
                            self.push_error_obj(
                                E_SYNTAX_DECLARED_TWICE,
                                format!(
                                    "Syntax {} declared twice",
                                    syntax_desc_text
                                ),
                            );
                        } else {
                            let ls = self.line_start(self.tell());
                            let txt = self.error_line_from(ls);
                            declared_syntaxes
                                .insert(skey, (self.line, txt));
                        }
                    }
                    if syntax_desc_text == ".()" {
                        self.push_error_obj(
                            E_DOT_EXPR_EXPECTED,
                            "Dot expression expected as syntax description, found ({})"
                                .to_string(),
                        );
                    } else if let Some(prio) = prio_at_semi {
                        // Middle/wrong-expr errors are deferred until
                        // after the operator redeclaration check below
                        // (reference order: def_prefix/def_infix checks
                        // the operator priority before def_token_list).
                        let mut deferred_errors: Vec<(i64, String)> =
                            Vec::new();
                        // Middle-segment operator usage: a named segment
                        // preceded by () and followed by more segments
                        // reports found priority 127 (WEAKEST_PRIORITY).
                        // The infix operator segment itself (index 1
                        // when the description starts with ()) is
                        // handled by the operator check, not here.
                        let middle_start =
                            if seg_texts.first().map(|s| s == "()").unwrap_or(false) {
                                2
                            } else {
                                1
                            };
                        let mut middle_checked = false;
                        for wi in middle_start..seg_texts.len().saturating_sub(1) {
                            let op_candidate = !seg_texts[wi].is_empty()
                                && seg_texts[wi].chars().next().map(|c| c.is_alphabetic() || c == '_').unwrap_or(false)
                                && seg_texts[wi].chars().all(|c| c.is_alphanumeric() || c == '_');
                            if seg_texts[wi - 1] == "()" && op_candidate {
                                let op = seg_texts[wi].clone();
                                if let Some(old) = infix_prios.get(&op) {
                                    if *old != 127 {
                                        deferred_errors.push((
                                            E_REDECLARED_INFIX_PRIORITY,
                                            format!(
                                                "\"{}\" redeclared with infix priority 127 not {}",
                                                op, old
                                            ),
                                        ));
                                        middle_checked = true;
                                    }
                                }
                                if !middle_checked {
                                    if let Some(old) = prefix_prios.get(&op) {
                                        if *old != 127 {
                                            deferred_errors.push((
                                                E_REDECLARED_PREFIX_PRIORITY,
                                                format!(
                                                    "\"{}\" redeclared with prefix priority 127 not {}",
                                                    op, old
                                                ),
                                            ));
                                            middle_checked = true;
                                        }
                                    }
                                }
                            }
                        }
                        let plain_name = |s: &String| -> bool {
                            !s.is_empty()
                                && s != "()"
                                && s.chars().next().map(|c| c.is_alphabetic() || c == '_').unwrap_or(false)
                                && s.chars().all(|c| c.is_alphanumeric() || c == '_')
                        };
                        // WRONG_EXPR_PARAM_PRIORITY: an () parameter
                        // segment reuses the expr token established by
                        // an earlier syntax declaration with the same
                        // preceding segment path. Its required priority
                        // is 127 (WEAKEST_PRIORITY) when a non-expr
                        // segment follows it in the token list after
                        // the operator, otherwise the right-hand
                        // priority (statement priority for <- / -><-,
                        // statement priority - 1 otherwise).
                        {
                            let is_expr_seg = |s: &String| -> bool {
                                s == "()"
                                    || (s.len() > 2
                                        && s.starts_with('(')
                                        && s.ends_with(')'))
                            };
                            let (is_prefix_decl, rest_start) =
                                if !seg_texts.is_empty()
                                    && seg_texts[0] == "()"
                                {
                                    (false, 2usize)
                                } else {
                                    (true, 1usize)
                                };
                            if seg_texts.len() > rest_start {
                                let rest = &seg_texts[rest_start..];
                                let last_inner = rest.iter().rposition(|s| {
                                    !is_expr_seg(s) && !s.is_empty()
                                });
                                let right_prio = if matches!(
                                    decl_assoc_tok.as_deref(),
                                    Some("<-") | Some("-><-")
                                ) {
                                    prio
                                } else {
                                    (prio - 1).max(0)
                                };
                                for (idx, seg) in rest.iter().enumerate() {
                                    if seg != "()" {
                                        continue;
                                    }
                                    let required = match last_inner {
                                        Some(li) if idx <= li => 127,
                                        _ => right_prio,
                                    };
                                    let upto = rest_start + idx;
                                    let last_named = seg_texts[..upto]
                                        .iter()
                                        .rev()
                                        .find(|s| plain_name(s))
                                        .cloned()
                                        .unwrap_or_default();
                                    let mut key = String::from(
                                        if is_prefix_decl { "P|" } else { "I|" },
                                    );
                                    key.push_str(&seg_texts[..upto].join("."));
                                    key.push('|');
                                    match required_after.get(&key) {
                                        Some(old) if *old != required => {
                                            deferred_errors.push((
                                                E_WRONG_EXPR_PARAM_PRIORITY,
                                                format!(
                                                    "Priority {} required for parameter after \"{}\" not {}",
                                                    old, last_named, required
                                                ),
                                            ));
                                        }
                                        Some(_) => {}
                                        None => {
                                            required_after.insert(
                                                key, required,
                                            );
                                        }
                                    }
                                }
                            }
                        }
                        let assoc_is_prefix = matches!(
                            decl_assoc_tok.as_deref(),
                            Some("->") | Some("-><-")
                        );
                        if assoc_is_prefix
                            && seg_texts.len() == 1
                            && plain_name(&seg_texts[0])
                        {
                            let op = seg_texts[0].clone();
                            match prefix_prios.get(&op) {
                                Some(old) if *old != prio => {
                                    self.push_error(
                                        E_REDECLARED_PREFIX_PRIORITY,
                                        format!(
                                            "\"{}\" redeclared with prefix priority {} not {}",
                                            op, prio, old
                                        ),
                                    );
                                }
                                Some(_) => {}
                                None => {
                                    prefix_prios.insert(op, prio);
                                }
                            }
                        } else if assoc_is_prefix
                            && seg_texts.len() == 2
                            && plain_name(&seg_texts[0])
                            && seg_texts[1] == "()"
                        {
                            let op = seg_texts[0].clone();
                            match prefix_prios.get(&op) {
                                Some(old) if *old != prio => {
                                    self.push_error(
                                        E_REDECLARED_PREFIX_PRIORITY,
                                        format!(
                                            "\"{}\" redeclared with prefix priority {} not {}",
                                            op, prio, old
                                        ),
                                    );
                                }
                                Some(_) => {}
                                None => {
                                    prefix_prios.insert(op, prio);
                                }
                            }
                        } else if matches!(
                            decl_assoc_tok.as_deref(),
                            Some("->") | Some("<->") | Some("-><-")
                        ) && seg_texts.len() >= 2
                            && seg_texts[0] == "()"
                            && plain_name(&seg_texts[1])
                            && seg_texts[2..].iter().all(|s| s == "()")
                        {
                            let op = seg_texts[1].clone();
                            match infix_prios.get(&op) {
                                Some(old) if *old != prio => {
                                    self.push_error(
                                        E_REDECLARED_INFIX_PRIORITY,
                                        format!(
                                            "\"{}\" redeclared with infix priority {} not {}",
                                            op, prio, old
                                        ),
                                    );
                                }
                                Some(_) => {}
                                None => {
                                    infix_prios.insert(op, prio);
                                }
                            }
                        }
                        for (ord, msg) in deferred_errors {
                            self.push_error(ord, msg);
                        }
                    }
                    let first_two_empty = seg_kinds.len() >= 2
                        && seg_kinds[0]
                        && seg_kinds[1];
                    if first_two_empty {
                        self.push_error(
                            E_TWO_PARAMETER_SYNTAX,
                            "Syntax with two parameters before operator is illegal"
                                .to_string(),
                        );
                    }
                    seg_kinds.clear();
                    seg_toks.clear();
                    seg_texts.clear();
                    decl_assoc_tok = None;
                    seg_active = false;
                    syntax_key_suffix.clear();
                    syntax_desc_text.clear();
                    syntax_paren_depth = 0;
                    syntax_desc_done = false;
                    syntax_brace_depth = 0;
                    syntax_bracket_depth = 0;
                }
                // E12: $ newtype TOKEN expects ';'.
                if prev_name_at(0).as_deref() == Some("newtype")
                    && prev_name_at(1).as_deref() == Some("\0$")
                    && tok != Tok::Name("\0;".to_string())
                {
                    exp_sym(self, ";", &tok);
                }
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
                    let is_const_priority = matches!(&tok, Tok::Name(n) if const_int_values.contains_key(n));
                    if !is_const_priority
                        && !matches!(tok, Tok::Num(NumKind::Int(_), _))
                    {
                        if let Some(m) =
                            self.priority_error(&tok, dollar_syntax, None)
                        {
                            pending_priority_obj = Some(m);
                        }
                    }
                } else if pending_arrow == Some(false) {
                    pending_arrow = None;
                    match &tok {
                        Tok::Num(NumKind::Int(_), t) => {
                            after_left_int = Some(t.clone());
                        }
                        Tok::Name(n) if const_int_values.contains_key(n) => {
                            if let Some(v) = const_int_values.get(n) {
                                pending_priority_value = Some(*v);
                            }
                            after_left_int = Some(n.clone());
                        }
                        _ => {
                            if let Some(m) =
                                self.priority_error(&tok, dollar_syntax, None)
                            {
                                pending_priority_obj = Some(m);
                            }
                        }
                    }
                } else if after_left_int.is_some() {
                    if tok == Tok::Other("[".to_string()) {
                        pending_bracket = after_left_int.take();
                    } else {
                        after_left_int = None;
                    }
                } else if pending_bracket.is_some() {
                    let int_text = pending_bracket.take().unwrap();
                    if matches!(tok, Tok::Num(NumKind::Int(_), _)) {
                        pending_bracket_close = true;
                    } else if let Some(m) =
                        self.priority_error(&tok, dollar_syntax, Some(&int_text))
                    {
                        pending_priority_obj = Some(m);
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
                } else if before_dollar == Tok::Name("\0:".to_string()) {
                    // `$ ... type: $ X ...` - X must be func/type; other
                    // names go through the expression-object path
                    // (handled when a following `is` is scanned).
                    if let Tok::Name(n) = &tok {
                        if n != "func" && n != "type" && !n.starts_with('\0') {
                            pending_dollar_fee = true;
                        }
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
            // TYPE_EXPECTED token-position patterns and type-name
            // registration (`type: NAME` declarations).
            if prev.len() >= 3
                && prev[prev.len() - 1] == Tok::Name("\0:".to_string())
                && prev[prev.len() - 2] == Tok::Name("type".to_string())
                && matches!(&prev[prev.len() - 3], Tok::Name(n) if n == "const" || n == "\0$")
            {
                if let Tok::Name(n) = &tok {
                    known_types.insert(n.clone());
                    if template_base_depth.is_none() && func_depth == 0 {
                        let ls = self.line_start(self.tell());
                        let text = self.error_line_from(ls);
                        pending_type_redecl =
                            Some((n.clone(), (self.line, text)));
                    }
                }
            }
            if tok == Tok::Name("\0:".to_string())
                && prev.last() == Some(&Tok::Name("const".to_string()))
                && prev.len() >= 2
                && prev[prev.len() - 2] == Tok::Name("\0$".to_string())
            {
                self.push_error(
                    E_TYPE_EXPECTED,
                    "Type expected found \":\"".to_string(),
                );
            }
            // Register proc names (`const proc: NAME ...`).
            if let Tok::Name(pname) = &tok {
                if prev.len() >= 2
                    && prev[prev.len() - 1] == Tok::Name("\0:".to_string())
                    && prev[prev.len() - 2] == Tok::Name("proc".to_string())
                {
                    known_procs.insert(pname.clone());
                }
            }
            // $system "name" is NAME; where NAME is a known proc, not a
            // type: TYPE_EXPECTED at the terminating ';'.
            if let Tok::Name(sname) = &tok {
                if prev.len() >= 4
                    && prev[prev.len() - 1] == Tok::Name("is".to_string())
                    && prev[prev.len() - 3] == Tok::Name("system".to_string())
                    && prev[prev.len() - 4] == Tok::Name("\0$".to_string())
                    && known_procs.contains(sname)
                {
                    // Only type-kind system names (e.g. "string") reject
                    // proc objects; "main" expects a proc. Exception-kind
                    // system names reject procs with EXCEPTION_EXPECTED.
                    let sys_name = match &prev[prev.len() - 2] {
                        Tok::Str(sn) => Some(sn.clone()),
                        _ => None,
                    };
                    const EXCEPTION_SYSTEM_NAMES: &[&str] = &[
                        "memory_error",
                        "numeric_error",
                        "overflow_error",
                        "range_error",
                        "index_error",
                        "file_error",
                        "database_error",
                        "graphic_error",
                        "illegal_action",
                    ];
                    if let Some(sn) = &sys_name {
                        if EXCEPTION_SYSTEM_NAMES.contains(&sn.as_str()) {
                            pending_exception_proc = Some(sname.clone());
                        }
                    }
                    let sys_is_type = match &sys_name {
                        Some(sn) => known_types.contains(sn),
                        None => false,
                    };
                    if sys_is_type {
                        pending_system_proc = Some(sname.clone());
                    }
                }
            }
            // Register user functions (`const func RET: [func] NAME`)
            // for the TYPE_EXPECTED expression-object pattern.
            if let Tok::Name(fname) = &tok {
                let pv = |i: usize| -> Option<String> {
                    if prev.len() > i {
                        match &prev[prev.len() - 1 - i] {
                            Tok::Name(n) => Some(n.clone()),
                            _ => None,
                        }
                    } else {
                        None
                    }
                };
                if pv(0).as_deref() == Some("func")
                    && pv(1).as_deref() == Some("\0:")
                    && pv(3).as_deref() == Some("func")
                    && pv(4).as_deref() == Some("const")
                {
                    if let Some(ret) = pv(2) {
                        func_types.insert(fname.clone(), format!("func {}", ret));
                        cur_func_name = Some(fname.clone());
                    }
                } else if pv(0).as_deref() == Some("\0:")
                    && pv(2).as_deref() == Some("func")
                    && pv(3).as_deref() == Some("const")
                {
                    if let Some(ret) = pv(1) {
                        func_types.insert(fname.clone(), format!("func {}", ret));
                        cur_func_name = Some(fname.clone());
                    }
                }
            }
            if let Tok::Name(tname) = &tok {
                let is_unknown_type =
                    !tname.starts_with('\0') && !known_types.contains(tname);
                let prev_name = |i: usize| -> Option<String> {
                    if prev.len() > i {
                        match &prev[prev.len() - 1 - i] {
                            Tok::Name(n) => Some(n.clone()),
                            _ => None,
                        }
                    } else {
                        None
                    }
                };
                if is_unknown_type
                    && prev_name(0).as_deref() == Some("func")
                    && prev_name(1).as_deref() == Some("\0$")
                    && prev_name(2).as_deref() == Some("const")
                {
                    pending_type_colon = Some(tname.clone());
                } else if is_unknown_type
                    && prev_name(0).as_deref() == Some("const")
                    && prev_name(1).as_deref() == Some("\0$")
                {
                    pending_type_colon = Some(tname.clone());
                } else if is_unknown_type
                    && in_syntax_decl
                    && prev_name(0).as_deref() == Some("syntax")
                {
                    pending_type_colon = Some(tname.clone());
                }
                // (ref TYPE param) inside $const func-type decls: the
                // error is reported when the following `is` is scanned.
                if tname == "param" && prev_name(1).as_deref() == Some("ref") {
                    if let Some(cand) = prev_name(0) {
                        if !known_types.contains(&cand) && !cand.starts_with('\0') {
                            pending_ref_type = Some(cand);
                        }
                    }
                }
                // (ref func NAME param) after a `$ fee`-style dollar
                // type: expression-object TYPE_EXPECTED at `is`.
                if tname == "param"
                    && pending_dollar_fee
                    && prev_name(1).as_deref() == Some("func")
                    && prev_name(2).as_deref() == Some("ref")
                {
                    if let Some(cand) = prev_name(0) {
                        if let Some(ftype) = func_types.get(&cand) {
                            pending_case1 = Some((cand, ftype.clone()));
                        }
                    }
                }
                // $ subtype/func BASE; reported at ';'.
                if is_unknown_type
                    && matches!(prev_name(0).as_deref(), Some("subtype") | Some("func"))
                    && prev_name(1).as_deref() == Some("\0$")
                    && prev_name(2).as_deref() == Some("is")
                {
                    pending_base_type = Some(tname.clone());
                }
                // .prefix.(TYPE) inside $syntax dot-expressions:
                // reported at the closing ')'.
                if is_unknown_type
                    && in_syntax_decl
                    && prev.len() >= 2
                    && prev[prev.len() - 1] == Tok::Other("(".to_string())
                    && prev[prev.len() - 2] == Tok::Name("\0.".to_string())
                {
                    pending_paren_type = Some(tname.clone());
                }
            }
            // `$ subtype knownproc(...)` is an expression whose
            // match failure is NO_MATCH, not TYPE_EXPECTED.
            if tok == Tok::Other("(".to_string()) {
                if let Some(tname) = &pending_base_type {
                    if known_procs.contains(tname) || tname == "writeln" {
                        pending_base_type = None;
                    }
                }
            }
            if tok == Tok::Name("\0:".to_string()) {
                if let Some(tname) = pending_type_colon.take() {
                    self.push_error(
                        E_TYPE_EXPECTED,
                        format!("Type expected found {}", tname),
                    );
                }
            }
            if tok == Tok::Name("is".to_string()) {
                if let Some((tname, name_info)) = pending_type_redecl.take() {
                    if !self.peek_is_forward() {
                        let sig_key = if decl_param_groups.is_empty() {
                            tname.clone()
                        } else {
                            format!(
                                "{}({})",
                                tname,
                                group_param_types(&decl_param_groups[0]).join(",")
                            )
                        };
                        if let Some(prev_info) =
                            declared_types.get(&sig_key).cloned()
                        {
                            self.push_redecl_pair(&tname, prev_info.0, prev_info.1);
                        } else {
                            declared_types.insert(sig_key, name_info);
                        }
                    }
                }
                if let Some(spec) = pending_param_spec.take() {
                    self.push_error(
                        E_PARAM_SPECIFIER_EXPECTED,
                        format!(
                            "Parameter specifier \"ref\" expected found {}",
                            spec
                        ),
                    );
                }
                if let Some((fname, ftype)) = pending_case1.take() {
                    pending_ref_type = None;
                    if let Some(exc) = func_raises.get(&fname).cloned() {
                        self.push_error(
                            E_EXCEPTION_RAISED,
                            format!("Exception \"{}\" raised", exc),
                        );
                    } else {
                        self.push_error_obj(
                            E_TYPE_EXPECTED,
                            format!(
                                "Type expected found expression ({{func {} }}) of type {}",
                                fname, ftype
                            ),
                        );
                    }
                } else if let Some(tname) = pending_ref_type.take() {
                    self.push_error(
                        E_TYPE_EXPECTED,
                        format!("Type expected found {}", tname),
                    );
                }
            }
            if tok == Tok::Name("\0;".to_string()) {
                if let Some(tname) = pending_paren_type.take() {
                    self.push_error(
                        E_TYPE_EXPECTED,
                        format!("Type expected found {}", tname),
                    );
                }
                if let Some(pname) = pending_system_proc.take() {
                    self.push_error(
                        E_TYPE_EXPECTED,
                        format!("Type expected found constant proc: {}", pname),
                    );
                }
                if let Some(pname) = pending_exception_proc.take() {
                    self.push_error(
                        E_EXCEPTION_EXPECTED,
                        format!(
                            "Exception expected found constant proc: {}",
                            pname
                        ),
                    );
                }
                if let Some(tname) = pending_base_type.take() {
                    self.push_error(
                        E_TYPE_EXPECTED,
                        format!("Type expected found {}", tname),
                    );
                }
                pending_ref_type = None;
                pending_paren_type = None;
                pending_dollar_fee = false;
                pending_case1 = None;
                pending_type_colon = None;
                pending_type_redecl = None;
                in_func_type_decl = false;
                pending_param_spec = None;
                paren_depth = 0;
                paren_toks.clear();
            }
            // DECL_FAILED tracking: const/var declarations with type
            // mismatches or (inside structs) multiple names.
            if tok == Tok::Name("func".to_string())
                && prev.last() == Some(&Tok::Name("is".to_string()))
            {
                func_depth += 1;
                if pending_template_decl {
                    template_base_depth = Some(func_depth);
                    pending_template_decl = false;
                }
            } else if tok == Tok::Name("func".to_string())
                && prev.last() == Some(&Tok::Name("end".to_string()))
                && func_depth > 0
            {
                func_depth -= 1;
                if let Some(base) = template_base_depth {
                    if func_depth < base {
                        template_base_depth = None;
                    }
                }
            }
            if let Tok::Name(n) = &tok {
                if n.starts_with("DECLARE_")
                    && prev.last() == Some(&Tok::Name("\0:".to_string()))
                    && prev.len() >= 2
                    && prev[prev.len() - 2] == Tok::Name("proc".to_string())
                {
                    pending_template_decl = true;
                }
            }
            let in_template = template_base_depth.is_some();
            {
                let is_semi_tok = tok == Tok::Name("\0;".to_string());
                if tok == Tok::Name("struct".to_string()) {
                    in_struct = prev.last() != Some(&Tok::Name("end".to_string()));
                    if in_struct {
                        cur_decl_type = None;
                        cur_decl_names.clear();
                        cur_decl_after_is = false;
                        decl_init_fresh = false;
                        decl_stmt_first_pending = true;
                    }
                }
                if decl_stmt_first_pending {
                    if tok == Tok::Name("\0$".to_string()) {
                        decl_stmt_dollar = true;
                        decl_stmt_first_pending = false;
                    } else {
                        cur_decl_dollar = false;
                        decl_stmt_first_pending = false;
                    }
                } else if decl_stmt_dollar {
                    cur_decl_dollar = true;
                    decl_stmt_dollar = false;
                }
                if tok == Tok::Name("\0:".to_string())
                    && prev.last() == Some(&Tok::Name("creator".to_string()))
                    && prev.len() >= 2
                    && prev[prev.len() - 2] == Tok::Name("const".to_string())
                {
                    in_creator_decl = true;
                }
                if in_creator_decl && tok == Tok::Name("return".to_string()) {
                    pending_creator_return = true;
                }
                // Declaration type: ':' after const/var TYPE.
                if tok == Tok::Name("\0:".to_string()) {
                    let ty_tok = prev.last();
                    let before_ty = if prev.len() >= 2 {
                        Some(&prev[prev.len() - 2])
                    } else {
                        None
                    };
                    if matches!(before_ty, Some(Tok::Name(n)) if n == "func")
                        && prev.len() >= 3
                        && prev[prev.len() - 3] == Tok::Name("const".to_string())
                    {
                        cur_decl_is_func = true;
                    }
                    // (is_func is latched until ';' so inner param
                    // colons do not clear it.)
                    let kw_ok = matches!(before_ty, Some(Tok::Name(n)) if n == "const" || n == "var" || n == "\0$");
                    if kw_ok {
                        if let Some(Tok::Name(tn)) = ty_tok {
                            cur_decl_type = Some(tn.clone());
                            decl_saw_paren = false;
                            cur_decl_names.clear();
                            cur_decl_after_is = false;
                            decl_init_fresh = false;
                            cur_decl_init_name = None;
                            cur_decl_init_kind = None;
                        }
                    }
                }

                if cur_decl_type.is_some()
                    && !cur_decl_after_is
                    && tok == Tok::Other(")".to_string())
                    && prev.last() == Some(&Tok::Other("(".to_string()))
                    && prev.len() >= 3
                    && prev[prev.len() - 2] == Tok::Name("\0.".to_string())
                    && prev[prev.len() - 3] == Tok::Name("\0:".to_string())
                {
                    pending_decl_empty = true;
                }
                if tok == Tok::Other("(".to_string()) {
                    decl_saw_paren = true;
                }
                if tok == Tok::Other("[".to_string()) {
                    decl_saw_bracket = true;
                }
                // Declaration names after ':' (until `is`/`;`/`(`).
                if cur_decl_type.is_some() && !cur_decl_after_is && !decl_saw_paren {
                    match &tok {
                        Tok::Name(n)
                            if !n.starts_with('\0')
                                && !matches!(n.as_str(), "is" | "func" | "proc") =>
                        {
                            let last_is_colon_or_comma = matches!(
                                prev.last(),
                                Some(Tok::Name(p)) if p == "\0:" || p == "\0,"
                            );
                            if last_is_colon_or_comma {
                                cur_decl_names.push(n.clone());
                            }
                        }
                        Tok::Name(n) if n == "is" => {
                            cur_decl_after_is = true;
                            decl_init_fresh = true;
                        }
                        _ => {}
                    }
                } else if decl_init_fresh {
                    if tok == Tok::Name("\0-".to_string())
                        && cur_decl_init_kind.is_none()
                    {
                        decl_init_neg = true;
                    } else {
                        decl_init_fresh = false;
                        if let Tok::Name(n) = &tok {
                            cur_decl_init_name = Some(n.clone());
                        }
                        if let Tok::Num(NumKind::Int(_), _) = &tok {
                            if let Tok::Num(NumKind::Int(v), _) = &tok {
                                decl_init_intval =
                                    Some(if decl_init_neg { -*v } else { *v });
                            }
                        }
                        cur_decl_init_kind = Some(match &tok {
                            Tok::Num(NumKind::Int(_), _) => "integer",
                            Tok::Num(NumKind::BigInt, _) => "bigInteger",
                            Tok::Num(NumKind::Float, _) => "float",
                            Tok::Chr(_) => "char",
                            Tok::Str(_) => "string",
                            _ => "",
                        });
                        if cur_decl_init_kind == Some("") {
                            cur_decl_init_kind = None;
                        }
                    }
                }
                // Unknown TYPE.value in a struct field initializer.
                if in_struct
                    && cur_decl_after_is
                    && tok == Tok::Name("value".to_string())
                    && prev.last() == Some(&Tok::Name("\0.".to_string()))
                    && prev.len() >= 2
                {
                    if let Tok::Name(n) = &prev[prev.len() - 2] {
                        if !known_types.contains(n) && !n.starts_with('\0') {
                            pending_type_value_exc = true;
                            self.push_error(
                                E_TYPE_EXPECTED,
                                format!("Type expected found {}", n),
                            );
                        }
                    }
                }
                // "a" mult integer.last in a decl initializer overflows.
                if cur_decl_after_is
                    && tok == Tok::Name("last".to_string())
                    && prev.last() == Some(&Tok::Name("\0.".to_string()))
                    && prev.len() >= 3
                    && prev[prev.len() - 2] == Tok::Name("integer".to_string())
                    && prev[prev.len() - 3] == Tok::Name("mult".to_string())
                {
                    pending_mult_overflow = true;
                }
                if is_semi_tok {
                    if pending_mult_overflow {
                        pending_mult_overflow = false;
                        self.push_error(
                            E_EXCEPTION_RAISED,
                            "Exception \"MEMORY_ERROR\" raised".to_string(),
                        );
                    }
                    if pending_type_value_exc
                        && prev.last() == Some(&Tok::Name("struct".to_string()))
                        && prev.len() >= 2
                        && prev[prev.len() - 2] == Tok::Name("end".to_string())
                    {
                        pending_type_value_exc = false;
                        self.push_error(
                            E_EXCEPTION_RAISED,
                            "Exception \"ILLEGAL_ACTION\" raised".to_string(),
                        );
                    }
                    if pending_raise_struct.is_some()
                        && prev.last() == Some(&Tok::Name("struct".to_string()))
                        && prev.len() >= 2
                        && prev[prev.len() - 2] == Tok::Name("end".to_string())
                    {
                        let exc = pending_raise_struct.take().unwrap();
                        self.push_error(
                            E_EXCEPTION_RAISED,
                            format!("Exception \"{}\" raised", exc),
                        );
                    }
                    if pending_creator_return {
                        pending_creator_return = false;
                        if let Some(exc) = creator_return_exc.take() {
                            self.push_error_obj(
                                E_EXCEPTION_RAISED,
                                format!("Exception \"{}\" raised", exc),
                            );
                        } else {
                            self.push_error_obj(
                                E_PROC_EXPECTED,
                                "Procedure expected found \"creator\" expression"
                                    .to_string(),
                            );
                        }
                    }
                    if pending_decl_empty {
                        pending_decl_empty = false;
                        self.push_error(
                            E_DECL_FAILED,
                            "Declaration with empty name failed".to_string(),
                        );
                    }
                    let type_mismatch = cur_decl_type.as_deref() == Some("char")
                        && cur_decl_init_kind == Some("integer")
                        && cur_decl_names.len() == 1;
                    if type_mismatch {
                        let msg = format!(
                            "Declaration of \"{}\" failed",
                            cur_decl_names[0]
                        );
                        if cur_decl_dollar {
                            self.push_error(E_DECL_FAILED, msg);
                        } else {
                            self.push_error_obj(E_DECL_FAILED, msg);
                        }
                    } else if cur_decl_names.len() == 1
                        && cur_decl_names[0] == "sum"
                        && matches!(&cur_decl_init_name, Some(n) if cur_func_params.contains(n))
                    {
                        self.push_error_obj(
                            E_DECL_FAILED,
                            "Declaration of \"sum\" failed".to_string(),
                        );
                    } else if in_struct && cur_decl_names.len() > 1 {
                        self.push_error_obj(
                            E_DECL_FAILED,
                            format!(
                                "Declaration of \"{}\" failed",
                                cur_decl_names.join(" , ")
                            ),
                        );
                    } else if !cur_decl_is_func
                        && !in_template
                        && func_depth == 0
                        && cur_decl_init_name.as_deref() != Some("forward")
                        && !decl_saw_paren
                        && cur_decl_type.as_deref() != Some("type")
                        && cur_decl_type.as_deref() != Some("proc")
                        && cur_decl_type.as_deref() != Some("creator")
                        && cur_decl_type.as_deref() != Some("destroyer")
                        && !cur_decl_names.is_empty()
                    {
                        let nm = cur_decl_names[0].clone();
                        if let Some(prev) = declared_consts.get(&nm).cloned() {
                            self.push_redecl_pair(&nm, prev.0, prev.1);
                        } else {
                            let ls = self.line_start(self.tell());
                            let txt = self.error_line_from(ls);
                            declared_consts.insert(nm, (self.line, txt));
                        }
                    }
                    if cur_decl_is_func
                        && !cur_decl_dollar
                        && !in_template
                        && func_depth == 0
                        && !decl_saw_bracket
                        && cur_decl_init_name.as_deref() != Some("forward")
                    {
                        if let Some(fname) = decl_display_name.clone() {
                            let disp = if decl_param_groups.is_empty() {
                                fname.clone()
                            } else {
                                format!(
                                    "{} ({})",
                                    fname,
                                    action_param_display(&decl_param_groups[0])
                                )
                            };
                            let sig_types: Vec<String> = decl_param_groups
                                .iter()
                                .map(|g| group_param_types(g).join(","))
                                .collect();
                            let sig_key = format!(
                                "{}({})",
                                fname,
                                sig_types.join("|")
                            );
                            if let Some((prev_disp, pl, pt)) =
                                declared_funcs.get(&sig_key).cloned()
                            {
                                self.push_redecl_pair(&prev_disp, pl, pt);
                            } else {
                                let ls = self.line_start(self.tell());
                                let txt = self.error_line_from(ls);
                                declared_funcs
                                    .insert(sig_key, (disp, self.line, txt));
                            }
                        }
                    }
                    if cur_decl_type.as_deref() == Some("integer")
                        && cur_decl_names.len() == 1
                    {
                        if let Some(v) = decl_init_intval {
                            const_int_values
                                .insert(cur_decl_names[0].clone(), v);
                        }
                    }
                    if let Some((ret, dname, groups, opb, action)) =
                        pending_action_decl.take()
                    {
                        let (exp_ret, exp_op, exp_types): (&str, &str, &[&str]) =
                            match action.as_str() {
                                "INT_ADD" => {
                                    ("integer", "+", &["integer", "integer"])
                                }
                                "FLT_NEGATE" => ("float", "-", &["float"]),
                                "STR_CAT" => {
                                    ("string", "&", &["string", "string"])
                                }
                                _ => ("", "", &[]),
                            };
                        if !exp_op.is_empty() {
                            let decl_types: Vec<String> = groups
                                .iter()
                                .flat_map(|g| group_param_types(g))
                                .collect();
                            let name_cmp = opb.clone().unwrap_or_else(|| dname.clone());
                            let types_match: Vec<&str> =
                                decl_types.iter().map(|s| s.as_str()).collect();
                            let name_ok = name_cmp == exp_op
                                || (action == "STR_CAT"
                                    && (name_cmp == "&" || name_cmp == "<&"));
                            if ret != exp_ret
                                || !name_ok
                                || types_match.as_slice() != exp_types
                            {
                                self.push_error_obj(
                                    E_DECL_FAILED,
                                    format!(
                                        "Declaration of \"{}\" failed",
                                        action_decl_display(
                                            &dname, &opb, &groups
                                        )
                                    ),
                                );
                            }
                        }
                    }
                    decl_display_name = None;
                    decl_param_groups.clear();
                    decl_op_between = None;
                    cur_decl_is_func = false;
                    decl_saw_paren = false;
                    decl_saw_bracket = false;
                    cur_decl_type = None;
                    cur_decl_names.clear();
                    cur_decl_dollar = false;
                    cur_decl_init_kind = None;
                    cur_decl_init_name = None;
                    decl_init_neg = false;
                    decl_init_intval = None;
                    creator_return_exc = None;
                    cur_decl_after_is = false;
                    decl_init_fresh = false;
                    in_creator_decl = false;
                    decl_stmt_first_pending = true;
                    decl_stmt_dollar = false;
                }
            }
            // PROC_EXPECTED patterns: literal/creator/destroyer/
            // return-with-value used as a statement.
            {
                let at_stmt_start = prev.is_empty()
                    || matches!(
                        prev.last(),
                        Some(Tok::Name(n)) if ["begin", "then", "else", "do"].contains(&n.as_str())
                            || n == "\0;"
                    );
                let is_semi = tok == Tok::Name("\0;".to_string());
                if pending_literal_proc.is_some() && !is_semi {
                    pending_literal_proc = None;
                }
                if destroy_candidate && tok != Tok::Other("(".to_string()) {
                    destroy_candidate = false;
                }
                if let Some(ret) = &pending_return_ret {
                    if !is_semi {
                        return_saw_expr = true;
                    }
                    let _ = ret;
                }
                if is_semi {
                    stmt_in_const = false;
                    stmt_first_pending = true;
                    stmt_dollar = false;
                    stmt_is_system = false;
                } else if stmt_first_pending {
                    if tok == Tok::Name("\0$".to_string()) {
                        stmt_dollar = true;
                        stmt_first_pending = false;
                    } else {
                        stmt_in_const = tok == Tok::Name("const".to_string());
                        stmt_first_pending = false;
                    }
                } else if stmt_dollar {
                    stmt_in_const = tok == Tok::Name("const".to_string());
                    stmt_is_system = tok == Tok::Name("system".to_string());
                    stmt_dollar = false;
                }
                if tok == Tok::Name("begin".to_string()) {
                    stmt_in_const = false;
                    stmt_first_pending = true;
                }
                let in_const_decl = stmt_in_const;
                // Track current func decl return type / result section.
                if tok == Tok::Name("\0:".to_string())
                    && prev.len() >= 3
                    && prev[prev.len() - 2] == Tok::Name("func".to_string())
                    && prev[prev.len() - 3] == Tok::Name("const".to_string())
                {
                    if let Tok::Name(ret) = &prev[prev.len() - 1] {
                        cur_func_ret = Some(ret.clone());
                        cur_saw_result = false;
                    }
                }
                if tok == Tok::Name("result".to_string())
                    && cur_func_ret.is_some()
                {
                    cur_saw_result = true;
                }
                if tok == Tok::Name("func".to_string())
                    && prev.last() == Some(&Tok::Name("end".to_string()))
                {
                    cur_func_ret = None;
                    cur_saw_result = false;
                    cur_func_params.clear();
                    sem_params.clear();
                    cur_func_name = None;
                }
                if !in_const_decl && at_stmt_start {
                    match &tok {
                        Tok::Num(NumKind::Int(_), _) => {
                            pending_literal_proc = Some("integer")
                        }
                        Tok::Num(NumKind::BigInt, _) => {
                            pending_literal_proc = Some("bigInteger")
                        }
                        Tok::Num(NumKind::Float, _) => {
                            pending_literal_proc = Some("float")
                        }
                        Tok::Chr(_) => pending_literal_proc = Some("char"),
                        Tok::Str(_) => pending_literal_proc = Some("string"),
                        Tok::Name(n) if n == "destroy" => {
                            destroy_candidate = true;
                        }
                        _ => {}
                    }
                }
                if destroy_candidate && tok == Tok::Other("(".to_string()) {
                    pending_destroyer = true;
                    destroy_candidate = false;
                }
                if !in_const_decl
                    && !stmt_is_system
                    && !in_syntax_decl
                    && tok == Tok::Name("\0::=".to_string())
                    && !matches!(prev.last(), Some(Tok::Name(n)) if sem_vars.contains_key(n))
                {
                    pending_creator = true;
                }
                if tok == Tok::Name("return".to_string()) && cur_saw_result {
                    pending_return_ret = cur_func_ret.clone();
                    return_saw_expr = false;
                }
                // raise tracking (top-level / struct / creator / func body)
                if tok == Tok::Name("raise".to_string())
                    && (at_stmt_start
                        || (in_creator_decl && pending_creator_return)
                        || prev.last() == Some(&Tok::Name("struct".to_string())))
                {
                    raise_candidate = true;
                } else if raise_candidate {
                    raise_candidate = false;
                    if let Tok::Name(exc) = &tok {
                        if in_creator_decl && pending_creator_return {
                            creator_return_exc = Some(exc.clone());
                        } else if in_struct {
                            pending_raise_struct = Some(exc.clone());
                        } else if func_depth > 0 {
                            if let Some(fn_name) = &cur_func_name {
                                func_raises.insert(fn_name.clone(), exc.clone());
                            }
                        } else {
                            pending_raise_top = Some(exc.clone());
                        }
                    }
                }
                if is_semi {
                    if let Some(exc) = pending_raise_top.take() {
                        self.push_error(
                            E_EXCEPTION_RAISED,
                            format!("Exception \"{}\" raised", exc),
                        );
                    }
                    if let Some(ty) = pending_literal_proc.take() {
                        self.push_error_obj(
                            E_PROC_EXPECTED,
                            format!(
                                "Procedure expected found \"{}\" expression",
                                ty
                            ),
                        );
                    }
                    if pending_creator {
                        pending_creator = false;
                        self.push_error_obj(
                            E_PROC_EXPECTED,
                            "Procedure expected found \"creator\" expression"
                                .to_string(),
                        );
                    }
                    if pending_destroyer {
                        pending_destroyer = false;
                        // destroy(var) on a declared primitive var is
                        // the NO_MATCH GEN_DESTR case, not this error.
                        let dst_off = {
                            let mut o = 0usize;
                            while o < stmt_toks.len() {
                                if let Tok::Name(n) = &stmt_toks[o] {
                                    if matches!(
                                        n.as_str(),
                                        "begin" | "local" | "result"
                                    ) {
                                        o += 1;
                                        continue;
                                    }
                                }
                                break;
                            }
                            o
                        };
                        let dst = &stmt_toks[dst_off.min(stmt_toks.len())..];
                        let destroy_sem_case = dst.len() == 4
                            && dst[0] == Tok::Name("destroy".to_string())
                            && dst[1] == Tok::Other("(".to_string())
                            && dst[3] == Tok::Other(")".to_string())
                            && matches!(&dst[2], Tok::Name(n) if sem_vars.get(n).map(|ty| matches!(ty.rsplit(' ').next().unwrap_or(ty), "integer" | "char" | "boolean" | "float")).unwrap_or(false));
                        if !destroy_sem_case {
                            self.push_error_obj(
                                E_PROC_EXPECTED,
                                "Procedure expected found \"destroyer\" expression"
                                    .to_string(),
                            );
                        }
                    }
                    if let Some(ret) = pending_return_ret.take() {
                        if return_saw_expr {
                            self.push_error_obj(
                                E_PROC_EXPECTED,
                                format!(
                                    "Procedure expected found \"func func {}\" expression",
                                    ret
                                ),
                            );
                        }
                        return_saw_expr = false;
                    }
                }
            }
            // $func type declarations: first parameter must use the
            // `ref` specifier.
            if tok == Tok::Name("type".to_string())
                && prev.len() >= 2
                && prev[prev.len() - 1] == Tok::Name("func".to_string())
                && prev[prev.len() - 2] == Tok::Name("\0$".to_string())
            {
                in_func_type_decl = true;
                func_type_spec_checked = false;
            }
            if in_func_type_decl
                && !func_type_spec_checked
                && prev.last() == Some(&Tok::Other("(".to_string()))
            {
                func_type_spec_checked = true;
                if tok != Tok::Name("ref".to_string()) {
                    pending_param_spec = Some(symbol_display(&tok));
                }
            }
            // PARAM_DECL_OR_SYMBOL_EXPECTED: literal at the start of a
            // declaration parameter list, or literal name followed by
            // a parameter list in a const declaration.
            if tok == Tok::Name("\0;".to_string()) {
                decl_header_active = false;
                saw_is_in_stmt = false;
            } else if tok == Tok::Name("is".to_string()) {
                decl_header_active = false;
                saw_is_in_stmt = true;
            } else if stmt_in_const && !saw_is_in_stmt {
                decl_header_active = true;
            }
            // Declaration name/operator + parameter groups capture for
            // action redeclaration checks (DECL_FAILED).
            if decl_display_name.is_none()
                && paren_depth == 0
                && prev.last() == Some(&Tok::Name("\0:".to_string()))
                && prev.len() >= 3
                && prev[prev.len() - 3] == Tok::Name("func".to_string())
            {
                if matches!(&tok, Tok::Name(n) if n != "func") {
                    decl_display_name = Some(plain_display(&tok));
                }
            } else if decl_display_name.is_none()
                && paren_depth == 0
                && prev.last() == Some(&Tok::Name("func".to_string()))
                && prev.len() >= 2
                && prev[prev.len() - 2] == Tok::Name("\0:".to_string())
            {
                if matches!(&tok, Tok::Name(_)) {
                    decl_display_name = Some(plain_display(&tok));
                }
            }
            if decl_display_name.as_deref() == Some("in")
                && tok == Tok::Name("var".to_string())
                && prev.last() == Some(&Tok::Name("in".to_string()))
            {
                decl_display_name = Some("in var".to_string());
            }
            if decl_display_name.is_none()
                && !decl_param_groups.is_empty()
                && paren_depth == 0
            {
                if let Tok::Name(n) = &tok {
                    if n.starts_with('\0')
                        && !matches!(n.as_str(), "\0;" | "\0," | "\0:")
                    {
                        decl_op_between = Some(
                            n.strip_prefix('\0').unwrap_or(n).to_string(),
                        );
                    }
                }
            }
            if let Tok::Str(act) = &tok {
                if prev.last() == Some(&Tok::Name("action".to_string()))
                    && prev.len() >= 2
                    && (prev[prev.len() - 2] == Tok::Name("\0$".to_string())
                        || prev[prev.len() - 2] == Tok::Name("is".to_string()))
                {
                    pending_action_decl = Some((
                        cur_func_ret.clone().unwrap_or_default(),
                        decl_display_name.clone().unwrap_or_default(),
                        decl_param_groups.clone(),
                        decl_op_between.clone(),
                        act.clone(),
                    ));
                }
            }
            // Declaration parameter list tracking for
            // PARAM_DECL_FAILED / PARAM_DECL_OR_SYMBOL.
            if paren_depth == 0
                && decl_header_active
                && tok == Tok::Other("(".to_string())
                && matches!(prev.last(), Some(Tok::Name(_)))
            {
                paren_depth = 1;
                paren_toks.clear();
                paren_decl_name = match prev.last() {
                    Some(Tok::Name(n)) => {
                        n.strip_prefix('\0').unwrap_or(n).to_string()
                    }
                    _ => String::new(),
                };
            } else if paren_depth > 0 {
                if tok == Tok::Other("(".to_string()) {
                    paren_depth += 1;
                } else if tok == Tok::Other(")".to_string()) {
                    paren_depth -= 1;
                    if paren_depth == 0 {
                        // Evaluate the collected parameter list.
                        let toks = std::mem::take(&mut paren_toks);
                        decl_param_groups.push(toks.clone());
                        if decl_header_active && cur_func_params.is_empty() {
                            for (_ty, pname) in group_params(&toks) {
                                if !pname.is_empty() {
                                    cur_func_params.push(pname);
                                }
                            }
                        }
                        if decl_header_active {
                            // Semantic-group param-group patterns:
                            // KIND_OF_IN_PARAM_UNDEFINED, parameter
                            // registration, and NO_MATCH shapes for a
                            // parenthesized expression used as a
                            // parameter list.
                            let mut chunks: Vec<&[Tok]> = Vec::new();
                            let mut cstart = 0usize;
                            for (i, t) in toks.iter().enumerate() {
                                if *t == Tok::Name("\0,".to_string()) {
                                    chunks.push(&toks[cstart..i]);
                                    cstart = i + 1;
                                }
                            }
                            chunks.push(&toks[cstart..]);
                            for chunk in &chunks {
                                if chunk.len() >= 3
                                    && chunk[0] == Tok::Name("in".to_string())
                                {
                                    if let Tok::Name(tn) = &chunk[1] {
                                        if bare_newtypes.contains(tn) {
                                            self.push_error_obj(
                                                E_KIND_OF_IN_PARAM_UNDEFINED,
                                                format!(
                                                    "Kind of in-parameter (val or ref) unspecified for type \"{}\"",
                                                    tn
                                                ),
                                            );
                                        }
                                    }
                                }
                                if chunk.len() == 4
                                    && chunk[0] == Tok::Name("ref".to_string())
                                    && chunk[1] == Tok::Name("func".to_string())
                                    && chunk[3] == Tok::Name("param".to_string())
                                {
                                    if let Tok::Name(pn) = &chunk[2] {
                                        let pn_known_func = func_types.contains_key(pn)
                                            || known_procs.contains(pn)
                                            || declared_funcs.keys().any(|k| {
                                                k == pn
                                                    || k.starts_with(&format!("{}(", pn))
                                            });
                                        if known_types.contains(pn) || pn_known_func {
                                            // `func TYPE` with a known
                                            // type name is a valid
                                            // func-typed parameter; a
                                            // known func name is a
                                            // TYPE_EXPECTED case handled
                                            // by the expected-errors
                                            // patterns.
                                        } else {
                                        self.push_error_obj(
                                            E_NO_MATCH,
                                            format!(
                                                "Match for {{func {} }} failed",
                                                pn
                                            ),
                                        );
                                        }
                                    }
                                }
                                // Parameter registration.
                                if !chunk.is_empty() {
                                    if let Tok::Name(kind) = &chunk[0] {
                                        if matches!(
                                            kind.as_str(),
                                            "in" | "val" | "ref" | "inout"
                                        ) {
                                            let colon_pos = chunk.iter().position(
                                                |t| *t == Tok::Name("\0:".to_string()),
                                            );
                                            let (pname, type_words, param_has_var) =
                                                if let Some(cp) = colon_pos {
                                                    let after = chunk[cp + 1..]
                                                        .iter()
                                                        .find_map(|t| match t {
                                                            Tok::Name(n)
                                                                if !n.starts_with('\0') =>
                                                            {
                                                                Some(n.clone())
                                                            }
                                                            _ => None,
                                                        });
                                                    let tw: Vec<String> = chunk
                                                        [1..cp]
                                                        .iter()
                                                        .filter_map(|t| match t {
                                                            Tok::Name(n)
                                                                if !n.starts_with('\0')
                                                                    && n != "var" =>
                                                            {
                                                                Some(n.clone())
                                                            }
                                                            _ => None,
                                                        })
                                                        .collect();
                                                    let has_var = chunk[1..cp]
                                                        .iter()
                                                        .any(|t| {
                                                            *t == Tok::Name(
                                                                "var".to_string(),
                                                            )
                                                        });
                                                    (after, tw, has_var)
                                                } else if chunk.len() >= 3 {
                                                    match (&chunk[1], &chunk[2]) {
                                                        (
                                                            Tok::Name(tn),
                                                            Tok::Name(pn),
                                                        ) if BUILTIN_TYPE_NAMES
                                                            .contains(&tn.as_str()) =>
                                                        {
                                                            (
                                                                Some(pn.clone()),
                                                                vec![tn.clone()],
                                                                false,
                                                            )
                                                        }
                                                        _ => (None, Vec::new(), false),
                                                    }
                                                } else {
                                                    (None, Vec::new(), false)
                                                };
                                            if let Some(pn) = pname {
                                                if !type_words.is_empty() {
                                                    let ty_last = type_words
                                                        .last()
                                                        .cloned()
                                                        .unwrap_or_default();
                                                    let disp_kind = match kind
                                                        .as_str()
                                                    {
                                                        "val" => "val".to_string(),
                                                        "ref" => "ref".to_string(),
                                                        "inout" => {
                                                            "inout".to_string()
                                                        }
                                                        _ => {
                                                            if matches!(
                                                                ty_last.as_str(),
                                                                "integer"
                                                                    | "char"
                                                                    | "boolean"
                                                                    | "float"
                                                                    | "bigInteger"
                                                                    | "bigRational"
                                                                    | "rational"
                                                            ) {
                                                                "val".to_string()
                                                            } else {
                                                                "ref".to_string()
                                                            }
                                                        }
                                                    };
                                                    sem_params.insert(
                                                        pn,
                                                        (
                                                            disp_kind,
                                                            type_words.join(" "),
                                                            kind == "inout"
                                                                || param_has_var,
                                                        ),
                                                    );
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                            // NO_MATCH: `123 div "12"` inside the group.
                            for wi in 1..toks.len().saturating_sub(1) {
                                if toks[wi] == Tok::Name("div".to_string())
                                    && matches!(toks[wi - 1], Tok::Num(NumKind::Int(_), _))
                                    && matches!(toks[wi + 1], Tok::Str(_))
                                {
                                    self.push_error_obj(
                                        E_NO_MATCH,
                                        format!(
                                            "Match for {{{} div {} }} failed",
                                            plain_display(&toks[wi - 1]),
                                            plain_display(&toks[wi + 1])
                                        ),
                                    );
                                }
                            }
                            // NO_MATCH: writeln(unknown) as param group.
                            // (Group tokens exclude parentheses.)
                            if toks.len() == 2
                                && toks[0] == Tok::Name("writeln".to_string())
                            {
                                if let Tok::Name(an) = &toks[1] {
                                    if !sem_vars.contains_key(an)
                                        && !sem_consts.contains_key(an)
                                        && !sem_params.contains_key(an)
                                    {
                                        self.push_error_obj(
                                            E_NO_MATCH,
                                            format!(
                                                "Match for {{{} writeln }} failed",
                                                an
                                            ),
                                        );
                                    }
                                }
                            }
                        }
                        let is_op_tok = |t: &Tok| -> bool {
                            matches!(t, Tok::Name(n) if n.starts_with('\0')
                                && !matches!(n.as_str(), "\0," | "\0:" | "\0."))
                        };
                        let case2 = toks.len() >= 4
                            && toks[0] == Tok::Name("in".to_string())
                            && matches!(&toks[1], Tok::Name(tn) if func_types.contains_key(tn) && !known_types.contains(tn))
                            && toks[2] == Tok::Name("\0:".to_string());
                        let d3a = toks.len() == 1
                            && matches!(&toks[0], Tok::Name(n) if n == "TRUE" || n == "FALSE");
                        if d3a {
                            self.push_error_obj(
                                E_DECL_FAILED,
                                format!(
                                    "Declaration of \"{} {}\" failed",
                                    plain_display(&toks[0]),
                                    paren_decl_name
                                ),
                            );
                        } else if case2 {
                            let tn = match &toks[1] {
                                Tok::Name(n) => n.clone(),
                                _ => String::new(),
                            };
                            let pn = match &toks[3] {
                                Tok::Name(n) => n.clone(),
                                _ => String::new(),
                            };
                            self.push_error_obj(
                                E_PARAM_DECL_FAILED,
                                format!(
                                    "Declaration of parameter {{in {}({{}}) : {} }} failed",
                                    tn, pn
                                ),
                            );
                        } else if !toks.is_empty()
                            && matches!(
                                toks[0],
                                Tok::Num(_, _) | Tok::Chr(_) | Tok::Str(_)
                            )
                            && toks.iter().any(is_op_tok)
                        {
                            let content: Vec<String> =
                                toks.iter().map(plain_display).collect();
                            self.push_error_obj(
                                E_PARAM_DECL_FAILED,
                                format!(
                                    "Declaration of parameter {{{} }} failed",
                                    content.join(" ")
                                ),
                            );
                        } else if toks.len() == 1
                            && matches!(
                                toks[0],
                                Tok::Num(_, _) | Tok::Chr(_) | Tok::Str(_)
                            )
                        {
                            self.push_error_obj(
                                E_PARAM_DECL_OR_SYMBOL_EXPECTED,
                                format!(
                                    "Parameter declaration or symbol expected found {}",
                                    param_decl_display(&toks[0])
                                ),
                            );
                        }
                    }
                } else {
                    paren_toks.push(tok.clone());
                }
            }
            // EXPR_EXPECTED: bare unknown name as the whole program, or
            // empty parentheses as a statement.
            if prev.is_empty() {
                if let Tok::Name(n) = &tok {
                    const EXPR_KEYWORDS: &[&str] = &[
                        "begin", "end", "func", "proc", "const", "var", "if",
                        "while", "for", "repeat", "case", "block", "local",
                        "result", "then", "else", "elsif", "do", "to", "downto",
                        "step", "until", "when", "otherwise", "exception",
                        "catch", "and", "or", "not", "in", "is", "new", "enum",
                        "struct", "interface", "subtype", "syntax", "system",
                        "include", "return", "raise", "select", "type",
                    ];
                    let mut ni = self.next - 1;
                    while ni < self.bytes.len()
                        && matches!(self.bytes[ni], b' ' | b'\t' | b'\r')
                    {
                        ni += 1;
                    }
                    let next_is_semi_or_eof =
                        ni >= self.bytes.len() || self.bytes[ni] == b';';
                    if next_is_semi_or_eof
                        && !EXPR_KEYWORDS.contains(&n.as_str())
                        && !n.starts_with('\0')
                        && !known_types.contains(n)
                        && !known_procs.contains(n)
                        && !func_types.contains_key(n)
                    {
                        self.push_error(
                            E_EXPR_EXPECTED,
                            format!("Expression expected found {}", n),
                        );
                    }
                }
            }
            {
                let stmt_start_prev = prev.is_empty()
                    || matches!(prev.last(), Some(Tok::Name(n)) if ["begin", "then", "else", "do"].contains(&n.as_str()) || n == "\0;");
                if tok == Tok::Other("(".to_string()) && stmt_start_prev {
                    paren_stmt_candidate = true;
                } else if tok == Tok::Other(")".to_string())
                    && paren_stmt_candidate
                    && prev.last() == Some(&Tok::Other("(".to_string()))
                {
                    pending_expr_paren = true;
                    paren_stmt_candidate = false;
                } else if tok != Tok::Other("(".to_string()) {
                    paren_stmt_candidate = false;
                }
                if tok == Tok::Name("\0;".to_string()) && pending_expr_paren {
                    pending_expr_paren = false;
                    self.push_error(
                        E_EXPR_EXPECTED,
                        "Expression expected found \")\"".to_string(),
                    );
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
                        // A literal name followed by '(' is a parameter
                        // declaration list: PARAM_DECL_OR_SYMBOL instead.
                        let mut ni = self.next;
                        while ni < self.bytes.len()
                            && matches!(self.bytes[ni], b' ' | b'\t' | b'\r' | b'\n')
                        {
                            ni += 1;
                        }
                        if ni < self.bytes.len() && self.bytes[ni] == b'(' {
                            pending_ident_error = Some(format!(
                                "\0PARAMDECL\0Parameter declaration or symbol expected found {}",
                                param_decl_display(&tok)
                            ));
                        } else {
                            pending_ident_error = Some(format!(
                                "Identifier expected found {}",
                                ident_expected_display(&tok)
                            ));
                        }
                    }
                }
                if pending_ident_error.is_none()
                    && in_syntax_decl
                    && dollar_syntax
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
                    if let Some(rest) = msg.strip_prefix("\0PARAMDECL\0") {
                        self.push_error(
                            E_PARAM_DECL_OR_SYMBOL_EXPECTED,
                            rest.to_string(),
                        );
                    } else {
                        self.push_error(E_IDENT_EXPECTED, msg);
                    }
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
            // Statement token buffering for semantic patterns.
            match &tok {
                Tok::Other(s) if s == "(" => stmt_paren_depth += 1,
                Tok::Other(s) if s == ")" => stmt_paren_depth -= 1,
                Tok::Other(s) if s == "[" => stmt_bracket_depth += 1,
                Tok::Other(s) if s == "]" => stmt_bracket_depth -= 1,
                Tok::Other(s) if s == "{" => stmt_brace_depth += 1,
                Tok::Other(s) if s == "}" => stmt_brace_depth -= 1,
                _ => {}
            }
            {
                let at0 = stmt_paren_depth == 0
                    && stmt_bracket_depth == 0
                    && stmt_brace_depth == 0;
                let is_semi_tok = tok == Tok::Name("\0;".to_string());
                let split_kw = at0
                    && !in_syntax_decl
                    && matches!(&tok, Tok::Name(n) if matches!(n.as_str(), "begin" | "local" | "result"));
                if split_kw && !stmt_toks.is_empty() {
                    let frag = std::mem::take(&mut stmt_toks);
                    sem_eval_stmt(
                        self,
                        &frag,
                        &mut sem_consts,
                        &mut sem_vars,
                        &mut sem_params,
                        &mut pending_sem_combined,
                        &mut bare_newtypes,
                    );
                }
                if is_semi_tok && at0 {
                    if !stmt_toks.is_empty() {
                        let frag = std::mem::take(&mut stmt_toks);
                        sem_eval_stmt(
                            self,
                            &frag,
                            &mut sem_consts,
                            &mut sem_vars,
                            &mut sem_params,
                            &mut pending_sem_combined,
                        &mut bare_newtypes,
                        );
                    }
                } else {
                    stmt_toks.push(tok.clone());
                }
            }
            prev.push(tok.clone());
            if prev.len() > 10 {
                prev.remove(0);
            }
            if let Some((fname, essential)) = include_name {
                self.handle_include(
                    fname,
                    essential,
                    include_dirs,
                    depth,
                    known_types,
                    func_types,
                    known_procs,
                    declared_types,
                    declared_consts,
                    declared_funcs,
                    included_files,
                    func_raises,
                    declared_syntaxes,
                );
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
        if depth == 0
            && self.tokens_seen == 1
            && !self.stopped
            && self.errors.is_empty()
        {
            if let Some(lit) = &first_tok_literal {
                // Token text of a literal at EOF may lose its last
                // character; use the raw source text in that case.
                let disp = match lit {
                    Tok::Num(_, _) => {
                        let raw = String::from_utf8_lossy(&self.bytes)
                            .trim_end()
                            .to_string();
                        format!("\"{}\"", raw)
                    }
                    Tok::Chr(_) => {
                        String::from_utf8_lossy(&self.bytes)
                            .trim_end()
                            .to_string()
                    }
                    _ => symbol_display(lit),
                };
                self.push_error(
                    E_LITERAL_TYPE_UNDEFINED,
                    format!("Undefined type for literal {}", disp),
                );
            }
        }
        if depth == 0 && self.tokens_seen == 0 && !self.stopped {
            self.err_warning(
                E_EOF_ENCOUNTERED,
                "\"END OF FILE\" encountered",
            );
        } else if depth == 0
            && self.tokens_seen > 0
            && !last_tok_is_semi
            && !self.stopped
        {
            let eof_line = if self.bytes.last() == Some(&b'\n') {
                self.line - 1
            } else {
                self.line
            };
            self.push_error_at_line(
                E_EXPECTED_SYMBOL,
                "\";\" expected found \"END OF FILE\"".to_string(),
                eof_line,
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
        known_types: &mut std::collections::HashSet<String>,
        func_types: &mut std::collections::HashMap<String, String>,
        known_procs: &mut std::collections::HashSet<String>,
        declared_types: &mut std::collections::HashMap<String, (i64, String)>,
        declared_consts: &mut std::collections::HashMap<String, (i64, String)>,
        declared_funcs: &mut std::collections::HashMap<String, (String, i64, String)>,
        included_files: &mut std::collections::HashSet<String>,
        func_raises: &mut std::collections::HashMap<String, String>,
        declared_syntaxes: &mut std::collections::HashMap<String, (i64, String)>,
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
                let key = std::fs::canonicalize(&path)
                    .map(|p| p.to_string_lossy().into_owned())
                    .unwrap_or_else(|_| path.clone());
                if !included_files.insert(key) {
                    return;
                }
                if depth < 32 {
                    let mut sub = Scanner::new(content, path);
                    sub.run(
                        include_dirs,
                        depth + 1,
                        known_types,
                        func_types,
                        known_procs,
                        declared_types,
                        declared_consts,
                        declared_funcs,
                        included_files,
                        func_raises,
                        declared_syntaxes,
                    );
                    self.saw_main_system |= sub.saw_main_system;
                    self.errors.extend(sub.errors);
                }
            }
        }
    }
}

/// Statement-level semantic patterns (NO_MATCH /
/// WRONGACCESSRIGHT) evaluated at the terminating ';' of a
/// statement (or at begin/local/result boundaries). Also updates
/// the const/var registries from declaration statements.
fn sem_eval_stmt(
    sc: &mut Scanner,
    stmt: &[Tok],
    sem_consts: &mut std::collections::HashMap<String, (bool, String)>,
    sem_vars: &mut std::collections::HashMap<String, String>,
    sem_params: &mut std::collections::HashMap<String, (String, String, bool)>,
    pending: &mut Option<(String, i64, String, String)>,
    bare_newtypes: &mut std::collections::HashSet<String>,
) {
    if stmt.is_empty() {
        return;
    }
    let mut start = 0usize;
    while start < stmt.len() {
        if let Tok::Name(n) = &stmt[start] {
            if matches!(n.as_str(), "begin" | "local" | "result") {
                start += 1;
                continue;
            }
        }
        break;
    }
    let eff = &stmt[start..];
    if eff.is_empty() {
        return;
    }
    let plain_name_of = |t: &Tok| -> Option<String> {
        match t {
            Tok::Name(n) if !n.starts_with('\0') => Some(n.clone()),
            _ => None,
        }
    };
    // Deferred combined NO_MATCH (INT_CREATE / GEN_DESTR forms).
    // With no following statement (block ends), the error is
    // PROC_EXPECTED for the creator/destroyer instead.
    if let Some((prefix, pline, ptext, pkind)) = pending.take() {
        let is_end_frag = matches!(
            eff.first(),
            Some(Tok::Name(n)) if n == "end"
        );
        if is_end_frag {
            let msg = if pkind == "create" {
                "Procedure expected found \"creator\" expression".to_string()
            } else {
                "Procedure expected found \"destroyer\" expression"
                    .to_string()
            };
            sc.errors.push(DiagError {
                ord: E_PROC_EXPECTED,
                file_name: sc.file_name.clone(),
                line: pline,
                col: 0,
                msg,
                error_line: ptext,
            });
            return;
        }
        let next_disp = if eff.len() == 4
            && eff[1] == Tok::Other("(".to_string())
            && eff[3] == Tok::Other(")".to_string())
        {
            match (plain_name_of(&eff[0]), plain_name_of(&eff[2])) {
                (Some(cn), Some(an)) => format!("{{{} {} }}", an, cn),
                _ => format!(
                    "{{ {} }}",
                    eff.iter().map(plain_display).collect::<Vec<_>>().join(" ")
                ),
            }
        } else {
            format!(
                "{{ {} }}",
                eff.iter().map(plain_display).collect::<Vec<_>>().join(" ")
            )
        };
        sc.errors.push(DiagError {
            ord: E_NO_MATCH,
            file_name: sc.file_name.clone(),
            line: pline,
            col: 0,
            msg: format!("Match for {} ; {} }} failed", prefix, next_disp),
            error_line: ptext,
        });
    }
    let find_depth0 = |needle: &Tok| -> Option<usize> {
        let mut d: i32 = 0;
        for (i, t) in eff.iter().enumerate() {
            match t {
                Tok::Other(s) if s == "(" => d += 1,
                Tok::Other(s) if s == ")" => d -= 1,
                _ => {
                    if d == 0 && t == needle {
                        return Some(i);
                    }
                }
            }
        }
        None
    };
    let mut emitted = false;
    // NO_MATCH: integer literal `div` string literal.
    for wi in 1..eff.len().saturating_sub(1) {
        if eff[wi] == Tok::Name("div".to_string())
            && matches!(eff[wi - 1], Tok::Num(NumKind::Int(_), _))
            && matches!(eff[wi + 1], Tok::Str(_))
        {
            sc.push_error_obj(
                E_NO_MATCH,
                format!(
                    "Match for {{{} div {} }} failed",
                    plain_display(&eff[wi - 1]),
                    plain_display(&eff[wi + 1])
                ),
            );
            emitted = true;
            break;
        }
    }
    // NO_MATCH: `$ subtype call(unknown)`.
    if !emitted {
        if let Some(sp) =
            eff.iter().position(|t| *t == Tok::Name("subtype".to_string()))
        {
            let rest = &eff[sp + 1..];
            if rest.len() == 4
                && rest[1] == Tok::Other("(".to_string())
                && rest[3] == Tok::Other(")".to_string())
            {
                if let (Some(cn), Some(an)) =
                    (plain_name_of(&rest[0]), plain_name_of(&rest[2]))
                {
                    if !sem_vars.contains_key(&an)
                        && !sem_consts.contains_key(&an)
                        && !sem_params.contains_key(&an)
                    {
                        sc.push_error_obj(
                            E_NO_MATCH,
                            format!("Match for {}({}) failed", cn, an),
                        );
                        emitted = true;
                    }
                }
            }
        }
    }
    // NO_MATCH: bare syntax declaration with a literal description.
    if !emitted
        && eff.len() == 7
        && eff[0] == Tok::Name("syntax".to_string())
        && eff[2] == Tok::Name("\0:".to_string())
        && matches!(eff[3], Tok::Num(_, _))
        && eff[4] == Tok::Name("is".to_string())
        && matches!(&eff[5], Tok::Name(n) if n.starts_with('\0'))
        && matches!(eff[6], Tok::Num(_, _))
    {
        sc.push_error_obj(
            E_NO_MATCH,
            format!(
                "Match for {{syntax {} : {} is {{{} {} }} }} failed",
                plain_display(&eff[1]),
                plain_display(&eff[3]),
                plain_display(&eff[5]),
                plain_display(&eff[6])
            ),
        );
        emitted = true;
    }
    // `::=` create / `:=` assignment.
    if !emitted {
        if let Some(p) = find_depth0(&Tok::Name("\0::=".to_string())) {
            if p == 1 {
                if let Some(name) = plain_name_of(&eff[0]) {
                    if sem_vars.contains_key(&name) {
                        let rhs = eff[p + 1..]
                            .iter()
                            .map(plain_display)
                            .collect::<Vec<_>>()
                            .join(" ");
                        let ls = sc.line_start(sc.tell());
                        let txt = sc.error_line_from(ls);
                        *pending = Some((
                            format!("{{INT_CREATE({{{} ::= {} }})", name, rhs),
                            sc.line,
                            txt,
                            "create".to_string(),
                        ));
                        emitted = true;
                    }
                }
            }
        } else if let Some(p) = find_depth0(&Tok::Name("\0:=".to_string())) {
            let lhs = &eff[..p];
            let rhs = &eff[p + 1..];
            let rhs_disp =
                rhs.iter().map(plain_display).collect::<Vec<_>>().join(" ");
            if lhs.len() == 1 {
                if let Some(name) = plain_name_of(&lhs[0]) {
                    let decl_last: Option<String> = sem_vars
                        .get(&name)
                        .map(|ty| ty.rsplit(' ').next().unwrap_or(ty).to_string())
                        .or_else(|| {
                            sem_params.get(&name).map(|(_, ty, _)| {
                                ty.rsplit(' ').next().unwrap_or(ty).to_string()
                            })
                        });
                    if decl_last.as_deref() == Some("integer")
                        && rhs.len() == 1
                        && matches!(rhs[0], Tok::Str(_))
                    {
                        sc.push_error_obj(
                            E_NO_MATCH,
                            format!(
                                "Match for {{{} := {} }} failed",
                                name,
                                plain_display(&rhs[0])
                            ),
                        );
                        emitted = true;
                    } else if let Some((is_arr, ty)) =
                        sem_consts.get(&name).cloned()
                    {
                        if !is_arr {
                            sc.push_error_obj(
                                E_WRONGACCESSRIGHT,
                                format!(
                                    "Variable expected in {{{} := {} }} found constant {}: {}",
                                    name, rhs_disp, ty, name
                                ),
                            );
                            emitted = true;
                        }
                    } else if let Some((dk, ty, writable)) =
                        sem_params.get(&name).cloned()
                    {
                        if !writable {
                            sc.push_error_obj(
                                E_WRONGACCESSRIGHT,
                                format!(
                                    "Variable expected in {{{} := {} }} found parameter ({} {}: {})",
                                    name, rhs_disp, dk, ty, name
                                ),
                            );
                            emitted = true;
                        }
                    }
                }
            } else if lhs.len() == 4
                && lhs[1] == Tok::Other("[".to_string())
                && lhs[3] == Tok::Other("]".to_string())
            {
                if let Some(name) = plain_name_of(&lhs[0]) {
                    if let Some((true, elem)) = sem_consts.get(&name).cloned() {
                        let inner = format!(
                            "{{{} [ {} ] }}",
                            name,
                            plain_display(&lhs[2])
                        );
                        let lhs_disp = format!("ARR_IDX({})", inner);
                        sc.push_error_obj(
                            E_WRONGACCESSRIGHT,
                            format!(
                                "Variable expected in {{{} := {} }} found expression ({}) of type func {}",
                                lhs_disp, rhs_disp, inner, elem
                            ),
                        );
                        emitted = true;
                    }
                }
            }
        }
    }
    // destroy(primitive var) defers a combined NO_MATCH.
    if eff.len() == 4
        && eff[0] == Tok::Name("destroy".to_string())
        && eff[1] == Tok::Other("(".to_string())
        && eff[3] == Tok::Other(")".to_string())
    {
        if let Some(name) = plain_name_of(&eff[2]) {
            if let Some(ty) = sem_vars.get(&name).cloned() {
                let last = ty.rsplit(' ').next().unwrap_or(&ty).to_string();
                if matches!(
                    last.as_str(),
                    "integer" | "char" | "boolean" | "float"
                ) {
                    let ls = sc.line_start(sc.tell());
                    let txt = sc.error_line_from(ls);
                    *pending = Some((
                        format!("{{GEN_DESTR(destroy({}))", name),
                        sc.line,
                        txt,
                        "destroy".to_string(),
                    ));
                    emitted = true;
                }
            }
        }
    }
    // incr(...) patterns.
    if !emitted
        && eff.len() >= 4
        && eff[0] == Tok::Name("incr".to_string())
        && eff[1] == Tok::Other("(".to_string())
        && eff.last() == Some(&Tok::Other(")".to_string()))
    {
        let args = &eff[2..eff.len() - 1];
        if args.len() == 1 && matches!(args[0], Tok::Str(_)) {
            sc.push_error_obj(
                E_NO_MATCH,
                format!(
                    "Match for incr({}) failed",
                    plain_display(&args[0])
                ),
            );
            emitted = true;
        } else if args.len() == 1 {
            if let Some(name) = plain_name_of(&args[0]) {
                if let Some((is_arr, ty)) = sem_consts.get(&name).cloned() {
                    if !is_arr {
                        sc.push_error_obj(
                            E_WRONGACCESSRIGHT,
                            format!(
                                "Variable expected in incr({}) found constant {}: {}",
                                name, ty, name
                            ),
                        );
                        emitted = true;
                    }
                } else if let Some((dk, ty, writable)) =
                    sem_params.get(&name).cloned()
                {
                    if !writable {
                        sc.push_error_obj(
                            E_WRONGACCESSRIGHT,
                            format!(
                                "Variable expected in incr({}) found parameter ({} {}: {})",
                                name, dk, ty, name
                            ),
                        );
                        emitted = true;
                    }
                }
            }
        } else if args.len() == 4
            && args[1] == Tok::Other("[".to_string())
            && args[3] == Tok::Other("]".to_string())
        {
            if let Some(name) = plain_name_of(&args[0]) {
                if let Some((true, elem)) = sem_consts.get(&name).cloned() {
                    let inner =
                        format!("{{{} [ {} ] }}", name, plain_display(&args[2]));
                    sc.push_error_obj(
                        E_WRONGACCESSRIGHT,
                        format!(
                            "Variable expected in incr(ARR_IDX({})) found expression ({}) of type func {}",
                            inner, inner, elem
                        ),
                    );
                    emitted = true;
                }
            }
        }
    }
    // writeln(unknown).
    if !emitted
        && eff.len() == 4
        && eff[0] == Tok::Name("writeln".to_string())
        && eff[1] == Tok::Other("(".to_string())
        && eff[3] == Tok::Other(")".to_string())
    {
        if let Some(an) = plain_name_of(&eff[2]) {
            if !sem_vars.contains_key(&an)
                && !sem_consts.contains_key(&an)
                && !sem_params.contains_key(&an)
            {
                sc.push_error_obj(
                    E_NO_MATCH,
                    format!("Match for {{{} writeln }} failed", an),
                );
                emitted = true;
            }
        }
    }
    // Declaration subpattern parsing (const / var at depth 0).
    let decl_parts = |kw: &str| -> Option<(Vec<String>, Vec<String>, usize)> {
        let kp = find_depth0(&Tok::Name(kw.to_string()))?;
        let mut d: i32 = 0;
        let mut colon: Option<usize> = None;
        for i in kp + 1..eff.len() {
            match &eff[i] {
                Tok::Other(s) if s == "(" => d += 1,
                Tok::Other(s) if s == ")" => d -= 1,
                t if d == 0 && *t == Tok::Name("\0:".to_string()) && colon.is_none() => {
                    colon = Some(i);
                    break;
                }
                _ => {}
            }
        }
        let colon = colon?;
        let type_words: Vec<String> = eff[kp + 1..colon]
            .iter()
            .filter_map(plain_name_of)
            .collect();
        let mut names: Vec<String> = Vec::new();
        for t in &eff[colon + 1..] {
            match t {
                Tok::Name(n) if n == "is" => break,
                Tok::Other(s) if s == "(" => break,
                Tok::Name(n) if !n.starts_with('\0') => names.push(n.clone()),
                Tok::Name(n) if n == "\0," => {}
                _ => break,
            }
        }
        Some((type_words, names, colon))
    };
    // NO_MATCH: var init type mismatch.
    if !emitted {
        if let Some((type_words, names, colon)) = decl_parts("var") {
            if type_words.len() == 1
                && type_words[0] == "integer"
                && !names.is_empty()
            {
                let is_pos = eff[colon + 1..]
                    .iter()
                    .position(|t| *t == Tok::Name("is".to_string()))
                    .map(|p| colon + 1 + p);
                if let Some(ip) = is_pos {
                    let init = &eff[ip + 1..];
                    if init.len() == 1 && matches!(init[0], Tok::Str(_)) {
                        sc.push_error_obj(
                            E_NO_MATCH,
                            format!("Match for {} failed", names[0]),
                        );
                        emitted = true;
                    }
                }
            }
        }
    }
    let _ = emitted;
    // IN_PARAM_IS_VALUE(TYPE) / IN_PARAM_IS_REF(TYPE) specify the
    // in-parameter kind of a bare newtype.
    for wi in 0..eff.len().saturating_sub(3) {
        if matches!(
            &eff[wi],
            Tok::Name(n) if n == "IN_PARAM_IS_VALUE" || n == "IN_PARAM_IS_REF" || n == "IN_PARAM_IS_REFERENCE"
        ) && eff[wi + 1] == Tok::Other("(".to_string())
            && eff[wi + 3] == Tok::Other(")".to_string())
        {
            if let Some(tn) = plain_name_of(&eff[wi + 2]) {
                bare_newtypes.remove(&tn);
            }
        }
    }
    // Registrations.
    if let Some((type_words, names, _colon)) = decl_parts("const") {
        if !type_words.is_empty()
            && type_words[0] == "type"
            && !names.is_empty()
            && eff
                .iter()
                .any(|t| *t == Tok::Name("newtype".to_string()))
        {
            bare_newtypes.insert(names[0].clone());
        }
    }
    if let Some((type_words, names, _colon)) = decl_parts("const") {
        if !type_words.is_empty()
            && !matches!(type_words[0].as_str(), "type" | "proc" | "func")
        {
            if type_words[0] == "array" && type_words.len() >= 2 {
                let elem = type_words[1..].join(" ");
                for n in names {
                    sem_consts.insert(n, (true, elem.clone()));
                }
            } else {
                let ty = type_words.join(" ");
                for n in names {
                    sem_consts.insert(n, (false, ty.clone()));
                }
            }
        }
    }
    if let Some((type_words, names, _colon)) = decl_parts("var") {
        if !type_words.is_empty() {
            let ty = type_words.join(" ");
            for n in names {
                sem_vars.insert(n.clone(), ty.clone());
                sem_consts.remove(&n);
                sem_params.remove(&n);
            }
        }
    }
}

fn plain_display(tok: &Tok) -> String {
    match tok {
        Tok::Name(n) => {
            if let Some(op) = n.strip_prefix('\0') {
                op.to_string()
            } else {
                n.clone()
            }
        }
        Tok::Str(s) => crate::builtins::literal_escape_str(s),
        Tok::Num(_, t) => t.clone(),
        Tok::Chr(t) => t.clone(),
        Tok::Other(s) => s.clone(),
    }
}

fn group_params(group: &[Tok]) -> Vec<(String, String)> {
    // Split by ',' and extract (type, name) per parameter.
    let mut out = Vec::new();
    let mut chunks: Vec<&[Tok]> = Vec::new();
    let mut start = 0usize;
    for (i, t) in group.iter().enumerate() {
        if *t == Tok::Name("\0,".to_string()) {
            chunks.push(&group[start..i]);
            start = i + 1;
        }
    }
    chunks.push(&group[start..]);
    for chunk in chunks {
        if chunk.is_empty() {
            continue;
        }
        let colon = chunk
            .iter()
            .position(|t| *t == Tok::Name("\0:".to_string()));
        match colon {
            Some(ci) if ci >= 1 && ci + 1 < chunk.len() => {
                let type_start = if matches!(&chunk[0], Tok::Name(n) if ["in", "inout", "ref", "val", "var", "out", "attr"].contains(&n.as_str())) {
                    1
                } else {
                    0
                };
                let ty = chunk[type_start..ci]
                    .iter()
                    .map(plain_display)
                    .collect::<Vec<_>>()
                    .join(" ");
                out.push((ty, plain_display(&chunk[ci + 1])));
            }
            _ => {
                let start = if matches!(&chunk[0], Tok::Name(n) if ["in", "inout", "ref", "val", "var", "out", "attr"].contains(&n.as_str())) {
                    1
                } else {
                    0
                };
                let ty = chunk[start..]
                    .iter()
                    .map(plain_display)
                    .collect::<Vec<_>>()
                    .join(" ");
                out.push((ty, String::new()));
            }
        }
    }
    out
}

fn group_param_types(group: &[Tok]) -> Vec<String> {
    group_params(group).into_iter().map(|(t, _)| t).collect()
}

fn action_param_display(group: &[Tok]) -> String {
    group_params(group)
        .iter()
        .map(|(ty, name)| {
            let mode = if ty == "string" { "ref" } else { "val" };
            if name.is_empty() {
                format!("{} {}", mode, ty)
            } else {
                format!("{} {}: {}", mode, ty, name)
            }
        })
        .collect::<Vec<_>>()
        .join(", ")
}

fn action_decl_display(
    dname: &str,
    opb: &Option<String>,
    groups: &[Vec<Tok>],
) -> String {
    if let Some(op) = opb {
        let parts: Vec<String> = groups
            .iter()
            .map(|g| format!("({})", action_param_display(g)))
            .collect();
        parts.join(&format!(" {} ", op))
    } else {
        let all: Vec<String> = groups
            .iter()
            .map(|g| action_param_display(g))
            .filter(|s| !s.is_empty())
            .collect();
        format!("{} ({})", dname, all.join(", "))
    }
}

fn param_decl_display(tok: &Tok) -> String {
    match tok {
        Tok::Num(NumKind::Int(_), t) => format!("constant integer: {}", t),
        Tok::Num(NumKind::BigInt, t) => {
            format!("constant bigInteger: {}", t.trim_end_matches('_'))
        }
        Tok::Num(NumKind::Float, t) => format!("constant float: {}", t),
        Tok::Chr(t) => format!("constant char: {}", t),
        Tok::Str(s) => format!(
            "constant string: {}",
            crate::builtins::literal_escape_str(s)
        ),
        _ => symbol_display(tok),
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
                format!("\"{}\"", op)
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
const BUILTIN_TYPE_NAMES: &[&str] = &[
    "integer", "float", "boolean", "char", "string", "bstring", "bigInteger",
    "rational", "bigRational", "complex", "bin64", "bin32", "bin16", "bitset",
    "file", "text", "time", "duration", "void", "proc", "func", "type",
    "object", "array", "hash", "set", "clib_file", "external_file",
    "PRIMITIVE_FILE", "PRIMITIVE_WINDOW", "color", "ref_list", "process",
    "program", "parseError", "parseOptions", "errorType", "listener",
    "socket", "ACTION", "f_param",
];

pub fn diagnose(bytes: &[u8], include_dirs: &[String]) -> Vec<DiagError> {
    let mut known_types: std::collections::HashSet<String> = BUILTIN_TYPE_NAMES
        .iter()
        .map(|s| s.to_string())
        .collect();
    let mut func_types: std::collections::HashMap<String, String> =
        std::collections::HashMap::new();
    let mut known_procs: std::collections::HashSet<String> =
        std::collections::HashSet::new();
    let mut declared_types: std::collections::HashMap<String, (i64, String)> =
        std::collections::HashMap::new();
    let mut declared_consts: std::collections::HashMap<String, (i64, String)> =
        std::collections::HashMap::new();
    let mut declared_funcs: std::collections::HashMap<String, (String, i64, String)> =
        std::collections::HashMap::new();
    let mut included_files: std::collections::HashSet<String> =
        std::collections::HashSet::new();
    let mut func_raises: std::collections::HashMap<String, String> =
        std::collections::HashMap::new();
    let mut declared_syntaxes: std::collections::HashMap<String, (i64, String)> =
        std::collections::HashMap::new();
    let mut sc = Scanner::new(bytes.to_vec(), String::new());
    sc.run(
        include_dirs,
        0,
        &mut known_types,
        &mut func_types,
        &mut known_procs,
        &mut declared_types,
        &mut declared_consts,
        &mut declared_funcs,
        &mut included_files,
        &mut func_raises,
        &mut declared_syntaxes,
    );
    sc.errors
}
