# Server performance baseline

This is the [Rust server](rust-server.md)'s performance baseline: start-up, memory and response times under a reader's load. Measure a change that may affect them with the same command and compare.

It was recorded on 2026-12-18 for [#270](https://github.com/StevenBuglione/wordperch/issues/270) from `main` at `337dcb69`.

## How it is measured

```bash
python3 tests/integration/conformance.py --load 30 --workers 8   # run three times; medians below
```

- **Install.** A disposable install from `tests/integration/serve.py`: the synthetic fixture library behind the Kavita stand-in, a claimed installation, an owner and a reader with one prepared book. No real account or library is involved.
- **Build.** The shipping package, `nix build .#wordperch-server` (fat LTO, one codegen unit), passed to the harness as `WORDPERCH_RUST_SERVER=<package>/bin/wordperch`. The load client is `wordperch-conformance` from `cargo build --release`, as `conformance.py` builds it.
- **Load.** Eight workers cycle a reader's read routes for 30 seconds after one warm-up pass, on one keep-alive connection each. The routes are `/me`, `/home`, `/books`, `/books/{id}`, `/search`, a book's bookmarks, `/highlights` and `/release`.
- **Start-up.** From starting the process to its first answer on `/api/v2/setup/status`, checked every 20 ms. `/health/ready` answered in the same poll (median 36 ms).
- **Memory.** The resident memory (`VmRSS`) of the server's process tree, read from `/proc` before and after the load. PSS (from `smaps_rollup`) was read at the same moments and sampled every 250 ms during the load for the peak.
- **Machine.** The workstation: AMD Ryzen 9 5900X (12 cores, 24 threads), 125 GB, NixOS. The server, the Kavita stand-in and the load client share the machine. Other worktrees were building: the 1-minute load average was 1.4 to 2.4 at the three starts and 2.7 to 4.7 at their ends. The third run, under the most load, had every route's highest p95 and the lowest throughput, so it sets none of the latency or throughput medians.

## Results

The medians of three runs.

| Measure | Result |
| --- | ---: |
| Start-up | 37 ms |
| Idle memory (RSS) | 42.6 MiB |
| Idle memory (PSS) | 30.5 MiB |
| Memory under load (RSS, after) | 87.2 MiB |
| Memory under load (PSS, after) | 72.5 MiB |
| Peak during load (RSS / PSS) | 88.2 / 73.3 MiB |
| Throughput | 5,947 requests/s |
| Errors | 0 |

The three runs: start-up 35–42 ms, idle RSS 42.4–42.7 MiB, RSS after the load 84.3–89.6 MiB, throughput 5,342–6,007 requests/s.

| Route | p50 | p95 | p99 |
| --- | ---: | ---: | ---: |
| `GET /api/v2/books/{id}` | 2.7 ms | 3.9 ms | 4.5 ms |
| `GET /api/v2/books/{id}/bookmarks` | 2.6 ms | 3.7 ms | 4.2 ms |
| `GET /api/v2/highlights` | 0.29 ms | 0.43 ms | 0.51 ms |
| `GET /api/v2/home` | 2.6 ms | 4.2 ms | 5.0 ms |
| `GET /api/v2/books` | 1.8 ms | 3.1 ms | 5.1 ms |
| `GET /api/v2/me` | 0.16 ms | 0.21 ms | 0.25 ms |
| `GET /api/v2/release` | 0.09 ms | 0.12 ms | 0.15 ms |
| `GET /api/v2/search` | 0.18 ms | 0.23 ms | 0.27 ms |

## Notes

- **The Kavita stand-in.** The routes that ask it (a book, its bookmarks, Home, the library) keep a p50 of about 2 to 3 ms, most of it likely the stand-in's Python round trip. Their p95 and p99 stay within a few milliseconds of it.
- **Nagle's algorithm.** The stand-in sets `TCP_NODELAY` (`disable_nagle_algorithm`). Without it, Python's HTTP handler writes headers and body separately, its replies stall about 40 ms on the delayed ACK, and the measurement is of the stand-in instead of the server.
- **Memory under load** stays near twice the idle size.
