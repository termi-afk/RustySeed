# rs7c corpus report: algorithms

Generated: 2026-12-23T23:31:56+00:00  
Command: `run_corpus.py --corpus algorithms --exclude-network --filter file_transfer --workdir /work/tools/build/corpus-network-smoke --report-json /work/tools/build/corpus-network-smoke.json --report-md /work/tools/build/corpus-network-smoke.md`

- Selected: **2**, passed: **0** (0.0% of attempted), failed: **0**, skipped: **2**, from cache: 0
- Time: compile 0.0s, run 0.0s (summed over workers)

## Status counts

| status | count |
|---|---:|
| skipped | 2 |

## By category

| category | total | pass | fail | skipped | pass % |
|---|---:|---:|---:|---:|---:|
| file_transfer | 2 | 0 | 0 | 2 | 0.0 |

## Skipped (network programs, --exclude-network)

| program | message |
|---|---|
| file_transfer/receive_file.sd7 | skipped (--exclude-network): network program |
| file_transfer/send_file.sd7 | skipped (--exclude-network): network program |


## Failures

None.
