# World lifecycle validation — 2026-11-28

Base `main`: `52c38fc2716bbfbbd2522023038652f14397e59c` (merge of PR #2).
Before editing, GitHub's push pipeline for this exact commit was checked:
[run 46179669935](https://github.com/antoninomariolacommare/evolutionary-world/actions/runs/46179669935),
**completed / success**. Work is on `feat/world-lifecycle`.

Architecture, changed files, schema and operational instructions are in
[World lifecycle](../world-lifecycle.md). No sim-core/algorithm, checkpoint-v8,
dependency, desktop, server or workflow files changed.

## Local automated results

Environment: Linux x86_64, Rust 1.100.1, native release with parallel sim-core.

- `cargo test --release --locked -p world-history lifecycle::tests --features sim-core/parallel`:
  **8 passed, 0 failed**, 15 existing archive tests filtered; 34.06 seconds.
- `cargo test --release --locked --workspace --no-fail-fast`: **1,210 passed,
  0 failed, 2 pre-existing ignored**. Headless: 11; sim-core: 1,143
  (542.69 seconds); server: 33; world-history: 23 (91.86 seconds). This includes
  all unchanged PR #1 persistence and PR #2 archive regressions.
  The ignored tests remain `site_search_matches_the_single_site_rules_to_tick_18000`
  and `measure_frame_egress_over_mature_worlds`; they were not run.
- `cargo clippy --workspace --all-targets --locked -- -D warnings`: passed.
- `cargo fmt --all -- --check` and `git diff --check`: passed.
- `cargo build --release --locked -p headless`: passed.

The eight new tests cover:

1. ACTIVE → SUSPENDED → resumed → CONCLUDED, custom initial configuration and seed
   zero, full authoritative checkpoint/RNG equality, identical historical events,
   final statistics, terminal resume refusal and queries of the concluded world.
2. Seven injected interruption points during conclusion: before/after checkpoint
   file publication, after association, before/after manifest publication and
   before/after the permanent SQLite commit. A crash after commit is concluded;
   all earlier failures remain suspended and safely retryable.
3. Incompatible phase-2.1-like tail refusal without changing its schema, fingerprint,
   manifest or events.
4. Coordinated legacy conclusion without engine execution, immutable identity,
   explicitly unknown initial metadata, and atomic migration rollback on failure.
5. Separate world/timeline IDs for equal-seed experiments; concluding one does not
   affect the other; create cannot overwrite a concluded archive.
6. Historical chained-hash corruption refusal without deleting evidence.
7. SQLite write error during conclusion leaves the world unconcluded and resumable.
8. Damaged biography projection refusal before permanent conclusion.

## CLI checks with actual old and new binaries

The phase-2.1 binary from PR #2 was retained before rebuilding. A Python harness
ran 33 CLI commands using this old executable and the new one; no production
engine IDs were manually edited. Results: **all assertions passed**.

- Seed 0: create at 30, suspend, resume to 60. Full v8 output equals ordinary
  headless at tick 60. Conclusion leaves the checkpoint and ordered events intact,
  returns CONCLUDED, refuses resume and permits individual/event/genealogy queries.
- Seed 7: a live archive reports ACTIVE, then the process is killed with SIGKILL.
  Status reports SUSPENDED at durable tick **25**. Conclusion recovers exactly to
  tick 25, produces the same complete checkpoint as uninterrupted headless and
  adds/removes no historical events.
- A genuine phase-2.1 archive is readable, has an incompatible original fingerprint
  and cannot resume with the new engine. If checkpoint and durable head already
  coincide, conclusion preserves its bytes, events and IDs and adds archive schema
  2. The old 2.1 writer then refuses to reopen it.
- A genuine 2.1 process is killed with an uncheckpointed durable tail at tick **25**.
  The new executable refuses conclusion without altering the evidence. The original
  binary resumes to that exact tick and publishes its checkpoint. The new tool can
  then conclude it; original engine/world IDs and every historical event remain.
- The two old-engine worlds used the same seed 42 and retained distinct identities.

Full-checkpoint SHA-256 values (no cache/state exclusions):

```text
seed 0, tick 60: e18b6af27011dea96256c637d0686c372c063eee9684d671f87fe8c4eb009525
seed 7, tick 25: ab72ef090a8f766fae242aea444c33f7275e14df14a9b8261c71298d152c5533
```

## Existing long-run archive preservation

A stopped **copy** of the real phase-2.1 archive at tick **48,265** was concluded
with the new executable. This archive contains 1,183 observed individuals and
2,916 lifecycle events across five generations. All **2,916 ordered event rows**
and **three retained checkpoint files** remained identical. World and original
engine identity remained unchanged. The original source directory stayed schema
1/SUSPENDED and was not modified.

After conclusion, queries still returned removed individual `09cf3a87`, its
initial observation and recorded death at 9,592, and its children. The command
finished in **0.342 seconds** in this environment while other tests were running.
This is one observed duration, not a controlled benchmark or scalability guarantee.
No new long simulation was necessary: this specifically exercises preservation
of the existing archive.

Machine-readable evidence: [world-lifecycle-results.json](world-lifecycle-results.json).

## Limits of these checks

- Local results are distinct from CI results for this PR. Only the prerequisite
  `main` pipeline is claimed successful here.
- No Windows/MSI, actual electrical power loss, physical full filesystem or network
  filesystem run. Injected errors and real process termination do not replace those
  hardware/filesystem tests.
- No peak RSS measurement or performance comparison. The verifier streams bounded
  event batches; whole checkpoint recovery and existing statistical series retain
  their previous memory costs.
- The fingerprint now excludes observer/query source. Static inspection confirms
  this boundary; no separate multi-toolchain compatibility experiment was run.
  Compiler/profile/flags/lockfile changes intentionally remain incompatible.
- Missing phase-2.1 initial configuration and semantic engine version remain
  unknown. No active-world migration, force-resume or engine-identity alias exists.
- No desktop/server integration or full external-command replay was tested or added.
