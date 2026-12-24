# Network-algorithm integration evidence

The four network programs of TheAlgorithms-Seed7 are excluded from the offline generic
suite by the upstream project, so `scripts/test_network.sh` verifies them end to end
against local fixture servers inside the container:

| program | fixture | result |
|---|---|---|
| `file_transfer/send_file.sd7` | local TCP server (`once=1`) | PASS |
| `file_transfer/receive_file.sd7` | connects to the local sender | PASS — received bytes `cmp`-identical to payload |
| `web_programming/crawl_google_results.sd7` | local HTTP server with Google-style result anchors | PASS — expected links extracted |
| `web_programming/instagram_video.sd7` | local HTTP resolver + blob endpoints | PASS — downloaded fixture bytes written |

Run:

```bash
wslc exec rustyseed-dev bash -lc 'cd /work && ./scripts/test_network.sh'
```

Last output:

```text
--- compile network programs
--- TCP send_file -> receive_file (port 49113)
PASS tcp_file_transfer
--- HTTP crawl + resolver/download fixtures (port 49699)
PASS crawl_google_results
PASS instagram_video
network_script_rc=0
```
