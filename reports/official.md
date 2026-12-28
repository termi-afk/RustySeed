# rs7c corpus report: official

Generated: 2026-12-28T07:10:42+00:00  
Command: `run_corpus.py --corpus official -j 4 --timeout 45 --compile-timeout 180 --no-cache`

- Selected: **129**, passed: **108** (83.72% of attempted), failed: **21**, skipped: **0**, from cache: 0
- Time: compile 1095.23s, run 887.81s (summed over workers)

## Status counts

| status | count |
|---|---:|
| pass | 108 |
| compile_error | 2 |
| runtime_error | 2 |
| timeout | 17 |

## By category

| category | total | pass | fail | skipped | pass % |
|---|---:|---:|---:|---:|---:|
| prg | 129 | 108 | 21 | 0 | 83.7 |

## Failures

### compile_error (2)

| program | exit | message |
|---|---:|---|
| err.sd7 | 1 | rs7c exit 1: error: 'utf-8' codec can't decode byte 0xc0 in position 5672: invalid start byte |
| syntaxhl.sd7 | 1 | rs7c exit 1: /work/references/seed7/prg/syntaxhl.sd7:80:41: error: malformed numeric escape (expected \<digits>;) |

### runtime_error (2)

| program | exit | message |
|---|---:|---|
| nicoma.sd7 | 1 | exit code 1: *** Uncaught exception RANGE_ERROR |
| queen.sd7 | 1 | exit code 1: *** Uncaught exception RANGE_ERROR |

### timeout (17)

| program | exit | message |
|---|---:|---|
| chk_all.sd7 |  | exceeded 45s |
| db7.sd7 |  | exceeded 45s |
| gkbd.sd7 |  | exceeded 45s |
| ide7.sd7 |  | exceeded 45s |
| kbd.sd7 |  | exceeded 45s |
| pac.sd7 |  | exceeded 45s |
| pv7.sd7 |  | exceeded 45s |
| raytrace.sd7 |  | exceeded 45s |
| snake.sd7 |  | exceeded 45s |
| sokoban.sd7 |  | exceeded 45s |
| spigotpi.sd7 |  | exceeded 45s |
| startrek.sd7 |  | exceeded 45s |
| sudoku7.sd7 |  | exceeded 45s |
| tst_srv.sd7 |  | exceeded 45s |
| wiz.sd7 |  | exceeded 45s |
| wrinum.sd7 |  | exceeded 45s |
| wumpus.sd7 |  | exceeded 45s |

