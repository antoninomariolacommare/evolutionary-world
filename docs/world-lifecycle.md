# World lifecycle (phase 2.2)

Each world is an independent experiment tied to its recorded engine fingerprint.
An engine update starts a new world, even when the seed is reused. This module
never migrates an active simulation between incompatible engines, edits recorded
engine IDs, or changes checkpoint v8, RNG or simulation rules.

## Commands and states

```sh
cargo build --release --locked -p headless
# Independent directory and identity for every new experiment.
target/release/headless history create /data/world-A --seed 42 --ticks 6000
target/release/headless history status /data/world-A
target/release/headless history resume /data/world-A --ticks 6100
target/release/headless history conclude /data/world-A --reason 'Experiment completed before engine upgrade'
target/release/headless history status /data/world-A
# These queries also work after conclusion and with a different engine build.
target/release/headless history individuals /data/world-A --limit 20
target/release/headless history person /data/world-A --id PERSON_ID
target/release/headless history events /data/world-A --individual PERSON_ID --limit 20
target/release/headless history children /data/world-A --id PERSON_ID --limit 20
# A later engine uses another directory, without replacing world-A.
target/release/headless history create /data/world-B --seed 42 --ticks 6000
```

Only `status` and `conclude --reason TEXT` are new commands. Normal headless
execution and the existing history query cursors are unchanged. There is no
separate suspension command: reaching the requested tick publishes a coordinated
checkpoint and releases the existing writer lock on exit.

| State | Meaning |
| --- | --- |
| `ACTIVE` | A process holds the exclusive archive writer lease, including recovery/checkpoint work. Another process cannot conclude or resume it. |
| `SUSPENDED` | No writer owns the archive and no permanent conclusion exists. Resume still requires a compatible engine and valid coordinated checkpoint. |
| `CONCLUDED` | A durable, immutable conclusion has committed. Resume and additional historical batches are refused. Read-only queries remain available. |

`ACTIVE` is derived from the existing OS lock, not a stale database flag or a PID.
A crash or reboot releases that lock and leaves the world suspended. `status`
takes a shared lease where available and reads a SQLite snapshot; it is a
point-in-time report, not a promise that no writer will start afterwards.
`engine_matches` is separate from lifecycle state. A suspended world belonging
to another engine is still suspended, but this executable cannot resume it.
An incomplete initialization with no valid checkpoint remains an error, not a
concluded world or an automatically recreated experiment.

## Preserved metadata and format

The SQLite archive format becomes **2**, independently of checkpoint schema **8**.
The additive `lifecycle` table has one row containing `initial_json` and nullable
`conclusion_json`. Existing identity, event, genealogy, batch, checkpoint and
legacy `memories` tables are retained. SQL triggers prevent reopening/deleting a
conclusion or inserting batches afterwards. There is no simulation death event
for conclusion; living inhabitants remain alive in the final checkpoint.

The existing `archive_meta` retains world/timeline IDs, original engine fingerprint,
start tick and coverage origin. New worlds also capture seed (including zero),
engine package version, population limit, physics snapshot and observation tick
when observation starts. For an imported v8 world, this describes the observed
configuration, not an invented earlier configuration.

The final record contains its own version, mandatory reason, final checkpoint
reference (tick, sequence, filename, SHA-256 and batch digest), seed, final
configuration, living population, current era and existing engine `history`
statistics. `status` returns these records together. No simulation is loaded to
read metadata, final statistics, biographies, parentage or events. Existing
statistics may include time series, so metadata size follows those existing data;
this does not load the complete SQLite event archive into RAM.

For phase 2.1 archives (format 1), read-only queries and `status` work without a
schema change. The original engine fingerprint is preserved. Initial seed,
configuration and semantic engine version were not separately recorded by 2.1;
missing initial metadata is explicitly `null`. The final v8 checkpoint still
preserves its seed, configuration and statistics. Nothing is relabelled as
historical initial information. Conclusion upgrades only the archive schema and
adds the permanent marker in the **same transaction**; it does not migrate the
simulation. Older 2.1 executables reject format 2, preventing them from resuming a
world concluded by the new preservation tool.

## Safe conclusion protocol

1. Acquire the existing exclusive writer lock; refuse an active writer.
2. Check SQLite/schema and the published checkpoint manifest, original world and
   engine identities, association, position and SHA-256. Never promote an
   unpublished prepared file.
3. If durable batches extend beyond that checkpoint, recover **only with the exact
   compatible engine**, using the existing autonomous tail verifier. Publish the
   checkpoint at the durable head; do not add an extra tick.
4. Verify all historical batch sequences, payloads, event projections and chained
   hashes, plus identity/genealogy projections and foreign keys. Iterate bounded
   batches instead of reading the entire event archive at once. Refuse corrupt or
   incomplete history.
5. Read summary fields from the verified final v8 file without constructing a
   simulation. Require checkpoint and durable head to coincide. Check the known
   initial seed against the final seed.
6. Commit the final record (and archive-format migration, if needed) with SQLite
   `synchronous=FULL`. Only this commit means `CONCLUDED`.

Before that final commit, a failure leaves a suspended, unconcluded world with
its events intact; an already published newer checkpoint is valid recovery data.
After the commit, a crash before the CLI response still leaves the world concluded.
Repeating `conclude` with the same reason returns the existing result; a different
reason is refused. Read `status` when the outcome of an interrupted command is
uncertain. Retry does not reopen, rerun or rewrite a concluded experiment.

The existing bounded checkpoint-generation retention remains in force during
ordinary publication. Conclusion does not delete historical events, individuals,
relationships or legacy memories, reset the simulation or move the archive.
Final and previous coordinated files remain in the same directory.

## Updating the engine, including phase 2.1 worlds

Keep the **original executable** and its compatible environment until its world
has been concluded. Before installing an incompatible engine:

1. Stop the original writer and inspect the world with `history status`.
2. With its compatible phase 2.2 executable, run `history conclude` and verify
   `CONCLUDED`. This can recover an interrupted autonomous tail before sealing.
3. Back up the entire closed archive directory, including any SQLite WAL files.
4. Install the new engine and create a new world in a new directory. Reusing the
   seed does not reuse world/timeline IDs or the SQLite database.

A phase 2.1 executable has no conclusion command. Use that **original 2.1 binary**
to resume to the durable tick shown by the new `status` command (or a deliberately
chosen later tick). Its normal successful exit writes the coordinated v8 file.
Then use the new tool's `history conclude`: if the published checkpoint already
matches the durable head, sealing is a preservation-only operation and needs no
engine execution. The old engine ID is retained, not aliased to the new one.

If the old archive still has an uncheckpointed durable tail and only an
incompatible executable is available, conclusion and resume fail explicitly.
Keep every file and obtain the original executable/environment. There is no
force flag, relabelling, truncation, simulated-death fallback or new-engine replay.
An incompatible engine can seal an already coordinated pair, **never recover its
missing state**. Read-only historical queries remain available in either case.

## Engine identity and implementation boundaries

The new fingerprint uses sim-core sources/manifest, Cargo.lock, compiler, target,
profile, flags and serial/parallel flavor. It excludes world-history and headless
query/tool sources. Thus a tool-only source update need not end a world. Changes
to compiler/build settings or any lockfile dependency remain conservatively
incompatible. The fingerprint algorithm has a new domain; phase 2.1 fingerprints
are never rewritten or treated as automatically compatible, even with the same
semantic package version. The engine version alone is not sufficient for resume.

The existing server `world_archive` reset/snapshot mechanism is intentionally not
used here: it mutates/resets the server simulation and has a different metadata
contract. Its SQLite `memories` infrastructure and the archive's existing writer,
reader, transactions, manifests and recovery are retained. No server or desktop
integration is introduced.

Changed implementation files are limited to `crates/world-history/`, the headless
history dispatcher and documentation. The new lifecycle module/schema/tests reuse
Store, Session and checkpoint validation. No sim-core, simulation rules, v8
serializer, GUI, workflow or dependency changes are required.

## Limits

- Same supported local-filesystem durability assumptions as phase 2.1; no new
  power-loss, Windows/MSI or network-filesystem guarantees.
- Verification scans recorded batches/events and checks indexed projections, with
  bounded batch memory. Existing final history statistics and v8 restoration retain their
  previous memory costs. No long-run performance guarantee is added.
- A conclusion protects this archive's supported APIs; it is not a cryptographic
  restriction against manually editing files or loading an exported v8 file into
  an unrelated standalone process. Such a process is not continuation of this
  concluded archive.
- Archive/manifest and payload versions remain explicit. Future unknown formats
  require a compatible reader, not silent interpretation.

Executed checks and unverified cases are recorded in
[the validation report](validation/world-lifecycle.md).

[Phase 2.3 social history](social-history.md) extends new archives to format 3.
The lifecycle and same-engine continuation rules described here remain in force.
