# Saecula architecture — actual state and target

This is an integration contract, not a claim of implemented Alpha. Keep [the existing architecture guide](../ARCHITECTURE.md) for engine details, [development commands](../DEVELOPMENT.md) for toolchains and [fork CI policy](../fork-ci.md) for release safeguards.

## Existing, verified repository structure
- `crates/sim-core`: shared Rust simulation, decisions and rules; deterministic v8 checkpoints. Native/WASM support.
- `crates/world-history`: native SQLite historical archive, writer lease, atomic checkpoint/manifest, replay verification, lifecycle and read-only paginated queries. Archive formats 1–3 readable; v3 social/vital events share order and hash chain. Session owns Simulation in autonomous headless mode.
- `crates/headless`: autonomous CLI and tests. The permanent archive is integrated here, NOT yet in the desktop/server.
- `apps/server`: existing native tick loop, WebSocket/HTTP, world storage/archive, memory pressure and rollover. Its older save and memory paths are not equivalent to world-history.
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

## Existing technical contracts
[Persistence](../deterministic-persistence.md) · [Permanent history](../permanent-world-history.md) · [Lifecycle](../world-lifecycle.md) · [Social history](../social-history.md) · [Cognitive audit](../validation/cognition/Rapporto-6A.md) · [Cognitive fixes](../validation/cognition/6B1.md).

Record material changes in DECISIONS and update this page when the actual architecture changes; avoid a competing full engine guide.
