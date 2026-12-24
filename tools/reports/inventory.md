# rustySeed corpus inventory

Generated: 2026-12-23T23:31:14+00:00  
Library names known (from lib/*.s7i): 2856

## Totals

| corpus | files | lines | code lines | median lines | max lines |
|---|---:|---:|---:|---:|---:|
| algorithms | 1298 | 137629 | 115432 | 83.0 | 1124 |
| official | 129 | 316831 | 295045 | 295 | 41933 |

## Files and lines per category

| corpus | category | files | lines | code lines |
|---|---|---:|---:|---:|
| algorithms | maths | 216 | 16097 | 13199 |
| algorithms | data_structures | 130 | 17859 | 15025 |
| algorithms | project_euler | 100 | 9577 | 8871 |
| algorithms | strings | 72 | 5895 | 4995 |
| algorithms | graphs | 71 | 10309 | 8815 |
| algorithms | sorts | 58 | 5735 | 4586 |
| algorithms | ciphers | 54 | 6856 | 5660 |
| algorithms | dynamic_programming | 54 | 4043 | 3261 |
| algorithms | physics | 50 | 3672 | 2834 |
| algorithms | machine_learning | 45 | 8761 | 7763 |
| algorithms | conversions | 42 | 3031 | 2380 |
| algorithms | bit_manipulation | 36 | 2065 | 1557 |
| algorithms | web_programming | 35 | 4576 | 3613 |
| algorithms | other | 31 | 3272 | 2696 |
| algorithms | backtracking | 24 | 2524 | 2004 |
| algorithms | matrix | 24 | 2873 | 2501 |
| algorithms | neural_network | 24 | 1986 | 1677 |
| algorithms | electronics | 23 | 1817 | 1456 |
| algorithms | digital_image_processing | 20 | 2419 | 2005 |
| algorithms | financial | 17 | 1202 | 960 |
| algorithms | searches | 17 | 2167 | 1781 |
| algorithms | hashes | 14 | 1399 | 1162 |
| algorithms | linear_algebra | 14 | 2336 | 2038 |
| algorithms | divide_and_conquer | 13 | 1573 | 1393 |
| algorithms | boolean_algebra | 12 | 729 | 559 |
| algorithms | greedy_methods | 12 | 941 | 756 |
| algorithms | computer_vision | 11 | 1894 | 1622 |
| algorithms | geometry | 10 | 1450 | 1235 |
| algorithms | scheduling | 10 | 1423 | 1291 |
| algorithms | data_compression | 9 | 1124 | 918 |
| algorithms | fractals | 8 | 898 | 720 |
| algorithms | cellular_automata | 7 | 1240 | 1054 |
| algorithms | blockchain | 6 | 671 | 551 |
| algorithms | graphics | 6 | 507 | 417 |
| algorithms | audio_filters | 4 | 1505 | 1299 |
| algorithms | networking_flow | 4 | 657 | 599 |
| algorithms | geodesy | 3 | 349 | 295 |
| algorithms | knapsack | 3 | 243 | 208 |
| algorithms | file_transfer | 2 | 154 | 126 |
| algorithms | fuzzy_logic | 2 | 346 | 300 |
| algorithms | genetic_algorithm | 2 | 700 | 611 |
| algorithms | interpreters | 1 | 328 | 256 |
| algorithms | linear_programming | 1 | 305 | 285 |
| algorithms | quantum | 1 | 121 | 98 |
| official | prg | 129 | 316831 | 295045 |

## Feature presence (files that use it)

| feature | files | occurrences | rare (<=3 files) |
|---|---:|---:|:---:|
| new struct | 211 | 283 |  |
| new enum | 19 | 35 |  |
| hash literal/type | 55 | 315 |  |
| array type/literal | 1002 | 6454 |  |
| set of | 10 | 176 |  |
| case statement | 66 | 1670 |  |
| block/exception | 78 | 948 |  |
| catch | 78 | 593 |  |
| raise | 178 | 376 |  |
| assert | 1 | 12 | yes |
| bin64 | 39 | 7414 |  |
| bin32 | 8 | 1051 |  |
| bigInteger | 46 | 3132 |  |
| bigRational | 10 | 81 |  |
| rational | 5 | 270 |  |
| float | 425 | 7695 |  |
| complex | 15 | 3256 |  |
| bitset | 12 | 520 |  |
| socket | 6 | 6 |  |
| http | 2 | 2 | yes |
| time/duration | 33 | 2409 |  |
| hash functions (sha/md5/des/aes) | 6 | 11 |  |
| file open | 32 | 116 |  |
| file/keyboard input | 74 | 671 |  |
| ref param | 16 | 54 |  |
| inout param | 370 | 1849 |  |
| out param | 0 | 0 |  |
| in var param | 24 | 73 |  |
| val param | 2 | 5 | yes |
| forward declaration | 17 | 28 |  |
| repeat/until | 58 | 309 |  |
| downto | 104 | 212 |  |
| for key | 12 | 39 |  |
| for ... range | 1052 | 4884 |  |
| for each (in) | 0 | 0 |  |
| slice a..b | 249 | 6940 |  |
| times | 907 | 7385 |  |
| len | 10 | 9542 |  |
| lpad/rpad | 32 | 1334 |  |
| sci | 8 | 1332 |  |
| concat-assign &:= | 633 | 23349 |  |
| append-assign @:= | 62 | 5470 |  |
| concat <& | 78 | 4642 |  |
| ternary ?: | 13 | 361 |  |
| user operator decl | 3 | 7 | yes |
| enum literal/type | 19 | 70 |  |
| local block | 1349 | 5400 |  |
| is func (inline body) | 1426 | 8003 |  |
| random | 55 | 1724 |  |
| os/system/env | 35 | 553 |  |
| sleep/timing | 1 | 2 | yes |
| integer overflow ops | 15 | 1325 |  |
| pragma $ (non-include) | 2 | 29 | yes |

## Includes

| include | files | occurrences |
|---|---:|---:|
| `seed7_05.s7i` | 1427 | 1427 |
| `test.s7i` | 1293 | 1293 |
| `array.s7i` | 540 | 540 |
| `float.s7i` | 401 | 401 |
| `math.s7i` | 220 | 220 |
| `stdio.s7i` | 55 | 55 |
| `keybd.s7i` | 47 | 47 |
| `bin64.s7i` | 39 | 39 |
| `bigint.s7i` | 39 | 39 |
| `time.s7i` | 31 | 31 |
| `draw.s7i` | 30 | 30 |
| `osfiles.s7i` | 29 | 29 |
| `duration.s7i` | 27 | 27 |
| `console.s7i` | 24 | 24 |
| `complex.s7i` | 14 | 14 |
| `window.s7i` | 13 | 13 |
| `pixmap_file.s7i` | 12 | 12 |
| `dialog.s7i` | 11 | 11 |
| `getf.s7i` | 10 | 10 |
| `editline.s7i` | 9 | 9 |
| `bin32.s7i` | 8 | 8 |
| `bytedata.s7i` | 8 | 8 |
| `bigrat.s7i` | 7 | 7 |
| `strifile.s7i` | 7 | 7 |
| `pic32.s7i` | 7 | 7 |
| `bstring.s7i` | 7 | 7 |
| `stdfont9.s7i` | 7 | 7 |
| `msgdigest.s7i` | 6 | 6 |
| `socket.s7i` | 6 | 6 |
| `utf8.s7i` | 6 | 6 |
| `progs.s7i` | 5 | 5 |
| `rational.s7i` | 5 | 5 |
| `line.s7i` | 5 | 5 |
| `chartype.s7i` | 5 | 5 |
| `text.s7i` | 5 | 5 |
| `listener.s7i` | 4 | 4 |
| `hash.s7i` | 4 | 4 |
| `echo.s7i` | 4 | 4 |
| `scanstri.s7i` | 4 | 4 |
| `unicode.s7i` | 4 | 4 |

## Keywords (token counts, comments and strings excluded)

| keyword | count |
|---|---:|
| or | 135790 |
| not | 51964 |
| if | 42927 |
| end | 36992 |
| is | 34877 |
| var | 23541 |
| then | 22601 |
| func | 21237 |
| in | 12839 |
| const | 11387 |
| for | 9929 |
| and | 9036 |
| mod | 8902 |
| begin | 8003 |
| times | 7385 |
| array | 7167 |
| do | 6461 |
| local | 5400 |
| result | 5078 |
| include | 4529 |
| to | 4404 |
| div | 4031 |
| else | 3764 |
| proc | 3670 |
| mdiv | 3518 |
| when | 3220 |
| rem | 3094 |
| while | 2994 |
| mult | 2395 |
| inout | 1849 |
| elsif | 1784 |
| case | 1670 |
| sci | 1332 |
| type | 1120 |
| of | 1011 |
| block | 948 |
| return | 776 |
| struct | 600 |
| catch | 593 |
| exception | 474 |
| until | 412 |
| otherwise | 410 |
| raise | 376 |
| new | 322 |
| hash | 315 |

## Operators (punctuation runs)

| operator | count |
|---|---:|
| `-` | 122308 |
| `<>` | 91657 |
| `.` | 85127 |
| `:=` | 64855 |
| `:` | 52163 |
| `=` | 28053 |
| `&:=` | 23349 |
| `*` | 13995 |
| `+` | 12641 |
| `**` | 12127 |
| `..` | 9793 |
| `&` | 9482 |
| `@:=` | 5470 |
| `<&` | 4642 |
| `<` | 4187 |
| `>` | 3693 |
| `<<` | 3411 |
| `<=` | 3230 |
| `+:=` | 3059 |
| `>=` | 3005 |
| `*:=` | 2956 |
| `-:=` | 2753 |
| `!` | 2426 |
| `\` | 2328 |
| `/` | 2215 |
| `>>` | 1610 |
| `?` | 1118 |
| `|` | 875 |
| `|:=` | 857 |
| `><` | 831 |

## Declarations

| item | count |
|---|---:|
| const func decls | 5197 |
| const proc decls | 3651 |
| const type decls | 933 |
| forward decls | 28 |
| operator decls | 7 |
| var decls (var keyword) | 23541 |
| local blocks | 5400 |

## Type declaration kinds (`const type: X is ...`)

| kind | count |
|---|---:|
| array | 303 |
| new struct | 283 |
| hash | 273 |
| new enum | 35 |
| alias | 26 |
| set | 9 |
| new object | 2 |
| new interface | 2 |

## Library calls (names declared in lib/*.s7i)

644 distinct library names are called.

| name | call sites | files |
|---|---:|---:|
| `writeln` | 15923 | 108 |
| `abs` | 10051 | 361 |
| `check` | 9400 | 1293 |
| `length` | 8472 | 1011 |
| `bin64` | 7387 | 39 |
| `bytes` | 5846 | 8 |
| `succ` | 4413 | 51 |
| `str` | 4106 | 263 |
| `pos` | 3304 | 94 |
| `bstring` | 3281 | 8 |
| `bytes2Int` | 3187 | 5 |
| `pred` | 3100 | 69 |
| `complex` | 3006 | 13 |
| `isNaN` | 2558 | 9 |
| `incr` | 2369 | 359 |
| `rpos` | 1921 | 7 |
| `time` | 1871 | 26 |
| `compare` | 1793 | 9 |
| `rand` | 1528 | 54 |
| `float` | 1518 | 93 |
| `ord` | 1495 | 154 |
| `isPositiveZero` | 1408 | 1 |
| `finishTests` | 1293 | 1293 |
| `write` | 1261 | 75 |
| `bigInteger` | 1203 | 30 |
| `bin32` | 1036 | 8 |
| `log2` | 1035 | 7 |
| `isNegativeZero` | 1030 | 2 |
| `literal` | 901 | 28 |
| `bitLength` | 886 | 10 |
| `integer` | 839 | 82 |
| `bytes2BigInt` | 808 | 1 |
| `width` | 712 | 19 |
| `round` | 647 | 38 |
| `split` | 601 | 26 |
| `date` | 594 | 1 |
| `sqrt` | 562 | 104 |
| `isLetter` | 521 | 2 |
| `setLocalTZ` | 444 | 2 |
| `keys` | 438 | 12 |
| `lowestSetBit` | 430 | 7 |
| `setPos` | 405 | 20 |
| `c_literal` | 394 | 3 |
| `card` | 373 | 5 |
| `quotRem` | 372 | 1 |
| `values` | 369 | 2 |
| `decr` | 353 | 147 |
| `flt` | 352 | 106 |
| `log10` | 310 | 11 |
| `replace` | 274 | 16 |
| `join` | 274 | 8 |
| `duration` | 274 | 2 |
| `upper` | 265 | 46 |
| `trunc` | 261 | 43 |
| `trim` | 255 | 32 |
| `char` | 248 | 19 |
| `prepare` | 237 | 3 |
| `rational` | 235 | 2 |
| `bitset` | 232 | 4 |
| `rect` | 231 | 16 |

## Calls to names not declared in the file or library (called but undeclared)

Expected to be helpers from other include files, local declarations the regex cannot see, or library functions missing from lib/. Review these first.

| name | call sites | files | example |
|---|---:|---:|---|
| `conv` | 166 | 8 | castle.sd7 |
| `ceilDiv` | 114 | 1 | chkint.sd7 |
| `parse` | 38 | 5 | castle.sd7 |
| `range` | 12 | 9 | bit_manipulation/binary_and_operator.sd7 |
| `dna` | 8 | 1 | dnafight.sd7 |
| `cowWithoutComments` | 1 | 1 | interpreters/cow/cow.sd7 |
| `cowTokens` | 1 | 1 | interpreters/cow/cow.sd7 |
| `cowIsBlank` | 1 | 1 | interpreters/cow/cow.sd7 |

## Per-corpus top keywords

Keyword/operator/include counts split by corpus (comments and strings excluded).

### algorithms

- Top keywords: is=22738, var=16092, end=15436, func=14151, if=10218, in=7898, for=7540, const=6651, times=6258, array=6063, then=5817, begin=5123
- Top includes: seed7_05.s7i (1298), test.s7i (1293), array.s7i (540), float.s7i (364), math.s7i (209), bin64.s7i (32), bigint.s7i (25), complex.s7i (9)

### official

- Top keywords: or=135072, not=50769, if=32709, end=21556, then=16784, is=12139, mod=8121, var=7449, func=7086, and=6464, in=4941, const=4736
- Top includes: seed7_05.s7i (129), stdio.s7i (55), keybd.s7i (47), float.s7i (37), draw.s7i (30), time.s7i (30), duration.s7i (27), console.s7i (24)

## Largest files

| file | corpus | lines |
|---|---|---:|
| chkint.sd7 | official | 41933 |
| chkarr.sd7 | official | 33147 |
| chkbig.sd7 | official | 29025 |
| chkstr.sd7 | official | 26999 |
| chkflt.sd7 | official | 20619 |
| chkidx.sd7 | official | 19566 |
| chkset.sd7 | official | 12977 |
| bas7.sd7 | official | 11458 |
| chkprc.sd7 | official | 10179 |
| s7c.sd7 | official | 9162 |
| chkovf.sd7 | official | 8262 |
| chkdb.sd7 | official | 7454 |
| chkbitdata.sd7 | official | 6623 |
| chkbin.sd7 | official | 6468 |
| chkerr.sd7 | official | 4719 |
