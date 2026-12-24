# rs7c corpus report: official

Generated: 2026-12-24T12:34:39+00:00  
Command: `run_corpus.py --corpus official --rs7c /work/rs7c -j 4 --timeout 45 --compile-timeout 180 --workdir /tmp/rs7-official-final29 --report-json reports/official.json --report-md reports/official.md`

- Selected: **129**, passed: **57** (44.19% of attempted), failed: **72**, skipped: **0**, from cache: 0
- Time: compile 1952.18s, run 556.76s (summed over workers)

## Status counts

| status | count |
|---|---:|
| pass | 57 |
| compile_error | 19 |
| compile_timeout | 7 |
| runtime_error | 34 |
| timeout | 12 |

## By category

| category | total | pass | fail | skipped | pass % |
|---|---:|---:|---:|---:|---:|
| prg | 129 | 57 | 72 | 0 | 44.2 |

## Failures

### compile_error (19)

| program | exit | message |
|---|---:|---|
| chkbst.sd7 | 1 | rs7c exit 1: /work/references/seed7/prg/chkbst.sd7:29:84: error: expected ';' (found str literal '"BST_APPEND"') |
| chkdb.sd7 | 1 | rs7c exit 1: /work/references/seed7/prg/chkdb.sd7:203:44: error: expected ':' and parameter name (found ')') |
| chkdecl.sd7 | 1 | rs7c exit 1: /work/references/seed7/prg/chkdecl.sd7:212:9: error: assignment target is not an lvalue: Name |
| chkhsh.sd7 | 1 | rs7c exit 1: /work/references/seed7/prg/chkhsh.sd7:4400:66: error: expected ']' (found ':') |
| chkjson.sd7 | 1 | rs7c exit 1: /work/references/seed7/prg/chkjson.sd7:1182:42: error: expected ')' (found 'structElement') |
| chkstr.sd7 | 1 | rs7c exit 1: /work/references/seed7/prg/chkstr.sd7:24808:9: error: assignment target is not an lvalue: Name |
| dnafight.sd7 | 1 | rs7c exit 1: /work/references/seed7/prg/white.dna:28:23: error: expected ':' and parameter name (found ')') |
| err.sd7 | 1 | rs7c exit 1: error: 'utf-8' codec can't decode byte 0xc0 in position 5672: invalid start byte |
| klondike.sd7 | 1 | rs7c exit 1: /work/references/seed7/prg/klondike.sd7:70:18: error: expected variable name (found '(') |
| mahjong.sd7 | 1 | rs7c exit 1: /work/references/seed7/prg/mahjong.sd7:927:12: error: expected 'range' (found '.') |
| mirror.sd7 | 1 | rs7c exit 1: /work/references/seed7/prg/mirror.sd7:118:9: error: assignment target is not an lvalue: Name |
| ms.sd7 | 1 | rs7c exit 1: /work/references/seed7/prg/ms.sd7:628:5: error: assignment target is not an lvalue: Name |
| pac.sd7 | 1 | rs7c exit 1: /work/references/seed7/prg/pac.sd7:58:19: error: expected ';' (found '(') |
| rever.sd7 | 1 | rs7c exit 1: /work/references/seed7/prg/rever.sd7:39:19: error: expected variable name (found '(') |
| s7c.sd7 | 1 | rs7c exit 1: /work/references/seed7/prg/s7c.sd7:42:11: error: cannot find include file 'comp/config.s7i' (searched: /work/references/seed7/prg, /work/references/seed7/prg) |
| snake.sd7 | 1 | rs7c exit 1: /work/references/seed7/prg/snake.sd7:75:24: error: expected ':' and parameter name (found ',') |
| syntaxhl.sd7 | 1 | rs7c exit 1: /work/references/seed7/prg/syntaxhl.sd7:80:41: error: malformed numeric escape (expected \<digits>;) |
| tet.sd7 | 1 | rs7c exit 1: /work/references/seed7/prg/tet.sd7:59:22: error: expected ';' (found '(') |
| tetg.sd7 | 1 | rs7c exit 1: /work/references/seed7/prg/tetg.sd7:65:22: error: expected ';' (found '(') |

### compile_timeout (7)

| program | exit | message |
|---|---:|---|
| chkarr.sd7 |  | rs7c exceeded 180s |
| chkbig.sd7 |  | rs7c exceeded 180s |
| chkflt.sd7 |  | rs7c exceeded 180s |
| chkidx.sd7 |  | rs7c exceeded 180s |
| chkint.sd7 |  | rs7c exceeded 180s |
| chkovf.sd7 |  | rs7c exceeded 180s |
| chkset.sd7 |  | rs7c exceeded 180s |

### runtime_error (34)

| program | exit | message |
|---|---:|---|
| bifurk.sd7 | 1 | exit code 1: *** Uncaught exception UNKNOWN_BUILTIN:screen |
| calc7.sd7 | 1 | exit code 1: *** Uncaught exception INDEX_ERROR |
| carddemo.sd7 | 1 | exit code 1: *** Uncaught exception UNKNOWN_BUILTIN:screen |
| castle.sd7 | 1 | exit code 1: *** Uncaught exception UNKNOWN_CONSTANT:itemType.first |
| cellauto.sd7 | 1 | exit code 1: *** Uncaught exception UNKNOWN_BUILTIN:screen |
| chk_all.sd7 | 1 | exit code 1: *** Uncaught exception UNKNOWN_BUILTIN:commandPath |
| chkerr.sd7 | 1 | exit code 1: *** Uncaught exception UNKNOWN_CONSTANT:EOF_ENCOUNTERED |
| clock.sd7 | 1 | exit code 1: *** Uncaught exception TYPE_ERROR |
| clock3.sd7 | 1 | exit code 1: *** Uncaught exception UNKNOWN_CONSTANT:White |
| db7.sd7 | 1 | exit code 1: *** Uncaught exception UNKNOWN_CONSTANT:exit_pic |
| dirtst.sd7 | 1 | exit code 1: *** Uncaught exception UNKNOWN_BUILTIN:openDirPath |
| dragon.sd7 | 1 | exit code 1: *** Uncaught exception UNKNOWN_BUILTIN:screen |
| fractree.sd7 | 1 | exit code 1: *** Uncaught exception UNKNOWN_BUILTIN:screen |
| ftpserv.sd7 | 1 | exit code 1: *** Uncaught exception INDEX_ERROR |
| gkbd.sd7 | 1 | exit code 1: *** Uncaught exception UNKNOWN_CONSTANT:exit_pic |
| hal.sd7 | 1 | exit code 1: *** Uncaught exception UNKNOWN_BUILTIN:openWindow |
| hilbert.sd7 | 1 | exit code 1: *** Uncaught exception UNKNOWN_BUILTIN:screen |
| ide7.sd7 | 1 | exit code 1: *** Uncaught exception UNKNOWN_BUILTIN:label |
| kbd.sd7 | 1 | exit code 1: *** Uncaught exception UNKNOWN_CONSTANT:keyDescription |
| lander.sd7 | 1 | exit code 1: *** Uncaught exception UNKNOWN_BUILTIN:screen |
| mandelbr.sd7 | 1 | exit code 1: *** Uncaught exception UNKNOWN_BUILTIN:screen |
| pairs.sd7 | 1 | exit code 1: *** Uncaught exception UNKNOWN_CONSTANT:card_back_pic |
| panic.sd7 | 1 | exit code 1: *** Uncaught exception TYPE_ERROR |
| percolation.sd7 | 1 | exit code 1: *** Uncaught exception UNKNOWN_BUILTIN:screen |
| planets.sd7 | 1 | exit code 1: *** Uncaught exception UNKNOWN_BUILTIN:screen |
| pv7.sd7 | 1 | exit code 1: *** Uncaught exception UNKNOWN_BUILTIN:screen |
| raytrace.sd7 | 1 | exit code 1: *** Uncaught exception UNKNOWN_BUILTIN:vector3d |
| shisen.sd7 | 1 | exit code 1: *** Uncaught exception UNKNOWN_CONSTANT:crown_pic |
| sl.sd7 | 1 | exit code 1: *** Uncaught exception UNKNOWN_BUILTIN:cursor |
| sokoban.sd7 | 1 | exit code 1: *** Uncaught exception UNKNOWN_BUILTIN:screen |
| sudoku7.sd7 | 1 | exit code 1: *** Uncaught exception UNKNOWN_BUILTIN:screen |
| testfont.sd7 | 1 | exit code 1: *** Uncaught exception UNKNOWN_CONSTANT:stdFont10 |
| wator.sd7 | 1 | exit code 1: *** Uncaught exception UNKNOWN_BUILTIN:screen |
| wiz.sd7 | 1 | exit code 1: *** Uncaught exception UNKNOWN_CONSTANT:objectType |

### timeout (12)

| program | exit | message |
|---|---:|---|
| addup.sd7 |  | exceeded 45s |
| clock2.sd7 |  | exceeded 45s |
| fannkuch.sd7 |  | exceeded 45s |
| hamu.sd7 |  | exceeded 45s |
| mind.sd7 |  | exceeded 45s |
| nicoma.sd7 |  | exceeded 45s |
| queen.sd7 |  | exceeded 45s |
| rand.sd7 |  | exceeded 45s |
| spigotpi.sd7 |  | exceeded 45s |
| startrek.sd7 |  | exceeded 45s |
| tst_srv.sd7 |  | exceeded 45s |
| wumpus.sd7 |  | exceeded 45s |

