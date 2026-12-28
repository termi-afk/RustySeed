//! Zero-argument constants accessible through `const_value`.

use crate::cells::*;
use crate::io;
use crate::ops::*;
use crate::value::*;
use num_bigint::BigInt;
use num_rational::BigRational;

fn enum_val(type_name: &str, ord: i64) -> Value {
    Value::Enum(type_name.to_string(), ord)
}

fn int_const(n: i64) -> Value {
    Value::Int(n)
}

fn fail(name: &str) -> Signal {
    Signal::exn(&format!("UNKNOWN_CONSTANT:{}", name))
}

pub fn const_value(name: &str) -> RtResult<Value> {
    let n = name.trim();
    // Dotted constants such as integer.first, float.value, hashType.EMPTY_HASH.
    if let Some((prefix, attr)) = n.rsplit_once('.') {
        match attr {
            "value" => {
                if let Ok(v) = typed_attr(prefix, attr) {
                    return Ok(v);
                }
                return default_value(prefix);
            }
            "first" | "last" => return typed_attr(prefix, attr),
            "EMPTY" => return default_value(prefix),
            "EMPTY_SET" => return Ok(make_set_empty()),
            "EMPTY_HASH" => return Ok(make_hash("", "")),
            "EMPTY_ARRAY" => return Ok(new_array_val(1, Vec::new(), "")),
            "EMPTY_STRING" => return Ok(Value::Str(String::new())),
            _ => return Err(fail(n)),
        }
    }
    // errorType enum literals (progs.s7i), in declaration order.
    const ERROR_TYPE_NAMES: &[&str] = &[
        "OUT_OF_HEAP_SPACE", "EOF_ENCOUNTERED", "CHAR_ILLEGAL", "UNCLOSED_COMMENT",
        "INCLUDE_FILE_NOT_FOUND", "WRONG_PATH_DELIMITER", "ESSENTIAL_INCLUDE_FAILED",
        "ILLEGALPRAGMA", "UNDEFINED_ACTION", "WRONGSYSTEM", "DOLLAR_VALUE_WRONG",
        "DOLLAR_TYPE_WRONG", "SYSTEM_MAIN_MISSING", "INTEGER_TOO_BIG",
        "NEGATIVE_EXPONENT", "DIGIT_EXPECTED", "INTEGER_WITH_EXPONENT_TOO_BIG",
        "BASE2TO36ALLOWED", "EXTENDED_DIGIT_EXPECTED", "ILLEGAL_BASED_DIGIT",
        "BASED_INTEGER_TOO_BIG", "APOSTROPHE_EXPECTED", "CHAR_EXCEEDS",
        "WRONG_QUOTATION_REPRESENTATION", "ILLEGAL_STRING_ESCAPE",
        "WRONG_NUMERICAL_ESCAPE", "NUMERICAL_ESCAPE_TOO_BIG",
        "WRONG_STRING_CONTINUATION", "STRING_EXCEEDS", "NAME_EXPECTED",
        "INTEGER_EXPECTED", "STRING_EXPECTED", "IDENT_EXPECTED", "TYPE_EXPECTED",
        "PROC_EXPECTED", "PARAM_SPECIFIER_EXPECTED", "PARAM_DECL_OR_SYMBOL_EXPECTED",
        "EXCEPTION_EXPECTED", "EXPR_EXPECTED", "EXPECTED_SYMBOL", "PARAM_DECL_FAILED",
        "DECL_FAILED", "REDECLARATION", "PREVIOUS_DECLARATION", "EXCEPTION_RAISED",
        "ILLEGAL_ASSOCIATIVITY", "ILLEGAL_PRIORITY", "TWO_PARAMETER_SYNTAX",
        "EMPTY_SYNTAX", "SYNTAX_DECLARED_TWICE", "DOT_EXPR_EXPECTED",
        "REDECLARED_INFIX_PRIORITY", "REDECLARED_PREFIX_PRIORITY",
        "WRONG_EXPR_PARAM_PRIORITY", "WRONG_PREFIX_PRIORITY", "DOT_EXPR_ILLEGAL",
        "NO_MATCH", "WRONGACCESSRIGHT", "LITERAL_TYPE_UNDEFINED",
        "KIND_OF_IN_PARAM_UNDEFINED", "OVERLONG_UTF8_ENCODING",
        "UTF16_SURROGATE_CHAR_FOUND", "CHAR_NOT_UNICODE",
        "UTF8_CONTINUATION_BYTE_EXPECTED", "UNEXPECTED_UTF8_CONTINUATION_BYTE",
        "SOLITARY_UTF8_START_BYTE", "UTF16_BYTE_ORDER_MARK_FOUND",
    ];
    if let Some(ord) = ERROR_TYPE_NAMES.iter().position(|x| *x == n) {
        return Ok(enum_val("errorType", ord as i64));
    }
    // category.s7i symbolic object categories (used by s7c), in
    // declaration order. Ordinals only need internal consistency.
    const CATEGORY_NAMES: &[&str] = &[
        "ILLEGALOBJECT", "SYMBOLOBJECT", "DECLAREDOBJECT", "FORWARDOBJECT",
        "FWDREFOBJECT", "BLOCKOBJECT", "CALLOBJECT", "MATCHOBJECT",
        "TYPEOBJECT", "FORMPARAMOBJECT", "INTOBJECT", "BIGINTOBJECT",
        "CHAROBJECT", "STRIOBJECT", "BSTRIOBJECT", "ARRAYOBJECT",
        "HASHOBJECT", "HASHELEMOBJECT", "STRUCTOBJECT", "STRUCTELEMOBJECT",
        "CLASSOBJECT", "INTERFACEOBJECT", "SETOBJECT", "FILEOBJECT",
        "SOCKETOBJECT", "POLLOBJECT", "LISTOBJECT", "FLOATOBJECT",
        "WINOBJECT", "POINTLISTOBJECT", "PROCESSOBJECT", "ENUMLITERALOBJECT",
        "CONSTENUMOBJECT", "VARENUMOBJECT", "REFOBJECT", "REFLISTOBJECT",
        "EXPROBJECT", "ACTENTRYOBJECT", "ACTOBJECT", "VALUEPARAMOBJECT",
        "REFPARAMOBJECT", "RESULTOBJECT", "LOCALVOBJECT", "DATABASEOBJECT",
        "SQLSTMTOBJECT", "PROGOBJECT", "BOOLOBJECT", "ENUMOBJECT",
        "VOIDOBJECT",
    ];
    if let Some(ord) = CATEGORY_NAMES.iter().position(|x| *x == n) {
        return Ok(enum_val("category", ord as i64));
    }
    match n {
        "TRUE" => return Ok(Value::Bool(true)),
        "FALSE" => return Ok(Value::Bool(false)),
        "EOF" => return Ok(Value::Char(io::EOF_CHAR)),
        "STD_IN" => return Ok(io::std_in()),
        "STD_OUT" => return Ok(io::std_out()),
        "STD_ERR" => return Ok(io::std_err()),
        "STD_NULL" | "NULL" => return Ok(io::std_null()),
        "CLIB_NULL_FILE" => return Ok(io::clib_null()),
        "getHostname" => return Ok(Value::Str("localhost".to_string())),
        "KEY_PAD_CENTER" => return Ok(Value::Char('\u{E1AA}')),
        // browser.s7i openBrowser (skipped): dummy connection.
        "openBrowser" => return Ok(make_struct("browserConnection", Vec::new())),
        // sokoban1.s7i levels (skipped): one minimal level headlessly.
        "levels" => {
            let row = |s: &str| Value::Str(s.to_string());
            return Ok(new_array_val(
                1,
                vec![new_array_val(
                    1,
                    vec![row("#####"), row("#@$.#"), row("#####")],
                    "string",
                )],
                "",
            ));
        }
        "screenWidth" => return Ok(Value::Int(800)),
        "screenHeight" => return Ok(Value::Int(600)),
        "CLIB_INPUT" => return Ok(io::std_in()),
        "CLIB_OUTPUT" => return Ok(io::std_out()),
        "CLIB_ERROR" => return Ok(io::std_err()),
        "PROGRAM" => return Ok(enum_val("PROGRAM", 0)),
        "ROMAN" => return Ok(enum_val("ROMAN", 0)),
        "ENGLISH" => return Ok(enum_val("ENGLISH", 0)),
        "GERMAN" => return Ok(enum_val("GERMAN", 0)),
        "CONSOLE" => return Ok(enum_val("CONSOLE", 0)),
        "STD_UTF8_OUT" | "STD_UTF16_OUT" | "STD_UTF16LE_OUT" | "STD_UTF16BE_OUT"
        | "STD_UTF32_OUT" | "STD_UTF32LE_OUT" | "STD_UTF32BE_OUT" | "STD_CTRL" => {
            return Ok(io::std_out())
        }
        "STD_UTF8_IN" | "CONSOLE_KEYBOARD" => {
            return Ok(io::std_in())
        }
        "KEYBOARD" => return Ok(io::keyboard()),
        "GRAPH_KEYBOARD" => return Ok(io::graph_keyboard()),
        "STD_UTF8_ERR" => return Ok(io::std_err()),
        "STD_UTF8_IN" | "STD_UTF16_IN" | "STD_UTF16LE_IN" | "STD_UTF16BE_IN"
        | "STD_UTF32_IN" | "STD_UTF32LE_IN" | "STD_UTF32BE_IN" | "CONSOLE_KEYBOARD" => {
            return Ok(io::std_in())
        }
        "STD_CONSOLE" => return Ok(io::std_out()),
        "listener" => {
            return Ok(make_struct("listener", vec![("value", cell_new(Value::Void))]))
        }
        "program" => return Ok(make_program_empty()),
        "parseError" | "parseOptions" | "fileSys" | "process" | "sqlStatement"
        | "console_file" | "keyboard_file" | "console_keybd_file" => {
            return Ok(make_struct(n, vec![("value", cell_new(Value::Void))]))
        }
        "stringHash" => {
            return Ok(make_struct("stringHash", vec![("value", cell_new(make_hash("string", "string")))]))
        }
        "propertyDataType" => return Ok(make_hash("string", "string")),
        "ccConf" => return Ok(make_struct("ccConf", vec![])),
        "makeFlags" => {
            return Ok(make_struct("makeFlags", vec![("value", cell_new(make_set_empty()))]))
        }
        "makeFlag" => return Ok(make_set_empty()),
        "SINGLE" => return Ok(Value::Str("SINGLE".to_string())),
        "DOUBLE" => return Ok(Value::Str("DOUBLE".to_string())),
        "floatElements" => {
            return Ok(make_struct("floatElements", vec![("value", cell_new(crate::builtins::make_float_elements(0.0)))]))
        }
        "NO_DB" => return Ok(enum_val("driver", 0)),
        "_GENERATE_EMPTY_CLIB_FILE" | "_GENERATE_EMPTY_CLIB_FILE8" => return Ok(io::clib_null()),
        "black" | "white" | "red" | "green" | "blue" | "yellow" | "cyan" | "magenta"
        | "gray" | "grey" | "brown" | "orange" | "pink" | "purple" | "lightGray"
        | "darkGray" | "dark_gray" | "dark_red" | "dark_green" | "dark_blue" | "dark_magenta"
        | "dark_cyan" | "light_gray" | "middle_gray" | "light_red" | "light_green"
        | "light_blue" | "light_magenta" | "light_cyan" | "lavender" | "amber"
        | "light_pink" | "mint" | "forestgreen" | "middle_blue" | "Black"
        | "Maroon" | "Green" | "Navy" | "Silver" | "Red" | "Lime" | "Blue"
        | "Gray" | "Purple" | "Olive" | "Teal" | "White" | "Fuchsia" | "Yellow"
        | "Aqua" => {
            return Ok(Value::Int(0))
        }
        "alphanum_char" => {
            let mut acc = make_set_empty();
            for (a, b) in [('a', 'z'), ('A', 'Z'), ('0', '9')] {
                let part = make_set_range(Value::Char(a), Value::Char(b))?;
                acc = op_bin("|", acc, part)?;
            }
            return Ok(acc);
        }
        "database" | "httpServer" | "httpServerRequest" | "httpResponseData"
        | "fileSys" | "osFileSys" | "ftpFileSys" | "emptyFileSys" | "databaseFileSys"
        | "sqlStatement" | "driver" | "htmlEntityType" | "bitmapFont" | "fontType" => {
            return Ok(make_struct(n, vec![("value", cell_new(Value::Void))]))
        }
        "htdocsDefault" => return Ok(Value::Str("htdocs".to_string())),
        "cgiDirDefault" => return Ok(Value::Str("cgi-bin".to_string())),
        "cgiNameDefault" => return Ok(Value::Str("cgi".to_string())),
        "defaultFtpControlPort" => return Ok(Value::Int(21)),
        "NOW" => return Ok(enum_val("NOW", 0)),
        "REVERSE" => return Ok(enum_val("sortOrder", 1)),
        "SCIENTIFIC" => return Ok(enum_val("floatNotation", 1)),
        "EMPTY_SET" => return Ok(make_set_empty()),
        "EMPTY_HASH" => return Ok(make_hash("", "")),
        "NIL" => return Ok(Value::Void),
        "PI" => return Ok(Value::Float(std::f64::consts::PI)),
        "E" => return Ok(Value::Float(std::f64::consts::E)),
        "Infinity" | "INFINITY" => return Ok(Value::Float(f64::INFINITY)),
        "NaN" | "NAN" => return Ok(Value::Float(f64::NAN)),
        "UNSIGNED" => return Ok(enum_val("signedness", 0)),
        "SIGNED" => return Ok(enum_val("signedness", 1)),
        "LE" => return Ok(enum_val("endianness", 0)),
        "BE" => return Ok(enum_val("endianness", 1)),
        "NO_WAIT" => return Ok(enum_val("waitMode", 0)),
        "WAIT" => return Ok(enum_val("waitMode", 1)),
        "KEY_NONE" => return Ok(Value::Char(io::EOF_CHAR)),
        // Headless: window-close key equals the EOF char so event
        // loops exit on end-of-file stdin.
        "KEY_CLOSE" => return Ok(Value::Char(io::EOF_CHAR)),
        "KEY_ESC" => return Ok(Value::Char('\u{1b}')),
        "KEY_TAB" => return Ok(Value::Char('\t')),
        "KEY_BACKTAB" => return Ok(Value::Char('\u{E130}')),
        "KEY_SFT_TAB" => return Ok(Value::Char('\u{E130}')),
        "KEY_NL" => return Ok(Value::Char('\n')),
        "KEY_CR" => return Ok(Value::Char('\r')),
        "KEY_BS" => return Ok(Value::Char('\u{8}')),
        "KEY_CTL_A" => return Ok(Value::Char('\u{1}')),
        "KEY_CTL_B" => return Ok(Value::Char('\u{2}')),
        "KEY_CTL_C" => return Ok(Value::Char('\u{3}')),
        "KEY_CTL_D" => return Ok(Value::Char('\u{4}')),
        "KEY_CTL_E" => return Ok(Value::Char('\u{5}')),
        "KEY_CTL_F" => return Ok(Value::Char('\u{6}')),
        "KEY_CTL_G" => return Ok(Value::Char('\u{7}')),
        "KEY_CTL_H" => return Ok(Value::Char('\u{8}')),
        "KEY_CTL_I" => return Ok(Value::Char('\t')),
        "KEY_CTL_J" => return Ok(Value::Char('\n')),
        "KEY_CTL_K" => return Ok(Value::Char('\u{b}')),
        "KEY_CTL_L" => return Ok(Value::Char('\u{c}')),
        "KEY_CTL_M" => return Ok(Value::Char('\r')),
        "KEY_CTL_N" => return Ok(Value::Char('\u{e}')),
        "KEY_CTL_O" => return Ok(Value::Char('\u{f}')),
        "KEY_CTL_P" => return Ok(Value::Char('\u{10}')),
        "KEY_CTL_Q" => return Ok(Value::Char('\u{11}')),
        "KEY_CTL_R" => return Ok(Value::Char('\u{12}')),
        "KEY_CTL_S" => return Ok(Value::Char('\u{13}')),
        "KEY_CTL_T" => return Ok(Value::Char('\u{14}')),
        "KEY_CTL_U" => return Ok(Value::Char('\u{15}')),
        "KEY_CTL_V" => return Ok(Value::Char('\u{16}')),
        "KEY_CTL_W" => return Ok(Value::Char('\u{17}')),
        "KEY_CTL_X" => return Ok(Value::Char('\u{18}')),
        "KEY_CTL_Y" => return Ok(Value::Char('\u{19}')),
        "KEY_CTL_Z" => return Ok(Value::Char('\u{1a}')),
        "KEY_MOUSE1" => return Ok(Value::Char('\u{E001}')),
        "KEY_MOUSE2" => return Ok(Value::Char('\u{E002}')),
        "KEY_MOUSE3" => return Ok(Value::Char('\u{E003}')),
        "KEY_MOUSE4" => return Ok(Value::Char('\u{E004}')),
        "KEY_MOUSE5" => return Ok(Value::Char('\u{E005}')),
        "KEY_MOUSE_FWD" => return Ok(Value::Char('\u{E006}')),
        "KEY_MOUSE_BACK" => return Ok(Value::Char('\u{E007}')),
        // Arrow/navigation and modified-mouse keys (keybd.s7i
        // KEYCODE_BASE values are beyond Unicode; mapped to
        // distinct private-use chars for headless comparisons).
        "KEY_LEFT" | "KEY_RIGHT" | "KEY_UP" | "KEY_DOWN" | "KEY_HOME"
        | "KEY_END" | "KEY_PGUP" | "KEY_PGDN" | "KEY_INS" | "KEY_DEL"
        | "KEY_INSLN" | "KEY_DELLN" | "KEY_SFT_MOUSE1" | "KEY_SFT_MOUSE2"
        | "KEY_SFT_MOUSE3" | "KEY_SFT_MOUSE4" | "KEY_SFT_MOUSE5"
        | "KEY_SFT_MOUSE_FWD" | "KEY_SFT_MOUSE_BACK" | "KEY_CTL_MOUSE1"
        | "KEY_CTL_MOUSE2" | "KEY_CTL_MOUSE3" | "KEY_CTL_MOUSE4"
        | "KEY_CTL_MOUSE5" | "KEY_CTL_MOUSE_FWD" | "KEY_CTL_MOUSE_BACK"
        | "KEY_ALT_MOUSE1" | "KEY_ALT_MOUSE2" | "KEY_ALT_MOUSE3"
        | "KEY_ALT_MOUSE4" | "KEY_ALT_MOUSE5" | "KEY_ALT_MOUSE_FWD"
        | "KEY_ALT_MOUSE_BACK" | "KEY_F1" | "KEY_F2" | "KEY_F3" | "KEY_F4"
        | "KEY_F5" | "KEY_F6" | "KEY_F7" | "KEY_F8" | "KEY_F9" | "KEY_F10"
        | "KEY_F11" | "KEY_F12" | "KEY_SFT_F1" | "KEY_SFT_F2" | "KEY_SFT_F3"
        | "KEY_SFT_F4" | "KEY_SFT_F5" | "KEY_SFT_F6" | "KEY_SFT_F7"
        | "KEY_SFT_F8" | "KEY_SFT_F9" | "KEY_SFT_F10" | "KEY_SFT_F11"
        | "KEY_SFT_F12" | "KEY_CTL_F1" | "KEY_CTL_F2" | "KEY_CTL_F3"
        | "KEY_CTL_F4" | "KEY_CTL_F5" | "KEY_CTL_F6" | "KEY_CTL_F7"
        | "KEY_CTL_F8" | "KEY_CTL_F9" | "KEY_CTL_F10" | "KEY_CTL_F11"
        | "KEY_CTL_F12" | "KEY_ALT_F1" | "KEY_ALT_F2" | "KEY_ALT_F3"
        | "KEY_ALT_F4" | "KEY_ALT_F5" | "KEY_ALT_F6" | "KEY_ALT_F7"
        | "KEY_ALT_F8" | "KEY_ALT_F9" | "KEY_ALT_F10" | "KEY_ALT_F11"
        | "KEY_ALT_F12" | "KEY_ALT_A" | "KEY_ALT_B" | "KEY_ALT_C"
        | "KEY_ALT_D" | "KEY_ALT_E" | "KEY_ALT_F" | "KEY_ALT_G" | "KEY_ALT_H"
        | "KEY_ALT_I" | "KEY_ALT_J" | "KEY_ALT_K" | "KEY_ALT_L" | "KEY_ALT_M"
        | "KEY_ALT_N" | "KEY_ALT_O" | "KEY_ALT_P" | "KEY_ALT_Q" | "KEY_ALT_R"
        | "KEY_ALT_S" | "KEY_ALT_T" | "KEY_ALT_U" | "KEY_ALT_V" | "KEY_ALT_W"
        | "KEY_ALT_X" | "KEY_ALT_Y" | "KEY_ALT_Z" | "KEY_CTL_0" | "KEY_CTL_1"
        | "KEY_CTL_2" | "KEY_CTL_3" | "KEY_CTL_4" | "KEY_CTL_5" | "KEY_CTL_6"
        | "KEY_CTL_7" | "KEY_CTL_8" | "KEY_CTL_9" | "KEY_ALT_0" | "KEY_ALT_1"
        | "KEY_ALT_2" | "KEY_ALT_3" | "KEY_ALT_4" | "KEY_ALT_5" | "KEY_ALT_6"
        | "KEY_ALT_7" | "KEY_ALT_8" | "KEY_ALT_9" => {
            const NAMES: &[&str] = &[
                "KEY_LEFT", "KEY_RIGHT", "KEY_UP", "KEY_DOWN", "KEY_HOME",
                "KEY_END", "KEY_PGUP", "KEY_PGDN", "KEY_INS", "KEY_DEL",
                "KEY_INSLN", "KEY_DELLN", "KEY_SFT_MOUSE1", "KEY_SFT_MOUSE2",
                "KEY_SFT_MOUSE3", "KEY_SFT_MOUSE4", "KEY_SFT_MOUSE5",
                "KEY_SFT_MOUSE_FWD", "KEY_SFT_MOUSE_BACK", "KEY_CTL_MOUSE1",
                "KEY_CTL_MOUSE2", "KEY_CTL_MOUSE3", "KEY_CTL_MOUSE4",
                "KEY_CTL_MOUSE5", "KEY_CTL_MOUSE_FWD", "KEY_CTL_MOUSE_BACK",
                "KEY_ALT_MOUSE1", "KEY_ALT_MOUSE2", "KEY_ALT_MOUSE3",
                "KEY_ALT_MOUSE4", "KEY_ALT_MOUSE5", "KEY_ALT_MOUSE_FWD",
                "KEY_ALT_MOUSE_BACK", "KEY_F1", "KEY_F2", "KEY_F3", "KEY_F4",
                "KEY_F5", "KEY_F6", "KEY_F7", "KEY_F8", "KEY_F9", "KEY_F10",
                "KEY_F11", "KEY_F12", "KEY_SFT_F1", "KEY_SFT_F2",
                "KEY_SFT_F3", "KEY_SFT_F4", "KEY_SFT_F5", "KEY_SFT_F6",
                "KEY_SFT_F7", "KEY_SFT_F8", "KEY_SFT_F9", "KEY_SFT_F10",
                "KEY_SFT_F11", "KEY_SFT_F12", "KEY_CTL_F1", "KEY_CTL_F2",
                "KEY_CTL_F3", "KEY_CTL_F4", "KEY_CTL_F5", "KEY_CTL_F6",
                "KEY_CTL_F7", "KEY_CTL_F8", "KEY_CTL_F9", "KEY_CTL_F10",
                "KEY_CTL_F11", "KEY_CTL_F12", "KEY_ALT_F1", "KEY_ALT_F2",
                "KEY_ALT_F3", "KEY_ALT_F4", "KEY_ALT_F5", "KEY_ALT_F6",
                "KEY_ALT_F7", "KEY_ALT_F8", "KEY_ALT_F9", "KEY_ALT_F10",
                "KEY_ALT_F11", "KEY_ALT_F12", "KEY_ALT_A", "KEY_ALT_B",
                "KEY_ALT_C", "KEY_ALT_D", "KEY_ALT_E", "KEY_ALT_F",
                "KEY_ALT_G", "KEY_ALT_H", "KEY_ALT_I", "KEY_ALT_J",
                "KEY_ALT_K", "KEY_ALT_L", "KEY_ALT_M", "KEY_ALT_N",
                "KEY_ALT_O", "KEY_ALT_P", "KEY_ALT_Q", "KEY_ALT_R",
                "KEY_ALT_S", "KEY_ALT_T", "KEY_ALT_U", "KEY_ALT_V",
                "KEY_ALT_W", "KEY_ALT_X", "KEY_ALT_Y", "KEY_ALT_Z",
                "KEY_CTL_0", "KEY_CTL_1", "KEY_CTL_2", "KEY_CTL_3",
                "KEY_CTL_4", "KEY_CTL_5", "KEY_CTL_6", "KEY_CTL_7",
                "KEY_CTL_8", "KEY_CTL_9", "KEY_ALT_0", "KEY_ALT_1",
                "KEY_ALT_2", "KEY_ALT_3", "KEY_ALT_4", "KEY_ALT_5",
                "KEY_ALT_6", "KEY_ALT_7", "KEY_ALT_8", "KEY_ALT_9",
            ];
            let i = NAMES.iter().position(|x| *x == n).unwrap_or(0);
            return Ok(Value::Char(
                char::from_u32(0xE100 + i as u32).unwrap_or('\u{E100}'),
            ));
        }
        "KEY_RESIZE" => return Ok(Value::Char(io::EOF_CHAR)),
        "vecFont10" | "vecFont18" | "cronos27" => {
            return Ok(make_struct(
                "vectorFont",
                vec![("value", cell_new(Value::Void))],
            ))
        }
        // Card suit/rank enum literals from the skipped cards.s7i
        // (ordinals as declared there).
        "clubs" => return Ok(enum_val("cardSuit", 0)),
        "diamonds" => return Ok(enum_val("cardSuit", 1)),
        "hearts" => return Ok(enum_val("cardSuit", 2)),
        "spades" => return Ok(enum_val("cardSuit", 3)),
        "two" => return Ok(enum_val("cardRank", 0)),
        "three" => return Ok(enum_val("cardRank", 1)),
        "four" => return Ok(enum_val("cardRank", 2)),
        "five" => return Ok(enum_val("cardRank", 3)),
        "six" => return Ok(enum_val("cardRank", 4)),
        "seven" => return Ok(enum_val("cardRank", 5)),
        "eight" => return Ok(enum_val("cardRank", 6)),
        "nine" => return Ok(enum_val("cardRank", 7)),
        "ten" => return Ok(enum_val("cardRank", 8)),
        "jack" => return Ok(enum_val("cardRank", 9)),
        "queen" => return Ok(enum_val("cardRank", 10)),
        "king" => return Ok(enum_val("cardRank", 11)),
        "ace" => return Ok(enum_val("cardRank", 12)),
        "cardBackside" => {
            return Ok(make_struct("PRIMITIVE_WINDOW", Vec::new()))
        }
        "stdFont8" | "stdFont9" | "stdFont10" | "stdFont12" | "stdFont14"
        | "stdFont16" | "stdFont18" | "stdFont20" | "stdFont24" => {
            return Ok(make_struct(
                "bitmapFont",
                vec![("value", cell_new(Value::Void))],
            ))
        }
        "NO_DIGEST" => return Ok(enum_val("digestAlgorithm", 0)),
        "MD4" => return Ok(enum_val("digestAlgorithm", 1)),
        "MD5" => return Ok(enum_val("digestAlgorithm", 2)),
        "RIPEMD160" => return Ok(enum_val("digestAlgorithm", 3)),
        "SHA1" => return Ok(enum_val("digestAlgorithm", 4)),
        "SHA224" => return Ok(enum_val("digestAlgorithm", 5)),
        "SHA256" => return Ok(enum_val("digestAlgorithm", 6)),
        "SHA384" => return Ok(enum_val("digestAlgorithm", 7)),
        "SHA512" => return Ok(enum_val("digestAlgorithm", 8)),
        "FILE_ABSENT" => return Ok(enum_val("fileType", 0)),
        "FILE_UNKNOWN" => return Ok(enum_val("fileType", 1)),
        "FILE_REGULAR" => return Ok(enum_val("fileType", 2)),
        "FILE_DIR" | "FILE_DIRECTORY" => return Ok(enum_val("fileType", 3)),
        "FILE_CHAR" => return Ok(enum_val("fileType", 4)),
        "FILE_BLOCK" => return Ok(enum_val("fileType", 5)),
        "FILE_FIFO" => return Ok(enum_val("fileType", 6)),
        "FILE_SYMLINK" => return Ok(enum_val("fileType", 7)),
        "FILE_SOCKET" => return Ok(enum_val("fileType", 8)),
        "SYMLINK" => return Ok(Value::Str("SYMLINK".to_string())),
        "ABSOLUTE" => return Ok(Value::Str("ABSOLUTE".to_string())),
        "JSON_NULL" => return Ok(enum_val("jsonCategory", 0)),
        "JSON_BOOLEAN" => return Ok(enum_val("jsonCategory", 1)),
        "JSON_NUMBER" => return Ok(enum_val("jsonCategory", 2)),
        "JSON_STRING" => return Ok(enum_val("jsonCategory", 3)),
        "JSON_ARRAY" => return Ok(enum_val("jsonCategory", 4)),
        "JSON_OBJECT" => return Ok(enum_val("jsonCategory", 5)),
        "NO_DB" => return Ok(enum_val("dbCategory", 0)),
        "DB_MYSQL" => return Ok(enum_val("dbCategory", 1)),
        "DB_SQLITE" => return Ok(enum_val("dbCategory", 2)),
        "DB_POSTGRESQL" => return Ok(enum_val("dbCategory", 3)),
        "DB_OCI" => return Ok(enum_val("dbCategory", 4)),
        "DB_ODBC" => return Ok(enum_val("dbCategory", 5)),
        "DB_FIRE" => return Ok(enum_val("dbCategory", 6)),
        "DB_DB2" => return Ok(enum_val("dbCategory", 7)),
        "DB_SQL_SERVER" => return Ok(enum_val("dbCategory", 8)),
        "DB_TDS" => return Ok(enum_val("dbCategory", 9)),
        "DB_INFORMIX" => return Ok(enum_val("dbCategory", 10)),
        "EXEC_OTHER" => return Ok(enum_val("filePermission", 0)),
        "WRITE_OTHER" => return Ok(enum_val("filePermission", 1)),
        "READ_OTHER" => return Ok(enum_val("filePermission", 2)),
        "EXEC_GROUP" => return Ok(enum_val("filePermission", 3)),
        "WRITE_GROUP" => return Ok(enum_val("filePermission", 4)),
        "READ_GROUP" => return Ok(enum_val("filePermission", 5)),
        "EXEC_USER" => return Ok(enum_val("filePermission", 6)),
        "WRITE_USER" => return Ok(enum_val("filePermission", 7)),
        "READ_USER" => return Ok(enum_val("filePermission", 8)),
        "environment" => {
            let elems: Vec<Value> = std::env::vars().map(|(k, _)| Value::Str(k)).collect();
            return Ok(new_array_val(1, elems, "string"));
        }
        "PI_" => return Err(fail(n)),
        _ => {}
    }
    if let Some(ord) = exception_ord(n) {
        return Ok(enum_val("EXCEPTION", ord));
    }
    if n.ends_with("_ERROR") {
        return Ok(Value::Str(n.to_string()));
    }
    let nl = n.to_lowercase();
    if nl.starts_with("hashset") {
        return Ok(new_set_val(false));
    }
    if nl.starts_with("bitset") {
        return Ok(new_set_val(true));
    }
    if nl.starts_with("array") {
        return default_value(n);
    }
    if nl.starts_with("hash") {
        return Ok(make_hash("", ""));
    }
    if nl.starts_with("set of") {
        return default_value(n);
    }
    // Maybe a bare type used as value? Return its default value.
    match n {
        "integer" | "int" | "float" | "boolean" | "char" | "string" | "bigInteger"
        | "rational" | "bigRational" | "complex" | "bin64" | "bin32" | "bitset"
        | "set" | "hash" | "array" | "file" | "text" | "time" | "duration" | "void" => {
            return default_value(n)
        }
        _ => {}
    }
    // Picture data constants from the skipped pic16/pic32 libraries
    // (`const array string: statue_pic is [](...)`): headless dummy.
    if n.ends_with("_pic") {
        return Ok(new_array_val(
            1,
            vec![Value::Str(" ".to_string())],
            "string",
        ));
    }
    Err(fail(n))
}

fn typed_attr(prefix: &str, attr: &str) -> RtResult<Value> {
    match (prefix, attr) {
        ("integer", "value") => Ok(int_const(0)),
        ("integer", "first") => Ok(int_const(i64::MIN)),
        ("integer", "last") => Ok(int_const(i64::MAX)),
        ("boolean", "value") | ("boolean", "first") => Ok(Value::Bool(false)),
        ("boolean", "last") => Ok(Value::Bool(true)),
        ("char", "value") => Ok(Value::Char(' ')),
        ("char", "first") => Ok(Value::Char('\0')),
        ("char", "last") => Ok(Value::Char('\u{10FFFF}')),
        ("string", "value") | ("bstring", "value") => Ok(Value::Str(String::new())),
        ("float", "value") => Ok(Value::Float(0.0)),
        ("float", "first") => Ok(Value::Float(-f64::MAX)),
        ("float", "last") => Ok(Value::Float(f64::MAX)),
        ("void", "value") => Ok(Value::Void),
        ("bigInteger", "value") => Ok(Value::BigInt(BigInt::from(0))),
        ("rational", "value") | ("bigRational", "value") => {
            Ok(Value::Rational(BigRational::from_integer(BigInt::from(0))))
        }
        ("complex", "value") => Ok(Value::Complex { re: 0.0, im: 0.0 }),
        ("bin64", "value") => Ok(Value::Bin64(0)),
        ("bin64", "first") => Ok(Value::Bin64(0)),
        ("bin64", "last") => Ok(Value::Bin64(u64::MAX)),
        ("bin32", "value") => Ok(Value::Bin32(0)),
        ("bin32", "first") => Ok(Value::Bin32(0)),
        ("bin32", "last") => Ok(Value::Bin32(u32::MAX as i64)),
        ("bitset", "value") | ("set", "value") => Ok(make_set_empty()),
        ("fileMode", "value") => Ok(make_set_empty()),
        ("file", "value") | ("text", "value") => Ok(io::std_null()),
        ("clib_file", "value") => Ok(io::clib_null()),
        ("time", "value") => Ok(default_time_value()),
        ("duration", "value") => Ok(make_duration(0)),
        ("array", "value") => Ok(new_array_val(1, Vec::new(), "")),
        ("hash", "value") => Ok(make_hash("", "")),
        ("program", "value") => Ok(make_program_empty()),
        (p, _) if p.starts_with("hashset") => Ok(new_set_val(false)),
        (p, _) if p.starts_with("bitset") => Ok(new_set_val(true)),
        (p, _) if p.starts_with("array") => {
            let hint = p.split_whitespace().last().unwrap_or("");
            Ok(new_array_val(1, Vec::new(), if hint == "array" { "" } else { hint }))
        }
        (p, _) if p.starts_with("hash") => Ok(make_hash("", "")),
        (p, a) if (a == "first" || a == "last") => match crate::ops::enum_len(p) {
            Some(count) if count > 0 => Ok(enum_val(p, if a == "first" { 0 } else { count - 1 })),
            _ => Err(fail(&format!("{}.{}", prefix, attr))),
        },
        _ => Err(fail(&format!("{}.{}", prefix, attr))),
    }
}
