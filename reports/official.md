# rs7c corpus report: official

Generated: 2026-12-24T14:23:07+00:00  
Command: `run_corpus.py --corpus official --rs7c /tmp/rs7snap/rs7c -j 4 --timeout 45 --compile-timeout 180 --workdir /tmp/rs7-official-final34 --report-json reports/official.json --report-md reports/official.md`

- Selected: **129**, passed: **67** (51.94% of attempted), failed: **62**, skipped: **0**, from cache: 0
- Time: compile 1206.96s, run 631.11s (summed over workers)

## Status counts

| status | count |
|---|---:|
| pass | 67 |
| compile_error | 7 |
| compile_timeout | 1 |
| runtime_error | 42 |
| timeout | 12 |

## By category

| category | total | pass | fail | skipped | pass % |
|---|---:|---:|---:|---:|---:|
| prg | 129 | 67 | 62 | 0 | 51.9 |

## Failures

### compile_error (7)

| program | exit | message |
|---|---:|---|
| dnafight.sd7 | 1 | rs7c exit 1: /work/references/seed7/prg/dnafight.sd7:99:29: error: expected 'attr' (found 'inout') |
| err.sd7 | 1 | rs7c exit 1: error: 'utf-8' codec can't decode byte 0xc0 in position 5672: invalid start byte |
| mahjong.sd7 | 1 | rs7c exit 1: /work/references/seed7/prg/mahjong.sd7:761:22: error: argument 1 of 'drawTile' must be an lvalue for 'inout' parameter |
| mirror.sd7 | 1 | rs7c exit 1: /work/references/seed7/prg/mirror.sd7:118:9: error: assignment target is not an lvalue: Name |
| ms.sd7 | 1 | rs7c exit 1: /work/references/seed7/prg/ms.sd7:628:5: error: assignment target is not an lvalue: Name |
| s7c.sd7 | 1 | rs7c exit 1: /work/references/seed7/prg/s7c.sd7:42:11: error: cannot find include file 'comp/config.s7i' (searched: /work/references/seed7/prg, /work/references/seed7/prg) |
| syntaxhl.sd7 | 1 | rs7c exit 1: /work/references/seed7/prg/syntaxhl.sd7:80:41: error: malformed numeric escape (expected \<digits>;) |

### compile_timeout (1)

| program | exit | message |
|---|---:|---|
| chkint.sd7 |  | rs7c exceeded 180s |

### runtime_error (42)

| program | exit | message |
|---|---:|---|
| bifurk.sd7 | 1 | exit code 1: *** Uncaught exception UNKNOWN_BUILTIN:screen |
| calc7.sd7 | 1 | exit code 1: *** Uncaught exception INDEX_ERROR |
| carddemo.sd7 | 1 | exit code 1: *** Uncaught exception UNKNOWN_BUILTIN:screen |
| castle.sd7 | 1 | exit code 1: *** Uncaught exception UNKNOWN_BUILTIN:screen |
| cellauto.sd7 | 1 | exit code 1: *** Uncaught exception UNKNOWN_BUILTIN:screen |
| chk_all.sd7 | 1 | exit code 1: *** Uncaught exception FILE_ERROR |
| chkarr.sd7 | 1 | exit code 1: *** Uncaught exception RANGE_ERROR |
| chkbig.sd7 | 1 | exit code 1: *** Uncaught exception RANGE_ERROR |
| chkerr.sd7 | 1 | exit code 1: *** Uncaught exception UNKNOWN_CONSTANT:EOF_ENCOUNTERED |
| chkscan.sd7 | 1 | exit code 1: *** Uncaught exception RANGE_ERROR |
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
| klondike.sd7 | 1 | exit code 1: *** Uncaught exception UNKNOWN_BUILTIN:cardBackside |
| lander.sd7 | 1 | exit code 1: *** Uncaught exception UNKNOWN_BUILTIN:screen |
| mandelbr.sd7 | 1 | exit code 1: *** Uncaught exception UNKNOWN_BUILTIN:screen |
| pac.sd7 | 1 | exit code 1: *** Uncaught exception UNKNOWN_BUILTIN:openWindow |
| pairs.sd7 | 1 | exit code 1: *** Uncaught exception UNKNOWN_CONSTANT:card_back_pic |
| panic.sd7 | 1 | exit code 1: *** Uncaught exception TYPE_ERROR |
| percolation.sd7 | 1 | exit code 1: *** Uncaught exception UNKNOWN_BUILTIN:screen |
| planets.sd7 | 1 | exit code 1: *** Uncaught exception UNKNOWN_BUILTIN:screen |
| pv7.sd7 | 1 | exit code 1: *** Uncaught exception UNKNOWN_BUILTIN:screen |
| raytrace.sd7 | 1 | exit code 1: *** Uncaught exception UNKNOWN_BUILTIN:vector3d |
| shisen.sd7 | 1 | exit code 1: *** Uncaught exception UNKNOWN_CONSTANT:crown_pic |
| sl.sd7 | 1 | exit code 1: *** Uncaught exception UNKNOWN_BUILTIN:cursor |
| snake.sd7 | 1 | exit code 1: *** Uncaught exception INDEX_ERROR |
| sokoban.sd7 | 1 | exit code 1: *** Uncaught exception UNKNOWN_BUILTIN:screen |
| sudoku7.sd7 | 1 | exit code 1: *** Uncaught exception UNKNOWN_BUILTIN:screen |
| testfont.sd7 | 1 | exit code 1: *** Uncaught exception UNKNOWN_CONSTANT:stdFont10 |
| tet.sd7 | 1 | exit code 1: *** Uncaught exception TYPE_ERROR |
| tetg.sd7 | 1 | exit code 1: *** Uncaught exception TYPE_ERROR |
| wator.sd7 | 1 | exit code 1: *** Uncaught exception UNKNOWN_BUILTIN:screen |
| wiz.sd7 | 1 | exit code 1: *** Uncaught exception TYPE_ERROR |

### timeout (12)

| program | exit | message |
|---|---:|---|
| addup.sd7 |  | exceeded 45s |
| clock2.sd7 |  | exceeded 45s |
| hamu.sd7 |  | exceeded 45s |
| mind.sd7 |  | exceeded 45s |
| nicoma.sd7 |  | exceeded 45s |
| queen.sd7 |  | exceeded 45s |
| rand.sd7 |  | exceeded 45s |
| rever.sd7 |  | exceeded 45s |
| spigotpi.sd7 |  | exceeded 45s |
| startrek.sd7 |  | exceeded 45s |
| tst_srv.sd7 |  | exceeded 45s |
| wumpus.sd7 |  | exceeded 45s |

