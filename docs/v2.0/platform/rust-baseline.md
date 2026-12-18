# Kotlin server performance baseline

This is the baseline that the [Rust server](rust-server.md) is measured against at each milestone and at the switchover. It was recorded in milestone M2 ([#262](https://github.com/StevenBuglione/wordperch/issues/262)) from `main` at `8486e03a`. The targets are lower idle memory and start-up time, and a p95 no worse than Kotlin's.

## How it was measured

```bash
python3 tests/integration/conformance.py --load 30 --workers 8   # run three times; medians below
```

- **Install.** A disposable install from `tests/integration/serve.py`: the synthetic fixture library behind the Kavita stand-in, a claimed installation, an owner and a reader with one prepared book. No real account or library is involved.
- **Load.** Eight workers cycle a reader's read routes for 30 seconds after one warm-up pass, on one keep-alive connection each. The routes are `/me`, `/home`, `/books`, `/books/{id}`, `/search`, a book's bookmarks, `/highlights` and `/release`.
- **Start-up.** From starting the process to its first answer on `/api/v2/setup/status`, checked every 20 ms.
- **Memory.** The resident memory (`VmRSS`) of the server's whole process tree, read from `/proc` before and after the load.
- **Machine.** The workstation: AMD Ryzen 9 5900X (12 cores, 24 threads), 125 GB, NixOS, OpenJDK 17.0.20.1, default JVM options. The server, the Kavita stand-in and the load client share the machine.

## Results

The medians of three runs. The three runs agreed to within 2% on start-up (1,390–1,415 ms) and throughput (3,031–3,046 requests/s).

| Measure | Kotlin |
| --- | ---: |
| Start-up | 1,391 ms |
| Idle memory | 280 MiB |
| Memory under load | 1,170 MiB |
| Throughput | 3,042 requests/s |
| Errors | 0 |

| Route | p50 | p95 | p99 |
| --- | ---: | ---: | ---: |
| `GET /api/v2/books/{id}` | 2.6 ms | 6.9 ms | 20.6 ms |
| `GET /api/v2/books/{id}/bookmarks` | 2.3 ms | 5.7 ms | 19.8 ms |
| `GET /api/v2/highlights` | 0.8 ms | 8.6 ms | 18.9 ms |
| `GET /api/v2/home` | 3.5 ms | 7.5 ms | 20.8 ms |
| `GET /api/v2/books` | 2.6 ms | 9.6 ms | 20.4 ms |
| `GET /api/v2/me` | 0.3 ms | 3.6 ms | 18.6 ms |
| `GET /api/v2/release` | 0.1 ms | 0.3 ms | 0.5 ms |
| `GET /api/v2/search` | 1.3 ms | 8.4 ms | 18.7 ms |

## Notes

- **The Kavita stand-in.** The first runs measured the stand-in instead of the server: its replies stalled about 40 ms on the delayed ACK, because Python's HTTP handler writes headers and body separately with Nagle's algorithm on. Every route that asks Kavita sat at a p50 of about 43 ms and the server managed about 350 requests a second. The stand-in now sets `TCP_NODELAY` (`disable_nagle_algorithm`), the same fix the Gradle stand-ins already had.
- **p99.** Most routes share a p99 of about 20 ms, which looks like garbage collection pauses rather than the routes themselves.
- **Memory under load.** The JVM grows its heap to about four times its idle size under this load and keeps it.
- **Comparing later.** From M3, run the same command with `--server rust` on the same machine. A Rust build behind its front door counts the Kotlin child in its memory until the switchover.

## Rust alone (M10)

Measured for [#270](https://github.com/StevenBuglione/wordperch/issues/270), acceptance item 7, on 2026-12-18 from `main` at `337dcb69`, with Rust serving alone (no Kotlin child exists). The same machine, install, load and command as above, run three times; medians below.

- **Build.** The shipping package, `nix build .#wordperch-server` (fat LTO, one codegen unit; the build Preview 216 runs), passed to the harness as `WORDPERCH_RUST_SERVER=<package>/bin/wordperch`. The load client is `wordperch-conformance` from `cargo build --release`, as `conformance.py` builds it.
- **Start-up.** As for Kotlin, to the first answer on `/api/v2/setup/status`. A copy of `serve.py`'s start-up wait that also polled `/health/ready` every 20 ms found it ready in the same poll (median 36 ms).
- **Memory.** `VmRSS` of the process tree, read by the load client as for Kotlin. PSS (from `smaps_rollup`) was read at the same moments and sampled every 250 ms during the load for the peak.
- **Machine load.** Other worktrees were building: the 1-minute load average was 1.4, 2.1 and 2.4 at the three starts and rose to 2.7, 3.2 and 4.7 by their ends. The third run, under the most load, had every route's highest p95 and the lowest throughput, so it sets none of the latency or throughput medians.

| Measure | Kotlin | Rust | Change |
| --- | ---: | ---: | ---: |
| Start-up | 1,391 ms | 37 ms | −97% |
| Idle memory (RSS) | 280 MiB | 42.6 MiB | −85% |
| Idle memory (PSS) | | 30.5 MiB | |
| Memory under load (RSS, after) | 1,170 MiB | 87.2 MiB | −93% |
| Memory under load (PSS, after) | | 72.5 MiB | |
| Peak during load (RSS / PSS) | | 88.2 / 73.3 MiB | |
| Throughput | 3,042 requests/s | 5,947 requests/s | +95% |
| Errors | 0 | 0 | |

The three runs: start-up 35–42 ms, idle RSS 42.4–42.7 MiB, RSS after the load 84.3–89.6 MiB, throughput 5,342–6,007 requests/s.

| Route | Kotlin p95 | Rust p50 | Rust p95 | Rust p99 |
| --- | ---: | ---: | ---: | ---: |
| `GET /api/v2/books/{id}` | 6.9 ms | 2.7 ms | 3.9 ms | 4.5 ms |
| `GET /api/v2/books/{id}/bookmarks` | 5.7 ms | 2.6 ms | 3.7 ms | 4.2 ms |
| `GET /api/v2/highlights` | 8.6 ms | 0.29 ms | 0.43 ms | 0.51 ms |
| `GET /api/v2/home` | 7.5 ms | 2.6 ms | 4.2 ms | 5.0 ms |
| `GET /api/v2/books` | 9.6 ms | 1.8 ms | 3.1 ms | 5.1 ms |
| `GET /api/v2/me` | 3.6 ms | 0.16 ms | 0.21 ms | 0.25 ms |
| `GET /api/v2/release` | 0.3 ms | 0.09 ms | 0.12 ms | 0.15 ms |
| `GET /api/v2/search` | 8.4 ms | 0.18 ms | 0.23 ms | 0.27 ms |

Every target is met: start-up and memory are far lower, and every route's p95 is lower than Kotlin's, so nothing needed profiling. The routes that still ask the Kavita stand-in (a book, its bookmarks, Home, the library) keep a p50 of about 2 to 3 ms, close to Kotlin's, so most of it is likely the stand-in's Python round trip; their p95 and p99 stay within a few milliseconds of it, where Kotlin's p99 sat near 20 ms. Memory under load stays near twice the idle size instead of four times.
