# Test and delivery policy

Use [existing development commands](../DEVELOPMENT.md), [fork CI](../fork-ci.md) and the existing harnesses. Tests protect the product; they are not a deliverable in place of it. Run targeted tests during iteration, full relevant checks on the integration candidate; reuse CI rather than rerunning identical expensive suites without reason. Never mark skipped or cached checks as a fresh execution.

## Required Alpha acceptance
Record build SHA, engine identity, environment, commands, actual results and artifacts. QA should independently attempt to break the integrated product, not merely read implementation reports.

| ID | Scenario | Expected outcome |
|---|---|---|
| T01 | Start packaged Windows build on clean supported environment, offline | Saecula opens; bundled native runtime starts; no upstream account/network required |
| T02 | Create two named worlds, select one, observe map and change speed | Distinct directories/identity, accurate live frames, responsive controls, one authoritative writer |
| T03 | Observe individual/community; query genealogy and social events | Real IDs and bounded pagination, current state distinguished from historical observations, unavailable history explicit |
| T04 | Close observer window with run-continuation enabled, reopen; explicitly suspend | Native process advances independently when requested; suspend publishes durable state and releases writer; no unintended orphan processes |
| T05 | Resume from suspension; compare continuous vs interrupted run at equal seed/tick | Complete checkpoint, RNG, ordered events and hashes match within same engine; observer is neutral |
| T06 | Kill process during active world; retry from durable state | Recover verified tail exactly or fail closed with actionable message; no duplicates or data loss presented as success |
| T07 | Conclude a world and reopen archive, including extinct communities and removed dead | Remains readable, cannot resume, no new events/ticks on conclusion |
| T08 | Try incompatible engine / old aligned and tail-ahead archives | No cross-engine resume or relabeling, safe original-engine recovery/closure or explicit refusal; old data retained |
| T09 | Duplicate writer, malformed request, unsafe path, unauthorized local mutation, disk/write failure | Refusal or bounded error; no silent state/DB corruption; no unsafe external network access |
| T10 | Run sustained world with observer opened/closed and archive growing | Capture ticks/s, CPU, RSS, disk, population and query responsiveness; identify limits. No unmeasured hardware claims. |
| T11 | Verify installer/portable artifact, uninstall/reinstall or explicit version change using disposable worlds | No deletion of world history by default; update path does not resume incompatible worlds |
| T12 | Cognitive regressions: PR5 controls and representative new fixes | Retain learning and identity, adaptation possible, no hidden omniscience, bounded cognitive state |

Use disposable test directories; never test destructive failures against the owner's worlds. For disk/interruption fault injection label simulated versus real failures. For native/WASM parity use existing scripts. If an intentional behavioral change shifts a trajectory, compare determinism within the new build and report old/new behavior instead of requiring old hashes. Verify no unrecorded state mutations from pressure controls or unsupported commands.

## Native archive development smoke

From the repository root, build both native executables together in Release and run the local process smoke. The script starts its own processes on loopback and uses a new directory under the OS temporary folder. It checks access control, writer exclusion, frame and census reads, pause, suspension, exact-engine resume and conclusion. It also force-terminates a disposable writer, resumes the same world and compares its checkpoint and event hashes against a continuous run at the recovered tick. This is native API evidence. The Alpha UI and packaged Windows acceptance cases require their own runs.

```powershell
cargo build --release --locked --bin simulation-rs --bin headless
node scripts/saecula-runtime-smoke.cjs
```

## Packaged catalog and incompatible-engine checks

On Windows, extract the candidate ZIP into a disposable directory and pass that directory to the UI smoke test. It opens the packaged Electron app with a fresh profile, creates two named worlds, checks live and historical inspection, closes and reopens the observer, and concludes a world. The native processes and temporary profiles used by the test are separate from the owner's catalog.

```powershell
node scripts/saecula-catalog-smoke.cjs 'C:\path\to\extracted\Saecula' 'C:\path\to\second\extraction'
pnpm --dir apps/desktop run build:main
$env:RUSTFLAGS = '--cfg saecula_qa_incompatible'
cargo build --release --locked --target-dir target/saecula-incompatible --bin simulation-rs
Remove-Item Env:RUSTFLAGS
node scripts/saecula-update-smoke.cjs
```

The second executable has a different engine fingerprint. The update test force-terminates a disposable writer, verifies incompatible resume and world creation are refused, tests refusal with the original executable unavailable, and verifies conclusion with the checksum-verified original. It confirms the durable tick and engine provenance survive conclusion.

For the catalog smoke, the optional second argument exercises reopening with another extraction of the same ZIP and the same profile. The test blocks Chromium remote requests and checks that the archive remains readable after relocation and conclusion.

## Independent Windows QA

See [MSI results and commands](QA-MSI.md) for the identity regression, failed checkpoint injection, one-hour packaged run and sanitized measurements. The extended catalog smoke also substitutes a same-seed archive at confirmation. Run it on a build containing the A04 identity fix.

## Build and release evidence
- Rust: fmt check, clippy workspace all targets, release workspace tests, build. Frontend and Electron: existing lint, typecheck, unit/build commands and actual smoke. Run applicable performance gates and archive/lifecycle regressions.
- Provide Windows artifact from CI or local build, exact SHA, checksums if available, launch instructions and data location. Artifact access depends on repository permissions; never call a public-repo artifact private. Keep upstream deploy/release jobs disabled; add separate authorized artifact-only workflow if needed.
- Distinguish built, tested in automated environment, tested on Windows, tested on owner's MSI. If Windows runtime unavailable, state that explicitly and deliver a reproducible MSI test checklist; no claim of accepted Windows Alpha until T01/T02/T04/T05/T07 pass on Windows and other acceptance-critical tests have evidence. A successful compile alone is a preview.
- No required check hidden as a generic "CI green"; examine job conclusions, source-key reuse, actual tested commit. Report all unresolved P0 separately from P1/P2, and do not claim acceptance with P0 open.
- PR includes concise summary, artifact/run links, actual test evidence, known risks, rollback/recovery note. Owner merges main. No release without explicit authorization.
