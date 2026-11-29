# Permanent world history — first native/headless slice

This document describes phase 2.1. For archive format 2, lifecycle commands and
the current engine identity contract, see [World lifecycle](world-lifecycle.md).

The checkpoint remains schema 8 and is the authoritative simulation state. History
is an observer archive: no decision, cognitive, social, demographic, resource or
animal rule reads it. This implementation does not connect the server or desktop
and does not add a UI, social-history expansion, or a general command replay system.

## Try it locally

```sh
cargo build --release --locked -p headless
# Autonomous simulation; target ticks are absolute.
target/release/headless history create /tmp/world-history --seed 42 --ticks 6000 --checkpoint-every 1000
target/release/headless history resume /tmp/world-history --ticks 6100 --save /tmp/resumed-v8.json
# Start observation of an existing v8 checkpoint, without inventing its past.
target/release/headless history create /tmp/imported-history --load /tmp/resumed-v8.json --ticks 6200
# Consult without loading a simulation or requiring the person to remain in RAM.
target/release/headless history individuals /tmp/world-history --limit 20
target/release/headless history person /tmp/world-history --id PERSON_ID
target/release/headless history events /tmp/world-history --individual PERSON_ID --limit 20
target/release/headless history events /tmp/world-history --after-seq 100 --after-ordinal 3 --limit 20
target/release/headless history children /tmp/world-history --id PERSON_ID --after-id LAST_CHILD_ID --limit 20
```

`history --help` lists supported options. Cursors are exclusive; take the last ID,
or `(sequence, ordinal)`, from the returned page. Continue until an empty page:
pages can also end at the byte limit. Parents plus paginated children support
walking a genealogy without materializing the entire family tree. The person
query returns the **initial observation**, not an invented complete biography;
the events query gives subsequent recorded lifecycle transitions.

Normal headless commands keep their prior behavior. Archived mode requires an
explicit `create` or `resume`, rejects unknown/duplicate options, and excludes
summoned wolves, player commands, sweeps and adaptive memory pressure. Resume
cannot roll back to a requested older target or fork an existing timeline. Copying
an archive makes a replica with the same identity, not a new experimental branch.
Do not independently advance replicas and then combine their databases.

## Data flow and source coverage

`sim-core::history` emits versioned `Observation` values at existing serial mutation
points. The scoped thread-local collector is enabled only around the calling
operation. It is discarded on return or unwinding, is absent from checkpoint v8,
and makes no RNG calls. It must never be used around multiple worlds at once or
from Rayon workers; decisions still join before the lifecycle hooks run. Nested
collection is rejected. The reusable `world-history` crate owns SQLite and a
private `Simulation` in `Session`, preventing unrecorded mutations through that API.

| Event | Source |
| --- | --- |
| `IndividualObserved` | Initial census, newly spawned arrivals and pending children at conception |
| `IndividualBorn` | `growth::deliver_births`, immediately after actual delivery |
| `PregnancyEnded` | Explicit pending-birth cancellation |
| `IndividualDied` | Organism mortality and `fall_in_battle` |
| `IndividualRevived` | Existing `revive_near` transition |

Revival observations are tested at the engine level; the first autonomous CLI does
not accept the external command that causes a revival. Death/revival may repeat
for one ID. A pending embryo is not a dead person. `engine_birth_tick` is retained
as a source field, not interpreted as delivery time. Parent IDs come from the
child record, not from the mother's current partner. Existing founders and dead
bodies are observations only: no past birth/death events are synthesized.

Each payload has a version, tick, kind, source, subject identity, parent IDs,
lineage, generation, observed life status, location and optional reason. Unknown
parents remain unknown. The archive does not copy subjective memories or use
retained text logs as an authoritative source of births/deaths.

## SQLite contract

`world.sqlite` uses bundled `rusqlite`, WAL, `synchronous=FULL`, foreign keys, an
8 MiB writer page-cache target and periodic WAL checkpoints. A process-lifetime
exclusive OS file lock permits one archive writer. Readers use read-only SQLite
connections and bounded pages; they do not acquire the simulation or writer lock.

`PRAGMA user_version=1` is independent of checkpoint v8. Version-zero migration
accepts an empty database or the existing legacy `memories` table and adds history
tables transactionally. It never rewrites legacy memories, deduplicates them or
claims they are complete. Unknown/future schemas are refused.

| Table | Purpose |
| --- | --- |
| `archive_meta` | World/timeline identity, engine identity, start tick, coverage origin |
| `batches` | Consecutive operations, including empty ticks, event count and chained SHA-256 |
| `events` | Immutable payloads, primary key `(seq, ordinal)`, subject/tick indices |
| `individuals` | Initial identity observation indexed by stable organism ID |
| `parentage` | Mother/father edges, indexed in both query directions |
| `checkpoints` | Generation filename, tick, sequence, checkpoint SHA-256, batch digest |

A globally qualified event ID is `(world_id, timeline_id, seq, ordinal)`. The CLI
returns the world/timeline namespace with each page. IDs use no simulation RNG.
An identical batch retry checks count, hash and exact payloads and writes nothing.
A conflicting retry or parentage is a divergence. Reuse of an already observed
engine individual ID is rejected rather than silently merging two lives. SQL triggers forbid event
updates/deletions. Every batch and its genealogy projections commit together.

## Checkpoints, interruptions and durability

1. Commit the completed autonomous tick and its observations in one FULL SQLite
   transaction. Only then does `Session::step` report success.
2. At the same boundary, write a standard v8 checkpoint through the existing
   synchronized temporary-file/rename writer, then hash the actual file bytes.
3. Associate the immutable generation with the committed batch in SQLite.
4. Synchronize and atomically replace `manifest.json` (version 1), retaining a
   previous manifest and checkpoint references before replacing the pointer.

Published manifests retain a bounded set of up to three checkpoint generations;
unreferenced generations are removed after publication. Checkpoint association
rows remain as history metadata. `world.save` and the server's `_live` marker are
not repurposed. `--save` exports an ordinary v8 checkpoint outside the archive;
that export alone does not include history.

On resume, verify schema, engine, world/timeline identity, batch continuity,
checkpoint association and SHA-256 before strict v8 restoration. A corrupt or
missing latest checkpoint may fall back to a previous verified published pair.
An incompatible identity/version is an error. Never promote an unpublished
prepared checkpoint just because its tick is newer.

SQLite may be ahead of the checkpoint after an interruption. Resume re-executes
only the autonomous tail, verifying every already committed batch and payload.
No confirmed events are deleted or duplicated. A failed transaction is replayed
as a new tick after recovery. Divergence aborts before appending new history.
This narrow tail recovery is not replay of arbitrary server/player input.

A write, capacity or checkpoint error poisons the session: it cannot step or save
again. Drop it and resume after addressing the storage problem. Initialization
is successful only after the first coordinated checkpoint is published; an
interrupted initialization with no valid pair is refused and left intact for
inspection. There is no silent fresh-world fallback or overwrite on `create`.

Engine identity fingerprints sim-core/history sources, Cargo.lock, compiler,
target, profile, compiler flags and serial/parallel execution flavor. Resume with
a different build is deliberately refused; read-only historical queries remain
available. Existing archives are not automatically upgraded across engine changes.

## Resource boundaries and remaining limits

- Observation batches: at most 65,536 events and 16 MiB serialized payload; each
  event at most 1 MiB. Overflow fails explicitly. No background unbounded queue.
- Query pages: at most 1,000 rows and 16 MiB of event/identity payload. No full
  archive scan is materialized in RAM. SQLite cache values are targets, not a
  hard total-process memory limit.
- Whole-world checkpoints retain their existing serialization/restore memory cost.
  Existing headless pending-memory-flush queues and annual aggregates are not
  changed by this slice and can still grow. Long-run total RSS is not guaranteed
  constant. Storage grows with recorded history; no automatic event deletion.
- Durability assumes SQLite and the filesystem honor sync/atomic replacement.
  Parent-directory synchronization is performed on Unix. Windows/MSI behavior,
  actual power loss, network filesystems and damaged storage require separate tests.
- No server watchdog equivalence claim: the new mode deliberately excludes that
  external policy. Desktop, server, WASM, online services and GUI are outside scope.
- For backup, stop the writer cleanly and copy the **entire archive directory**,
  including any SQLite WAL files. Do not copy only the live `world.sqlite` file.

Actual checks and measurements for this implementation are reported separately in
`docs/validation/permanent-world-history.md` and in its pull request.

The subsequent [social-history module](social-history.md) adds versioned social
and community observations for new archives while retaining read access to these
original vital histories.
