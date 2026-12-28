# rs7c corpus report: algorithms

Generated: 2026-12-28T06:34:40+00:00  
Command: `run_corpus.py --corpus algorithms -j 4 --timeout 45 --compile-timeout 180 --no-cache`

- Selected: **1298**, passed: **1292** (99.54% of attempted), failed: **6**, skipped: **0**, from cache: 0
- Time: compile 1874.23s, run 426.14s (summed over workers)

## Status counts

| status | count |
|---|---:|
| pass | 1292 |
| runtime_error | 2 |
| timeout | 1 |
| no_pass_line | 3 |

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
| data_structures | 130 | 130 | 0 | 0 | 100.0 |
| digital_image_processing | 20 | 20 | 0 | 0 | 100.0 |
| divide_and_conquer | 13 | 13 | 0 | 0 | 100.0 |
| dynamic_programming | 54 | 54 | 0 | 0 | 100.0 |
| electronics | 23 | 23 | 0 | 0 | 100.0 |
| file_transfer | 2 | 0 | 2 | 0 | 0.0 |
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
| interpreters | 1 | 1 | 0 | 0 | 100.0 |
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
| project_euler | 100 | 99 | 1 | 0 | 99.0 |
| quantum | 1 | 1 | 0 | 0 | 100.0 |
| scheduling | 10 | 10 | 0 | 0 | 100.0 |
| searches | 17 | 17 | 0 | 0 | 100.0 |
| sorts | 58 | 58 | 0 | 0 | 100.0 |
| strings | 72 | 72 | 0 | 0 | 100.0 |
| web_programming | 35 | 33 | 2 | 0 | 94.3 |

## Failures

### runtime_error (2)

| program | exit | message |
|---|---:|---|
| file_transfer/send_file.sd7 | 1 | exit code 1: *** Uncaught exception FILE_ERROR |
| web_programming/instagram_video.sd7 | 1 | exit code 1 |

### timeout (1)

| program | exit | message |
|---|---:|---|
| project_euler/problem_068.sd7 |  | exceeded 45s |

### no_pass_line (3)

| program | exit | message |
|---|---:|---|
| file_transfer/receive_file.sd7 | 0 | exit 0 but no stdout line starts with 'PASS ' |
| other/quine.sd7 | 0 | exit 0 but no stdout line starts with 'PASS ' |
| web_programming/crawl_google_results.sd7 | 0 | exit 0 but no stdout line starts with 'PASS ' |

