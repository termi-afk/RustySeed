# rs7c corpus report: official

Generated: 2026-12-24T20:13:00+00:00  
Command: `run_corpus.py --corpus official -j 4 --timeout 45 --compile-timeout 180 --no-cache`

- Selected: **129**, passed: **83** (64.34% of attempted), failed: **46**, skipped: **0**, from cache: 0
- Time: compile 1218.53s, run 1021.58s (summed over workers)

## Status counts

| status | count |
|---|---:|
| pass | 83 |
| compile_error | 3 |
| runtime_error | 22 |
| timeout | 21 |

## By category

| category | total | pass | fail | skipped | pass % |
|---|---:|---:|---:|---:|---:|
| prg | 129 | 83 | 46 | 0 | 64.3 |

## Failures

### compile_error (3)

| program | exit | message |
|---|---:|---|
| err.sd7 | 1 | rs7c exit 1: error: 'utf-8' codec can't decode byte 0xc0 in position 5672: invalid start byte |
| s7c.sd7 | 1 | rs7c exit 1: /work/references/seed7/prg/s7c.sd7:42:11: error: cannot find include file 'comp/config.s7i' (searched: /work/references/seed7/prg, /work/references/seed7/prg) |
| syntaxhl.sd7 | 1 | rs7c exit 1: /work/references/seed7/prg/syntaxhl.sd7:80:41: error: malformed numeric escape (expected \<digits>;) |

### runtime_error (22)

| program | exit | message |
|---|---:|---|
| carddemo.sd7 | 1 | exit code 1: *** Uncaught exception INDEX_ERROR |
| chk_all.sd7 | 1 | exit code 1: *** Uncaught exception FILE_ERROR |
| db7.sd7 | 1 | exit code 1: *** Uncaught exception TYPE_ERROR |
| dirtst.sd7 | 1 | exit code 1: *** Uncaught exception UNKNOWN_BUILTIN:openDirPath |
| ftpserv.sd7 | 1 | exit code 1: *** Uncaught exception INDEX_ERROR |
| gkbd.sd7 | 1 | exit code 1: *** Uncaught exception UNKNOWN_CONSTANT:KEY_SFT_MOUSE1 |
| ide7.sd7 | 1 | exit code 1: *** Uncaught exception UNKNOWN_BUILTIN:textArea |
| klondike.sd7 | 1 | exit code 1: *** Uncaught exception UNKNOWN_CONSTANT:two |
| mahjong.sd7 | 1 | exit code 1: *** Uncaught exception INDEX_ERROR |
| mirror.sd7 | 1 | exit code 1: *** Uncaught exception UNKNOWN_BUILTIN:isOkay |
| ms.sd7 | 1 | exit code 1: *** Uncaught exception UNKNOWN_CONSTANT:KEY_DOWN |
| percolation.sd7 | 1 | exit code 1: *** Uncaught exception UNKNOWN_BUILTIN:init_unionfind |
| planets.sd7 | 1 | exit code 1: *** Uncaught exception TYPE_ERROR |
| pv7.sd7 | 1 | exit code 1: *** Uncaught exception UNKNOWN_BUILTIN:capHeight |
| raytrace.sd7 | 1 | exit code 1: *** Uncaught exception UNKNOWN_BUILTIN:vector3d |
| shisen.sd7 | 1 | exit code 1: *** Uncaught exception UNKNOWN_BUILTIN:find_way |
| sl.sd7 | 1 | exit code 1: *** Uncaught exception UNKNOWN_CONSTANT:KEY_LEFT |
| snake.sd7 | 1 | exit code 1: *** Uncaught exception UNKNOWN_BUILTIN:set_position |
| sokoban.sd7 | 1 | exit code 1: *** Uncaught exception UNKNOWN_CONSTANT:levels |
| sudoku7.sd7 | 1 | exit code 1: *** Uncaught exception TYPE_ERROR |
| tet.sd7 | 1 | exit code 1: *** Uncaught exception INDEX_ERROR |
| tetg.sd7 | 1 | exit code 1: *** Uncaught exception INDEX_ERROR |

### timeout (21)

| program | exit | message |
|---|---:|---|
| addup.sd7 |  | exceeded 45s |
| calc7.sd7 |  | exceeded 45s |
| chkbig.sd7 |  | exceeded 45s |
| clock.sd7 |  | exceeded 45s |
| clock2.sd7 |  | exceeded 45s |
| clock3.sd7 |  | exceeded 45s |
| hal.sd7 |  | exceeded 45s |
| hamu.sd7 |  | exceeded 45s |
| kbd.sd7 |  | exceeded 45s |
| mind.sd7 |  | exceeded 45s |
| nicoma.sd7 |  | exceeded 45s |
| pac.sd7 |  | exceeded 45s |
| queen.sd7 |  | exceeded 45s |
| rand.sd7 |  | exceeded 45s |
| rever.sd7 |  | exceeded 45s |
| spigotpi.sd7 |  | exceeded 45s |
| startrek.sd7 |  | exceeded 45s |
| tst_srv.sd7 |  | exceeded 45s |
| wiz.sd7 |  | exceeded 45s |
| wrinum.sd7 |  | exceeded 45s |
| wumpus.sd7 |  | exceeded 45s |

