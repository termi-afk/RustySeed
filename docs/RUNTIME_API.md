# Runtime contract (`runtime/`, crate `rs7_runtime`)

The runtime is a normal Rust library crate (`Cargo.toml` at `runtime/`, lib name
`rs7_runtime`). It is built once with `cargo build --release`; generated programs are
compiled with `rustc --edition 2021 --extern rs7_runtime=...rlib -L dependency=...`.

Everything listed below is exported from the crate root (`use rs7_runtime::*;` in generated
code). The runtime agent may add APIs, but **must keep these names/signatures compatible**
because the backend generates against them. Python codegen never sees internal types.

## Core types

```rust
pub type RtResult<T> = Result<T, Signal>;

#[derive(Debug, Clone)]
pub enum Signal { Exn(String), Exit(i32) }
impl Signal {
    pub fn exn(name: &str) -> Signal;
    pub fn is_exn(&self, name: &str) -> bool;
    // Display + std::error::Error
}

pub type Cell = std::rc::Rc<std::cell::RefCell<Value>>;

pub enum Value {
    Void,
    Bool(bool),
    Int(i64),
    BigInt(num_bigint::BigInt),
    Rational(num_rational::BigRational),   // covers rational and bigRational
    Float(f64),
    Complex { re: f64, im: f64 },
    Char(char),
    Str(String),
    Array(Rc<RefCell<ArrayVal>>),          // ArrayVal { start: i64, elems: Vec<Cell>, /* hint */ }
    Hash(Rc<RefCell<HashVal>>),            // insertion-ordered Vec<(Value, Cell)> (linear lookup is fine)
    Struct(Rc<RefCell<StructVal>>),        // StructVal { type_name: String, fields: Vec<(String, Cell)> }
    Set(Rc<RefCell<SetVal>>),              // covers bitset and set of X (ordered/sorted values or ints)
    Bin64(u64),
    Bin32(u32),
    File(Rc<RefCell<FileVal>>),            // files, std streams, text
    Enum(String, i64),                     // optional (enum type, ordinal)
    // agents may add variants (e.g. Ref, Nil, Exception) as needed
}
```

Use crates `num-bigint`, `num-traits`, `num-integer`, `num-rational` for big numbers,
`sha2`/`md-5` (or own implementation) for digests, etc. `Cargo.lock` committed.

`Value: Clone` should be **shallow** for containers (clone Rc); user-visible copy semantics
is implemented by `deep_clone` and the cell helpers below. Deep clone recursively copies
arrays/structs/hashes/sets (and cells inside), so mutations of a copy never affect the
original.

## Literal constructors (used by generated code)

```rust
pub fn v_void() -> Value;
pub fn v_bool(b: bool) -> Value;
pub fn v_int(n: i64) -> Value;
pub fn v_bigint(s: &str) -> Value;       // decimal string, may be huge; or from i64
pub fn v_float(f: f64) -> Value;
pub fn v_char(c: char) -> Value;
pub fn v_string(s: &str) -> Value;       // s is the decoded Rust string
pub fn v_bin64(n: u64) -> Value;         // optional
pub fn v_bin32(n: u32) -> Value;         // optional
```

## Cell helpers and lvalues

```rust
pub fn cell_new(v: Value) -> Cell;       // deep-clones v into a new cell
pub fn cell_ro(v: Value) -> Cell;        // stores v shallow; ONLY for read-only `in` parameter binding
pub fn cell_empty() -> Cell;             // Void
pub fn read(c: &Cell) -> Value;          // shallow snapshot of current value (read-only discipline)
pub fn read_deep(c: &Cell) -> Value;     // deep clone snapshot
pub fn set(c: &Cell, v: Value);          // deep-clone v and replace contents
pub fn set_raw(c: &Cell, v: Value);      // replace with v as-is (rarely used by backend)
pub fn deep_clone(v: &Value) -> Value;

pub fn field_get(base: &Value, name: &str) -> RtResult<Value>;   // shallow snapshot
pub fn field_cell(base: &Cell, name: &str) -> RtResult<Cell>;
pub fn index_get(base: &Value, idx: Value) -> RtResult<Value>;   // shallow snapshot
pub fn index_cell(base: &Cell, idx: Value) -> RtResult<Cell>;    // lvalue arr[i] / hash[key]
pub fn slice_get(base: &Value, kind: &str,
                 start: Option<Value>, end: Option<Value>,
                 length: Option<Value>) -> RtResult<Value>;
// kind: ".." (start/end optional for open slices), "len" (start+length), "fixLen" (start+length)
```

Semantics/invariants:

* `read` returns a shallow handle. Codegen only passes it to read-only operations, `set`
  (which deep-clones), `cell_new` (deep-clones) or `Arg::Val`; runtime builtins must never
  mutate a `Value` obtained from `Arg::Val` in place (deep-clone first).
* `index_get`/`index_cell` on an Array use the Seed7 index value (1-based or custom
  `start`); out of range raises `INDEX_ERROR`. Index on Hash returns/aliases existing
  entry; missing key raises `INDEX_ERROR` for `index_get`/`index_cell` (insertion is done
  by `incl`/`@:=`). Index on String returns a Char. Index on Struct by string key may
  access a field (rare).
* `slice_get` on arrays and strings: bounds semantics from `doc/manual.txt` section 5.10/5.9
  (`a[..b]`, `a[a..]`, `a[a..b]`, `a[a len n]`, `a[a fixLen n]`); out-of-bounds raises
  `INDEX_ERROR`/`RANGE_ERROR` as specified there. Slices return a fresh array/string with
  Seed7 index base (arrays: 1 by default? manual: slice result has index base 1? check
  manual; string result is string).
* `field_cell` returns the field's `Cell` for a Struct, so nested `s.a.b[i]` lvalues alias
  the original struct. `field_get` returns a field snapshot. `field_get` of `"value"` on a
  struct returns default-constructed? Not needed; codegen handles `Type.value`.

## Assignments / statements

```rust
pub fn assign_op(cell: &Cell, op: &str, rhs: Value) -> RtResult<()>;
// op one of ":=", "+:=", "-:=", "*:=", "/:=", "<<:=", ">>:=", "&:=", "><:=", "|:="
pub fn at_assign(cell: &Cell, key: Value, rhs: Value) -> RtResult<()>;
// `A @:= [key] rhs`: Array -> replace element at index key (or splice if rhs is an array
// of the element type and A is not an array-of-arrays; follow Seed7 manual), Hash -> insert
// or replace key (deep-cloned rhs), Str -> replace char(s) at index.
```

`assign_op(":=")` must deep-clone `rhs` into `cell`. Compound ops compute `old OP rhs`
(using `op_bin` semantics) and deep-clone/store the result; `&:=` on arrays appends
element or array, on strings appends; `@:=` is not compound here.

## Operators

```rust
pub fn op_bin(op: &str, a: Value, b: Value) -> RtResult<Value>;
pub fn op_un(op: &str, a: Value) -> RtResult<Value>;
pub fn as_bool(v: &Value) -> RtResult<bool>;
pub fn to_str(v: &Value) -> RtResult<String>;       // Seed7 `str` / `<&` conversion
pub fn display_str(v: &Value) -> RtResult<String>;  // output formatting (strings raw, etc.)
pub fn value_kind(v: &Value) -> String;             // "integer", "float", "string", "boolean", "char", "bigInteger",
                                                    // "complex", "bin64", "bin32", "bitset", "array", "hash",
                                                    // "struct:<TypeName>", "file", ...
pub fn matches_type(v: &Value, type_name: &str) -> bool; // for runtime overload dispatch; see below
```

Operator strings that codegen emits: binary `+ - * / div rem mdiv ceilDiv mod ** << >> & >< |
= <> < > <= >= and or xor in "not in" times mult find lpad rpad lpad0 sci exp radix RADIX
digits val <&`; unary `- + not ~ ! conj`. Implement all that are meaningful in the
language, with dynamic dispatch by Value kinds:

* arithmetic `+ - * /` on integer, bigInteger, rational, float, complex as defined in
  Seed7; mixed int/float etc. where Seed7 defines conversions. Follow Seed7 integer
  semantics: `div` truncates toward zero, `rem = a - (a div b)*b`, `mdiv` floor,
  `mod = a - (a mdiv b)*b` (divisor's sign), `ceilDiv`, `**` integer power,
  overflow -> `OVERFLOW_ERROR`, division by zero -> `NUMERIC_ERROR`.
* `<< >>` on integers and bin64/bin32; `~` bitwise not (bin64/bin32); `& | ><` on
  bin64/bin32 (bitwise and/or/xor), booleans (`and/or`), sets/bitsets (intersection/union/
  symmetric difference; `><` on bin64 is XOR), and strings/arrays for `&` (concat).
* comparisons return Bool; `=`/`<>` deep structural equality for arrays/structs/hashes/sets;
  strings/chars compare lexicographically/ordinal; floats with NaN semantics as Seed7.
* `in` / `not in`: membership in sets (`x in {1,3}` and range sets), bitsets (`i in bs`),
  hashes (key in hash), strings (substring? Seed7 `in` for string is in string.s7i? support
  char/substring if sensible), arrays (element in array).
* `times`: integer * integer numeric? In Seed7 `times` is array generation: `N times x`
  makes an array of N copies with start 1; `[a..b] times x` / `[a len n] times x` usually
  lowered via ArrayGen helpers; still support Range object if convenient. `N times x` on
  negative N raises RANGE_ERROR (or per manual). If both are numeric and not intended as
  generation codegen only uses `times` for generation.
* `&` on string+string concat, array+array concat; `<&` converts both operands via
  `to_str`/display formatting and concatenates to a string (`"x" <& 42`).
* `mult`, `find`, `lpad`, `rpad`, `lpad0`, `sci`, `exp`, `radix`, `RADIX`, `digits`, `val`
  as in Seed7 `string.s7i`/`float.s7i`/`integer.s7i`/`bigint.s7i`.
* `and`/`or` evaluate operands eagerly in codegen (`op_bin`), but codegen handles
  short-circuit itself where needed. `xor` boolean xor.
* Unary `!` factorial (integer/bigint), `conj` complex conjugate, `~` bitwise not.
* Set subset comparisons `<=`, `<`, `>=`, `>`.

Also for set literals:

```rust
pub fn make_set_empty() -> Value;
pub fn make_set(elems: Vec<Value>) -> RtResult<Value>;       // union of elements; Range/Set values expanded
pub fn make_set_range(start: Value, end: Value) -> RtResult<Value>; // inclusive int/char range set
```

## Container construction

```rust
pub fn make_array(start: Value, elems: Vec<Value>, elem_hint: &str) -> RtResult<Value>;
// start: Int or Char (for non-integer index arrays); elems deep-cloned; elem_hint can be ""
pub fn array_lit(elems: Vec<Value>, elem_hint: &str) -> RtResult<Value>;       // start 1
pub fn array_gen_range(start: Value, stop: Value, val: Value, elem_hint: &str) -> RtResult<Value>;
pub fn array_gen_len(start: Value, n: Value, val: Value, elem_hint: &str) -> RtResult<Value>;
pub fn make_hash(key_hint: &str, val_hint: &str) -> Value;
pub fn make_struct(name: &str, fields: Vec<(&str, Cell)>) -> Value;
pub fn default_value(type_name: &str) -> RtResult<Value>; // builtin types (integer, float, boolean, char, string, bigInteger, rational, bigRational, complex, bin64, bin32, bitset, set, array, hash, file, text, time, duration, color, point, ...)
```

`elem_hint` is used for overload dispatch (`matches_type`) and for array `@:=` splice
vs. element replacement; runtime stores it in `ArrayVal`. `make_array` deep-clones each
element (so `3 times arr` copies values). `make_hash` creates an empty hash.

`declare_default_struct` is NOT needed: codegen emits a Rust constructor function per
user struct type that evaluates field initializers and calls `make_struct`.

## Iteration helpers

```rust
pub fn iterate_values(v: &Value) -> RtResult<Vec<Value>>;   // values (array elems, string chars, hash values)
pub fn iterate_keys(v: &Value) -> RtResult<Vec<Value>>;     // keys/indices (array ints, string ints, hash keys)
pub fn iterate_pairs(v: &Value) -> RtResult<Vec<(Value, Value)>>; // (value, key) for `for x key k range v`
```

For arrays: keys are indices (`start..`), values elements. Strings: keys 1.., values
chars. Hashes: values and keys per manual 5.13 (insertion order acceptable).

## Builtins

```rust
pub enum Arg { Val(Value), Cell(Cell) }
impl Arg {
    pub fn read(&self) -> Value;   // shallow clone for Val / read(cell) for Cell
    pub fn is_cell(&self) -> bool;
}
pub fn call_builtin(vm: &mut Vm, name: &str, args: Vec<Arg>) -> RtResult<Value>;
pub fn const_value(name: &str) -> RtResult<Value>;   // TRUE/FALSE handled as literals by parser; constants like RANGE_ERROR, INFINITY, PI, EOF, STD_OUT, STD_ERR, PROGRAM, EMPTY_SET, NIL, integer.first, integer.last, float.first, ...
```

`call_builtin` receives `Arg::Cell` for every argument expression that is an lvalue
(variable/field/index), and `Arg::Val` for rvalues. Builtins with `inout` parameters
(`incr`, `decr`, `incl`, `excl`, `insert`, `remove`, `sort`? check libraries, `flip`,
`read`/`writeln` file args, etc.) mutate the cell. Pure builtins must deep-clone before
returning anything derived from a shared input. Missing/unknown builtin returns
`Signal::exn("UNKNOWN_BUILTIN:<name>")`; missing constant returns
`Signal::exn("UNKNOWN_CONSTANT:<name>")`.

`Vm`:

```rust
pub struct Vm { /* argv, rng state, stdio/files, ... */ }
impl Vm {
    pub fn new() -> Vm;
    pub fn set_args(&mut self, args: Vec<String>);   // command line arguments without program name
}
```

Generated `main` does `let mut vm = Vm::new(); vm.set_args(std::env::args().skip(1).collect());`

## Builtin catalogue (must be real, not stubs, for the algorithm corpus)

Implement dynamic dispatch for common names; consult `references/seed7/lib/*.s7i` and
`references/seed7/doc/manual.txt` for exact signatures/semantics. Frequency in the
algorithm corpus is in parentheses.

* Core/general: `length` (arrays, strings, hashes, sets/bitsets), `str`, `string`,
  `integer` (string->int, int conversions, float->int trunc, bigint, bin values),
  `float`/`flt`, `bigInteger`, `rational`, `bigRational`, `complex`, `char`, `chr`, `ord`,
  `succ`, `pred`, `abs`, `odd`, `min`, `max`, `compare`, `incr`, `decr`, `ignore`,
  `exit`, `argv`, `getenv`, `name`, `path`, `dir`, `file`, `sourceLine`, `literal`,
  `radix`, `RADIX`, `digits`, `val`, `bytes`, `intBytes`/`bytes` conversions as needed,
  `sizeof`? (unknown -> error).
* Arrays: `length`, `minIdx`, `maxIdx`, `low`, `high`, `rand(arr)`, `remove` (inout,
  2/3 args), `insert` (inout, 2/3 args), `sort` (returns sorted copy; optional REVERSE?),
  `reverse`, `head`, `tail`, `keys`, `values`, `flip`, `index`? (`index(arr, val)`),
  `contains`, `count`, `find`, `empty`, `times` handled as operator/ArrayGen.
* Strings/chars: `length`, `str`, `trim`, `ltrim`, `rtrim`, `replace` (2/3/4 arg),
  `startsWith`, `endsWith`, `pos` (2/3 args, char/string), `rpos` (2/3 args),
  `split` (separator char/string, optional?), `join` (array + separator), `lower`,
  `upper`, `reverse`, `substr` (if used), `head`, `tail`, `chPos`, `char`, `ord`,
  `succ`, `pred`, `isLetter`, `isDigit`, `isUpper`, `isLower`, `isWhiteSpace`/`isSpace`,
  `width`, `lpad`, `rpad`, `lpad0`, `mult`, `find`, `sci`, `exp`.
* Math/float: `abs`, `sqrt`, `sin`, `cos`, `tan`, `asin`, `acos`, `atan`, `atan2`,
  `sinh`, `cosh`, `tanh`, `exp`, `ln` and `log` (natural or base? check float.s7i/math.s7i;
  `log` in math.s7i is natural log; `log10`, `log2`, `pow`), `round`, `round10` (float.s7i),
  `trunc`, `floor`, `ceil`, `fract`, `isNaN`, `isInfinity`/`isFinite`, `INFINITY`, `NaN`,
  `PI`, `min`, `max`, `rand(low, high)` int/float.
* Big integer: conversions, `+ - *` etc. via operators, `div rem mdiv ceilDiv mod **`,
  `abs`, `sqrt`, `gcd`, `lcm`, `pow`/`**`, `radix`, `digits`, `bitLength`,
  `lowestSetBit`, `factorial` via `!`, comparisons. Big int literals come from parser as
  `v_bigint("...")`.
* Rational/bigRational: `rational(num, den)`/`rat`, arithmetic, `numerator`,
  `denominator`, conversions `float`, `str`, comparisons.
* Complex: `complex(re, im)`, `complex(re)`, `re`, `im` or `.re`/`.im` fields? check
  complex.s7i and corpus; `abs`, `conj`, `arg`, `sqrAbs`, arithmetic, comparisons,
  `str`.
* `bin64`/`bin32`: constructors `bin64(x)`/`bin32(x)` from integer, `integer(bin64)`,
  `bin64(integer)` sign/wrap semantics; bitwise `& | >< ~ << >>`; `bin64` literals via
  `const_value` if any; `lowestSetBit`? `bin64`/`bin32` fields (`.first`, `.last`?).
* bitset/set: `incl`/`excl` (inout bitset/set, int/char), `card`, `length` (set size),
  `min`, `max`, `rand`, `in`, `not in`, set ops `| & - ><`, subset comparisons `<= < >
  >=`, `for x range set`, `keys/values` on set.
* Hash: `length`, `incl(hash,key,val)`, `excl(hash,key)`, `keys(hash)`, `values(hash)`,
  `flip(hash)`, `in`, `for` via iteration helpers, default `HashType.value`.
* Structs: `Type.value` codegen default constructor; no builtins needed except fields.
* Crypto/msgdigest: `sha256(string)`, `sha1`, `sha512`?, `md5(string)` (lowercase hex or raw
  bytes? inspect `msgdigest.s7i`/uses in corpus: bloom_filter iterates `digest[index]` and
  does `ord(ch)` *256 — check whether builtin returns string of hex or raw bytes! Look at
  `msgdigest.s7i`: `sha256` likely returns 32 raw bytes as string; there may be
  `sha256Hex` user function. Verify and implement exactly), `crc32`? (user code), DES
  (`setDesKey`, `processDesBlock`, `reverseKeyScheduleOrder` from `des.s7i` — inspect
  corpus `ciphers/des_ecb.sd7` and `des.s7i`), `hex`? (user/builtin), `base64` maybe.
* Files/OS: `open`, `close`, `readln`, `read`, `write`, `writeln`, `getc`, `getln`, `gets`,
  `eof`, `hasNext`, `flush`, `seek`, `tell`, `removeFile`, `fileType`, `dir` (directory
  listing), `getf`, `putf`, `getHttp`, `getHttps`, `openInetSocket`,
  `openInetListener`, `listen`, `accept`, `send`/`recv`? (inspect network ciphers and
  `socket.s7i`, `gethttp.s7i`; `web_programming` corpus likely mocks? read those files).
  Also `time`, `now`, `toUTC`, `year`, `month`, `day`, `hour`, `minute`, `second`,
  duration ops, `color` operations if needed.
* `writeln`/`write`: optional leading `file` argument (STD_OUT/STD_ERR/text), value
  formatting; `writeln()` newline; `writeln(a, b)`? support variadic concatenation if used.

Unknown builtin names should be tracked by the compiler/test harness; do not silently
return Void.

## Tests and quality

* `cargo test` must cover: cell/deep-clone semantics, array indexing/slicing/custom start,
  `@:=` on array/hash/string, integer `div/rem/mdiv/mod/ceilDiv`, `**`, bit ops, floats,
  big ints, rationals, complex, set/bitset, string functions, hash functions, crypto
  digests, and a few I/O buffering cases.
* Keep public functions panic-free: user-visible errors are `Signal::Exn`. RefCell borrow
  conflicts should be avoided by not holding borrows across calls.
* Performance matters modestly: corpus programs include loops up to ~1e6 and arrays ~1e4;
  avoid needless deep clones in read-only paths; `length`/index builtins should work on
  shared snapshots.

Work only inside `runtime/` while the agents run; report interface gaps to the main agent.
