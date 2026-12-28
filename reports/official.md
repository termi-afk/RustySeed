# rs7c corpus report: official

Generated: 2026-12-28T06:24:23+00:00  
Command: `run_corpus.py --corpus official -j 4 --timeout 45 --compile-timeout 180 --no-cache`

- Selected: **129**, passed: **103** (79.84% of attempted), failed: **26**, skipped: **0**, from cache: 0
- Time: compile 1122.13s, run 1204.53s (summed over workers)

## Status counts

| status | count |
|---|---:|
| pass | 103 |
| compile_error | 2 |
| timeout | 24 |

## By category

| category | total | pass | fail | skipped | pass % |
|---|---:|---:|---:|---:|---:|
| prg | 129 | 103 | 26 | 0 | 79.8 |

## Failures

### compile_error (2)

| program | exit | message |
|---|---:|---|
| err.sd7 | 1 | rs7c exit 1: error: 'utf-8' codec can't decode byte 0xc0 in position 5672: invalid start byte |
| syntaxhl.sd7 | 1 | rs7c exit 1: /work/references/seed7/prg/syntaxhl.sd7:80:41: error: malformed numeric escape (expected \<digits>;) |

### timeout (24)

| program | exit | message |
|---|---:|---|
| addup.sd7 |  | exceeded 45s |
| calc7.sd7 |  | exceeded 45s |
| chk_all.sd7 |  | exceeded 45s |
| db7.sd7 |  | exceeded 45s |
| gkbd.sd7 |  | exceeded 45s |
| hamu.sd7 |  | exceeded 45s |
| ide7.sd7 |  | exceeded 45s |
| kbd.sd7 |  | exceeded 45s |
| mind.sd7 |  | exceeded 45s |
| nicoma.sd7 |  | exceeded 45s |
| pac.sd7 |  | exceeded 45s |
| pv7.sd7 |  | exceeded 45s |
| queen.sd7 |  | exceeded 45s |
| raytrace.sd7 |  | exceeded 45s |
| rever.sd7 |  | exceeded 45s |
| snake.sd7 |  | exceeded 45s |
| sokoban.sd7 |  | exceeded 45s |
| spigotpi.sd7 |  | exceeded 45s |
| startrek.sd7 |  | exceeded 45s |
| sudoku7.sd7 |  | exceeded 45s |
| tst_srv.sd7 |  | exceeded 45s |
| wiz.sd7 |  | exceeded 45s |
| wrinum.sd7 |  | exceeded 45s |
| wumpus.sd7 |  | exceeded 45s |

