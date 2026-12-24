# rs7c corpus report: official

Generated: 2026-12-24T00:31:37+00:00  
Command: `run_corpus.py --corpus official --rs7c /work/rs7c -j 12 --timeout 10 --workdir /work/.rs7cache-official --rerun-failed --report-json reports/official_run2.json --report-md reports/official_run2.md`

- Selected: **129**, passed: **31** (24.03% of attempted), failed: **98**, skipped: **0**, from cache: 19
- Time: compile 220.03s, run 84.65s (summed over workers)

## Status counts

| status | count |
|---|---:|
| pass | 31 |
| compile_error | 42 |
| runtime_error | 48 |
| timeout | 8 |

## By category

| category | total | pass | fail | skipped | pass % |
|---|---:|---:|---:|---:|---:|
| prg | 129 | 31 | 98 | 0 | 24.0 |

## Failures

### compile_error (42)

| program | exit | message |
|---|---:|---|
| bas7.sd7 | 1 | rs7c exit 1: /work/references/seed7/prg/bas7.sd7:7501:9: error: expected loop variable (found int literal '2') |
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
| chkjson.sd7 | 1 | rs7c exit 1: /work/references/seed7/prg/chkjson.sd7:41:26: error: expected ')' (found 'string') |
| chkovf.sd7 | 1 | rs7c exit 1: /work/references/seed7/prg/chkovf.sd7:465:52: error: numeric escape out of range |
| chkset.sd7 | 1 | rs7c exit 1: /work/references/seed7/prg/chkset.sd7:91:5: error: unexpected keyword in statement (found 'const') |
| chkstr.sd7 | 1 | rs7c exit 1: /work/references/seed7/prg/chkstr.sd7:200:14: error: numeric escape out of range |
| chktime.sd7 | 1 | rs7c exit 1: /work/references/seed7/prg/chktime.sd7:32:5: error: unexpected keyword in statement (found 'const') |
| chktoml.sd7 | 1 | rs7c exit 1: /work/references/seed7/prg/chktoml.sd7:33:5: error: unexpected keyword in statement (found 'const') |
| db7.sd7 | 1 | rs7c exit 1: /work/references/seed7/prg/db7.sd7:77:31: error: expected ')' (found ':=') |
| dnafight.sd7 | 1 | rs7c exit 1: /work/references/seed7/prg/white.dna:28:23: error: expected ':' and parameter name (found ')') |
| err.sd7 | 1 | rs7c exit 1: error: 'utf-8' codec can't decode byte 0xc0 in position 5672: invalid start byte |
| ftp7.sd7 | 1 | rs7c exit 1: /work/references/seed7/prg/ftp7.sd7:218:45: error: argument 3 of 'copyFtpFile' must be an lvalue for 'inout' parameter |
| klondike.sd7 | 1 | rs7c exit 1: /work/references/seed7/prg/klondike.sd7:70:18: error: expected variable name (found '(') |
| mahjong.sd7 | 1 | rs7c exit 1: /work/references/seed7/prg/mahjong.sd7:927:12: error: expected 'range' (found '.') |
| mirror.sd7 | 1 | rs7c exit 1: /work/references/seed7/prg/mirror.sd7:118:9: error: assignment target is not an lvalue: Name |
| ms.sd7 | 1 | rs7c exit 1: /work/references/seed7/prg/ms.sd7:628:5: error: assignment target is not an lvalue: Name |
| pac.sd7 | 1 | rs7c exit 1: /work/references/seed7/prg/pac.sd7:58:19: error: expected ';' (found '(') |
| planets.sd7 | 1 | rs7c exit 1: /work/references/seed7/prg/planets.sd7:454:43: error: expected ';' (found '(') |
| rever.sd7 | 1 | rs7c exit 1: /work/references/seed7/prg/rever.sd7:39:19: error: expected variable name (found '(') |
| s7c.sd7 | 1 | rs7c exit 1: /work/references/seed7/prg/s7c.sd7:42:11: error: cannot find include file 'comp/config.s7i' (searched: /work/references/seed7/prg, /work/references/seed7/prg) |
| snake.sd7 | 1 | rs7c exit 1: /work/references/seed7/prg/snake.sd7:75:24: error: expected ':' and parameter name (found ',') |
| syntaxhl.sd7 | 1 | rs7c exit 1: /work/references/seed7/prg/syntaxhl.sd7:80:41: error: malformed numeric escape (expected \<digits>;) |
| tet.sd7 | 1 | rs7c exit 1: /work/references/seed7/prg/tet.sd7:59:22: error: expected ';' (found '(') |
| tetg.sd7 | 1 | rs7c exit 1: /work/references/seed7/prg/tetg.sd7:65:22: error: expected ';' (found '(') |
| wator.sd7 | 1 | rs7c exit 1: /work/references/seed7/prg/wator.sd7:232:26: error: expected ')' (found ':=') |
| wiz.sd7 | 1 | rs7c exit 1: /work/references/seed7/prg/wiz.sd7:486:5: error: unexpected keyword in statement (found 'const') |

### runtime_error (48)

| program | exit | message |
|---|---:|---|
| addup.sd7 | 1 | exit code 1: *** Uncaught exception UNKNOWN_BUILTIN:openEcho |
| bifurk.sd7 | 1 | exit code 1: *** Uncaught exception UNKNOWN_BUILTIN:screen |
| calc7.sd7 | 1 | exit code 1: *** Uncaught exception UNKNOWN_CONSTANT:program |
| carddemo.sd7 | 1 | exit code 1: *** Uncaught exception UNKNOWN_CONSTANT:image |
| castle.sd7 | 1 | exit code 1: *** Uncaught exception UNKNOWN_CONSTANT:itemType.first |
| cellauto.sd7 | 1 | exit code 1: *** Uncaught exception UNKNOWN_BUILTIN:screen |
| chkbitdata.sd7 | 1 | exit code 1: *** Uncaught exception UNKNOWN_CONSTANT:lsbInBitStream |
| chkcmd.sd7 | 1 | exit code 1: *** Uncaught exception UNKNOWN_BUILTIN:makeDir |
| chkhent.sd7 | 1 | exit code 1: *** Uncaught exception UNKNOWN_BUILTIN:encodeHtmlEntities |
| chkprc.sd7 | 1 | exit code 1: *** Uncaught exception TYPE_ERROR |
| chkscan.sd7 | 1 | exit code 1: *** Uncaught exception UNKNOWN_BUILTIN:getDigits |
| clock.sd7 | 1 | exit code 1: *** Uncaught exception UNKNOWN_BUILTIN:truncToSecond |
| clock2.sd7 | 1 | exit code 1: *** Uncaught exception UNKNOWN_CONSTANT:NO_WAIT |
| clock3.sd7 | 1 | exit code 1: *** Uncaught exception UNKNOWN_CONSTANT:White |
| comanche.sd7 | 1 | exit code 1: *** Uncaught exception UNKNOWN_CONSTANT:propertyDataType |
| confval.sd7 | 1 | exit code 1: *** Uncaught exception UNKNOWN_CONSTANT:STD_UTF8_OUT |
| dirtst.sd7 | 1 | exit code 1: *** Uncaught exception UNKNOWN_BUILTIN:openDirPath |
| dragon.sd7 | 1 | exit code 1: *** Uncaught exception UNKNOWN_BUILTIN:screen |
| fractree.sd7 | 1 | exit code 1: *** Uncaught exception UNKNOWN_BUILTIN:screen |
| ftpserv.sd7 | 1 | exit code 1: *** Uncaught exception UNKNOWN_CONSTANT:ftpServer |
| gkbd.sd7 | 1 | exit code 1: *** Uncaught exception UNKNOWN_CONSTANT:exit_pic |
| gtksvtst.sd7 | 1 | exit code 1: *** Uncaught exception UNKNOWN_BUILTIN:set_gtk_logging |
| hal.sd7 | 1 | exit code 1: *** Uncaught exception UNKNOWN_CONSTANT:CONSOLE |
| hilbert.sd7 | 1 | exit code 1: *** Uncaught exception UNKNOWN_BUILTIN:screen |
| ide7.sd7 | 1 | exit code 1: *** Uncaught exception UNKNOWN_BUILTIN:label |
| kbd.sd7 | 1 | exit code 1: *** Uncaught exception UNKNOWN_CONSTANT:keyDescription |
| lander.sd7 | 1 | exit code 1: *** Uncaught exception UNKNOWN_CONSTANT:PRIMITIVE_WINDOW |
| make7.sd7 | 1 | exit code 1: *** Uncaught exception UNKNOWN_CONSTANT:stringHash |
| mandelbr.sd7 | 1 | exit code 1: *** Uncaught exception UNKNOWN_CONSTANT:black |
| nicoma.sd7 | 1 | exit code 1: *** Uncaught exception UNKNOWN_BUILTIN:succeeds |
| pairs.sd7 | 1 | exit code 1: *** Uncaught exception UNKNOWN_CONSTANT:PRIMITIVE_WINDOW |
| panic.sd7 | 1 | exit code 1: *** Uncaught exception TYPE_ERROR |
| percolation.sd7 | 1 | exit code 1: *** Uncaught exception UNKNOWN_CONSTANT:unionfind |
| prime.sd7 | 1 | exit code 1: *** Uncaught exception UNKNOWN_BUILTIN:inputReady |
| pv7.sd7 | 1 | exit code 1: *** Uncaught exception UNKNOWN_CONSTANT:PRIMITIVE_WINDOW |
| rand.sd7 | 1 | exit code 1: *** Uncaught exception UNKNOWN_CONSTANT:NO_WAIT |
| raytrace.sd7 | 1 | exit code 1: *** Uncaught exception UNKNOWN_BUILTIN:vector3d |
| roman.sd7 | 1 | exit code 1: *** Uncaught exception UNKNOWN_CONSTANT:ROMAN |
| s7check.sd7 | 1 | exit code 1: *** Uncaught exception UNKNOWN_CONSTANT:program |
| shisen.sd7 | 1 | exit code 1: *** Uncaught exception UNKNOWN_CONSTANT:PRIMITIVE_WINDOW |
| sl.sd7 | 1 | exit code 1: *** Uncaught exception UNKNOWN_CONSTANT:CONSOLE |
| sokoban.sd7 | 1 | exit code 1: *** Uncaught exception UNKNOWN_CONSTANT:PRIMITIVE_WINDOW |
| sql7.sd7 | 1 | exit code 1: *** Uncaught exception UNKNOWN_CONSTANT:NO_DB |
| sudoku7.sd7 | 1 | exit code 1: *** Uncaught exception UNKNOWN_CONSTANT:black |
| tak.sd7 | 1 | exit code 1: *** Uncaught exception TYPE_ERROR |
| testfont.sd7 | 1 | exit code 1: *** Uncaught exception UNKNOWN_CONSTANT:stdFont10 |
| tst_cli.sd7 | 1 | exit code 1: *** Uncaught exception WRONG_ARGUMENTS:openInetSocket |
| wrinum.sd7 | 1 | exit code 1: *** Uncaught exception UNKNOWN_CONSTANT:ENGLISH |

### timeout (8)

| program | exit | message |
|---|---:|---|
| fannkuch.sd7 |  | exceeded 10s |
| hamu.sd7 |  | exceeded 10s |
| mind.sd7 |  | exceeded 10s |
| queen.sd7 |  | exceeded 10s |
| spigotpi.sd7 |  | exceeded 10s |
| startrek.sd7 |  | exceeded 10s |
| tst_srv.sd7 |  | exceeded 10s |
| wumpus.sd7 |  | exceeded 10s |

