# rs7c corpus report: official

Generated: 2026-12-28T04:11:43+00:00  
Command: `run_corpus.py --corpus official -j 4 --timeout 45 --compile-timeout 180 --no-cache`

- Selected: **129**, passed: **95** (73.64% of attempted), failed: **34**, skipped: **0**, from cache: 0
- Time: compile 1110.0s, run 983.0s (summed over workers)

## Status counts

| status | count |
|---|---:|
| pass | 95 |
| compile_error | 3 |
| runtime_error | 12 |
| timeout | 19 |

## By category

| category | total | pass | fail | skipped | pass % |
|---|---:|---:|---:|---:|---:|
| prg | 129 | 95 | 34 | 0 | 73.6 |

## Failures

### compile_error (3)

| program | exit | message |
|---|---:|---|
| err.sd7 | 1 | rs7c exit 1: error: 'utf-8' codec can't decode byte 0xc0 in position 5672: invalid start byte |
| s7c.sd7 | 1 | rs7c exit 1: /work/references/seed7/lib/comp/act_act.s7i:27:38: error: expected ';' (found str literal '"ACE_CMP"') |
| syntaxhl.sd7 | 1 | rs7c exit 1: /work/references/seed7/prg/syntaxhl.sd7:80:41: error: malformed numeric escape (expected \<digits>;) |

### runtime_error (12)

| program | exit | message |
|---|---:|---|
| db7.sd7 | 1 | exit code 1: *** Uncaught exception TYPE_ERROR |
| dirtst.sd7 | 1 | exit code 1: *** Uncaught exception UNKNOWN_BUILTIN:openDirPath |
| ftpserv.sd7 | 1 | exit code 1: *** Uncaught exception UNKNOWN_CONSTANT:getHostname |
| ide7.sd7 | 1 | exit code 1: *** Uncaught exception UNKNOWN_BUILTIN:textArea |
| klondike.sd7 | 1 | exit code 1: *** Uncaught exception TYPE_ERROR |
| mahjong.sd7 | 1 | exit code 1: *** Uncaught exception UNKNOWN_BUILTIN:genPointList |
| mirror.sd7 | 1 | exit code 1: *** Uncaught exception UNKNOWN_BUILTIN:isOkay |
| pv7.sd7 | 1 | exit code 1: *** Uncaught exception UNKNOWN_BUILTIN:capHeight |
| snake.sd7 | 1 | exit code 1: *** Uncaught exception UNKNOWN_BUILTIN:set_position |
| sokoban.sd7 | 1 | exit code 1: *** Uncaught exception UNKNOWN_CONSTANT:levels |
| tet.sd7 | 1 | exit code 1: *** Uncaught exception INDEX_ERROR |
| tetg.sd7 | 1 | exit code 1: *** Uncaught exception INDEX_ERROR |

### timeout (19)

| program | exit | message |
|---|---:|---|
| addup.sd7 |  | exceeded 45s |
| calc7.sd7 |  | exceeded 45s |
| chk_all.sd7 |  | exceeded 45s |
| gkbd.sd7 |  | exceeded 45s |
| hamu.sd7 |  | exceeded 45s |
| kbd.sd7 |  | exceeded 45s |
| mind.sd7 |  | exceeded 45s |
| nicoma.sd7 |  | exceeded 45s |
| pac.sd7 |  | exceeded 45s |
| queen.sd7 |  | exceeded 45s |
| raytrace.sd7 |  | exceeded 45s |
| rever.sd7 |  | exceeded 45s |
| spigotpi.sd7 |  | exceeded 45s |
| startrek.sd7 |  | exceeded 45s |
| sudoku7.sd7 |  | exceeded 45s |
| tst_srv.sd7 |  | exceeded 45s |
| wiz.sd7 |  | exceeded 45s |
| wrinum.sd7 |  | exceeded 45s |
| wumpus.sd7 |  | exceeded 45s |

