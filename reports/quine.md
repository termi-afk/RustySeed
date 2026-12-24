# Quine check

`references/TheAlgorithms-Seed7/other/quine.sd7` is excluded from the generic suite by
upstream because it prints its own source instead of `PASS`. The dedicated check
`scripts/test_quine.sh` compiles it with `rs7c` and compares stdout byte-for-byte with the
source file.

Last output:

```text
PASS quine (byte-identical, 1783 bytes)
quine_script_rc=0
```
