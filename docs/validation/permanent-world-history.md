# Permanent history validation — 2026-11-28

Base: `a724a46f307bdfc50ff859c6b156885b5b32e353`; branch:
`feat/permanent-world-history`. Linux x86_64, Rust 1.100.1, native release build,
parallel sim-core feature. These are local execution results, not GitHub Actions
results. Architecture, schema and CLI examples: [implementation guide](../permanent-world-history.md).

## Automated checks actually executed

| Command | Result |
| --- | --- |
| `cargo test --release --locked --workspace --no-fail-fast` | Passed: headless 11, sim-core 1,143, server 33, world-history 14; 1,201 passed, 2 existing tests ignored |
| `cargo test --release --locked -p world-history --features sim-core/parallel` | Final archive revision: 15 passed, 0 failed; 325.40 seconds |
| `cargo clippy --workspace --all-targets --locked -- -D warnings` | Passed on final Rust sources |
| `cargo fmt --all -- --check` and `git diff --check` | Passed |
| `cargo build --release --locked -p headless` | Passed; final binary used for CLI checks below |
| `cargo check --locked -p sim-core --target wasm32-unknown-unknown` | Passed compilation only; no WASM runtime test |

The complete workspace run preceded the final archive ID-reuse guard and its
regression test. After that isolated change, all 15 archive tests were rerun,
including the 6,000/6,001/6,100 continuity test; lint and the native build were
repeated. There are **1,202 distinct passing tests across these runs**, not a
single workspace execution reporting 1,202. No simulation source changed after
the successful workspace run.

The two pre-existing ignored tests were
`site_search_matches_the_single_site_rules_to_tick_18000` and
`measure_frame_egress_over_mature_worlds`; they were not run.

Coverage includes:

- Full v8 serialized state and RNG equality with observation disabled/enabled;
  seeds 0, 1, 7 and 42, custom population configuration, resume at 6,001 and 6,100.
  Existing deterministic-persistence regressions remain unchanged and passed.
- Actual delivery versus conception, cancelled pregnancies, mortality, battle
  deaths, repeated death/revival, and persisted parentage. Revival is exercised
  by engine tests; no external revival command is accepted by the archived CLI.
- Exact retry idempotency, conflicting retries, reused organism IDs, immutable
  events, single-writer exclusion, incompatible schema/identity/build and missing
  associations, corrupt latest checkpoint fallback and divergent confirmed tails.
- Seven injected interruption boundaries: before/after batch commit, before/after
  checkpoint file publication, after database association, before/after manifest
  publication. Recovery checks full state and confirmed events.
- Real SQLite `SQLITE_FULL` through a page-count quota, transaction rollback,
  SQLite write rejection, and injected filesystem `ENOSPC` at checkpoint writing.
  A failed session cannot continue until restarted from durable storage.
- Existing v8 import as an observed baseline, legacy `memories` preservation,
  bounded collector failures, paginated queries and a synthetic 1,001-person
  ancestor chain whose removed ancestor remains queryable. This fixture does
  **not** represent 1,001 naturally simulated generations.

## Independent CLI continuity check

Three final-binary runs used seed 42 and target tick 6,100:

1. Ordinary headless execution without the archive.
2. Continuous archived execution, checkpoint interval 1,000.
3. Archived execution killed with **SIGKILL** after durable tick 703, then resumed
   to 6,100. The durable tail was reconstructed from the published checkpoint.

All three exported v8 checkpoint files were byte-identical, SHA-256:

```text
99777e876c1af6762e9765143d2ab8628d2a91da5c650bb2edfd48c609233b30
```

All **507 ordered events** matched between continuous and resumed archives
(excluding their intentionally independent world/timeline namespaces): 354
observations, 149 deliveries, 3 deaths and 1 ended pregnancy. The comparison
covered the entire checkpoint, including RNG; no derived-cache exclusions.

Commands follow the implementation guide; the non-archive baseline was:

```sh
target/release/headless --seed 42 --ticks 6100 --every 6100 --save /tmp/plain-v8.json
```

## Natural lifecycle and removal check

The resumed final-build archive continued from 6,100 toward 60,000 with checkpoints
every 3,000 ticks. At published tick 48,100, 29 individuals with recorded deaths
were absent from the checkpoint's organism list. The process was then terminated
with **SIGTERM**; restart recovered to durable tick **48,265** and exported v8.

| Measurement at tick 48,265 | Result |
| --- | ---: |
| Individually observed identities | 1,183 |
| Highest engine generation | 5 |
| `IndividualBorn` | 900 |
| `IndividualDied` | 694 |
| `PregnancyEnded` | 139 |
| Recorded deceased absent from simulation RAM | 29 |
| IDs with duplicate `IndividualObserved` events | 0 |
| SQLite database | 6,037,504 bytes |
| Entire archive, including retained checkpoints | 113,894,463 bytes |

CLI queries for removed individual `09cf3a87` returned its initial observation
(`Lidogum`, tick 0), death from old age at tick 9,592, and a children page containing
`1a1bae64` and `2b48ec1b`. Its parents are unknown in the original world and remain
unknown; none were invented. These queries used the archive after recovery, not
the organism list. Five generations and actual body removal were demonstrated;
thousands of simulated years were not benchmarked.

The long-run harness took 467.233 seconds including interruption, resume and
queries. The three 6,100-tick runs took 70.404 seconds (ordinary), 63.099 seconds
(continuous archive) and 129.793 seconds (recovery run). Other checks overlapped
these executions, so these numbers **do not establish archive overhead**. Peak RSS
was not measured. Page/batch limits were tested; total-process bounded memory is
not claimed, especially with the unchanged legacy pending-memory-flush queue.

Machine-readable CLI results are in
[permanent-world-history-results.json](permanent-world-history-results.json).

## Unverified and residual limits

- No Windows/MSI execution, actual power-loss test, physical full filesystem,
  network-filesystem durability test, or controlled performance comparison.
- No desktop/server integration, UI, online dependency or external-input replay.
  A different engine build is refused for resume; read-only queries remain usable.
- Initialization interrupted before its first published pair is explicitly
  incomplete and refused. Recovery requires a valid published checkpoint and its
  database; neither component can recreate a missing counterpart.
- Historical identity reuse aborts instead of combining lives. Population growth
  can reach the existing engine's limits; this change does not modify those rules.
- Historical storage grows with events and batches. Checkpoint generations are
  bounded, but the existing whole-world snapshot memory cost is unchanged.
- Hashes and SQLite integrity checks detect supported accidental corruption;
  this is not authentication against deliberate database rewriting.
- GitHub CI status must be read separately from these local results. No merge was
  performed as part of this implementation.
