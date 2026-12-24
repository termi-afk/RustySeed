use num_bigint::BigInt;
use rs7_runtime::*;
use std::cell::RefCell;
use std::rc::Rc;

fn raw_cell(v: Value) -> Cell {
    Rc::new(RefCell::new(v))
}

fn call(vm: &mut Vm, name: &str, args: Vec<Arg>) -> RtResult<Value> {
    call_builtin(vm, name, args)
}

fn b(vm: &mut Vm, name: &str, args: Vec<Arg>) -> Value {
    call(vm, name, args).unwrap_or_else(|e| panic!("builtin {} failed: {}", name, e))
}

fn exn_name(r: RtResult<Value>) -> String {
    match r {
        Err(Signal::Exn(n)) => n,
        other => panic!("expected exception, got {:?}", other),
    }
}

fn s(v: &str) -> Arg {
    Arg::Val(v_string(v))
}

fn i(n: i64) -> Arg {
    Arg::Val(v_int(n))
}

fn f(x: f64) -> Arg {
    Arg::Val(v_float(x))
}

#[test]
fn literals_and_cells_deep_clone() {
    assert!(matches!(v_void(), Value::Void));
    assert!(matches!(v_bool(true), Value::Bool(true)));
    assert_eq!(to_str(&v_int(-42)).unwrap(), "-42");
    assert_eq!(to_str(&v_bigint("123456789012345678901234567890")).unwrap(), "123456789012345678901234567890");
    assert_eq!(to_str(&v_float(1.0)).unwrap(), "1.0");
    assert_eq!(to_str(&v_char('x')).unwrap(), "x");
    assert_eq!(to_str(&v_string("hi")).unwrap(), "hi");

    let inner = array_lit(vec![v_int(1), v_int(2)], "integer").unwrap();
    let outer = array_lit(vec![inner.clone(), inner], "array integer").unwrap();
    let c1 = cell_new(outer.clone());
    let c2 = cell_new(read(&c1));
    // Mutating copy must not affect original.
    let e = index_cell(&c2, v_int(1)).unwrap();
    let inner_cell = index_cell(&e, v_int(1)).unwrap();
    set(&inner_cell, v_int(99));
    assert_eq!(to_str(&index_get(&outer, v_int(1)).unwrap()).unwrap(), "[1, 2]");
    assert_eq!(to_str(&index_get(&read(&c1), v_int(1)).unwrap()).unwrap(), "[1, 2]");

    // Deep clone produces independent containers.
    let arr = array_lit(vec![v_string("a")], "string").unwrap();
    let cloned = deep_clone(&arr);
    if let Value::Array(a) = &cloned {
        set(&a.borrow().elems[0], v_string("c"));
    }
    assert_eq!(to_str(&index_get(&arr, v_int(1)).unwrap()).unwrap(), "a");
    assert_eq!(to_str(&index_get(&cloned, v_int(1)).unwrap()).unwrap(), "c");
}

#[test]
fn lvalue_aliases_and_fields() {
    let v = make_struct(
        "Point",
        vec![("x", cell_new(v_int(1))), ("y", cell_new(v_int(2)))],
    );
    let c = cell_new(v);
    let fx = field_cell(&c, "x").unwrap();
    set(&fx, v_int(10));
    assert_eq!(to_str(&field_get(&read(&c), "x").unwrap()).unwrap(), "10");
    // Nested array inside struct
    let arr = array_lit(vec![v_int(1), v_int(2), v_int(3)], "integer").unwrap();
    let st = make_struct("S", vec![("a", cell_new(arr))]);
    let sc = cell_new(st);
    let fa = field_cell(&sc, "a").unwrap();
    let el = index_cell(&fa, v_int(2)).unwrap();
    set(&el, v_int(20));
    assert_eq!(to_str(&index_get(&field_get(&read(&sc), "a").unwrap(), v_int(2)).unwrap()).unwrap(), "20");
    assert_eq!(field_get(&v_string("x"), "nope").unwrap_err().is_exn("TYPE_ERROR"), true);
}

#[test]
fn arrays_and_slices() {
    let vm = &mut Vm::new();
    let a = make_array(v_int(0), vec![v_int(10), v_int(20), v_int(30)], "integer").unwrap();
    assert_eq!(to_str(&index_get(&a, v_int(0)).unwrap()).unwrap(), "10");
    assert_eq!(to_str(&index_get(&a, v_int(2)).unwrap()).unwrap(), "30");
    assert!(index_get(&a, v_int(3)).unwrap_err().is_exn("INDEX_ERROR"));
    assert!(index_get(&a, v_int(-1)).unwrap_err().is_exn("INDEX_ERROR"));
    assert_eq!(to_str(&b(vm, "minIdx", vec![Arg::Val(a.clone())])).unwrap(), "0");
    assert_eq!(to_str(&b(vm, "maxIdx", vec![Arg::Val(a.clone())])).unwrap(), "2");

    // Slices preserve source base and copy elements.
    let sl = slice_get(&a, "..", Some(v_int(1)), Some(v_int(2)), None).unwrap();
    assert_eq!(to_str(&b(vm, "minIdx", vec![Arg::Val(sl.clone())])).unwrap(), "0");
    assert_eq!(to_str(&b(vm, "length", vec![Arg::Val(sl.clone())])).unwrap(), "2");
    assert_eq!(to_str(&index_get(&sl, v_int(0)).unwrap()).unwrap(), "20");
    assert_eq!(to_str(&slice_get(&a, "..", Some(v_int(3)), None, None).map(|x| b(vm, "length", vec![Arg::Val(x)])).unwrap()).unwrap(), "0");
    assert!(slice_get(&a, "..", Some(v_int(-1)), None, None).is_err());
    assert!(slice_get(&a, "..", None, Some(v_int(-2)), None).is_err());
    assert_eq!(to_str(&slice_get(&a, "..", None, Some(v_int(-1)), None).unwrap()).unwrap(), "[]");
    assert!(slice_get(&a, "..", Some(v_int(2)), Some(v_int(0)), None).is_err()); // stop < start-1
    let empty = slice_get(&a, "..", Some(v_int(2)), Some(v_int(1)), None).unwrap();
    assert_eq!(b(vm, "length", vec![Arg::Val(empty)]).to_str_or(), "0");

    // Array generation
    let g = array_gen_range(v_int(-1), v_int(1), v_string("x"), "string").unwrap();
    assert_eq!(b(vm, "length", vec![Arg::Val(g.clone())]).to_str_or(), "3");
    assert_eq!(b(vm, "minIdx", vec![Arg::Val(g.clone())]).to_str_or(), "-1");
    let gl = array_gen_len(v_int(5), v_int(2), v_int(7), "integer").unwrap();
    assert_eq!(b(vm, "minIdx", vec![Arg::Val(gl.clone())]).to_str_or(), "5");
    assert_eq!(b(vm, "length", vec![Arg::Val(gl)]).to_str_or(), "2");
    assert!(array_gen_range(v_int(2), v_int(0), v_int(0), "integer").is_err());
    assert!(array_gen_len(v_int(1), v_int(-1), v_int(0), "integer").is_err());
    let empty_t = op_bin("times", v_int(0), v_int(3)).unwrap();
    assert_eq!(b(vm, "length", vec![Arg::Val(empty_t)]).to_str_or(), "0");

    // @:= element replacement on array of arrays vs splice on plain array.
    let grid = array_lit(
        vec![
            array_lit(vec![v_int(1), v_int(2)], "integer").unwrap(),
            array_lit(vec![v_int(3), v_int(4)], "integer").unwrap(),
        ],
        "array integer",
    )
    .unwrap();
    let gc = raw_cell(grid);
    at_assign(&gc, v_int(1), array_lit(vec![v_int(9), v_int(8)], "integer").unwrap()).unwrap();
    if let Value::Array(a) = &*gc.borrow() {
        assert_eq!(a.borrow().elems.len(), 2);
    }
    let g1 = index_cell(&gc, v_int(1)).unwrap();
    let g1a = index_cell(&g1, v_int(1)).unwrap();
    assert_eq!(to_str(&read(&g1a)).unwrap(), "9");

    let nums = raw_cell(array_lit(vec![v_int(1), v_int(2), v_int(3), v_int(4)], "integer").unwrap());
    at_assign(&nums, v_int(2), array_lit(vec![v_int(20), v_int(30)], "integer").unwrap()).unwrap();
    assert_eq!(to_str(&index_get(&read(&nums), v_int(2)).unwrap()).unwrap(), "20");
    assert_eq!(to_str(&b(vm, "length", vec![Arg::Val(read(&nums))])).unwrap(), "4");
    assert!(at_assign(&nums, v_int(4), array_lit(vec![v_int(1), v_int(2)], "integer").unwrap()).is_err());
    at_assign(&nums, v_int(2), v_int(222)).unwrap();
    assert_eq!(to_str(&index_get(&read(&nums), v_int(2)).unwrap()).unwrap(), "222");

    // &:= append element and array
    let ac = raw_cell(array_lit(vec![v_int(1)], "integer").unwrap());
    assign_op(&ac, "&:=", v_int(2)).unwrap();
    assign_op(&ac, "&:=", array_lit(vec![v_int(3), v_int(4)], "integer").unwrap()).unwrap();
    assert_eq!(to_str(&b(vm, "str", vec![Arg::Val(read(&ac))])).unwrap(), "[1, 2, 3, 4]");
    // self-append
    assign_op(&ac, "&:=", read(&ac)).unwrap();
    assert_eq!(to_str(&index_get(&read(&ac), v_int(1)).unwrap()).unwrap(), "1");
    assert_eq!(to_str(&index_get(&read(&ac), v_int(5)).unwrap()).unwrap(), "1");

    // insert / remove / sort
    let ac2 = raw_cell(array_lit(vec![v_int(3), v_int(1), v_int(2)], "integer").unwrap());
    let sorted = b(vm, "sort", vec![Arg::Val(read(&ac2))]);
    assert_eq!(to_str(&b(vm, "str", vec![Arg::Val(sorted)])).unwrap(), "[1, 2, 3]");
    let rev = b(vm, "sort", vec![Arg::Val(read(&ac2)), Arg::Val(const_value("REVERSE").unwrap())]);
    assert_eq!(to_str(&b(vm, "str", vec![Arg::Val(rev)])).unwrap(), "[3, 2, 1]");
    call(vm, "insert", vec![Arg::Cell(ac2.clone()), i(2), i(9)]).unwrap();
    assert_eq!(to_str(&b(vm, "str", vec![Arg::Val(read(&ac2))])).unwrap(), "[3, 9, 1, 2]");
    let removed = call(vm, "remove", vec![Arg::Cell(ac2.clone()), i(2)]).unwrap();
    assert_eq!(to_str(&removed).unwrap(), "9");
    assert_eq!(to_str(&b(vm, "str", vec![Arg::Val(read(&ac2))])).unwrap(), "[3, 1, 2]");

    // iterate helpers
    let vals = iterate_values(&read(&ac2)).unwrap();
    assert_eq!(vals.len(), 3);
    assert_eq!(to_str(&vals[0]).unwrap(), "3");
    let keys = iterate_keys(&read(&ac2)).unwrap();
    assert_eq!(to_str(&keys[0]).unwrap(), "1");
    let pairs = iterate_pairs(&read(&ac2)).unwrap();
    assert_eq!(to_str(&pairs[0].0).unwrap(), "3");
    assert_eq!(to_str(&pairs[0].1).unwrap(), "1");
    // custom base keys
    let cbase = make_array(v_int(5), vec![v_int(7)], "integer").unwrap();
    assert_eq!(to_str(&iterate_keys(&cbase).unwrap()[0]).unwrap(), "5");
}

trait ToStrOr {
    fn to_str_or(&self) -> String;
}
impl ToStrOr for Value {
    fn to_str_or(&self) -> String {
        to_str(self).unwrap_or_default()
    }
}

#[test]
fn strings_slices_and_functions() {
    let vm = &mut Vm::new();
    let sval = v_string("abcde");
    assert_eq!(to_str(&index_get(&sval, v_int(1)).unwrap()).unwrap(), "a");
    assert!(index_get(&sval, v_int(0)).is_err());
    assert!(index_get(&sval, v_int(6)).is_err());

    let g = |kind: &str, st: Option<i64>, en: Option<i64>, ln: Option<i64>| -> RtResult<String> {
        slice_get(&sval, kind, st.map(v_int), en.map(v_int), ln.map(v_int)).map(|v| to_str(&v).unwrap())
    };
    assert_eq!(g("..", Some(2), Some(4), None).unwrap(), "bcd");
    assert_eq!(g("..", Some(2), Some(7), None).unwrap(), "bcde");
    assert_eq!(g("..", Some(4), Some(3), None).unwrap(), "");
    assert_eq!(g("..", Some(6), Some(8), None).unwrap(), "");
    assert_eq!(g("..", Some(1), Some(0), None).unwrap(), "");
    assert!(g("..", Some(0), Some(3), None).is_err());
    assert!(g("..", Some(1), Some(-1), None).is_err());
    assert!(g("..", Some(4), Some(2), None).is_err());
    assert_eq!(g("..", Some(3), None, None).unwrap(), "cde");
    assert_eq!(g("..", Some(6), None, None).unwrap(), "");
    assert!(g("..", Some(0), None, None).is_err());
    assert_eq!(g("..", None, Some(4), None).unwrap(), "abcd");
    assert_eq!(g("..", None, Some(6), None).unwrap(), "abcde");
    assert_eq!(g("..", None, Some(0), None).unwrap(), "");
    assert!(g("..", None, Some(-1), None).is_err());
    assert_eq!(g("len", Some(2), None, Some(3)).unwrap(), "bcd");
    assert_eq!(g("len", Some(2), None, Some(5)).unwrap(), "bcde");
    assert_eq!(g("len", Some(6), None, Some(2)).unwrap(), "");
    assert!(g("len", Some(3), None, Some(-1)).is_err());
    assert_eq!(g("fixLen", Some(2), None, Some(3)).unwrap(), "bcd");
    assert_eq!(g("fixLen", Some(3), None, Some(0)).unwrap(), "");
    assert!(g("fixLen", Some(2), None, Some(5)).is_err());
    assert!(g("fixLen", Some(6), None, Some(2)).is_err());
    let empty = v_string("");
    assert!(slice_get(&empty, "fixLen", Some(v_int(1)), None, Some(v_int(0))).is_err());
    assert_eq!(to_str(&slice_get(&empty, "..", Some(v_int(1)), None, None).unwrap()).unwrap(), "");

    // @:= string
    let sc = raw_cell(v_string("abcd"));
    at_assign(&sc, v_int(3), v_char('x')).unwrap();
    assert_eq!(to_str(&read(&sc)).unwrap(), "abxd");
    at_assign(&sc, v_int(2), v_string("xy")).unwrap();
    assert_eq!(to_str(&read(&sc)).unwrap(), "axyd");
    assert!(at_assign(&sc, v_int(0), v_char('q')).is_err());
    assert!(at_assign(&sc, v_int(5), v_char('q')).is_err());
    assert!(at_assign(&sc, v_int(3), v_string("xyz")).is_err());
    assign_op(&sc, "&:=", v_string("!")).unwrap();
    assign_op(&sc, "&:=", v_char('?')).unwrap();
    assert_eq!(to_str(&read(&sc)).unwrap(), "axyd!?");

    // String builtins
    assert_eq!(b(vm, "trim", vec![s(" \n xyz \r")]).to_str_or(), "xyz");
    assert_eq!(b(vm, "ltrim", vec![s("  hi ") ]).to_str_or(), "hi ");
    assert_eq!(b(vm, "rtrim", vec![s(" hi  ")]).to_str_or(), " hi");
    assert_eq!(b(vm, "upper", vec![s("aBc")]).to_str_or(), "ABC");
    assert_eq!(b(vm, "lower", vec![s("aBc")]).to_str_or(), "abc");
    assert_eq!(b(vm, "reverse", vec![s("abc")]).to_str_or(), "cba");
    assert_eq!(b(vm, "startsWith", vec![s("example"), s("ex")]).to_str_or(), "TRUE");
    assert_eq!(b(vm, "endsWith", vec![s("example"), s("ple")]).to_str_or(), "TRUE");
    assert_eq!(b(vm, "pos", vec![s("ABCDE ABCDE"), s("BC")]).to_str_or(), "2");
    assert_eq!(b(vm, "rpos", vec![s("ABCDE ABCDE"), s("BC")]).to_str_or(), "8");
    assert_eq!(b(vm, "pos", vec![s("ABCABC"), Arg::Val(v_char('B'))]).to_str_or(), "2");
    assert_eq!(b(vm, "rpos", vec![s("ABCABC"), Arg::Val(v_char('B'))]).to_str_or(), "5");
    assert_eq!(b(vm, "pos", vec![s("abcabc"), s("bc"), i(3)]).to_str_or(), "5");
    assert!(exn_name(call(vm, "pos", vec![s("abc"), s("a"), i(0)])) == "RANGE_ERROR");
    assert_eq!(b(vm, "replace", vec![s("old gold"), s("old"), s("one")]).to_str_or(), "one gone");
    assert_eq!(b(vm, "replace", vec![s("it   is very  low"), s("  "), s(" ")]).to_str_or(), "it  is very low");
    assert_eq!(b(vm, "replace", vec![s("balll"), s("all"), s("al")]).to_str_or(), "ball");
    let parts = b(vm, "split", vec![s("a,b,,c"), Arg::Val(v_char(','))]);
    assert_eq!(to_str(&b(vm, "str", vec![Arg::Val(parts.clone())])).unwrap(), "[a, b, , c]");
    let joined = b(vm, "join", vec![Arg::Val(parts), Arg::Val(v_char(','))]);
    assert_eq!(to_str(&joined).unwrap(), "a,b,,c");
    assert_eq!(b(vm, "hex", vec![s("!;Mn")]).to_str_or(), "213b4d6e");
    assert_eq!(b(vm, "char", vec![s("Z")]).to_str_or(), "Z");
    assert_eq!(b(vm, "ord", vec![Arg::Val(v_char('A'))]).to_str_or(), "65");
    assert_eq!(b(vm, "chr", vec![i(65)]).to_str_or(), "A");
    assert_eq!(b(vm, "isLetter", vec![Arg::Val(v_char('A'))]).to_str_or(), "TRUE");
    assert_eq!(b(vm, "isDigit", vec![Arg::Val(v_char('5'))]).to_str_or(), "TRUE");
    assert_eq!(op_bin("<&", v_string("x="), v_int(42)).unwrap().to_str_or(), "x=42");
}

#[test]
fn integer_semantics() {
    let vm = &mut Vm::new();
    assert_eq!(to_str(&op_bin("div", v_int(7), v_int(2)).unwrap()).unwrap(), "3");
    assert_eq!(to_str(&op_bin("div", v_int(-7), v_int(2)).unwrap()).unwrap(), "-3");
    assert_eq!(to_str(&op_bin("div", v_int(7), v_int(-2)).unwrap()).unwrap(), "-3");
    assert_eq!(to_str(&op_bin("rem", v_int(-7), v_int(2)).unwrap()).unwrap(), "-1");
    assert_eq!(to_str(&op_bin("mdiv", v_int(-7), v_int(2)).unwrap()).unwrap(), "-4");
    assert_eq!(to_str(&op_bin("mod", v_int(-7), v_int(2)).unwrap()).unwrap(), "1");
    assert_eq!(to_str(&op_bin("mdiv", v_int(7), v_int(-2)).unwrap()).unwrap(), "-4");
    assert_eq!(to_str(&op_bin("mod", v_int(7), v_int(-2)).unwrap()).unwrap(), "-1");
    assert_eq!(to_str(&op_bin("ceilDiv", v_int(7), v_int(2)).unwrap()).unwrap(), "4");
    assert_eq!(to_str(&op_bin("ceilDiv", v_int(-7), v_int(2)).unwrap()).unwrap(), "-3");
    assert_eq!(to_str(&op_bin("ceilDiv", v_int(7), v_int(-2)).unwrap()).unwrap(), "-3");
    assert_eq!(to_str(&op_bin("ceilDiv", v_int(-7), v_int(-2)).unwrap()).unwrap(), "4");
    assert!(op_bin("div", v_int(1), v_int(0)).unwrap_err().is_exn("NUMERIC_ERROR"));
    assert!(op_bin("rem", v_int(1), v_int(0)).unwrap_err().is_exn("NUMERIC_ERROR"));
    assert!(op_bin("+", v_int(i64::MAX), v_int(1)).unwrap_err().is_exn("OVERFLOW_ERROR"));
    assert!(op_bin("*", v_int(i64::MAX), v_int(2)).unwrap_err().is_exn("OVERFLOW_ERROR"));
    assert!(op_un("-", v_int(i64::MIN)).unwrap_err().is_exn("OVERFLOW_ERROR"));
    assert_eq!(b_result(vm, "abs", vec![i(i64::MIN)]).unwrap_err().is_exn("OVERFLOW_ERROR"), true);
    assert!(op_bin("div", v_int(i64::MIN), v_int(-1)).is_err());
    assert_eq!(to_str(&op_bin("**", v_int(2), v_int(10)).unwrap()).unwrap(), "1024");
    assert_eq!(to_str(&op_bin("**", v_int(0), v_int(0)).unwrap()).unwrap(), "1");
    assert!(op_bin("**", v_int(2), v_int(-1)).is_err());
    assert!(op_bin("**", v_int(10), v_int(20)).unwrap_err().is_exn("OVERFLOW_ERROR"));
    assert_eq!(to_str(&op_un("!", v_int(5)).unwrap()).unwrap(), "120");
    assert_eq!(to_str(&op_bin("<<", v_int(1), v_int(10)).unwrap()).unwrap(), "1024");
    assert_eq!(to_str(&op_bin(">>", v_int(-7), v_int(1)).unwrap()).unwrap(), "-4");
    assert!(op_bin("<<", v_int(1), v_int(64)).is_err());
    assert_eq!(to_str(&op_bin("&", v_int(12), v_int(10)).unwrap()).unwrap(), "8");
    assert_eq!(to_str(&op_bin("|", v_int(12), v_int(10)).unwrap()).unwrap(), "14");
    assert_eq!(to_str(&op_bin("><", v_int(12), v_int(10)).unwrap()).unwrap(), "6");
    assert_eq!(to_str(&op_bin("radix", v_int(48879), v_int(16)).unwrap()).unwrap(), "beef");
    assert_eq!(to_str(&op_bin("RADIX", v_int(48879), v_int(16)).unwrap()).unwrap(), "BEEF");
    assert_eq!(to_str(&b(vm, "integer", vec![s("-48879")])).unwrap(), "-48879");
    assert_eq!(to_str(&b(vm, "integer", vec![s("beef"), i(16)])).unwrap(), "48879");
    assert!(exn_name(call(vm, "integer", vec![s(" 1")])) == "RANGE_ERROR");
    assert!(exn_name(call(vm, "integer", vec![s("9223372036854775808")])) == "RANGE_ERROR");
    assert_eq!(b(vm, "odd", vec![i(-3)]).to_str_or(), "TRUE");
    assert_eq!(b(vm, "bitLength", vec![i(4)]).to_str_or(), "3");
    assert_eq!(b(vm, "bitLength", vec![i(-4)]).to_str_or(), "2");
    assert_eq!(b(vm, "bitLength", vec![i(0)]).to_str_or(), "0");
    assert_eq!(b(vm, "lowestSetBit", vec![i(0)]).to_str_or(), "-1");
    assert_eq!(b(vm, "lowestSetBit", vec![i(-4)]).to_str_or(), "2");
    assert_eq!(b(vm, "sqrt", vec![i(15)]).to_str_or(), "3");
    assert_eq!(b(vm, "log10", vec![i(1000)]).to_str_or(), "3");
    assert_eq!(b(vm, "log2", vec![i(8)]).to_str_or(), "3");
    assert_eq!(b(vm, "log2", vec![i(0)]).to_str_or(), "-1");
    assert_eq!(to_str(&b(vm, "succ", vec![i(4)])).unwrap(), "5");
    assert_eq!(to_str(&b(vm, "pred", vec![i(4)])).unwrap(), "3");
    // incr/decr mutate cell
    let c = raw_cell(v_int(10));
    call(vm, "incr", vec![Arg::Cell(c.clone())]).unwrap();
    call(vm, "decr", vec![Arg::Cell(c.clone())]).unwrap();
    call(vm, "decr", vec![Arg::Cell(c.clone())]).unwrap();
    assert_eq!(to_str(&read(&c)).unwrap(), "9");
    let ch = raw_cell(v_char('a'));
    call(vm, "incr", vec![Arg::Cell(ch.clone())]).unwrap();
    assert_eq!(to_str(&read(&ch)).unwrap(), "b");
    // rand bounds
    for _ in 0..20 {
        let n = b(vm, "rand", vec![i(3), i(7)]);
        if let Value::Int(x) = n {
            assert!((3..=7).contains(&x));
        } else { panic!(); }
    }
}

#[test]
fn float_semantics_and_formatting() {
    let vm = &mut Vm::new();
    assert_eq!(float_to_str(16.125), "16.125");
    assert_eq!(float_to_str(-0.0), "0.0");
    assert_eq!(float_to_str(f64::INFINITY), "Infinity");
    assert_eq!(float_to_str(f64::NEG_INFINITY), "-Infinity");
    assert_eq!(float_to_str(f64::NAN), "NaN");
    assert_eq!(float_to_str(1.0e20), "100000000000000000000.0");
    assert_eq!(float_to_str(1.0e-7), "0.0000001");
    assert_eq!(to_str(&b(vm, "str", vec![f(1.0)])).unwrap(), "1.0");
    assert_eq!(b(vm, "round10", vec![f(0.4990234375), i(0)]).to_str_or(), "0.0");
    assert_eq!(b(vm, "round10", vec![f(0.4990234375), i(1)]).to_str_or(), "0.5");
    assert_eq!(b(vm, "round10", vec![f(0.4990234375), i(3)]).to_str_or(), "0.499");
    assert_eq!(b(vm, "round10", vec![f(0.099609375), i(1)]).to_str_or(), "0.1");
    assert_eq!(b(vm, "round10", vec![f(-0.099609375), i(4)]).to_str_or(), "-0.0996");
    assert_eq!(b(vm, "round", vec![f(0.5)]).to_str_or(), "1");
    assert_eq!(b(vm, "round", vec![f(-0.5)]).to_str_or(), "-1");
    assert_eq!(b(vm, "round", vec![f(1.4999)]).to_str_or(), "1");
    assert_eq!(b(vm, "trunc", vec![f(-1.9999)]).to_str_or(), "-1");
    assert_eq!(b(vm, "floor", vec![f(-1.2)]).to_str_or(), "-2.0");
    assert_eq!(b(vm, "ceil", vec![f(-1.2)]).to_str_or(), "-1.0");
    assert_eq!(b(vm, "isNaN", vec![f(f64::NAN)]).to_str_or(), "TRUE");
    assert_eq!(to_str(&op_bin("=", v_float(f64::NAN), v_float(f64::NAN)).unwrap()).unwrap(), "FALSE");
    assert_eq!(to_str(&op_bin("<>", v_float(f64::NAN), v_float(f64::NAN)).unwrap()).unwrap(), "TRUE");
    assert_eq!(to_str(&op_bin("<", v_float(f64::NAN), v_float(1.0)).unwrap()).unwrap(), "FALSE");
    assert_eq!(to_str(&op_bin("/", v_float(1.0), v_float(0.0)).unwrap()).unwrap(), "Infinity");
    assert_eq!(to_str(&op_bin("rem", v_float(-7.0), v_float(2.0)).unwrap()).unwrap(), "-1.0");
    assert_eq!(to_str(&op_bin("mod", v_float(-7.0), v_float(2.0)).unwrap()).unwrap(), "1.0");
    assert_eq!(to_str(&op_bin("mod", v_float(7.0), v_float(-2.0)).unwrap()).unwrap(), "-1.0");
    assert_eq!(b(vm, "digits", vec![f(1.2468), i(2)]).to_str_or(), "1.25");
    assert_eq!(b(vm, "digits", vec![f(0.125), i(2)]).to_str_or(), "0.12");
    assert_eq!(b(vm, "digits", vec![f(3.1415), i(0)]).to_str_or(), "3");
    assert_eq!(b(vm, "sci", vec![f(0.012345), i(4)]).to_str_or(), "1.2345e-2");
    assert_eq!(b(vm, "sci", vec![f(1.2468), i(2)]).to_str_or(), "1.25e+0");
    assert_eq!(b(vm, "sci", vec![f(3.1415), i(0)]).to_str_or(), "3e+0");
    assert_eq!(b(vm, "sci", vec![f(-0.004), i(2)]).to_str_or(), "-4.00e-3");
    assert_eq!(b(vm, "sci", vec![f(0.375), i(1)]).to_str_or(), "3.8e-1");
    assert_eq!(to_str(&op_bin("exp", v_string("0.012345 sci 4"), v_int(2)).unwrap()).unwrap(), "0.012345 sci 4");
    let sci_str = b(vm, "sci", vec![f(0.012345), i(4)]);
    assert_eq!(to_str(&op_bin("exp", sci_str, v_int(2)).unwrap()).unwrap(), "1.2345e-02");

    // math
    let pi = std::f64::consts::PI;
    if let Value::Float(x) = b(vm, "sin", vec![f(pi / 2.0)]) {
        assert!((x - 1.0).abs() < 1e-12);
    } else { panic!(); }
    assert_eq!(to_str(&b(vm, "exp", vec![f(0.0)])).unwrap(), "1.0");
    assert_eq!(to_str(&op_bin("**", v_float(2.0), v_float(3.0)).unwrap()).unwrap(), "8.0");
    assert_eq!(to_str(&op_bin("**", v_float(2.0), v_int(10)).unwrap()).unwrap(), "1024.0");
    // bin64 float bit round trip
    let bits = b(vm, "bin64", vec![f(1.5)]);
    assert_eq!(to_str(&b(vm, "float", vec![Arg::Val(bits)])).unwrap(), "1.5");
}

#[test]
fn bigint_rational_complex() {
    let vm = &mut Vm::new();
    assert_eq!(to_str(&b(vm, "str", vec![s("x")])).unwrap(), "x");
    // bigInteger
    let big = b(vm, "bigInteger", vec![s("123456789012345678901234567890")]);
    let two = b(vm, "bigInteger", vec![i(2)]);
    let r = op_bin("*", big.clone(), big.clone()).unwrap();
    assert_eq!(to_str(&r).unwrap().len(), 59);
    assert_eq!(to_str(&b(vm, "sqrt", vec![Arg::Val(bi_from_i64(10005))])).unwrap(), "100");
    let p = op_bin("**", b(vm, "bigInteger", vec![i(2)]), v_int(100)).unwrap();
    assert_eq!(to_str(&p).unwrap(), "1267650600228229401496703205376");
    assert_eq!(to_str(&b(vm, "modPow", vec![Arg::Val(bi_from_i64(4)), Arg::Val(bi_from_i64(13)), Arg::Val(bi_from_i64(497))])).unwrap(), "445");
    assert_eq!(to_str(&b(vm, "gcd", vec![Arg::Val(bi_from_i64(48)), Arg::Val(bi_from_i64(18))])).unwrap(), "6");
    assert_eq!(to_str(&b(vm, "bitLength", vec![Arg::Val(bi_from_i64(4))])).unwrap(), "3");
    assert_eq!(to_str(&b(vm, "lowestSetBit", vec![Arg::Val(bi_from_i64(-4))])).unwrap(), "2");
    assert_eq!(to_str(&op_bin("radix", big.clone(), v_int(16)).unwrap()).unwrap(), format!("{:x}", big_dec("123456789012345678901234567890")));
    assert_eq!(to_str(&op_bin("div", v_int(-7), v_int(2)).unwrap()).unwrap(), "-3");
    assert_eq!(to_str(&op_bin("mdiv", bi_from_i64(-7), bi_from_i64(2)).unwrap()).unwrap(), "-4");
    assert_eq!(to_str(&op_bin("mod", bi_from_i64(-7), bi_from_i64(2)).unwrap()).unwrap(), "1");
    assert_eq!(to_str(&b(vm, "sqrt", vec![Arg::Val(bi_from_i64(15))])).unwrap(), "3");
    assert!(op_bin("div", bi_from_i64(1), bi_from_i64(0)).unwrap_err().is_exn("NUMERIC_ERROR"));
    let _ = two;

    // rational
    let r1 = b(vm, "rational", vec![i(1)]);
    let r3 = b(vm, "rational", vec![i(3)]);
    let third = op_bin("/", r1.clone(), r3.clone()).unwrap();
    assert_eq!(to_str(&third).unwrap(), "0.(3)");
    assert_eq!(to_str(&op_bin("+", third.clone(), third.clone()).unwrap()).unwrap(), "0.(6)");
    let r7over3 = op_bin("/", b(vm, "rational", vec![i(7)]), r3.clone()).unwrap();
    assert_eq!(to_str(&r7over3).unwrap(), "2.(3)");
    assert_eq!(to_str(&b(vm, "floor", vec![Arg::Val(r7over3.clone())])).unwrap(), "2");
    assert_eq!(to_str(&b(vm, "ceil", vec![Arg::Val(r7over3.clone())])).unwrap(), "3");
    assert_eq!(to_str(&b(vm, "trunc", vec![Arg::Val(r7over3.clone())])).unwrap(), "2");
    assert_eq!(to_str(&b(vm, "round", vec![Arg::Val(r7over3)])).unwrap(), "2");
    assert_eq!(to_str(&op_bin("/", v_int(1), v_int(3)).unwrap()).unwrap(), "0.(3)");
    assert_eq!(b(vm, "digits", vec![Arg::Val(r1), i(2)]).to_str_or(), "1.00");
    let r_half = op_bin("/", v_int(1), v_int(2)).unwrap();
    assert_eq!(to_str(&b(vm, "round10", vec![Arg::Val(r_half), i(1)])).unwrap(), "0.5");
    let r64 = op_bin("/", v_int(1), v_int(64)).unwrap();
    assert_eq!(b(vm, "digits", vec![Arg::Val(r64.clone()), i(4)]).to_str_or(), "0.0156");
    assert_eq!(b(vm, "digits", vec![Arg::Val(r64), i(7)]).to_str_or(), "0.0156250");
    // bigrat chudnovsky style
    let bnum = b(vm, "bigInteger", vec![s("1000000000000000000000000000000")]);
    let br = b(vm, "rat", vec![Arg::Val(bnum.clone())]);
    let bdiv = op_bin("/", br.clone(), b(vm, "rat", vec![Arg::Val(bi_from_i64(3))]).clone()).unwrap();
    let fl = b(vm, "floor", vec![Arg::Val(bdiv)]);
    assert_eq!(to_str(&fl).unwrap(), "333333333333333333333333333333");
    assert!(matches!(fl, Value::BigInt(_)));

    // complex
    let z = b(vm, "complex", vec![f(3.0), f(4.0)]);
    assert_eq!(to_str(&b(vm, "abs", vec![Arg::Val(z.clone())])).unwrap(), "5.0");
    assert_eq!(to_str(&b(vm, "sqrAbs", vec![Arg::Val(z.clone())])).unwrap(), "25.0");
    assert_eq!(to_str(&b(vm, "str", vec![Arg::Val(z.clone())])).unwrap(), "3.0+4.0i");
    assert_eq!(to_str(&field_get(&z, "re").unwrap()).unwrap(), "3.0");
    assert_eq!(to_str(&field_get(&z, "im").unwrap()).unwrap(), "4.0");
    let zz = op_bin("*", z.clone(), z.clone()).unwrap();
    assert_eq!(to_str(&zz).unwrap(), "-7.0+24.0i");
    let conj = b(vm, "conj", vec![Arg::Val(z)]);
    assert_eq!(to_str(&conj).unwrap(), "3.0-4.0i");
    let pol = b(vm, "polar", vec![f(2.0), f(0.0)]);
    assert_eq!(to_str(&pol).unwrap(), "2.0+0.0i");
}

fn bi_from_i64(n: i64) -> Value {
    Value::BigInt(BigInt::from(n))
}
fn big_dec(s: &str) -> BigInt {
    s.parse::<BigInt>().unwrap()
}

#[test]
fn bin_bitset_set_hash() {
    let vm = &mut Vm::new();
    let bm1 = b(vm, "bin64", vec![i(-1)]);
    assert_eq!(to_str(&b(vm, "str", vec![Arg::Val(bm1.clone())])).unwrap(), "18446744073709551615");
    assert_eq!(to_str(&b(vm, "integer", vec![Arg::Val(bm1)])).unwrap(), "-1");
    let bm2 = b(vm, "bin64", vec![i(-1)]);
    assert_eq!(to_str(&b(vm, "integer", vec![Arg::Val(bm2)])).unwrap(), "-1");
    let b32 = b(vm, "bin32", vec![i(-1)]);
    assert_eq!(to_str(&b(vm, "integer", vec![Arg::Val(b32)])).unwrap(), "-1");
    let x = v_bin64(0b1100);
    let y = v_bin64(0b1010);
    assert_eq!(to_str(&op_bin("&", x.clone(), y.clone()).unwrap()).unwrap(), "8");
    assert_eq!(to_str(&op_bin("|", x.clone(), y.clone()).unwrap()).unwrap(), "14");
    assert_eq!(to_str(&op_bin("><", x.clone(), y.clone()).unwrap()).unwrap(), "6");
    assert_eq!(to_str(&op_un("~", v_bin64(0)).unwrap()).unwrap(), "18446744073709551615");
    assert_eq!(to_str(&op_un("~", v_bin32(0)).unwrap()).unwrap(), "4294967295");
    assert_eq!(to_str(&op_bin("<<", v_bin64(1), v_int(3)).unwrap()).unwrap(), "8");
    assert_eq!(to_str(&op_bin(">>", v_bin64(8), v_int(2)).unwrap()).unwrap(), "2");
    assert_eq!(to_str(&b(vm, "bitLength", vec![Arg::Val(v_bin64(4))])).unwrap(), "3");
    assert_eq!(to_str(&b(vm, "lowestSetBit", vec![Arg::Val(v_bin64(4))])).unwrap(), "2");
    assert_eq!(to_str(&b(vm, "str", vec![Arg::Val(v_bin32(16))])).unwrap(), "16");

    // sets / bitsets
    let set = make_set(vec![v_int(1), v_int(3), v_int(5), v_int(3)]).unwrap();
    assert_eq!(to_str(&set).unwrap(), "{1, 3, 5}");
    assert_eq!(to_str(&b(vm, "length", vec![Arg::Val(set.clone())])).unwrap(), "3");
    assert_eq!(to_str(&b(vm, "card", vec![Arg::Val(set.clone())])).unwrap(), "3");
    assert_eq!(to_str(&op_bin("in", v_int(3), set.clone()).unwrap()).unwrap(), "TRUE");
    assert_eq!(to_str(&op_bin("not in", v_int(4), set.clone()).unwrap()).unwrap(), "TRUE");
    assert_eq!(to_str(&b(vm, "min", vec![Arg::Val(set.clone())])).unwrap(), "1");
    assert_eq!(to_str(&b(vm, "max", vec![Arg::Val(set.clone())])).unwrap(), "5");
    assert_eq!(to_str(&b(vm, "next", vec![Arg::Val(set.clone()), i(3)])).unwrap(), "5");
    assert!(b_result(vm, "next", vec![Arg::Val(set.clone()), i(5)]).is_err());
    let rng = make_set_range(v_int(2), v_int(4)).unwrap();
    assert_eq!(to_str(&rng).unwrap(), "{2, 3, 4}");
    let union = op_bin("|", set.clone(), rng.clone()).unwrap();
    assert_eq!(to_str(&union).unwrap(), "{1, 2, 3, 4, 5}");
    assert_eq!(to_str(&op_bin("&", set.clone(), rng.clone()).unwrap()).unwrap(), "{3}");
    assert_eq!(to_str(&op_bin("-", set.clone(), rng.clone()).unwrap()).unwrap(), "{1, 5}");
    assert_eq!(to_str(&op_bin("><", set.clone(), rng.clone()).unwrap()).unwrap(), "{1, 2, 4, 5}");
    assert_eq!(to_str(&op_bin("<=", make_set(vec![v_int(1), v_int(3)]).unwrap(), set.clone()).unwrap()).unwrap(), "TRUE");
    assert_eq!(to_str(&op_bin("<", set.clone(), set.clone()).unwrap()).unwrap(), "FALSE");
    let sc = raw_cell(make_set(vec![v_int(1)]).unwrap());
    call(vm, "incl", vec![Arg::Cell(sc.clone()), i(7)]).unwrap();
    call(vm, "excl", vec![Arg::Cell(sc.clone()), i(1)]).unwrap();
    assert_eq!(to_str(&read(&sc)).unwrap(), "{7}");
    at_assign(&sc, v_int(9), v_bool(true)).unwrap();
    at_assign(&sc, v_int(7), v_bool(false)).unwrap();
    assert_eq!(to_str(&read(&sc)).unwrap(), "{9}");
    // char set
    let cset = make_set(vec![v_char('a'), v_char('c')]).unwrap();
    assert_eq!(to_str(&op_bin("in", v_char('c'), cset.clone()).unwrap()).unwrap(), "TRUE");
    assert_eq!(to_str(&make_set_range(v_char('x'), v_char('z')).unwrap()).unwrap(), "{x, y, z}");
    // bitset conversion
    let bs = b(vm, "bitset", vec![i(13)]);
    assert_eq!(to_str(&bs).unwrap(), "{0, 2, 3}");
    assert_eq!(to_str(&b(vm, "integer", vec![Arg::Val(bs)])).unwrap(), "13");
    assert_eq!(to_str(&b(vm, "bitset", vec![s("{2, 3, 5, 7}")])).unwrap(), "{2, 3, 5, 7}");
    assert!(b_result(vm, "bitset", vec![i(-1)]).is_err());
    // hashset string
    let hs = raw_cell(b(vm, "hashset", vec![]));
    call(vm, "incl", vec![Arg::Cell(hs.clone()), s("one")]).unwrap();
    call(vm, "incl", vec![Arg::Cell(hs.clone()), s("two")]).unwrap();
    call(vm, "incl", vec![Arg::Cell(hs.clone()), s("one")]).unwrap();
    assert_eq!(to_str(&b(vm, "card", vec![Arg::Val(read(&hs))])).unwrap(), "2");
    assert_eq!(to_str(&op_bin("in", v_string("two"), read(&hs)).unwrap()).unwrap(), "TRUE");

    // hashes
    let hc = raw_cell(make_hash("string", "integer"));
    at_assign(&hc, v_string("a"), v_int(1)).unwrap();
    at_assign(&hc, v_string("b"), v_int(2)).unwrap();
    at_assign(&hc, v_string("a"), v_int(10)).unwrap();
    assert_eq!(to_str(&index_get(&read(&hc), v_string("a")).unwrap()).unwrap(), "10");
    assert_eq!(to_str(&b(vm, "length", vec![Arg::Val(read(&hc))])).unwrap(), "2");
    assert_eq!(to_str(&op_bin("in", v_string("b"), read(&hc)).unwrap()).unwrap(), "TRUE");
    assert_eq!(to_str(&op_bin("not in", v_string("z"), read(&hc)).unwrap()).unwrap(), "TRUE");
    let keys = b(vm, "keys", vec![Arg::Val(read(&hc))]);
    assert_eq!(to_str(&b(vm, "str", vec![Arg::Val(keys)])).unwrap(), "[a, b]");
    let values = b(vm, "values", vec![Arg::Val(read(&hc))]);
    assert_eq!(to_str(&b(vm, "str", vec![Arg::Val(values)])).unwrap(), "[10, 2]");
    call(vm, "incl", vec![Arg::Cell(hc.clone()), s("c"), i(3)]).unwrap();
    call(vm, "excl", vec![Arg::Cell(hc.clone()), s("b")]).unwrap();
    assert_eq!(to_str(&b(vm, "keys", vec![Arg::Val(read(&hc))])).unwrap(), "[a, c]");
    let old = call(vm, "update", vec![Arg::Cell(hc.clone()), s("d"), i(4)]).unwrap();
    assert_eq!(to_str(&old).unwrap(), "4");
    let old2 = call(vm, "update", vec![Arg::Cell(hc.clone()), s("d"), i(5)]).unwrap();
    assert_eq!(to_str(&old2).unwrap(), "4");
    let flipped = b(vm, "flip", vec![Arg::Val(read(&hc))]);
    if let Value::Hash(h) = &flipped {
        let b = h.borrow();
        // values 10 -> ["a"], 5 -> ["d"], 4 -> ["d"? replaced], 3 -> ["c"]
        assert!(b.map.len() >= 3);
    } else { panic!("flip not hash"); }
    call(vm, "clear", vec![Arg::Cell(hc.clone())]).unwrap();
    assert_eq!(to_str(&b(vm, "length", vec![Arg::Val(read(&hc))])).unwrap(), "0");
    // iteration
    let h2 = make_hash("string", "integer");
    if let Value::Hash(h) = &h2 {
        h.borrow_mut().map.insert(HKey(v_string("x")), cell_new(v_int(7)));
    }
    let pairs = iterate_pairs(&h2).unwrap();
    assert_eq!(to_str(&pairs[0].0).unwrap(), "7");
    assert_eq!(to_str(&pairs[0].1).unwrap(), "x");
}

fn b_result(vm: &mut Vm, name: &str, args: Vec<Arg>) -> RtResult<Value> {
    call_builtin(vm, name, args)
}

#[test]
fn crypto_and_des() {
    let vm = &mut Vm::new();
    let sha = b(vm, "sha256", vec![s("abc")]);
    assert_eq!(to_str(&b(vm, "hex", vec![Arg::Val(sha)])).unwrap(), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
    let md5v = b(vm, "md5", vec![s("abc")]);
    assert_eq!(to_str(&b(vm, "hex", vec![Arg::Val(md5v)])).unwrap(), "900150983cd24fb0d6963f7d28e17f72");
    let sha1v = b(vm, "sha1", vec![s("abc")]);
    assert_eq!(to_str(&b(vm, "hex", vec![Arg::Val(sha1v)])).unwrap(), "a9993e364706816aba3e25717850c26c9cd0d89d");
    let des_key_s = b(vm, "hex2Bytes", vec![s("133457799bbcdff1")]);
    let plain = b(vm, "hex2Bytes", vec![s("0123456789abcdef")]);
    let sk = b(vm, "setDesKey", vec![Arg::Val(des_key_s)]);
    let ct = b(vm, "processDesBlock", vec![Arg::Val(sk.clone()), Arg::Val(plain.clone())]);
    assert_eq!(to_str(&b(vm, "hex", vec![Arg::Val(ct.clone())])).unwrap(), "85e813540f0ab405");
    let rsk = b(vm, "reverseKeyScheduleOrder", vec![Arg::Val(sk)]);
    let pt = b(vm, "processDesBlock", vec![Arg::Val(rsk), Arg::Val(ct)]);
    assert_eq!(to_str(&b(vm, "hex", vec![Arg::Val(pt)])).unwrap(), "0123456789abcdef");
}

#[test]
fn io_files_and_builtins() {
    let vm = &mut Vm::new();
    let dir = std::env::temp_dir().join(format!("rs7_test_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("sample.txt");
    let path_s = path.to_string_lossy().to_string();

    let f = b(vm, "open", vec![s(&path_s), s("w")]);
    assert!(!matches!(f, Value::File(ref r) if r.borrow().is_null()));
    call(vm, "write", vec![Arg::Val(f.clone()), s("hello")]).unwrap();
    call(vm, "writeln", vec![Arg::Val(f.clone())]).unwrap();
    call(vm, "write", vec![Arg::Val(f.clone()), s("world")]).unwrap();
    call(vm, "close", vec![Arg::Val(f)]).unwrap();

    assert_eq!(to_str(&b(vm, "getf", vec![s(&path_s)])).unwrap(), "hello\nworld");
    assert_eq!(to_str(&b(vm, "fileType", vec![s(&path_s)])).unwrap(), "FILE_REGULAR");
    assert_eq!(
        to_str(&op_bin("=", b(vm, "fileType", vec![s(&path_s)]), const_value("FILE_REGULAR").unwrap()).unwrap()).unwrap(),
        "TRUE"
    );
    assert_eq!(
        to_str(&op_bin("=", b(vm, "fileType", vec![s(&path_s)]), const_value("FILE_DIR").unwrap()).unwrap()).unwrap(),
        "FALSE"
    );
    let rf = b(vm, "open", vec![s(&path_s), s("r")]);
    let line1 = b(vm, "getln", vec![Arg::Val(rf.clone())]);
    assert_eq!(to_str(&line1).unwrap(), "hello");
    let pos = call(vm, "tell", vec![Arg::Val(rf.clone())]).unwrap();
    assert_eq!(to_str(&pos).unwrap(), "7");
    call(vm, "seek", vec![Arg::Val(rf.clone()), i(1)]).unwrap();
    let word = b(vm, "gets", vec![Arg::Val(rf.clone()), i(5)]);
    assert_eq!(to_str(&word).unwrap(), "hello");
    let ch = b(vm, "getc", vec![Arg::Val(rf.clone())]);
    assert_eq!(to_str(&ch).unwrap(), "\n");
    assert_eq!(to_str(&b(vm, "eof", vec![Arg::Val(rf.clone())])).unwrap(), "FALSE");
    let rest = b(vm, "getln", vec![Arg::Val(rf.clone())]);
    assert_eq!(to_str(&rest).unwrap(), "world");
    let at_end = b(vm, "eof", vec![Arg::Val(rf.clone())]);
    assert_eq!(to_str(&at_end).unwrap(), "TRUE");
    let c = b(vm, "getc", vec![Arg::Val(rf.clone())]);
    assert_eq!(to_str(&c).unwrap(), "");
    assert_eq!(to_str(&b(vm, "eof", vec![Arg::Val(rf.clone())])).unwrap(), "TRUE");
    call(vm, "close", vec![Arg::Val(rf)]).unwrap();

    let path2 = dir.join("out.bin").to_string_lossy().to_string();
    call(vm, "putf", vec![s(&path2), Arg::Val(v_string("abc\x01"))]).unwrap();
    assert_eq!(to_str(&b(vm, "getf", vec![s(&path2)])).unwrap().chars().count(), 4);
    call(vm, "removeFile", vec![s(&path2)]).unwrap();
    assert!(b_result(vm, "fileType", vec![s(&path2)]).is_ok());
    assert_eq!(
        to_str(&b(vm, "fileType", vec![s(&path2)])).unwrap(),
        "FILE_ABSENT"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn constants_types_and_errors() {
    assert!(const_value("TRUE").unwrap().is_bool_true());
    assert_eq!(to_str(&const_value("integer.first").unwrap()).unwrap(), i64::MIN.to_string());
    assert_eq!(to_str(&const_value("integer.last").unwrap()).unwrap(), i64::MAX.to_string());
    assert_eq!(to_str(&const_value("PI").unwrap()).unwrap().chars().take(4).collect::<String>(), "3.14");
    assert_eq!(to_str(&const_value("RANGE_ERROR").unwrap()).unwrap(), "RANGE_ERROR");
    assert!(const_value("NO_SUCH_CONST").unwrap_err().is_exn("UNKNOWN_CONSTANT:NO_SUCH_CONST"));
    let vm = &mut Vm::new();
    assert!(call(vm, "noSuchBuiltin", vec![]).unwrap_err().is_exn("UNKNOWN_BUILTIN:noSuchBuiltin"));

    assert_eq!(value_kind(&v_int(1)), "integer");
    assert_eq!(value_kind(&v_float(1.0)), "float");
    assert_eq!(value_kind(&v_char('c')), "char");
    assert_eq!(value_kind(&v_string("s")), "string");
    assert_eq!(value_kind(&v_bool(true)), "boolean");
    assert_eq!(value_kind(&Value::Bin64(1)), "bin64");
    assert_eq!(value_kind(&Value::Bin32(1)), "bin32");
    assert_eq!(value_kind(&make_set_empty()), "bitset");
    assert_eq!(value_kind(&array_lit(vec![], "integer").unwrap()), "array");
    assert_eq!(value_kind(&make_hash("", "")), "hash");
    let st = make_struct("Foo", vec![]);
    assert_eq!(value_kind(&st), "struct:Foo");
    assert!(matches_type(&v_int(1), "integer"));
    assert!(matches_type(&st, "struct:Foo"));
    assert!(matches_type(&array_lit(vec![v_int(1)], "integer").unwrap(), "array integer"));
    assert!(!matches_type(&v_int(1), "float"));
    assert_eq!(to_str(&default_value("integer").unwrap()).unwrap(), "0");
    assert_eq!(to_str(&default_value("float").unwrap()).unwrap(), "0.0");
    assert_eq!(to_str(&default_value("boolean").unwrap()).unwrap(), "FALSE");
    assert_eq!(to_str(&default_value("char").unwrap()).unwrap(), " ");
    assert_eq!(to_str(&default_value("string").unwrap()).unwrap(), "");
    assert_eq!(to_str(&default_value("complex").unwrap()).unwrap(), "0.0+0.0i");
    assert!(matches!(default_value("time").unwrap(), Value::Struct(_)));
    assert!(matches!(default_value("file").unwrap(), Value::File(_)));
    assert!(matches!(default_value("array").unwrap(), Value::Array(_)));
    assert!(matches!(default_value("hash").unwrap(), Value::Hash(_)));
    assert!(matches!(default_value("bitset").unwrap(), Value::Set(_)));

    let mut vm = Vm::new();
    vm.set_args(vec!["one".into(), "two".into()]);
    let av = b(&mut vm, "argv", vec![Arg::Val(const_value("PROGRAM").unwrap())]);
    assert_eq!(to_str(&b(&mut vm, "str", vec![Arg::Val(av)])).unwrap(), "[one, two]");
    let _ = call(&mut vm, "ignore", vec![i(1)]);
    match call(&mut vm, "exit", vec![i(3)]) {
        Err(Signal::Exit(3)) => {}
        _ => panic!("exit expected"),
    }
}

trait IsTrue {
    fn is_bool_true(&self) -> bool;
}
impl IsTrue for Value {
    fn is_bool_true(&self) -> bool {
        matches!(self, Value::Bool(true))
    }
}

#[test]
fn regressions_and_extra_builtins() {
    let vm = &mut Vm::new();
    // Character arithmetic (used by `for ch range 'a' to 'z'` codegen).
    assert_eq!(to_str(&op_bin("+", v_char('a'), v_int(2)).unwrap()).unwrap(), "c");
    assert_eq!(to_str(&op_bin("-", v_char('c'), v_int(2)).unwrap()).unwrap(), "a");
    assert_eq!(to_str(&op_bin("+", v_int(1), v_char('a')).unwrap()).unwrap(), "b");
    // parse operator (type parse string)
    assert_eq!(to_str(&op_bin("parse", v_float(0.0), v_string("1.5")).unwrap()).unwrap(), "1.5");
    assert_eq!(to_str(&op_bin("parse", v_int(0), v_string("-42")).unwrap()).unwrap(), "-42");
    assert_eq!(to_str(&op_bin("parse", v_bool(false), v_string("TRUE")).unwrap()).unwrap(), "TRUE");
    assert!(op_bin("parse", v_int(0), v_string("x")).unwrap_err().is_exn("RANGE_ERROR"));

    // min/max orientation (regression: max used to return the smaller value).
    assert_eq!(to_str(&b(vm, "max", vec![i(3), i(5)])).unwrap(), "5");
    assert_eq!(to_str(&b(vm, "min", vec![i(3), i(5)])).unwrap(), "3");
    assert_eq!(to_str(&b(vm, "max", vec![i(-5), i(-2)])).unwrap(), "-2");
    assert_eq!(to_str(&b(vm, "max", vec![f(2.0), f(1.0)])).unwrap(), "2.0");
    assert_eq!(to_str(&b(vm, "min", vec![f(2.0), f(1.0)])).unwrap(), "1.0");
    // Hash hint preservation through `times` and `&:=` (array of hashes).
    let tc = raw_cell(op_bin("times", v_int(0), make_hash("string", "integer")).unwrap());
    let addition = make_array(v_int(1), vec![make_hash("string", "integer")], "hash [string] integer").unwrap();
    assign_op(&tc, "&:=", addition).unwrap();
    assert_eq!(to_str(&b(vm, "length", vec![Arg::Val(read(&tc))])).unwrap(), "1");
    let hcell = index_cell(&tc, v_int(1)).unwrap();
    at_assign(&hcell, v_string("x"), v_int(5)).unwrap();
    assert_eq!(to_str(&index_get(&read(&hcell), v_string("x")).unwrap()).unwrap(), "5");

    // swap builtin
    let ca = raw_cell(v_int(3));
    let cb = raw_cell(v_int(7));
    call(vm, "swap", vec![Arg::Cell(ca.clone()), Arg::Cell(cb.clone())]).unwrap();
    assert_eq!(to_str(&read(&ca)).unwrap(), "7");
    assert_eq!(to_str(&read(&cb)).unwrap(), "3");

    // extra scalar builtins
    let ln = b(vm, "ln", vec![f(std::f64::consts::E)]);
    if let Value::Float(x) = ln { assert!((x - 1.0).abs() < 1e-12); } else { panic!(); }
    assert_eq!(to_str(&b(vm, "fract", vec![f(2.75)])).unwrap(), "0.75");
    assert_eq!(to_str(&b(vm, "substr", vec![s("abcde"), i(2), i(3)])).unwrap(), "bcd");
    assert_eq!(to_str(&b(vm, "substr", vec![s("abcde"), i(4)])).unwrap(), "de");
    let r = op_bin("/", v_int(6), v_int(8)).unwrap();
    assert_eq!(to_str(&b(vm, "numerator", vec![Arg::Val(r.clone())])).unwrap(), "3");
    assert_eq!(to_str(&b(vm, "denominator", vec![Arg::Val(r)])).unwrap(), "4");
    assert_eq!(to_str(&b(vm, "fraction", vec![Arg::Val(op_bin("/", v_int(1), v_int(3)).unwrap())])).unwrap(), "1/3");
    // dynamic type `.value` fallback for parameterized hashset
    let hs_empty = field_get(&const_value("hashset(string)").unwrap(), "value").unwrap();
    assert!(matches!(hs_empty, Value::Set(_)));
    assert!(matches!(default_value("hash [string] integer").unwrap(), Value::Hash(_)));
    assert!(matches_type(&default_value("array array integer").unwrap(), "array array integer"));

    // bin32 float bits
    let b32 = b(vm, "bin32", vec![f(1.0)]);
    assert_eq!(to_str(&b(vm, "integer", vec![Arg::Val(b32.clone())])).unwrap(), "1065353216");
    assert_eq!(to_str(&b(vm, "float", vec![Arg::Val(b32)])).unwrap(), "1.0");

    // sci formatting examples from the standard library
    assert_eq!(to_str(&op_bin("sci", v_int(12345), v_int(4)).unwrap()).unwrap(), "1.2345e+4");
    assert_eq!(to_str(&op_bin("sci", v_int(12345), v_int(3)).unwrap()).unwrap(), "1.235e+4");
    assert_eq!(
        to_str(&op_bin("sci", op_bin("/", v_int(1), v_int(64)).unwrap(), v_int(4)).unwrap()).unwrap(),
        "1.5625e-2"
    );

    // bytes / bytes2Int
    let bytes = b(vm, "bytes", vec![i(0x01020304), Arg::Val(const_value("UNSIGNED").unwrap()), Arg::Val(const_value("BE").unwrap()), i(4)]);
    assert_eq!(bytes_to_escape(&bytes), "\\u{1}\\u{2}\\u{3}\\u{4}");
    let decoded = b(vm, "bytes2Int", vec![Arg::Val(bytes), Arg::Val(const_value("UNSIGNED").unwrap()), Arg::Val(const_value("BE").unwrap())]);
    assert_eq!(to_str(&decoded).unwrap(), "16909060");
    // binomial coefficient, integer padding, base64
    assert_eq!(to_str(&op_bin("!", v_int(5), v_int(2)).unwrap()).unwrap(), "10");
    assert_eq!(to_str(&op_bin("lpad", v_int(123), v_int(5)).unwrap()).unwrap(), "  123");
    assert_eq!(to_str(&op_bin("lpad0", v_int(-12), v_int(4)).unwrap()).unwrap(), "-0012");
    assert_eq!(to_str(&op_bin("rpad", v_int(123), v_int(5)).unwrap()).unwrap(), "123  ");
    assert_eq!(to_str(&b(vm, "toBase64", vec![s("Man")])).unwrap(), "TWFu");
    assert_eq!(to_str(&b(vm, "fromBase64", vec![s("TWFu")])).unwrap(), "Man");
}

fn bytes_to_escape(v: &Value) -> String {
    if let Value::Str(s) = v {
        s.chars().map(|c| format!("\\u{{{:x}}}", c as u32)).collect()
    } else {
        panic!("not a string");
    }
}

#[test]
fn http_loopback() {
    use std::io::{Read, Write};
    use std::net::TcpListener;
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let handle = std::thread::spawn(move || {
        if let Ok((mut stream, _)) = listener.accept() {
            let mut buf = [0u8; 512];
            let _ = stream.read(&mut buf);
            let body = "hello-http";
            let resp = format!(
                "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                body.len(),
                body
            );
            let _ = stream.write_all(resp.as_bytes());
        }
    });
    let vm = &mut Vm::new();
    let out = b(vm, "getHttp", vec![s(&format!("127.0.0.1:{}/test", port))]);
    assert_eq!(to_str(&out).unwrap(), "hello-http");
    let _ = handle.join();
}
