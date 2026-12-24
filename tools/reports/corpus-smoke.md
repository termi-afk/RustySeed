# rs7c corpus report: files

Generated: 2026-12-23T23:31:55+00:00  
Command: `run_corpus.py --corpus files --paths /work/references/seed7/prg/hello.sd7 /work/references/seed7/prg/fib.sd7 --workdir /work/tools/build/corpus-smoke --report-json /work/tools/reports/corpus-smoke.json --report-md /work/tools/reports/corpus-smoke.md -j 2`

- Selected: **2**, passed: **0** (0.0% of attempted), failed: **2**, skipped: **0**, from cache: 0
- Time: compile 0.23s, run 0.0s (summed over workers)

## Status counts

| status | count |
|---|---:|
| compile_error | 2 |

## By category

| category | total | pass | fail | skipped | pass % |
|---|---:|---:|---:|---:|---:|
| prg | 2 | 0 | 2 | 0 | 0.0 |

## Failures

### compile_error (2)

| program | exit | message |
|---|---:|---|
| fib.sd7 | 1 | rs7c exit 1: error: cannot import name 'generate_rust' from 'rs7c.backend' (unknown location) |
| hello.sd7 | 1 | rs7c exit 1: error: cannot import name 'generate_rust' from 'rs7c.backend' (unknown location) |

