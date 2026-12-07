# Independent Windows QA · 7 December 2026

## Recommendation

Integrate the QA branch into draft PR #7 before owner acceptance. The original ZIP can permanently conclude the wrong world. Use the QA ZIP. No further P0 reproduced in the tested scenarios. No release or acceptance decision was made.

| Item | Evidence |
|---|---|
| Base | `080edb533ec9fa2041af84e5a1a88b6184ba63c2`, Windows source `c0469bd7`, original ZIP SHA-256 verified against STATUS |
| QA | `codex/saecula-qa`, fix and package source `04bd10c1`, additional regression tests `361e35f3` |
| Local portable ZIP | `apps/desktop/out/saecula-alpha/Saecula-Windows-x64.zip` in the QA worktree, 170065282 bytes, SHA-256 `2886d4380a39e475b18e21d5d4bbff7c54831cf6b2e50d0de15afd150568e840` |
| Environment | MSI, Windows x64 build 26300, Node 24.22.3, Electron 45.2.3, engine `6d3ad889d5fa45c1116cae23fe063bb7c91aa7d71c9714e3d7ded199240bdbd4:parallel` |

Extract the entire ZIP and launch Saecula.exe. Use [Windows guidance](WINDOWS-PREVIEW.md). Keep the ZIP local. Suspend writers before backing up the profile, retained engines and any linked directories.

## A04 wrong-world conclusion

Two suspended worlds A and B had the same seed. After importing A, parking its folder and putting B at that path, concluding A left A suspended and B permanently concluded. The original catalog trusted the path. The fix records native world identity on create/import and verifies it on status, open, resume and conclusion. A mismatch disables access and asks for restoration. The packaged test swaps folders while confirmation is visible, checks the refusal, restores the original, concludes it and reads its history.

Older catalogs have no saved identity. Before first opening the updated app, verify linked paths against backups. First successful inspection binds an older entry using the recorded seed as a consistency check. A same-seed substitution predating that first binding cannot be detected. Do not move folders during operations. The desktop check cannot protect against concurrent hostile filesystem changes between verification and native access, or distinguish divergent copies retaining the same world ID. No archive schema, simulation or RNG change. Rolling back the executable loses this protection. Restore the intended directory on mismatch and retain both archives.

## T10 on the original packaged build

Seed 42, default speed, fresh temporary profile, 07:51:20–08:52:04 UTC. The monotonic interval was 3645.42 s. All 120 samples advanced, including 19 with Electron closed. The observer reconnected to the same writer. [Measurements](qa-msi-samples.json) omit paths, credentials and process IDs. Null UI latency means Electron was closed.

| Measurement | Result |
|---|---|
| Durable progress | Tick 4 to 32958, 9.04 ticks/s overall. Clean suspension at 32964 |
| Writer CPU | 739.58 CPU seconds over the interval, about 20.3% of one logical core |
| Working set | Writer 33.8 to 201.4 MB, peak 207.0 MB. Sampled process sum peaked at 1255.2 MB and may double-count shared pages |
| Storage | Archive files 8.69 to 104.48 MB, sampled peak 148.54 MB. Minimum free volume space 359.79 GB |
| API | Status plus 25-person census median 11.43 ms, p95 28.26 ms, max 547.48 ms |
| UI | 101 successful renderer runtime IPC and canvas-presence probes. Median 2.22 ms, p95 103.64 ms, max 975.57 ms on startup. This does not measure frame rate or input-to-paint latency |
| History | 120 initial observations. Final database had 861 individual records, 616 birth events, 417 deaths and 32965 batches through tick 32964. Counts describe recorded history |
| Recovery | SQLite integrity check returned ok and foreign key check returned no rows on a suspended copy. QA catalog and packaged engine resumed that copy and concluded it at tick 32989. Original test archive stayed suspended |

Sampling was roughly every 31 s on a shared machine. Peaks between samples are unknown. Memory growth warrants longer multi-world measurement under R01. A single hour cannot establish a leak or a steady-state bound.

## Review and regression coverage

- Examined native loopback binding, bearer middleware, writer loop, checkpoint errors and conclusion, catalog path and engine checks, preload, sender restrictions and confirmation UI. Electron enables sandbox and context isolation, disables Node integration, denies permissions and new windows, restricts IPC to the observer main frame and installs the offline CSP. Packaged runs used a dead Chromium proxy for remote traffic. No machine-wide network trace or hostile local-account audit was performed.
- Both packages passed catalog lifecycle smoke. The QA run used two extractions, maximum u64 seed, background continuation, pause/speed, live person and community inspection, suspension, resume, stop, replacement refusal, permanent conclusion and historical reads. Automated UI coverage does not establish accessibility or visual polish.
- Native smoke passed writer exclusion, unauthorized mutation refusal, malformed pagination, concluded resume refusal, forced termination and exact checkpoint SHA and batch digest against a continuous reference at tick 10. The added fault replaces the disposable checkpoint directory with a file. Suspend returned HTTP 500, released the session, and recovery succeeded after restoration. No physical disk was filled.
- Identity regression failed on the original and passed on QA, including managed and linked worlds. QA also checks legacy binding, wrong seed refusal and padded seeds. Incompatible-engine smoke passed refusal, missing original and recovery with the verified original at tick 4.
- Reused prior historical fixtures, cognition, parity and build evidence in STATUS. Confirmed the [Windows job](https://github.com/antoninomariolacommare/evolutionary-world/actions/runs/47758102930) succeeded on c0469bd7. These are inherited results. The hour was run once on the original ZIP. The rebuilt package passed targeted regressions. Its native executable is byte-identical and only main/saecula-catalog.js changed among 218 packaged dist files.

## Reproduction

Use TESTING.md prerequisites, disposable profiles and two fresh ZIP extractions. For the incremental MSI build, reuse the unchanged renderer output and both native binaries from the candidate, compile desktop TypeScript and run electron-builder from apps/desktop with `--config electron-builder.saecula.yml --publish never --win --x64`. The normal full build uses `pack:saecula:win`.

```powershell
node apps/desktop/node_modules/typescript/bin/tsc -p apps/desktop
node scripts/saecula-runtime-smoke.cjs
node scripts/saecula-identity-smoke.cjs
node scripts/saecula-update-smoke.cjs
node scripts/saecula-catalog-smoke.cjs target/qa-one target/qa-two
node scripts/saecula-catalog-smoke.cjs target/qa-one --endurance > target/soak.jsonl
```

The update smoke also accepts explicit original and incompatible executable paths, as used on MSI. Endurance needs Windows PowerShell, CIM and Node with node:sqlite. Keep the computer awake and leave the test window under script control. The original endurance harness was subsequently tightened to require native process metrics. Raw logs and profiles stay local.
