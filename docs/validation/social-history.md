# Social history validation — 2026-11-29

Base `main`: `361d451ae3dc20cf129e3b8bf7ac07640dae1d97`, merge of PR #3.
The prerequisite main pipeline was checked **completed / success** before work:
[run 46183821261](https://github.com/antoninomariolacommare/evolutionary-world/actions/runs/46183821261).
Branch: `feat/social-history`. Architecture, version boundaries, source-level
coverage and CLI examples: [implementation guide](../social-history.md).

## Automated checks

Environment: Linux x86_64, Rust 1.100.1, native release, parallel sim-core.

| Command | Actual result |
| --- | --- |
| `cargo test --release --locked --workspace --no-fail-fast` | **1,225 passed, 0 failed, 2 pre-existing ignored**: headless 11 (0.71 s), sim-core 1,152 (607.52 s), server 33 (7.88 s), world-history 29 (136.80 s) |
| `cargo clippy --workspace --all-targets --locked -- -D warnings` | Passed on final sources |
| `cargo fmt --all --check`, `git diff --check` | Passed |
| `cargo build --release --locked -p headless` | Passed; this release binary produced the CLI evidence |
| `cargo check --locked -p sim-core --target wasm32-unknown-unknown` | Passed compilation only; no browser/runtime test |

All 15 additional tests passed in this final complete workspace run. Existing
Rust regression assertions were retained; social assertions were added to the
seed-42 full-history and removed-ancestor tests.

The two ignored tests are pre-existing:
`site_search_matches_the_single_site_rules_to_tick_18000` and
`measure_frame_egress_over_mature_worlds`. They were not run. No desktop code
changed and no new desktop test run is claimed.

A preliminary leadership fixture failed because its candidate age did not satisfy
the engine's adult/elder condition. Only that fixture was corrected (explicit
adult lifespan, one candidate to avoid a coup); the final complete suite includes
the passing regression. One intermediate full run was interrupted by an execution
environment restart and is not counted as a completed run.

The new/regression tests exercise:

- Complete v8 state and explicit RNG equality, observation on/off, seeds 0/1/7/42,
  custom population limit, immediate resume and continuation at 6,001/6,100.
  The seed-42 archive comparison now checks the complete social **and** vital
  stream, retaining the previous vital assertions.
- Actual immigrant pair creation; wedding versus pair formation; once-only
  separation; directed friend acknowledgement without invented eviction breakups;
  existing argument/reconciliation and subjective grudge-healing transitions.
- Community split/extinction, unchanged biological parentage, refugee membership;
  office transitions without recording temporary leader-flag resets; battle
  start/end with IDs and no mirrored chronicle duplicates; treaty establishment,
  unchanged renewal suppression, renewal, hostilities, break and expiry.
- Atomic/idempotent mixed batches, conflicting retry refusal, immutable social
  payloads, unsupported event versions, page limits, multiple participant roles,
  community retention, projection corruption detection and lossless rebuild.
- Social queries for an ancestor removed from the organism list; permanent
  conclusion preserving all events/checkpoint bytes and refusing resume.
- Existing PR #1 persistence, PR #2 archive failure/recovery and PR #3 lifecycle
  regressions, including injected crash boundaries, SQLite failures and incompatible
  engine rejection. Legacy unit fixtures are generated as vital-only format-1/2
  histories in test code; no production archive rewriting procedure was added.

## Independent native CLI proof

The final release executable ran three seed-42 worlds to tick 6,100: ordinary
headless without archive, continuous archive and archive killed by SIGKILL at
confirmed durable tick 716 before its first periodic checkpoint, then resumed.
All three complete exported v8 files are byte-identical (no state/cache exclusions):

```text
99777e876c1af6762e9765143d2ab8628d2a91da5c650bb2edfd48c609233b30
```

This also matches the saved phase-2.1 baseline hash. All 507 vital and 1,131 social
observations, their global positions, serialized payloads and batch hash chains
match between the two independently named archives. Independent world/timeline
namespaces are intentionally excluded from event comparisons, not overwritten.

The actual CLI also rejected eight invalid requests: incomplete cursor, page limit
0/1001, identical IDs for shared/between, missing membership/community ID and an
unknown option. Social cursor traversal was checked against the SQL distinct-event
count, not just the first page.

## Natural observations and measured costs

The same seed-42 world continued naturally to **60,000 ticks**, without changing
configuration or injecting events.

| Measurement | At 6,100 | At 60,000 |
| --- | ---: | ---: |
| Tick | 6,100 | 60,000 |
| Batches | 6,101 | 60,001 |
| Vital observations | 507 | 3,533 |
| Social observations | 1,131 | 10,346 |
| Community IDs retained | 30 | 30 |
| SQLite bytes | 1,748,992 | 14,454,784 |
| Whole archive bytes (including retained checkpoints) | 68,482,287 | 122,420,453 |

At 60,000, 1,399 distinct identities and engine generation
5 are recorded. 249 recorded deceased are absent from the final
checkpoint's organism list; individual `003af61f` remains queryable.
Extinct-community history also remains queryable.

| Social event kind | Actually observed by tick 60,000 |
| --- | ---: |
| `BattleEnded` | 135 |
| `BattleStarted` | 135 |
| `CommunityChronicle` | 110 |
| `CommunityExtinct` | 15 |
| `CommunityFormed` | 1 |
| `CommunityObserved` | 12 |
| `CommunitySplit` | 17 |
| `EraChanged` | 289 |
| `FriendshipAcknowledged` | 5,042 |
| `GovernmentChanged` | 111 |
| `HostilitiesDeclared` | 1 |
| `LeaderDied` | 113 |
| `LeadershipChanged` | 272 |
| `MembershipChanged` | 112 |
| `MembershipInactive` | 878 |
| `MembershipObserved` | 1,213 |
| `TreatyEstablished` | 206 |
| `TreatyExpired` | 175 |
| `TreatyRenewed` | 1 |
| `UnionEnded` | 676 |
| `UnionFormed` | 791 |
| `WeddingCelebrated` | 41 |

An independent scan verified 791 pair formations, 676 link cessations,
41 ceremonies and 112 membership changes with **zero coherence
violations**: no repeated formation of an active pair, no end/ceremony without a
preceding recorded link, and no contradictory from/to membership chain. All
natural individual participants have an archived individual record. This checks
these recorded transitions; it does not infer that dead partners' uncleared
engine pointers represent an active living relationship. SQLite integrity check: `ok`.

The run contains no external commands or fabricated social events. Initial census
observations are separated from transitions and subjective friend records. Rare
cases listed below were exercised by controlled tests, not attributed to this run.

Not observed naturally in this run: `InterpersonalConflict`, `Reconciliation`, `GrudgeReinterpreted`, `TreatyBroken`.
Their recording paths passed targeted tests. Initial/imported observed-state
variants and malformed/overflow inputs are also tested as fixtures rather than
claimed to have arisen in this natural world. The explicit separation path was
verified by its targeted test; natural union endings here came from widowhood
and unavailable-partner cleanup. No uprising succession was observed in this run.

To repeat the uninterrupted natural run, use a fresh directory and the same build:

```sh
BIN=target/release/headless
$BIN history create /tmp/social-experiment --seed 42 --ticks 6100 --checkpoint-every 1000 --save /tmp/social-6100.json
$BIN --seed 42 --ticks 6100 --every 6100 --save /tmp/plain-6100.json
cmp /tmp/social-6100.json /tmp/plain-6100.json
$BIN history resume /tmp/social-experiment --ticks 60000 --checkpoint-every 6000 --save /tmp/social-60000.json
$BIN history conclude /tmp/social-experiment --reason 'Experiment completed'
```

The SIGKILL case additionally terminated a separate writer after its durable head
passed 703 (actually 716) and resumed it with the same build. Automated tests cover
fixed interruption boundaries independent of this wall-clock scheduling detail.

Five subprocess invocations per query and archive, identical subject IDs, page
limit 20. Timings include process startup and uncontrolled warm filesystem caches.

| Query | Median ms, 6,100 archive | Median ms, 60,000 archive | Rows at 60,000 |
| --- | ---: | ---: | ---: |
| `social` | 1.641 | 1.93 | 9 |
| `shared` | 1.64 | 1.557 | 4 |
| `memberships` | 1.717 | 1.745 | 3 |
| `community` | 1.723 | 1.809 | 20 |
| `between` | 1.581 | 1.713 | 2 |
| `conflicts` | 1.734 | 1.943 | 20 |
| `communities` | 1.651 | 1.565 | 20 |

The full conclusion/verification command took 0.3418 seconds locally.
This is an observed duration, not a scalability or storage-latency guarantee.

`EXPLAIN QUERY PLAN` for the subject/cursor query on the actual archive (Python
SQLite, version recorded in the JSON evidence) uses `social_party_history` as a
covering anchor index and the `social_events` primary-key index for payload lookup;
no full-archive JSON scan is needed for that query. Projections are derived solely
from immutable observations. A bounded page is not a constant-RSS guarantee for
the entire simulation/checkpoint machinery.

## Preservation and boundaries

Actual archives retained from phases 2.1 and 2.2 were queried by the new binary:
format 1 stayed SUSPENDED; the concluded format 2 stayed CONCLUDED. Their database
files and published checkpoint bytes remained identical. Individual/vital queries
worked, social queries explicitly reported unavailable, and original incompatible
engine fingerprints were retained. This complements, rather than substitutes for,
the generated legacy fixtures in the automated suite.

- The new world was concluded after verification. Every mixed event row and the
  final checkpoint remained identical, resume was refused and all seven new query
  commands still worked without simulation startup.
- No rules, RNG operations, checkpoint-v8 fields, cognitive/social/demographic
  algorithms, dependencies, desktop/server functionality or workflows changed.
  Engine-file changes are observer hooks and focused tests.
- Native local execution and process termination were tested; Windows/MSI, actual
  power loss, physical filesystem exhaustion and network filesystems were not.
- No million-person/millennial scalability claim, controlled archive-overhead
  benchmark, peak-RSS measurement or WASM runtime test. Query timings include
  process startup and use uncontrolled filesystem caches; other tests can overlap.
- The scope is the autonomous CLI. External commands, all individual violence,
  continuous relationship strength and pre-observation history are not fully
  captured. No subjective fact is promoted to objective truth.
- These are local results. GitHub checks for this PR must be read separately; the
  successful prerequisite main pipeline is not evidence that the new PR CI passed.

Machine-readable evidence: [social-history-results.json](social-history-results.json).
