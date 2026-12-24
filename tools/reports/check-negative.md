# rs7c negative tests (invalid Seed7 programs)

Generated: 2026-12-23T23:31:59+00:00  
Command: `check_negative.py -j 6`  
Mode: auto -> check

- Cases: **13**, pass: **13**, fail: **0**, timeout: **0**, skipped: **0

| case | expect | status | exit | file:line:col | message |
|---|---|---|---:|:---:|---|
| bad_expression | error | pass | 1 | yes | exit 1, diagnostic at bad_expression.sd7:1:41 |
| unclosed_paren | error | pass | 1 | yes | exit 1, diagnostic at unclosed_paren.sd7:1:44 |
| stray_number | error | pass | 1 | yes | exit 1, diagnostic at stray_number.sd7:1:1 |
| garbage_declaration | error | pass | 1 | yes | exit 1, diagnostic at garbage_declaration.sd7:1:1 |
| unterminated_string | error | pass | 1 | yes | exit 1, diagnostic at unterminated_string.sd7:1:40 |
| missing_end_if | error | pass | 1 | yes | exit 1, diagnostic at missing_end_if.sd7:1:63 |
| bad_function_decl | error | pass | 1 | yes | exit 1, diagnostic at bad_function_decl.sd7:1:21 |
| at_signs | error | pass | 1 | yes | exit 1, diagnostic at at_signs.sd7:1:1 |
| missing_include_semicolon | error | pass | 1 | yes | exit 1, diagnostic at missing_include_semicolon.sd7:2:1 |
| unterminated_comment | error | pass | 1 | yes | exit 1, diagnostic at unterminated_comment.sd7:1:1 |
| bad_char_literal | error | pass | 1 | yes | exit 1, diagnostic at bad_char_literal.sd7:1:40 |
| missing_colon | error | pass | 1 | yes | exit 1, diagnostic at missing_colon.sd7:1:12 |
| valid_control | ok | pass | 0 |  | accepted as expected |
