# Saecula architecture — actual state and target

This is an integration contract, not a claim of implemented Alpha. Keep [the existing architecture guide](../ARCHITECTURE.md) for engine details, [development commands](../DEVELOPMENT.md) for toolchains and [fork CI policy](../fork-ci.md) for release safeguards.

## Existing, verified repository structure
- `crates/sim-core`: shared Rust simulation, decisions and rules; deterministic v8 checkpoints. Native/WASM support.
- `crates/world-history`: native SQLite historical archive, writer lease, atomic checkpoint/manifest, replay verification, lifecycle and read-only paginated queries. Archive formats 1–3 readable; v3 social/vital events share order and hash chain. Session owns Simulation in autonomous headless mode.
- `crates/headless`: autonomous CLI, archive queries and permanent conclusion.
- `apps/server`: the opt-in `--archive` mode runs a `world-history::Session` with its own loopback API. The inherited WebSocket server keeps its existing save and memory paths.
- `apps/desktop`: `dev:archive` attaches a separate Saecula observer to the running archive API. It uses the existing map and a restricted IPC bridge for frames, runtime controls and census pages. The ordinary `dev` script starts the inherited application.
- `apps/web`: React/WebGL observer plus browser WASM runtime.
- `apps/desktop`: Electron main/preload, native server launcher, UI and installer configuration; still inherited upstream product configuration.

## Alpha target and ownership
```
Electron / React observer (read frames, query history, lifecycle controls)
                    |
          versioned local API / IPC
                    |
       native runtime: one authoritative world
                    |
        world-history session / writer lease
           |                         |
       sim-core                 SQLite + checkpoints
                                     |
                       read-only historic queries
```
Core and Desktop agree contract before parallel implementation:
- Native runtime owns tick loop, speed/pause, graceful suspend, checkpoint and lifecycle operations. Prefer extending the existing runtime with world-history rather than maintaining an independent second simulation or dual-writer save pipeline. Refactor Session access only as needed: expose bounded read snapshots and explicit operations without leaking mutable Simulation access or bypassing the commit boundary.
- UI consumes the authoritative native state; no hidden browser WASM world in native observer mode. Browser/legacy mode may remain separately supported if isolated and accurately labeled. A local world catalog tracks independent directories and identities; status is grounded in writer/lifecycle state, not just UI flags.
- Read history with bounded pagination, including individuals absent from RAM and old formats. Missing historical data is not an empty factual history. Keep IDs opaque and world-scoped; use sequence/ordinal for ordering.
- Run process independently of observer window; explicit stop/suspend, recover on restart. A crash or failed durable write must not silently continue with inconsistent state. No unsupported divine/external world mutation or background cognitive trimming outside recorded deterministic rules. Do not enable commands until their authoritative recording/replay semantics are implemented.
- Keep objective archive, subjective memory and authoritative checkpoint separate. Old engine identity and archives remain unchanged. Preserve compatible binary/environment where recovery requires it; do not promise automatic sealing of a durable tail with a mismatched binary. Require compatible recovery or block update. Aligned old archives may be concluded only through verified supported lifecycle APIs.
- Bind observer server to loopback by default; validate path/ID inputs, prevent directory traversal, restrict renderer IPC/API privileges, and keep local secrets and archives out of logs and telemetry. A local API must not be writable by arbitrary websites. Disable inherited external update/analytics/deployment paths where applicable.
- Packaging: adapt existing Electron builder and native binary bundling, create a fork-specific Windows CI artifact path without re-enabling upstream publishing. Test installed/portable product, not only dev server. Actual Windows user-data path, update strategy, API schema and runtime process ownership must be documented when implemented.

## Local archive API in development

On the QA branch, catalog metadata pins the native world ID. Legacy entries bind on first successful seed-consistent inspection. This changes only local catalog metadata. See [identity limits](QA-MSI.md).

The packaged observer opens its catalog by default. Electron stores named worlds under `%APPDATA%/Saecula/world-catalog/<uuid>/archive`. Display names do not form paths. The main process launches detached native writers, records connection metadata in the private profile, and reconnects using an authenticated loopback status request. Closing the window does not stop a writer. Read-only processes expire after inactivity. The renderer receives only scoped IPC methods and display data.

`archive-engines` keeps a content-addressed copy of each executable used to create a managed world. The native archive identity controls compatibility. An incompatible world can be read without a writer and can be sealed by the current executable if its durable state is aligned. Tail recovery uses a retained executable only after verifying its checksum and archive engine compatibility. Creating new worlds across an incompatible transition requires concluding the earlier managed worlds first.

Start `simulation-rs --archive create <new-directory> <u64-seed>` or `simulation-rs --archive resume <directory>`. Create requires an existing parent and reserves a new directory. Use `--archive observe <directory>` to serve historical reads without acquiring a writer, including for concluded worlds. The server prints its loopback URL when ready. Set `SAECULA_ARCHIVE_TOKEN` to 32 random bytes encoded as hex and pass `Authorization: Bearer <token>` on every API request. `SAECULA_ARCHIVE_PORT` is optional and defaults to an OS-assigned port. The API accepts no paths and serves no cross-origin browser clients. The Electron main process holds the token and the renderer can call only the observer preload methods.

| Route under `/saecula/v1` | Result |
|---|---|
| `GET /status` | World and timeline identity, archive schema, engine compatibility, provenance and durable position. The top-level `seed` uses a decimal string to preserve the full `u64` value in JavaScript. |
| `GET /snapshot` | Full binary frame in the renderer's existing transport codec. Returns 409 when the process holds no active session. |
| `GET /individuals?after=<id>&limit=<n>` | Historical census page ordered by ID. The limit defaults to 50 and accepts 1–100. Use `origin` and `start_tick` from `/status` to display archival coverage. |
| `GET /individuals/{id}` | First recorded observation and recorded parent links. A missing individual returns `null`. |
| `GET /individuals/{id}/live` | Timestamped needs, personality, memories and relations for a living individual in the active session. Returns `null` when the individual is not currently observable. |
| `GET /individuals/{id}/children?after=<id>&limit=<n>` | Recorded child IDs ordered by ID, with the same page limits as the census. |
| `GET /individuals/{id}/events?domain=<vital-or-social>&limit=<n>` | Events ordered by `(sequence, ordinal)`. Supply both `after_sequence` and `after_ordinal` to fetch the next page. `available: false` indicates an archive without social history support. An empty page with `available: true` means there were no more matching observations. |
| `GET /communities` | Historical community IDs, bounded and ordered by ID. The response indicates whether the archive supports social history. |
| `GET /communities/{id}/events` | Recorded social events and participants. Use `conflicts=true` for the conflict view and the same sequence/ordinal cursor as individual events. |
| `GET /runtime` | Whether this process holds the session, plus pause state and speed. |
| `POST /runtime` | `{"control":"pause"}`, `{"control":"resume"}` or `{"control":"speed","mult":2}`. Resume here unpauses the live session. |
| `POST /suspend` | Publishes the complete checkpoint and releases the writer lease. The process keeps serving historical reads. Start a new `--archive resume` process to reacquire the writer. Ctrl-C checkpoints and stops an active process. |
| `POST /stop` | Checkpoints any active session, releases its writer and shuts down the local API after the HTTP response. Existing read-only sessions stop without writing. |

Only `Session::step` advances the simulation. A failed tick or periodic checkpoint stops the writer. A failed suspend releases the session and reports failure, leaving the durable archive available for exact-engine recovery. The existing headless `history conclude` command can seal a suspended archive. This development API does not expose a world catalog or mutate historical data.

## Existing technical contracts
[Persistence](../deterministic-persistence.md) · [Permanent history](../permanent-world-history.md) · [Lifecycle](../world-lifecycle.md) · [Social history](../social-history.md) · [Cognitive audit](../validation/cognition/Rapporto-6A.md) · [Cognitive fixes](../validation/cognition/6B1.md).

Record material changes in DECISIONS and update this page when the actual architecture changes; avoid a competing full engine guide.
