# Social and community history (phase 2.3 / roadmap 5)

The observer now records existing social transitions alongside vital history. It
never supplies information to simulation decisions, changes social rules, draws
random numbers, or adds checkpoint fields. This phase supports autonomous local
headless sessions; desktop integration and external command replay are out of scope.

## Architecture and versions

`sim-core/src/history/social.rs` defines structured observations with a protocol,
payload version, tick, kind, source, evidence classification, participants with
roles, community IDs with roles, and event-specific data. Hooks run at existing
serial mutation points after parallel decisions join. The scoped collector retains
operation order; it must not be called from unordered Rayon workers.

`RecordedEvent` wraps vital or social observations without changing the serialized
vital payload. Both use one bounded collector, one SQLite writer, one transaction
per tick, and the existing batch hash chain. Positions `(sequence, ordinal)` are
unique across both tables within a world/timeline. A tick with no observations is
still a durable batch. Retries compare the complete ordered payload stream.

| Version axis | Current value | Meaning |
| --- | --- | --- |
| Checkpoint | 8, unchanged | Complete authoritative simulation state and RNG |
| SQLite archive | 3 | Adds `social_events`, `social_parties`, `communities` |
| Vital payload | 1, unchanged | Existing individual lifecycle observations |
| Social payload | `protocol: social`, `payload_version: 1` | Structured social observations |
| Engine identity | Existing build fingerprint | Same-engine resume/replay requirement, independent of archive/payload versions |

`social_events` is immutable source history. `social_parties` indexes each actual
participant ID, scope and role. `communities` retains the first recorded reference
to each community, including those later extinct. Indexes support subject/cursor,
kind and tick lookup. `Store::rebuild_social_projections()` reconstructs only these
derived tables from immutable payloads in a transaction under the writer lease;
it refuses concluded archives. There is no repair CLI and no payload rewriting.
Conclusion checks the projections against the source stream as well as its hashes.

Formats 1 and 2 remain readable. Social queries return an empty page with
`social_history_available: false`, which means **not recorded**, not “no social
history occurred.” Reading does not upgrade old archives, change their fingerprints,
or reopen concluded worlds. No format-3 migration or backfill is performed. The
phase-2.2 explicit conclusion path may still seal an aligned format-1 archive as
format 2; incompatible durable tails require the original engine first.

The new observation hooks change the engine fingerprint conservatively. Existing
worlds must be completed using their original engine before starting a distinct
world with this build. See [world lifecycle](world-lifecycle.md).

## Coverage matrix

Sources below are modules under `crates/sim-core/src`; paths within `sim`
are abbreviated. IDs come from source state; labels, if retained, are annotations
rather than identity keys.

| Observation | Source and registration point | Evidence and coverage limits |
| --- | --- | --- |
| `CommunityObserved`, `PartnerObserved`, `GovernmentObserved`, `TreatyObserved`, `BattleObserved` | `history/social.rs::baseline`, at the initial observation boundary | Observed state, not invented formation dates. Partner pointers are directed and can therefore produce two initial observations for a mutual pair. Only state still retained at the boundary is known. |
| `FriendshipObserved`, `FriendshipAcknowledged` | Initial retained friend maps; `organism/organism/state.rs::add_friend` after actual insertion | Subjective, directed acknowledgement. Capacity eviction/pruning emits no termination. Re-acknowledgement after forgetting is a new subjective record, not proof of a new objective friendship. |
| `UnionFormed` | `organism_tick/pairing.rs` after both partner links; `agents/spawn.rs` after both arriving-couple links | Actual link formation. No inference from a ceremony. External `marry` commands are outside archived autonomous sessions. |
| `UnionEnded` | `moments/relationships.rs` separation; `organism_tick/mortality.rs` widow cleanup; `organism_tick/routines.rs` unavailable-partner cleanup | Actual removal of the recorded partner link. An unavailable partner is not asserted dead. Sources distinguish causes. Initial asymmetric pointers are not repaired by the observer. |
| `WeddingCelebrated` | `moments/relationships.rs::tick_weddings`, the existing ceremony branch | Ceremony only; it can occur after formation of the union. |
| `InterpersonalConflict`, `Reconciliation` | `moments/relationships.rs`, after existing argument/reconciliation mutations | Actual selected interactions. Not a complete log of attacks, thefts or every continuous trust/attitude delta. |
| `GrudgeReinterpreted` | `moments/relationships.rs::tick_grudge_recall`, only when remembered grudge is healed | Subjective memory change, not a second objective reconciliation. |
| `MembershipObserved`, `MembershipInactive` | `history.rs::emit`/`social::vital_context`, beside observed/born/revived/dead vital events | Current `lineage_id` affiliation context. `MembershipInactive` accompanies a real death; it is not another death event. No parentage fields change. |
| `MembershipChanged` | `agents/spawn.rs::fork_new_tribe` and `society/refugees.rs`, at actual reassignment | From/to community IDs, independent of biological genealogy. Marriage diplomacy does not imply a community merger. External regroup/blessing commands excluded. |
| `CommunityFormed`, `CommunitySplit` | `simulation/tribe_chronicle.rs::chronicle`, existing arrival/split calls | Existing arrivals/forks, with related community ID. Initial communities use observed-state census. No unsupported merger event is invented. |
| `CommunityExtinct` | `simulation/lineage.rs::rebuild_lineage_aggregates` → `record_extinction` → chronicle | No living affiliated members at rebuild; may follow departure/reassignment, not necessarily death of all former inhabitants. The source cause word remains an engine annotation. Records remain queryable. |
| `GovernmentChanged`, `LeadershipChanged` | `civ_tick/politics.rs`, `society/government.rs::transition_to`, `society/unrest.rs`, at government/office changes | Former/new leader and council IDs. Government-map removal after extinction is not a separate succession event. No event for temporary clearing of `is_leader` flags or repeated selection of unchanged office holders. External leader commands excluded. |
| `LeaderDied` | Vital death hook when the individual has a leader flag | Office context of one vital death, not a fabricated additional death. Generic `leader_died` chronicle copy is suppressed. |
| `BattleStarted`, `BattleEnded` | `tribe_chronicle.rs::chronicle_battle`; `society/warfare/battles.rs` after outcome/end tick assignment | Battle ID, sides, participants, location, scale, casualties and outcome. Mirrored raid/war chronicle entries are suppressed. End participants are those retained by the engine; consult start for original roster. No per-blow or withdrawal stream. |
| `TreatyEstablished`, `TreatyRenewed`, `TreatyBroken`, `TreatyExpired`, `HostilitiesDeclared` | `society/warfare/treaties.rs` establishment, declaration, expiry paths | Actual source operations. Unchanged renewals emit nothing. Expiry observation tick can follow stored deadline. Malformed/duplicate treaty cleanup is not interpreted as a social transition. |
| `EraChanged`, `CommunityChronicle` | `tribe_chronicle.rs`, existing era and other meaningful entries (e.g. famine, craft) before bounded cache insertion | Community IDs plus existing word/place. No parsing of prose to invent participants or causes. Not every transient UI/world notification is archived. |

Evidence is explicitly `observed_state`, `state_transition`, or
`subjective_record`. Facts about a stored subjective record do not establish the
truth of its interpretation. Vital death, affiliation inactivity and office loss
are different facets with the same subject/source/tick; queries must not count
all three as separate deaths. Generic battle/death chronicle copies are filtered
at collection rather than deduplicated by text later.

## Bounded queries

Build with `cargo build --release --locked -p headless`. Existing create, resume,
status, conclude, person, events and genealogy commands remain available. `events`
continues to return vital events; `social` returns the new social stream.

```sh
BIN=target/release/headless
$BIN history create /data/world-social --seed 42 --ticks 6000
$BIN history social /data/world-social --individual PERSON_ID --limit 20
$BIN history shared /data/world-social --first PERSON_A --second PERSON_B --limit 20
$BIN history memberships /data/world-social --individual PERSON_ID --limit 20
$BIN history communities /data/world-social --limit 20
$BIN history community /data/world-social --id COMMUNITY_ID --limit 20
$BIN history between /data/world-social --first COMMUNITY_A --second COMMUNITY_B --limit 20
$BIN history conflicts /data/world-social --community COMMUNITY_ID --limit 20
# Continue after the final row's sequence and ordinal; both fields are required.
$BIN history social /data/world-social --individual PERSON_ID --after-seq 120 --after-ordinal 3 --limit 20
$BIN history communities /data/world-social --after-id COMMUNITY_ID --limit 20
```

`social` without an individual lists all social observations; `conflicts` without
a community lists all documented battles/hostilities/treaties. Shared-event
queries require both IDs in the same event, not inferred indirect relationships.
`communities` is an ID catalogue with first-reference positions, not a claim that
all entries are currently alive. All queries work after permanent conclusion and
without running the simulation, including people removed from RAM.

Pages are limited to 1–1000 rows and social payload output to 16 MiB, with a 1 MiB
per-event limit. A page may contain fewer than the requested limit; continue until
empty. Multiple roles for the same participant do not duplicate an event. The
collector shares the original limits of 65,536 events and 16 MiB per operation;
social observations additionally allow at most 4,096 participants, 4,096-byte IDs
and 128-byte roles. Overflow fails the session explicitly rather than committing
partial history. Transient serialization and caller-owned source state also use
memory: these limits are not a claim of constant process RSS.

## Checkpoint coherence and failure behavior

The existing protocol is unchanged: immutable v8 checkpoint generations, atomic
manifest publication, SQLite durability and verified batch digests. Social and
vital events commit together. On an interruption, same-engine autonomous replay
checks every durable tail batch including the new social payloads. An identical
retry adds nothing; mismatched data refuses continuation. A failed observer/write
poisons that session and forbids checkpoint publication; restart from durable
storage instead of continuing the mutated in-memory state.

Concluding a world verifies both streams and their projections before committing
the permanent conclusion. It neither creates social transitions nor kills living
inhabitants. Old archives remain independent; no online service is required.

## Limits and follow-up boundaries

This is a selective observation protocol, not a full account of every mental
experience or interpersonal interaction. Pre-observation events are unknown;
bounded engine memories and chronicle entries cannot reconstruct already lost
history. Continuous relationship strengths are not sampled as a new scientific
signal. No friendship-termination rule is invented where the engine has none.

Disk growth remains cumulative. There is one transaction and hash-chain position
per tick, including empty ticks. Checkpoint retention is the existing policy.
Resume/conclusion verification costs can grow with history; measurements on one
small local population do not establish million-person or millennial performance.
No compaction, archival deletion, asynchronous lossy queue or UI is introduced.

See [validation results](validation/social-history.md) for actual tests, natural
observations, targeted rare-event scenarios and measured query costs.
