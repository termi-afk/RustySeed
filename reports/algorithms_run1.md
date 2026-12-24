# rs7c corpus report: algorithms

Generated: 2026-12-24T00:21:17+00:00  
Command: `run_corpus.py --corpus algorithms --exclude-network --rs7c /work/rs7c -j 16 --timeout 30 --workdir /work/.rs7cache-run1 --report-json reports/algorithms_run1.json --report-md reports/algorithms_run1.md`

- Selected: **1298**, passed: **1279** (98.84% of attempted), failed: **15**, skipped: **4**, from cache: 0
- Time: compile 2850.2s, run 637.11s (summed over workers)

## Status counts

| status | count |
|---|---:|
| pass | 1279 |
| compile_error | 5 |
| runtime_error | 1 |
| timeout | 8 |
| no_pass_line | 1 |
| skipped | 4 |

## By category

| category | total | pass | fail | skipped | pass % |
|---|---:|---:|---:|---:|---:|
| audio_filters | 4 | 4 | 0 | 0 | 100.0 |
| backtracking | 24 | 24 | 0 | 0 | 100.0 |
| bit_manipulation | 36 | 36 | 0 | 0 | 100.0 |
| blockchain | 6 | 6 | 0 | 0 | 100.0 |
| boolean_algebra | 12 | 12 | 0 | 0 | 100.0 |
| cellular_automata | 7 | 7 | 0 | 0 | 100.0 |
| ciphers | 54 | 54 | 0 | 0 | 100.0 |
| computer_vision | 11 | 11 | 0 | 0 | 100.0 |
| conversions | 42 | 42 | 0 | 0 | 100.0 |
| data_compression | 9 | 9 | 0 | 0 | 100.0 |
| data_structures | 130 | 125 | 5 | 0 | 96.2 |
| digital_image_processing | 20 | 20 | 0 | 0 | 100.0 |
| divide_and_conquer | 13 | 13 | 0 | 0 | 100.0 |
| dynamic_programming | 54 | 54 | 0 | 0 | 100.0 |
| electronics | 23 | 23 | 0 | 0 | 100.0 |
| file_transfer | 2 | 0 | 0 | 2 | 0.0 |
| financial | 17 | 17 | 0 | 0 | 100.0 |
| fractals | 8 | 8 | 0 | 0 | 100.0 |
| fuzzy_logic | 2 | 2 | 0 | 0 | 100.0 |
| genetic_algorithm | 2 | 2 | 0 | 0 | 100.0 |
| geodesy | 3 | 3 | 0 | 0 | 100.0 |
| geometry | 10 | 10 | 0 | 0 | 100.0 |
| graphics | 6 | 6 | 0 | 0 | 100.0 |
| graphs | 71 | 71 | 0 | 0 | 100.0 |
| greedy_methods | 12 | 12 | 0 | 0 | 100.0 |
| hashes | 14 | 14 | 0 | 0 | 100.0 |
| interpreters | 1 | 0 | 1 | 0 | 0.0 |
| knapsack | 3 | 3 | 0 | 0 | 100.0 |
| linear_algebra | 14 | 14 | 0 | 0 | 100.0 |
| linear_programming | 1 | 1 | 0 | 0 | 100.0 |
| machine_learning | 45 | 45 | 0 | 0 | 100.0 |
| maths | 216 | 216 | 0 | 0 | 100.0 |
| matrix | 24 | 24 | 0 | 0 | 100.0 |
| networking_flow | 4 | 4 | 0 | 0 | 100.0 |
| neural_network | 24 | 24 | 0 | 0 | 100.0 |
| other | 31 | 30 | 1 | 0 | 96.8 |
| physics | 50 | 50 | 0 | 0 | 100.0 |
| project_euler | 100 | 92 | 8 | 0 | 92.0 |
| quantum | 1 | 1 | 0 | 0 | 100.0 |
| scheduling | 10 | 10 | 0 | 0 | 100.0 |
| searches | 17 | 17 | 0 | 0 | 100.0 |
| sorts | 58 | 58 | 0 | 0 | 100.0 |
| strings | 72 | 72 | 0 | 0 | 100.0 |
| web_programming | 35 | 33 | 0 | 2 | 100.0 |

## Skipped (network programs, --exclude-network)

| program | message |
|---|---|
| file_transfer/receive_file.sd7 | skipped (--exclude-network): network program |
| file_transfer/send_file.sd7 | skipped (--exclude-network): network program |
| web_programming/crawl_google_results.sd7 | skipped (--exclude-network): network program |
| web_programming/instagram_video.sd7 | skipped (--exclude-network): network program |


## Failures

### compile_error (5)

| program | exit | message |
|---|---:|---|
| data_structures/remove_nth_node_from_end_of_list.sd7 | 1 | rs7c exit 1: error: found crates (`rs7_runtime` and `rs7_runtime`) with colliding StableCrateId values |
| data_structures/reverse_array.sd7 | 1 | rs7c exit 1: error: found crates (`rs7_runtime` and `rs7_runtime`) with colliding StableCrateId values |
| data_structures/reverse_k_group.sd7 | 1 | rs7c exit 1: error[E0425]: cannot find function `v_int` in this scope |
| data_structures/rotate_array.sd7 | 1 | rs7c exit 1: error: extern location for rs7_runtime does not exist: /work/runtime/target/release/librs7_runtime.rlib |
| data_structures/rotate_to_the_right.sd7 | 1 | rs7c exit 1: error: extern location for rs7_runtime does not exist: /work/runtime/target/release/librs7_runtime.rlib |

### runtime_error (1)

| program | exit | message |
|---|---:|---|
| interpreters/cow/cow.sd7 | 1 | exit code 1: *** Uncaught exception UNKNOWN_CONSTANT:program |

### timeout (8)

| program | exit | message |
|---|---:|---|
| project_euler/problem_043.sd7 |  | exceeded 30s |
| project_euler/problem_059.sd7 |  | exceeded 30s |
| project_euler/problem_060.sd7 |  | exceeded 30s |
| project_euler/problem_068.sd7 |  | exceeded 30s |
| project_euler/problem_070.sd7 |  | exceeded 30s |
| project_euler/problem_073.sd7 |  | exceeded 30s |
| project_euler/problem_087.sd7 |  | exceeded 30s |
| project_euler/problem_092.sd7 |  | exceeded 30s |

### no_pass_line (1)

| program | exit | message |
|---|---:|---|
| other/quine.sd7 | 0 | exit 0 but no stdout line starts with 'PASS ' |

