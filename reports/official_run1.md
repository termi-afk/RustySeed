# rs7c corpus report: official

Generated: 2026-12-24T00:23:28+00:00  
Command: `run_corpus.py --corpus official --rs7c /work/rs7c -j 12 --timeout 10 --workdir /work/.rs7cache-official --report-json reports/official_run1.json --report-md reports/official_run1.md`

- Selected: **129**, passed: **19** (14.73% of attempted), failed: **110**, skipped: **0**, from cache: 0
- Time: compile 152.36s, run 43.61s (summed over workers)

## Status counts

| status | count |
|---|---:|
| pass | 19 |
| compile_error | 76 |
| runtime_error | 30 |
| timeout | 4 |

## By category

| category | total | pass | fail | skipped | pass % |
|---|---:|---:|---:|---:|---:|
| prg | 129 | 19 | 110 | 0 | 14.7 |

## Failures

### compile_error (76)

| program | exit | message |
|---|---:|---|
| addup.sd7 | 1 | rs7c exit 1: /work/references/seed7/prg/addup.sd7:132:5: error: assignment target is not an lvalue: Name |
| bas7.sd7 | 1 | rs7c exit 1: /work/references/seed7/prg/bas7.sd7:141:1: error: expected declaration ('const', 'var', 'include', ...) (found 'enable_output') |
| bifurk.sd7 | 1 | rs7c exit 1: /work/references/seed7/prg/bifurk.sd7:68:5: error: assignment target is not an lvalue: Name |
| bigfiles.sd7 | 1 | rs7c exit 1: /work/references/seed7/prg/bigfiles.sd7:100:5: error: assignment target is not an lvalue: Name |
| brainf7.sd7 | 1 | rs7c exit 1: /work/references/seed7/prg/brainf7.sd7:82:30: error: argument 2 of 'brainF' must be an lvalue for 'inout' parameter |
| calc7.sd7 | 1 | rs7c exit 1: /work/references/seed7/prg/calc7.sd7:43:5: error: assignment target is not an lvalue: Name |
| carddemo.sd7 | 1 | rs7c exit 1: /work/references/seed7/prg/carddemo.sd7:120:5: error: assignment target is not an lvalue: Name |
| castle.sd7 | 1 | rs7c exit 1: /work/references/seed7/prg/castle.sd7:73:1: error: expected declaration ('const', 'var', 'include', ...) (found 'enable_io') |
| cellauto.sd7 | 1 | rs7c exit 1: /work/references/seed7/prg/cellauto.sd7:74:5: error: assignment target is not an lvalue: Name |
| chk_all.sd7 | 1 | rs7c exit 1: /work/references/seed7/prg/chk_all.sd7:594:26: error: expected ')' (found ':=') |
| chkarr.sd7 | 1 | rs7c exit 1: /work/references/seed7/prg/chkarr.sd7:92:5: error: unexpected keyword in statement (found 'const') |
| chkbig.sd7 | 1 | rs7c exit 1: /work/references/seed7/prg/chkbig.sd7:59:5: error: unexpected keyword in statement (found 'const') |
| chkbin.sd7 | 1 | rs7c exit 1: /work/references/seed7/prg/chkbin.sd7:68:5: error: unexpected keyword in statement (found 'const') |
| chkbool.sd7 | 1 | rs7c exit 1: /work/references/seed7/prg/chkbool.sd7:841:24: error: argument 1 of 'check_eq_ref_param' must be an lvalue for 'ref' parameter |
| chkbst.sd7 | 1 | rs7c exit 1: /work/references/seed7/prg/chkbst.sd7:29:84: error: expected ';' (found str literal '"BST_APPEND"') |
| chkchr.sd7 | 1 | rs7c exit 1: /work/references/seed7/prg/chkchr.sd7:157:10: error: numeric escape out of range |
| chkdb.sd7 | 1 | rs7c exit 1: /work/references/seed7/prg/chkdb.sd7:109:5: error: unexpected keyword in statement (found 'const') |
| chkdecl.sd7 | 1 | rs7c exit 1: /work/references/seed7/prg/chkdecl.sd7:74:23: error: expected expression (found 'func') |
| chkenum.sd7 | 1 | rs7c exit 1: /work/references/seed7/prg/chkenum.sd7:48:5: error: unexpected keyword in statement (found 'const') |
| chkerr.sd7 | 1 | rs7c exit 1: /work/references/seed7/prg/chkerr.sd7:4020:22: error: numeric escape out of range |
| chkexc.sd7 | 1 | rs7c exit 1: error[E0618]: expected function, found `Rc<RefCell<rs7_runtime::Value>>` |
| chkfil.sd7 | 1 | rs7c exit 1: /work/references/seed7/prg/chkfil.sd7:354:43: error: numeric escape out of range |
| chkflt.sd7 | 1 | rs7c exit 1: /work/references/seed7/prg/chkflt.sd7:55:5: error: unexpected keyword in statement (found 'const') |
| chkhsh.sd7 | 1 | rs7c exit 1: /work/references/seed7/prg/chkhsh.sd7:252:5: error: unexpected keyword in statement (found 'const') |
| chkidx.sd7 | 1 | rs7c exit 1: /work/references/seed7/prg/chkidx.sd7:45:5: error: unexpected keyword in statement (found 'const') |
| chkint.sd7 | 1 | rs7c exit 1: /work/references/seed7/prg/chkint.sd7:9881:28: error: numeric escape out of range |
| chkjson.sd7 | 1 | rs7c exit 1: /work/references/seed7/prg/chkjson.sd7:39:1: error: expected declaration ('const', 'var', 'include', ...) (found 'declare_json_serde') |
| chkovf.sd7 | 1 | rs7c exit 1: /work/references/seed7/prg/chkovf.sd7:465:52: error: numeric escape out of range |
| chkprc.sd7 | 1 | rs7c exit 1: /work/references/seed7/prg/chkprc.sd7:34:1: error: expected declaration ('const', 'var', 'include', ...) (found 'CASE_DECLS') |
| chkset.sd7 | 1 | rs7c exit 1: /work/references/seed7/prg/chkset.sd7:91:5: error: unexpected keyword in statement (found 'const') |
| chkstr.sd7 | 1 | rs7c exit 1: /work/references/seed7/prg/chkstr.sd7:200:14: error: numeric escape out of range |
| chktime.sd7 | 1 | rs7c exit 1: /work/references/seed7/prg/chktime.sd7:32:5: error: unexpected keyword in statement (found 'const') |
| chktoml.sd7 | 1 | rs7c exit 1: /work/references/seed7/prg/chktoml.sd7:33:5: error: unexpected keyword in statement (found 'const') |
| clock3.sd7 | 1 | rs7c exit 1: /work/references/seed7/prg/clock3.sd7:47:5: error: assignment target is not an lvalue: Name |
| confval.sd7 | 1 | rs7c exit 1: /work/references/seed7/prg/confval.sd7:43:5: error: assignment target is not an lvalue: Name |
| db7.sd7 | 1 | rs7c exit 1: /work/references/seed7/prg/db7.sd7:77:31: error: expected ')' (found ':=') |
| dirx.sd7 | 1 | rs7c exit 1: /work/references/seed7/prg/dirx.sd7:87:5: error: assignment target is not an lvalue: Name |
| dnafight.sd7 | 1 | rs7c exit 1: /work/references/seed7/prg/dna_base.s7i:40:1: error: expected declaration ('const', 'var', 'include', ...) (found 'enable_output') |
| dragon.sd7 | 1 | rs7c exit 1: /work/references/seed7/prg/dragon.sd7:69:5: error: assignment target is not an lvalue: Name |
| echo.sd7 | 1 | rs7c exit 1: /work/references/seed7/prg/echo.sd7:33:5: error: assignment target is not an lvalue: Name |
| err.sd7 | 1 | rs7c exit 1: error: 'utf-8' codec can't decode byte 0xc0 in position 5672: invalid start byte |
| find7.sd7 | 1 | rs7c exit 1: /work/references/seed7/prg/find7.sd7:103:5: error: assignment target is not an lvalue: Name |
| findchar.sd7 | 1 | rs7c exit 1: /work/references/seed7/prg/findchar.sd7:100:5: error: assignment target is not an lvalue: Name |
| fractree.sd7 | 1 | rs7c exit 1: /work/references/seed7/prg/fractree.sd7:51:5: error: assignment target is not an lvalue: Name |
| ftp7.sd7 | 1 | rs7c exit 1: /work/references/seed7/prg/ftp7.sd7:218:45: error: argument 3 of 'copyFtpFile' must be an lvalue for 'inout' parameter |
| gkbd.sd7 | 1 | rs7c exit 1: /work/references/seed7/prg/gkbd.sd7:206:5: error: assignment target is not an lvalue: Name |
| hilbert.sd7 | 1 | rs7c exit 1: /work/references/seed7/prg/hilbert.sd7:104:5: error: assignment target is not an lvalue: Name |
| kbd.sd7 | 1 | rs7c exit 1: /work/references/seed7/prg/kbd.sd7:35:5: error: assignment target is not an lvalue: Name |
| klondike.sd7 | 1 | rs7c exit 1: /work/references/seed7/prg/klondike.sd7:68:1: error: expected declaration ('const', 'var', 'include', ...) (found 'type_implements_interface') |
| lander.sd7 | 1 | rs7c exit 1: /work/references/seed7/prg/lander.sd7:1526:5: error: assignment target is not an lvalue: Name |
| mahjong.sd7 | 1 | rs7c exit 1: /work/references/seed7/prg/mahjong.sd7:927:12: error: expected 'range' (found '.') |
| mandelbr.sd7 | 1 | rs7c exit 1: /work/references/seed7/prg/mandelbr.sd7:181:5: error: assignment target is not an lvalue: Name |
| mirror.sd7 | 1 | rs7c exit 1: /work/references/seed7/prg/mirror.sd7:104:5: error: assignment target is not an lvalue: Name |
| ms.sd7 | 1 | rs7c exit 1: /work/references/seed7/prg/ms.sd7:628:5: error: assignment target is not an lvalue: Name |
| pac.sd7 | 1 | rs7c exit 1: /work/references/seed7/prg/pac.sd7:45:1: error: expected declaration ('const', 'var', 'include', ...) (found 'enable_output') |
| pairs.sd7 | 1 | rs7c exit 1: /work/references/seed7/prg/pairs.sd7:1963:5: error: assignment target is not an lvalue: Name |
| panic.sd7 | 1 | rs7c exit 1: /work/references/seed7/prg/panic.sd7:67:1: error: expected declaration ('const', 'var', 'include', ...) (found 'enable_output') |
| percolation.sd7 | 1 | rs7c exit 1: /work/references/seed7/prg/percolation.sd7:67:1: error: expected declaration ('const', 'var', 'include', ...) (found 'type_implements_interface') |
| planets.sd7 | 1 | rs7c exit 1: /work/references/seed7/prg/planets.sd7:454:43: error: expected ';' (found '(') |
| pv7.sd7 | 1 | rs7c exit 1: /work/references/seed7/prg/pv7.sd7:248:5: error: assignment target is not an lvalue: Name |
| raytrace.sd7 | 1 | rs7c exit 1: /work/references/seed7/prg/raytrace.sd7:41:1: error: expected declaration ('const', 'var', 'include', ...) (found 'enable_output') |
| rever.sd7 | 1 | rs7c exit 1: /work/references/seed7/prg/rever.sd7:39:19: error: expected variable name (found '(') |
| s7c.sd7 | 1 | rs7c exit 1: /work/references/seed7/prg/s7c.sd7:42:11: error: cannot find include file 'comp/config.s7i' (searched: /work/references/seed7/prg, /work/references/seed7/prg) |
| savehd7.sd7 | 1 | rs7c exit 1: /work/references/seed7/prg/savehd7.sd7:56:1: error: expected declaration ('const', 'var', 'include', ...) (found 'enable_io') |
| shisen.sd7 | 1 | rs7c exit 1: /work/references/seed7/prg/shisen.sd7:1379:5: error: assignment target is not an lvalue: Name |
| snake.sd7 | 1 | rs7c exit 1: /work/references/seed7/prg/snake.sd7:58:1: error: expected declaration ('const', 'var', 'include', ...) (found 'APPLE') |
| sokoban.sd7 | 1 | rs7c exit 1: /work/references/seed7/prg/sokoban.sd7:879:5: error: assignment target is not an lvalue: Name |
| sql7.sd7 | 1 | rs7c exit 1: /work/references/seed7/prg/sql7.sd7:206:5: error: assignment target is not an lvalue: Name |
| sudoku7.sd7 | 1 | rs7c exit 1: /work/references/seed7/prg/sudoku7.sd7:2607:5: error: assignment target is not an lvalue: Name |
| syntaxhl.sd7 | 1 | rs7c exit 1: /work/references/seed7/prg/syntaxhl.sd7:80:41: error: malformed numeric escape (expected \<digits>;) |
| tar7.sd7 | 1 | rs7c exit 1: /work/references/seed7/prg/tar7.sd7:44:5: error: assignment target is not an lvalue: Name |
| testfont.sd7 | 1 | rs7c exit 1: /work/references/seed7/prg/testfont.sd7:57:5: error: assignment target is not an lvalue: Name |
| tet.sd7 | 1 | rs7c exit 1: /work/references/seed7/prg/tet.sd7:59:22: error: expected ';' (found '(') |
| tetg.sd7 | 1 | rs7c exit 1: /work/references/seed7/prg/tetg.sd7:65:22: error: expected ';' (found '(') |
| wator.sd7 | 1 | rs7c exit 1: /work/references/seed7/prg/wator.sd7:232:26: error: expected ')' (found ':=') |
| wiz.sd7 | 1 | rs7c exit 1: /work/references/seed7/prg/wiz.sd7:50:1: error: expected declaration ('const', 'var', 'include', ...) (found 'enable_output') |

### runtime_error (30)

| program | exit | message |
|---|---:|---|
| cat.sd7 | 1 | exit code 1: *** Uncaught exception UNKNOWN_CONSTANT:IN |
| chkbitdata.sd7 | 1 | exit code 1: *** Uncaught exception UNKNOWN_CONSTANT:lsbInBitStream |
| chkcmd.sd7 | 1 | exit code 1: *** Uncaught exception UNKNOWN_BUILTIN:makeDir |
| chkhent.sd7 | 1 | exit code 1: *** Uncaught exception UNKNOWN_BUILTIN:encodeHtmlEntities |
| chkscan.sd7 | 1 | exit code 1: *** Uncaught exception UNKNOWN_BUILTIN:getDigits |
| clock.sd7 | 1 | exit code 1: *** Uncaught exception UNKNOWN_BUILTIN:truncToSecond |
| clock2.sd7 | 1 | exit code 1: *** Uncaught exception UNKNOWN_CONSTANT:KEYBOARD |
| cmpfil.sd7 | 1 | exit code 1: *** Uncaught exception UNKNOWN_CONSTANT:IN |
| comanche.sd7 | 1 | exit code 1: *** Uncaught exception UNKNOWN_CONSTANT:propertyDataType |
| dirtst.sd7 | 1 | exit code 1: *** Uncaught exception UNKNOWN_CONSTANT:IN |
| eliza.sd7 | 1 | exit code 1: *** Uncaught exception UNKNOWN_CONSTANT:IN |
| ftpserv.sd7 | 1 | exit code 1: *** Uncaught exception UNKNOWN_CONSTANT:ftpServer |
| gtksvtst.sd7 | 1 | exit code 1: *** Uncaught exception UNKNOWN_BUILTIN:set_gtk_logging |
| hal.sd7 | 1 | exit code 1: *** Uncaught exception UNKNOWN_CONSTANT:CONSOLE |
| hamu.sd7 | 1 | exit code 1: *** Uncaught exception UNKNOWN_CONSTANT:IN |
| ide7.sd7 | 1 | exit code 1: *** Uncaught exception UNKNOWN_BUILTIN:label |
| make7.sd7 | 1 | exit code 1: *** Uncaught exception UNKNOWN_CONSTANT:stringHash |
| nicoma.sd7 | 1 | exit code 1: *** Uncaught exception UNKNOWN_BUILTIN:succeeds |
| prime.sd7 | 1 | exit code 1: *** Uncaught exception UNKNOWN_CONSTANT:KEYBOARD |
| rand.sd7 | 1 | exit code 1: *** Uncaught exception UNKNOWN_CONSTANT:KEYBOARD |
| roman.sd7 | 1 | exit code 1: *** Uncaught exception UNKNOWN_CONSTANT:ROMAN |
| s7check.sd7 | 1 | exit code 1: *** Uncaught exception UNKNOWN_CONSTANT:program |
| sl.sd7 | 1 | exit code 1: *** Uncaught exception UNKNOWN_CONSTANT:CONSOLE |
| spigotpi.sd7 | 1 | exit code 1: *** Uncaught exception UNKNOWN_CONSTANT:OUT |
| startrek.sd7 | 1 | exit code 1: *** Uncaught exception UNKNOWN_CONSTANT:IN |
| tak.sd7 | 1 | exit code 1: *** Uncaught exception TYPE_ERROR |
| tst_cli.sd7 | 1 | exit code 1: *** Uncaught exception WRONG_ARGUMENTS:openInetSocket |
| tst_srv.sd7 | 1 | exit code 1: *** Uncaught exception UNKNOWN_CONSTANT:listener |
| wordcnt.sd7 | 1 | exit code 1: *** Uncaught exception UNKNOWN_CONSTANT:IN |
| wrinum.sd7 | 1 | exit code 1: *** Uncaught exception UNKNOWN_CONSTANT:ENGLISH |

### timeout (4)

| program | exit | message |
|---|---:|---|
| fannkuch.sd7 |  | exceeded 10s |
| mind.sd7 |  | exceeded 10s |
| queen.sd7 |  | exceeded 10s |
| wumpus.sd7 |  | exceeded 10s |

