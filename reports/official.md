# rs7c corpus report: official

Generated: 2026-12-27T23:43:46+00:00  
Command: `run_corpus.py --corpus official -j 4 --timeout 45 --compile-timeout 180 --no-cache`

- Selected: **129**, passed: **93** (72.09% of attempted), failed: **36**, skipped: **0**, from cache: 0
- Time: compile 1216.81s, run 882.44s (summed over workers)

## Status counts

| status | count |
|---|---:|
| pass | 93 |
| compile_error | 3 |
| runtime_error | 16 |
| timeout | 17 |

## By category

| category | total | pass | fail | skipped | pass % |
|---|---:|---:|---:|---:|---:|
| prg | 129 | 93 | 36 | 0 | 72.1 |

## Failures

### compile_error (3)

| program | exit | message |
|---|---:|---|
| err.sd7 | 1 | rs7c exit 1: error: 'utf-8' codec can't decode byte 0xc0 in position 5672: invalid start byte |
| s7c.sd7 | 1 | rs7c exit 1: /work/references/seed7/prg/s7c.sd7:42:11: error: cannot find include file 'comp/config.s7i' (searched: /work/references/seed7/prg, /work/references/seed7/prg) |
| syntaxhl.sd7 | 1 | rs7c exit 1: /work/references/seed7/prg/syntaxhl.sd7:80:41: error: malformed numeric escape (expected \<digits>;) |

### runtime_error (16)

| program | exit | message |
|---|---:|---|
| chk_all.sd7 | 1 | exit code 1: *** Uncaught exception FILE_ERROR |
| db7.sd7 | 1 | exit code 1: *** Uncaught exception TYPE_ERROR |
| dirtst.sd7 | 1 | exit code 1: *** Uncaught exception UNKNOWN_BUILTIN:openDirPath |
| ftpserv.sd7 | 1 | exit code 1: *** Uncaught exception UNKNOWN_CONSTANT:getHostname |
| ide7.sd7 | 1 | exit code 1: *** Uncaught exception UNKNOWN_BUILTIN:textArea |
| klondike.sd7 | 1 | exit code 1: *** Uncaught exception TYPE_ERROR |
| mahjong.sd7 | 1 | exit code 1: *** Uncaught exception INDEX_ERROR |
| mirror.sd7 | 1 | exit code 1: *** Uncaught exception UNKNOWN_BUILTIN:isOkay |
| percolation.sd7 | 1 | exit code 1: *** Uncaught exception UNKNOWN_BUILTIN:init_unionfind |
| pv7.sd7 | 1 | exit code 1: *** Uncaught exception UNKNOWN_BUILTIN:capHeight |
| raytrace.sd7 | 1 | exit code 1: *** Uncaught exception UNKNOWN_BUILTIN:vector3d |
| shisen.sd7 | 1 | exit code 1: *** Uncaught exception UNKNOWN_BUILTIN:find_way |
| snake.sd7 | 1 | exit code 1: *** Uncaught exception UNKNOWN_BUILTIN:set_position |
| sokoban.sd7 | 1 | exit code 1: *** Uncaught exception UNKNOWN_CONSTANT:levels |
| tet.sd7 | 1 | exit code 1: *** Uncaught exception INDEX_ERROR |
| tetg.sd7 | 1 | exit code 1: *** Uncaught exception INDEX_ERROR |

### timeout (17)

| program | exit | message |
|---|---:|---|
| addup.sd7 |  | exceeded 45s |
| calc7.sd7 |  | exceeded 45s |
| gkbd.sd7 |  | exceeded 45s |
| hamu.sd7 |  | exceeded 45s |
| kbd.sd7 |  | exceeded 45s |
| mind.sd7 |  | exceeded 45s |
| nicoma.sd7 |  | exceeded 45s |
| pac.sd7 |  | exceeded 45s |
| queen.sd7 |  | exceeded 45s |
| rever.sd7 |  | exceeded 45s |
| spigotpi.sd7 |  | exceeded 45s |
| startrek.sd7 |  | exceeded 45s |
| sudoku7.sd7 |  | exceeded 45s |
| tst_srv.sd7 |  | exceeded 45s |
| wiz.sd7 |  | exceeded 45s |
| wrinum.sd7 |  | exceeded 45s |
| wumpus.sd7 |  | exceeded 45s |

