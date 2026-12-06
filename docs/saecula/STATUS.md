# Current status / handoff

Updated 2026-12-06. Alpha starts from `8a96617d0fb833ecd62dc6ca603d28643f44545a` (merged PR6). Local `main` and `origin/main` matched when the branch was created. No open PRs or other worktrees were present at setup.

## What is done
- PR1: deterministic full checkpoints and fork CI safeguards.
- PR2: native permanent vital history and genealogies.
- PR3: world lifecycle and permanent conclusion.
- PR4: permanent social/community history.
- PR5: memory identity/valence dedup and symmetric deterministic Q pruning. Motor CI [47551898150](https://github.com/antoninomariolacommare/evolutionary-world/actions/runs/47551898150) passed; final docs CI [47632014325](https://github.com/antoninomariolacommare/evolutionary-world/actions/runs/47632014325) passed. 1,227 Rust tests passed / 2 ignored according to [validation](../validation/cognition/6B1.md). Windows product not verified.
- Post-merge pipeline [47632558629](https://github.com/antoninomariolacommare/evolutionary-world/actions/runs/47632558629) completed successfully, verified after the workflow documents were prepared. Cache-cleanup run [47632558515](https://github.com/antoninomariolacommare/evolutionary-world/actions/runs/47632558515) reported startup_failure; inspect if relevant, not evidence of a motor failure. Recheck live results before implementation.

## What is not done
The Saecula observer opens from the Windows preview ZIP or through `dev:archive` and attaches to one separately launched world. It shows the live map, census, recorded parent and child links, and available vital and social events. The world catalog, community history UI, engine update workflow and Alpha acceptance remain open. See [BACKLOG](BACKLOG.md) for all acceptance-critical work.

## Next action
Connect a desktop catalog to the runtime so a user can select, create and reopen named worlds. Add community history to the observer and verify a historical individual whose runtime state has been removed. Preserve the current IPC and writer boundaries.

## Active work register
| Item | Evidence |
|---|---|
| Task and branch | A01–A06 development on `codex/saecula-alpha`, in the primary `Saecula Progetto` checkout. Native runtime `5a0cebb5`, Electron observer `3fcf0639`, individual archive `1b794ac4`, recovery smoke `ff0fdac5` and package source `9c58fb41630e3eb4bc0dd7487622ee08de7a58f5`. Git commits are local. |
| Baseline CI | [Run 47641773997](https://github.com/antoninomariolacommare/evolutionary-world/actions/runs/47641773997) passed native/WASM parity and the frontend build. Rust lint, test shards, performance gates and desktop typecheck were skipped on that run. Publication jobs were skipped. The two WASM packages supplied the renderer build. |
| Windows toolchain | Git 2.56.1, Rust/Cargo 1.100.1 with MSVC x64 and the `wasm32-unknown-unknown` target, Visual Studio 2022 Build Tools 17.14.45 and Windows SDK 10.0.26100.0, Node 24.22.3 and pnpm 11.25.0 on user PATH. |
| Desktop fixes | `3e109efa` makes the build portable across shells. `184199b0` corrects Windows file flushing during staged save migration and makes its tests runnable on an ordinary Windows account. |
| Build and startup | `cargo build --release --locked --bin simulation-rs --bin headless` succeeded. Headless seed 42 completed five ticks with 120 living inhabitants. `pnpm --dir apps/desktop run build` succeeded. Electron 45.2.3 opened the existing map (1384×697 canvas) with the native server returning HTTP 200 on `/health`, using an isolated data directory. |
| Automated checks | Electron main passed 221 tests with one macOS-only skip. The frontend passed 2,066 tests across 330 files after normalizing line endings in the command fixture check. `cargo test --release --locked -p world-history --lib` passed 30 tests. `cargo test --release --locked -p simulation-rs` passed 33 tests with one on-demand egress benchmark ignored. Workspace Clippy passed with `-D warnings` in Release. Rust format check passed with `--config newline_style=Auto`. ESLint passed on the changed renderer files. |
| Archive smoke | The Windows process smoke passed with engine `6d3ad889d5fa45c1116cae23fe063bb7c91aa7d71c9714e3d7ded199240bdbd4:parallel`. It checked a frame, census pagination, mutation without credentials, duplicate writer refusal, pause, speed, suspension at tick 21, resumed identity and permanent conclusion at tick 28 with readable history. The first run exposed a Windows lock error mapping and the retry included the fix. |
| Saecula observer smoke | Windows Electron displayed the native map and paged the census. The UI paused and continued the same session, the native tick advanced with the observer closed, a reopened observer suspended the world, and a fresh observer read the concluded census without a writer. Renderer requests used IPC. The native smoke also verified authorized stop and process exit. |
| Individual archive smoke | The Windows native smoke read a founder's first observation, empty recorded genealogy, vital and social pages, returned `null` for an unknown ID and rejected an incomplete cursor. Electron opened the corresponding person view and displayed its historical event in active and concluded worlds. |
| Process interruption | `node scripts/saecula-runtime-smoke.cjs` force-terminated a disposable Windows writer and recovered its durable tail. At tick 9, the resumed checkpoint SHA-256 and event batch hash matched an uninterrupted world with the same seed. |
| Windows preview artifact | `apps/desktop/out/saecula/Saecula-Development-Preview-x64.zip`, 169,977,909 bytes, SHA-256 `01b72aff637adf970416cdb5955b3e17513419a8727394b0b8c0a1234159555c`. Built from `9c58fb41630e3eb4bc0dd7487622ee08de7a58f5` with `pnpm --dir apps/desktop run pack:saecula:win`. Extracted to a disposable directory and launched on Windows with a fresh Electron profile and the bundled native runtime. Verified live canvas, census, localized person events and clean process exit. See [launch instructions](WINDOWS-PREVIEW.md). |
| Other local outputs | `target/release/simulation-rs.exe`, `target/release/headless.exe`, `apps/desktop/dist` and an application capture at `target/saecula-windows-smoke/package-lVpqrC/Saecula-preview.png`. The local WASM packages came from the matching CI build. Regenerating both WASM variants on Windows remains untested. |
| Outstanding evidence | Full Rust workspace tests, community and catalog integration, incompatible-build UI drills, long-duration measures, the fork artifact CI job and independent QA. |

If stopped by quota or context, resume by reading AGENTS, this entry, git status/log/diff and PR checks. A local-only commit is recoverable only from that local repository; do not claim remote persistence until push is confirmed. Never reset or clean a dirty worktree blindly. If an interruption prevents recording a handoff, inspect actual state before continuing.
