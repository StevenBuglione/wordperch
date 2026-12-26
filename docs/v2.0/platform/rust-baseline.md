# Server performance baseline

This is the [Rust server](rust-server.md)'s performance baseline: start-up, memory and response times under a reader's load. Measure a change that may affect them with the same command and compare.

It was recorded on 2026-12-18 for [#270](https://github.com/StevenBuglione/wordperch/issues/270) from `main` at `337dcb69`.

## Before the modular refactor

Recorded on 2026-12-18 for [#275](https://github.com/StevenBuglione/wordperch/issues/275), the baseline for [#274](https://github.com/StevenBuglione/wordperch/issues/274). It measures `main` at `c88e11b5`, the shipping package from `nix build .#wordperch-server`. Every milestone of #274 is compared with it.

### Instructions per request

```bash
tools/dev/perf-compare           # the main gate's perf lane runs it on the gate's binaries
```

`perf stat -e instructions:u` counts the server's user-space instructions while one client replays the reader's requests below (`tests/integration/conformance.py --replay 60`), after a short warm-up. The replay is counted in windows of four passes, 52 requests each, and its result is the middle window. The gate runs it on three servers at once, keeps the middle one, and fails when it is more than 1% above the baseline that `tools/dev/perf-baseline.json` records for that processor model.

A window counts only if the server's threads waited for a processor for less than 2% of the time they ran, which `/proc/<pid>/task/*/schedstat` tells. Otherwise it is counted again, and after 15 minutes of a machine that busy the check stops with that message. The reason was found on 2026-12-25: with no free processor, the same build takes about 5% fewer instructions for the same requests. On an idle machine the waiting was at most 1% of the running time and on a full one more than 113%, with nothing in between. Before that, one build's runs were up to 4% apart, a slower build could pass on a busy machine, and a change that made opening a book 69% dearer got through (`669a039d0`, 1.53 M to 2.58 M instructions).

Numbers from before that day can't be compared with later ones, because a window also counts the few requests with which the client starts. Measured the new way, `34bdd4fe3`, the commit the last baseline came from, takes between 1,426,642 and 1,431,553 instructions per request, where the old way gave 1,325,390. The baseline is the lower 1,416,873 of the commit that brought in this method, which looks up one book's place alone and counts a book's words in one pass over its text. To find which kind of request a rise comes from, compare the medians of several `tests/integration/conformance.py --replay 60 --each` runs of both builds on a machine with free processors.

### Load

```bash
python3 tests/integration/conformance.py --load 30 --workers 8   # three runs; medians below
```

The load now includes reading and writing as well as browsing:
- the edition's manifest, its first text block and the reading position;
- adding a bookmark and removing it again, each worker at its own offset;
- a real search: `query=lantern`. The earlier harness sent `q=`, which the server ignores, so it measured an empty search.

The load client was the development build of `wordperch-conformance`. It is the same for every comparison in #274, and it limits throughput, so compare throughput only against this table.

| Measure | Result |
| --- | ---: |
| Start-up | 34 ms |
| Idle memory (RSS) | 40.6 MiB |
| Memory under load (RSS, after) | 106.5 MiB |
| Throughput | 1,576 requests/s (runs: 1,572 to 1,576) |
| Errors | 0 |

| Route | p50 | p95 | p99 |
| --- | ---: | ---: | ---: |
| `GET /api/v2/editions/{id}/blocks/{id}` | 5.06 ms | 13.66 ms | 18.46 ms |
| `GET /api/v2/books/{id}` | 4.36 ms | 10.09 ms | 14.87 ms |
| `POST /api/v2/books/{id}/bookmarks` | 9.57 ms | 17.99 ms | 22.67 ms |
| `DELETE /api/v2/bookmarks/{id}` | 3.87 ms | 8.98 ms | 11.98 ms |
| `GET /api/v2/books/{id}/bookmarks` | 6.79 ms | 14.91 ms | 20.00 ms |
| `GET /api/v2/highlights` | 0.34 ms | 0.47 ms | 0.55 ms |
| `GET /api/v2/home` | 7.16 ms | 15.80 ms | 20.69 ms |
| `GET /api/v2/books` | 2.55 ms | 6.61 ms | 9.25 ms |
| `GET /api/v2/editions/{id}/manifest` | 9.36 ms | 18.08 ms | 23.00 ms |
| `GET /api/v2/me` | 0.23 ms | 0.28 ms | 0.31 ms |
| `GET /api/v2/editions/{id}/progress` | 6.30 ms | 13.63 ms | 17.98 ms |
| `GET /api/v2/release` | 0.11 ms | 0.15 ms | 0.17 ms |
| `GET /api/v2/search` | 4.08 ms | 9.08 ms | 11.85 ms |

The 1-minute load average was 2.4 to 3.9 across the runs.

### Compile time

Measured with `tools/dev/cargo` (forge) on the workstation, in a worktree whose build was already warm. Each figure is after adding one line to the file named.

| Change | `check -p wordperch-server` | `build -p wordperch-server` |
| --- | ---: | ---: |
| `wordperch-http` (`api/search.rs`) | 1.7 s | 6.3 s |
| `wordperch-jobs` (`lib.rs`) | 1.8 s | 6.3 s |
| `wordperch-reading` (`lib.rs`) | 2.7 s | 5.1 s |

## After the modular refactor

Recorded on 2026-12-19 for [#281](https://github.com/StevenBuglione/wordperch/issues/281), at the end of [#274](https://github.com/StevenBuglione/wordperch/issues/274). It measures `main` at `d86907086`, the shipping package from `nix build .#wordperch-server`. It is the same store path the main gate built, so the build is reproducible.

### Instructions per request

The main gate counts these on every commit (`tools/dev/perf-compare`). From `1c6e91fbc` to `d86907086`, the last gates of the refactor measured between 1,782,142 and 1,785,493 instructions per request against the baseline of 1,785,407: −0.18% to +0.00%. Every commit stayed well inside the 1% limit.

### Load

The A0 package (`c88e11b5`) was still in the store. The two packages ran alternately on the workstation, three times each (`python3 tests/integration/conformance.py --load 30 --workers 8`), so both saw the same machine load. The figures are medians.

| Measure | A0 | After |
| --- | ---: | ---: |
| Start-up | 38 ms | 37 ms |
| Idle memory (RSS) | 46.6 MiB | 49.4 MiB |
| Memory under load (RSS, after) | 98.3 MiB | 103.5 MiB |
| Throughput | 1,581 requests/s | 1,579 requests/s |
| Errors | 0 | 0 |
| Server binary | 55,653,272 bytes | 55,810,488 bytes |

| Route | p50 (A0 / after) | p95 (A0 / after) | p99 (A0 / after) |
| --- | ---: | ---: | ---: |
| `GET /api/v2/editions/{id}/blocks/{id}` | 5.31 / 4.96 ms | 13.47 / 13.70 ms | 18.61 / 19.16 ms |
| `GET /api/v2/books/{id}` | 4.33 / 4.25 ms | 10.32 / 10.39 ms | 14.96 / 14.89 ms |
| `POST /api/v2/books/{id}/bookmarks` | 9.59 / 9.54 ms | 18.00 / 18.15 ms | 21.78 / 23.35 ms |
| `DELETE /api/v2/bookmarks/{id}` | 3.77 / 3.78 ms | 9.00 / 8.98 ms | 12.08 / 11.94 ms |
| `GET /api/v2/books/{id}/bookmarks` | 6.77 / 6.81 ms | 14.92 / 15.22 ms | 19.82 / 20.28 ms |
| `GET /api/v2/highlights` | 0.32 / 0.32 ms | 0.45 / 0.45 ms | 0.54 / 0.54 ms |
| `GET /api/v2/home` | 7.18 / 7.14 ms | 15.86 / 16.31 ms | 20.85 / 21.04 ms |
| `GET /api/v2/books` | 2.50 / 2.44 ms | 6.62 / 6.65 ms | 9.29 / 9.46 ms |
| `GET /api/v2/editions/{id}/manifest` | 9.23 / 9.28 ms | 18.21 / 18.49 ms | 23.18 / 23.75 ms |
| `GET /api/v2/me` | 0.21 / 0.21 ms | 0.25 / 0.25 ms | 0.28 / 0.28 ms |
| `GET /api/v2/editions/{id}/progress` | 6.25 / 6.27 ms | 13.86 / 13.84 ms | 18.25 / 18.06 ms |
| `GET /api/v2/release` | 0.10 / 0.10 ms | 0.13 / 0.13 ms | 0.15 / 0.15 ms |
| `GET /api/v2/search` | 4.02 / 4.02 ms | 8.60 / 8.77 ms | 11.93 / 12.21 ms |

The 1-minute load average was 2.5 to 7.3 across the runs. The second "after" run saw the highest load, 7.3. It had that build's lowest throughput (1,543 requests/s) and highest memory under load, so it sets neither median.

Start-up, throughput and latency are unchanged within the spread between runs.

Idle memory is 2.8 MiB higher. Started alone three times each, with `tests/integration/serve.py`, the server's heap (`RssAnon`) was the same: 24.0 to 28.0 MiB at A0, 25.1 to 27.3 MiB after. The difference is in mapped files (`RssFile`): 18.6 to 19.0 MiB at A0, 21.1 to 21.9 MiB after. Start-up touches more pages of the executable. These pages are clean and shared, and the kernel can drop them under memory pressure. The binary itself is 157 KB (0.28%) larger.

### Compile time

Measured as at A0: forge, a warm worktree, one added line in the file named, then `-p wordperch-server`.

| Change | `check` (A0 / after) | `build` (A0 / after) |
| --- | ---: | ---: |
| `wordperch-http` (`api/search.rs`) | 1.7 / 0.7 s | 6.3 / 7.0 s |
| `wordperch-jobs` (`lib.rs`) | 1.8 / 0.6 s | 6.3 / 6.3 s |
| `wordperch-reading` (`lib.rs`) | 2.7 / 0.5 s | 5.1 / 2.9 s |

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

## A library of 20,000 books

The four paths of [large libraries](large-libraries.md), before and after the work for [#77](https://github.com/StevenBuglione/wordperch/issues/77), on 2026-12-23. The same benchmark measured both.

```bash
tools/dev/rust-gate conformance-build
python3 tests/integration/large_library.py --passes 20   # time; rust-gate large-time
python3 tests/integration/large_library.py --count       # work per request; rust-gate large-run
python3 tests/integration/large_library.py --sizes       # reply sizes and each gzip level
```

- **Library.** 20,000 generated books behind the stand-in Kavita, on loopback. One reader sees all of it, with five books started. A second reader is limited to one library and an age.
- **Build.** The `gate` profile (release optimisation, without fat LTO). Before is the server of `29d620b81` with the benchmark added.
- **Transport.** HTTP/1.1 on loopback, one request at a time on one kept connection, timed to the last byte. The timed client doesn't ask for gzip.
- **Machine.** A builder with 16 threads (Intel Core i7-11700K). Other work shared it: the 1-minute load average was 15 falling to 3 for the run before, and 16 falling to 8 for the run after. Each was measured twice, and these are the calmer runs.

### Time

320 requests for each path. The last column is the p95 of the path's slowest request, which is what the budget is held against.

| Path | Budget | p50 before | p50 after | p95 before | p95 after | Slowest before | Slowest after |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Home | 300 ms | 119.7 ms | 15.8 ms | 138.9 ms | 16.7 ms | 138.9 ms | 16.7 ms |
| Catalog page | 150 ms | 28.7 ms | 28.6 ms | 56.5 ms | 56.2 ms | 62.9 ms | 62.3 ms |
| Search | 200 ms | 24.9 ms | 11.8 ms | 81.5 ms | 66.5 ms | 87.6 ms | 69.9 ms |
| Resume | 100 ms | 24.6 ms | 15.9 ms | 27.5 ms | 17.7 ms | 28.3 ms | 18.8 ms |

While a refresh reads 9,000 changed series, with 13 to 15 requests for each path. These samples are small, so their p95 is close to the slowest request.

| Path | Budget | p50 before | p50 after | p95 before | p95 after |
| --- | ---: | ---: | ---: | ---: | ---: |
| Home | 300 ms | **488.0 ms** | 17.3 ms | **508.5 ms** | 19.1 ms |
| Catalog page | 150 ms | 46.1 ms | 32.6 ms | 68.6 ms | 55.1 ms |
| Search | 200 ms | 35.1 ms | 13.3 ms | 84.2 ms | 72.7 ms |
| Resume | 100 ms | 65.3 ms | 49.9 ms | 93.0 ms | 61.2 ms |

Home was over its budget, and one started book took 106 ms to resume. The first sync of the whole library took 138 s before and 40 s after.

### Work per request

The gate's measure, on the main gate's builder (32 threads). Home, a page and a search make two Kavita calls each, as before. A resume made 7.8 (four to open the book, and four more to find the place, or three for the one book in five whose chapter Kavita doesn't name) and now makes 6.8: a book verified within the hour doesn't need its series' files again.

| Path | Requests | Before | After | Ceiling |
| --- | ---: | ---: | ---: | ---: |
| Home | 10 | 1,332 M | 163 M | 205 M |
| Catalog page | 160 | 380 M | 381 M | 475 M |
| Search | 100 | 358 M | 229 M | 285 M |
| Resume | 50 | 49 M | 45 M | 56 M |

The server from before the work fails this check for Home and search.

On that builder, with a load average of 28 to 48, the same server before the work had a p95 of 299 ms for Home in one run and 237 ms in the next, and 228 ms and 81 ms for a resume. That is why the gate counts instructions instead of time.

Later, the index over the books being read (V143), counted on the development workstation. The ceilings stay as they were.

| Path | Before | After |
| --- | ---: | ---: |
| Home | 156 M | 122 M |
| Catalog page | 392 M | 361 M |
| Search | 240 M | 208 M |
| Resume | 36 M | 36 M |

What a reader's three helpers cost there: Home 135 M, their list 16 M, a page 15 M, a preview 346 M and a press 359 M. A press and a preview choose from every book, as a catalog page does.

### Compressed replies

Bytes and the shortest of 15 timings for each gzip level, on the 16-thread builder. The server uses level 4.

| Reply | Plain | Level 1 | Level 2 | Level 4 | Level 6 | Level 9 |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Home | 73,940 | 13,246 (0.07 ms) | 10,147 (0.12 ms) | 9,617 (0.19 ms) | 9,282 (0.24 ms) | 9,822 (0.46 ms) |
| A page of books | 7,045 | 2,324 (0.02 ms) | 1,794 (0.02 ms) | 1,712 (0.03 ms) | 1,672 (0.03 ms) | 1,695 (0.04 ms) |
| Every author | 181,772 | 70,796 (0.45 ms) | 50,226 (0.77 ms) | 47,221 (1.13 ms) | 45,851 (1.41 ms) | 47,966 (2.88 ms) |
| Every series | 783,228 | 266,127 (1.62 ms) | 192,206 (2.78 ms) | 174,520 (4.12 ms) | 166,410 (5.54 ms) | 172,611 (10.72 ms) |

Home goes out at 13% of its size, a page of books at 24% and the series list at 22%. Search stays plain, at 7 to 10 KB ([why](rust-server.md#compressed-replies)).

## Notes

- **The Kavita stand-in.** The routes that ask it (a book, its bookmarks, Home, the library) keep a p50 of about 2 to 3 ms, most of it likely the stand-in's Python round trip. Their p95 and p99 stay within a few milliseconds of it.
- **Nagle's algorithm.** The stand-in sets `TCP_NODELAY` (`disable_nagle_algorithm`). Without it, Python's HTTP handler writes headers and body separately, its replies stall about 40 ms on the delayed ACK, and the measurement is of the stand-in instead of the server.
- **Memory under load** stays near twice the idle size.
